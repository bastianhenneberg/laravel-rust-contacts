//! The address book's tools for MCP clients, on laravel-rust-mcp-access: what the routes do, through the same
//! functions, for the same people.
//!
//! Each tool first asks the application whether the holder may view contacts and do what the tool does, as
//! every route does, and answers "you may not do that" to anyone who may not, before it reads its arguments. A tool
//! that names a contact by `id` then answers "not found" for a key without a contact, and only then reads the rest of
//! its arguments. A change made on an old version, or one the application refuses, answers as input that doesn't pass:
//! the message under `version` (or `from_version`), or the application's reason under `id` (or `from`). The client
//! reads the contact as it is now with `contacts_show`.
//!
//! A tool that changes something runs in the transaction the MCP server opens around it. It locks the contacts it names
//! before it reads anything else, the application's answers included, so that two changes of one contact wait for each
//! other as they do on the routes.

use std::marker::PhantomData;
use std::sync::Arc;

use laravel::lang;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use laravel_rust_mcp_access::{Called, Effect, McpHolder, McpRequest, SwitchedOn, Tool, arguments};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::http::contacts::{Added, kind_asked, linked, with_kind_message};
use crate::http::email_blocks::{Blocking, Unblocking, address_of};
use crate::http::merges::Merging;
use crate::http::{PER_PAGE, SeenVersion, version_and_contact};
use crate::messages::{
    AFFILIATE_TOOL, BLOCK_EMAIL_TOOL, CONTACT_CHANGED, CREATE_TOOL, DELETE_TOOL, EXPORT_TOOL, LIST_TOOL, MERGE_TOOL,
    PEOPLE_TOOL, SHOW_TOOL, UNAFFILIATE_TOOL, UNBLOCK_EMAIL_TOOL, UPDATE_TOOL,
};
use crate::shown;
use crate::writing::{lock_ahead, lock_with_their_organizations};
use crate::{
    Contact, ContactAbility, ContactId, ContactsUser, DeletionRefused, ExportFormat, MergeRefused, Seen, Stale,
    WrittenAffiliation, WrittenContact,
};

/// A holder of MCP tokens who may be someone the address book asks: the application's user behind a token.
///
/// ```ignore
/// use laravel_rust_contacts::mcp::ContactsHolder;
///
/// impl ContactsHolder for User {
///     type User = User;
///
///     fn contacts_user(&self) -> Option<&User> {
///         Some(self)
///     }
/// }
/// ```
///
/// The tools ask [`ContactsUser::may`], [`links`](ContactsUser::links) and
/// [`export_sections`](ContactsUser::export_sections) of this user, not of the token. An application whose tokens let
/// someone do less than in the browser, such as one where a super admin holds their super powers only through a token
/// that opens an area for them, answers there as the token of the current request lets them act: with
/// `laravel_rust_api_tokens::current_token()`, which is the token of the MCP call.
///
/// An agent at one of the application's MCP entrances (`McpEntrance`) calls without a token: `current_token()` is
/// `None` for it, as in the browser. Where its entrance's `caller` builds the holder, leave out whatever the person
/// holds only in the browser, such as a super admin's powers.
pub trait ContactsHolder: McpHolder {
    /// The application's user, whom the address book asks what they may do.
    type User: ContactsUser;

    /// The person behind the token; none for a holder who is no person, such as a service account, whom the tools
    /// answer "you may not do that".
    fn contacts_user(&self) -> Option<&Self::User>;
}

/// The address book's tools in `area` of the application, one for each route:
///
/// | Tool | Ability | Does |
/// |---|---|---|
/// | `contacts_list` | `View` | lists contacts found by `search`, of `kind`, a `page` of [`PER_PAGE`] at a time |
/// | `contacts_show` | `View` | shows the contact `id` with its links; a merged key shows the contact it went into |
/// | `contacts_create` | `View` and `Create` | adds a contact and names its possible duplicates |
/// | `contacts_update` | `View` and `Update` | changes the contact `id`, made on its `version` |
/// | `contacts_delete` | `View` and `Delete` | deletes the contact `id`, made on its `version` |
/// | `contacts_merge` | `View` and `Merge` | merges the contact `from` into the contact `id` |
/// | `contacts_export` | `View` and `Export` | exports the contact `id` as vCard or JSContact, in `format` |
/// | `contacts_people` | `View` | lists the people of the organization `id` |
/// | `contacts_affiliate` | `View` and `Update` | places the person `person` at the organization `id` |
/// | `contacts_unaffiliate` | `View` and `Update` | removes the person `person` from the organization `id` |
///
/// They are there while the address book is [switched on](crate::address_book). Their descriptions come in the
/// holder's language, the one [`McpHolder::speaking`] sets.
///
/// ```ignore
/// let tools = laravel_rust_contacts::mcp::tools::<User>(Area::Contacts);
/// ```
#[must_use]
pub fn tools<H: ContactsHolder>(area: H::Area) -> Vec<Arc<dyn Tool<H>>> {
    Action::ALL
        .into_iter()
        .map(|action| {
            Arc::new(ContactsTool::<H> {
                action,
                area,
                holder: PhantomData,
            }) as Arc<dyn Tool<H>>
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    List,
    Show,
    Create,
    Update,
    Delete,
    Merge,
    Export,
    People,
    Affiliate,
    Unaffiliate,
    BlockEmail,
    UnblockEmail,
}

impl Action {
    const ALL: [Self; 12] = [
        Self::List,
        Self::Show,
        Self::Create,
        Self::Update,
        Self::Delete,
        Self::Merge,
        Self::Export,
        Self::People,
        Self::Affiliate,
        Self::Unaffiliate,
        Self::BlockEmail,
        Self::UnblockEmail,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::List => "contacts_list",
            Self::Show => "contacts_show",
            Self::Create => "contacts_create",
            Self::Update => "contacts_update",
            Self::Delete => "contacts_delete",
            Self::Merge => "contacts_merge",
            Self::Export => "contacts_export",
            Self::People => "contacts_people",
            Self::Affiliate => "contacts_affiliate",
            Self::Unaffiliate => "contacts_unaffiliate",
            Self::BlockEmail => "contacts_block_email",
            Self::UnblockEmail => "contacts_unblock_email",
        }
    }

    const fn description(self) -> &'static str {
        match self {
            Self::List => LIST_TOOL,
            Self::Show => SHOW_TOOL,
            Self::Create => CREATE_TOOL,
            Self::Update => UPDATE_TOOL,
            Self::Delete => DELETE_TOOL,
            Self::Merge => MERGE_TOOL,
            Self::Export => EXPORT_TOOL,
            Self::People => PEOPLE_TOOL,
            Self::Affiliate => AFFILIATE_TOOL,
            Self::Unaffiliate => UNAFFILIATE_TOOL,
            Self::BlockEmail => BLOCK_EMAIL_TOOL,
            Self::UnblockEmail => UNBLOCK_EMAIL_TOOL,
        }
    }

    /// What the holder may do besides viewing contacts, as the matching route asks.
    const fn ability(self) -> ContactAbility {
        match self {
            Self::List | Self::Show | Self::People => ContactAbility::View,
            Self::Create => ContactAbility::Create,
            Self::Update | Self::Affiliate | Self::Unaffiliate => ContactAbility::Update,
            Self::Delete => ContactAbility::Delete,
            Self::Merge => ContactAbility::Merge,
            Self::Export => ContactAbility::Export,
            Self::BlockEmail | Self::UnblockEmail => ContactAbility::Block,
        }
    }

    /// A merge removes the contact that goes into the other; lifting a block removes the block.
    const fn effect(self) -> Effect {
        match self {
            Self::List | Self::Show | Self::Export | Self::People => Effect::Reads,
            Self::Create => Effect::Creates,
            Self::Update | Self::Affiliate | Self::BlockEmail => Effect::Updates,
            Self::Delete | Self::Merge | Self::Unaffiliate | Self::UnblockEmail => Effect::Deletes,
        }
    }

    fn schema(self) -> Map<String, Value> {
        let id = json!({ "type": "integer", "minimum": 1, "description": "the contact's key" });
        let version = json!({ "type": "integer", "description": "the contact's `version` as it was read" });
        let page = json!({ "type": "integer", "minimum": 1 });
        let person = json!({ "type": "integer", "minimum": 1, "description": "the person's key" });
        let address = json!({ "type": "string", "description": "one of the contact's email addresses, in any case" });
        match self {
            Self::List => object(
                [
                    (
                        "search",
                        json!({
                            "type": "string",
                            "description": "words to find in a name, an email address or a phone number",
                        }),
                    ),
                    ("kind", json!({ "type": "string", "enum": ["individual", "org"] })),
                    ("page", page),
                ],
                &[],
            ),
            Self::Show => object([("id", id)], &["id"]),
            Self::People => object([("id", id), ("page", page)], &["id"]),
            Self::Export => object(
                [
                    ("id", id),
                    (
                        "format",
                        json!({ "type": "string", "enum": ["vcard", "jscontact"], "default": "vcard" }),
                    ),
                ],
                &["id"],
            ),
            Self::Create => contact_schema(Map::new()),
            Self::Update => contact_schema(Map::from_iter([("id".to_owned(), id), ("version".to_owned(), version)])),
            Self::Delete => object([("id", id), ("version", version)], &["id", "version"]),
            Self::Merge => object(
                [
                    ("id", id),
                    ("version", version),
                    (
                        "from",
                        json!({ "type": "integer", "minimum": 1, "description": "the key of the contact that goes" }),
                    ),
                    (
                        "from_version",
                        json!({ "type": "integer", "description": "the `version` of the contact that goes" }),
                    ),
                ],
                &["id", "version", "from", "from_version"],
            ),
            Self::Affiliate => object(
                [
                    ("id", id),
                    ("person", person),
                    ("function", json!({ "type": ["string", "null"], "maxLength": 120 })),
                    (
                        "position",
                        json!({
                            "type": ["integer", "null"],
                            "minimum": 0,
                            "description": "the person's place among the organization's people, from 0",
                        }),
                    ),
                ],
                &["id", "person"],
            ),
            Self::Unaffiliate => object([("id", id), ("person", person)], &["id", "person"]),
            Self::BlockEmail => object(
                [
                    ("id", id),
                    ("address", address),
                    (
                        "reason",
                        json!({
                            "type": "string",
                            "enum": ["bounce", "complaint", "sending_failure", "other"],
                            "description": "why: a hard bounce, a complaint or objection, sending failed again and \
                                again, or another reason",
                        }),
                    ),
                ],
                &["id", "address", "reason"],
            ),
            Self::UnblockEmail => object([("id", id), ("address", address)], &["id", "address"]),
        }
    }

    /// Locks the contacts the change names, as [`run`](Self::run) does first. A merge or a deletion that finds an
    /// organization held answers its [`Stale`] here, to be told after the rights are checked; any other error is the
    /// answer at once.
    async fn locked_first(self, input: &Value) -> laravel::Result<Option<laravel::Error>> {
        match self {
            Self::Merge | Self::Delete => match lock_with_their_organizations(&contacts_named(input)).await {
                Err(error) if error.downcast_ref::<Stale>().is_some() => Ok(Some(error)),
                locked => locked.map(|()| None),
            },
            _ if self.effect() != Effect::Reads => lock_ahead(contacts_named(input)).await.map(|()| None),
            _ => Ok(None),
        }
    }

    /// Locks the contacts a change names first, then asks for the rights, then reads the arguments, then does what the
    /// route does. A tool that changes something runs in the transaction the MCP server opens around it: the lock is
    /// its first statement, so that a second change at the same time waits for it before it reads anything, the
    /// application's answer to who may do it included, as on the routes. Only arguments that don't pass make it look
    /// for the contacts they name, to answer `404` for one that isn't there before their messages; the change itself
    /// answers `404` for a contact it doesn't find. A merge or a deletion, which moves or removes a person's places,
    /// locks the organizations of those places with them. When an organization stays held, that change is told the
    /// contact changed, as when it was made on an old version, once the rights are checked.
    async fn run<H: ContactsHolder>(self, holder: &H, input: Value) -> laravel::Result<Value> {
        let held = self.locked_first(&input).await?;
        let user = holder.contacts_user().or_abort(403)?;
        allowed(user, self.ability()).await?;
        if let Some(stale) = held {
            // The first contact named is the one under `id`, whose version is `version`.
            return told_as_input(Err(stale), |_| "version", "id");
        }
        match self {
            Self::List => {
                let listing: Listing = arguments(input).await?;
                let mut searched = crate::search(listing.search.as_deref().unwrap_or_default());
                if let Some(kind) = kind_asked(listing.kind.as_deref())? {
                    searched = searched.kind(kind);
                }
                let searched = searched.page(listing.page.unwrap_or(1));
                answer(&Numbered::of(shown::listed(user, &searched, PER_PAGE).await?))
            }
            Self::Show => {
                let contact = crate::find(key(input).await?).await?.or_abort(404)?;
                let mut links = user.links(&[contact.id]).await?;
                answer(&linked(contact, &mut links).await?)
            }
            Self::Create => {
                let written: WrittenContact = arguments(input).await.map_err(with_kind_message)?;
                answer(&Added::from(crate::create(written).await?))
            }
            Self::Update => {
                let read = async {
                    let id = key(input.clone()).await?;
                    let (version, written) = version_and_contact(
                        arguments(input.clone()).await,
                        arguments(input.clone()).await.map_err(with_kind_message),
                    )
                    .await?;
                    Ok((id, version, written))
                };
                let (id, version, written) = found_first(read.await, &input, &["id"]).await?;
                let changed = crate::update(Seen::new(id, version), written).await;
                answer(&told_as_input(changed, |_| "version", "id")?)
            }
            Self::Delete => {
                let read = async {
                    Ok((
                        key(input.clone()).await?,
                        arguments::<SeenVersion>(input.clone()).await?,
                    ))
                };
                let (id, SeenVersion { version }) = found_first(read.await, &input, &["id"]).await?;
                told_as_input(crate::delete(Seen::new(id, version)).await, |_| "version", "id")?;
                answer(&json!({ "deleted": id }))
            }
            Self::Merge => {
                let read = async { Ok((key(input.clone()).await?, arguments::<Merging>(input.clone()).await?)) };
                let (into, merging) = found_first(read.await, &input, &["id", "from"]).await?;
                let from = ContactId::new(merging.from);
                let merged =
                    crate::merge(Seen::new(from, merging.from_version), Seen::new(into, merging.version)).await;
                let stale_field = |current: &Contact| if current.id == from { "from_version" } else { "version" };
                answer(&told_as_input(merged, stale_field, "from")?)
            }
            Self::Export => {
                let contact = Contact::query().find(key(input.clone()).await?).await?.or_abort(404)?;
                let Formatting { format } = arguments(input).await?;
                let format = ExportFormat::asked(format.as_deref())?;
                let sections = user.export_sections(contact.id).await?;
                answer(&crate::export(contact, format, crate::ExportedBy::User, sections).await?)
            }
            Self::Affiliate => affiliating(input).await,
            Self::Unaffiliate => unaffiliating(input).await,
            Self::BlockEmail => blocking(input).await,
            Self::UnblockEmail => unblocking(input).await,
            Self::People => {
                let organization = existing(input.clone()).await?;
                let paging: Paging = arguments(input).await?;
                let people = crate::people_at(organization)
                    .page(paging.page.unwrap_or(1))
                    .paginate(PER_PAGE)
                    .await?;
                answer(&Numbered::of(people))
            }
        }
    }
}

/// Places a person at an organization, the arguments read once both are locked and the rights checked.
async fn affiliating(input: Value) -> laravel::Result<Value> {
    let read = async {
        let organization = key(input.clone()).await?;
        let PersonKey { person } = arguments(input.clone()).await?;
        let written: WrittenAffiliation = arguments(input.clone()).await?;
        Ok((organization, ContactId::new(person.unwrap_or_default()), written))
    };
    let (organization, person, written) = found_first(read.await, &input, &["id", "person"]).await?;
    answer(&crate::affiliate(person, organization, written).await?)
}

/// Removes a person from an organization, the arguments read once both are locked and the rights checked.
async fn unaffiliating(input: Value) -> laravel::Result<Value> {
    let read = async {
        let organization = key(input.clone()).await?;
        let PersonKey { person } = arguments(input.clone()).await?;
        Ok((organization, ContactId::new(person.unwrap_or_default())))
    };
    let (organization, person) = found_first(read.await, &input, &["id", "person"]).await?;
    crate::unaffiliate(person, organization).await?;
    answer(&json!({ "removed": { "person": person, "organization": organization } }))
}

/// Blocks an address of a contact, the arguments read once it is locked and the rights checked.
async fn blocking(input: Value) -> laravel::Result<Value> {
    let read = async {
        let id = key(input.clone()).await?;
        let Blocking { address, reason } = arguments(input.clone()).await?;
        Ok((id, address_of(&address)?, reason))
    };
    let (id, address, reason) = found_first(read.await, &input, &["id"]).await?;
    answer(&crate::block_email_of(id, &address, reason).await?)
}

/// Lifts the block of an address of a contact, the arguments read once it is locked and the rights checked.
async fn unblocking(input: Value) -> laravel::Result<Value> {
    let read = async {
        let id = key(input.clone()).await?;
        let Unblocking { address } = arguments(input.clone()).await?;
        Ok((id, address_of(&address)?))
    };
    let (id, address) = found_first(read.await, &input, &["id"]).await?;
    answer(&json!({ "unblocked": crate::unblock_email_of(id, &address).await? }))
}

struct ContactsTool<H: McpHolder> {
    action: Action,
    area: H::Area,
    holder: PhantomData<fn() -> H>,
}

impl<H: ContactsHolder> Tool<H> for ContactsTool<H> {
    fn name(&self) -> &'static str {
        self.action.name()
    }

    fn area(&self) -> H::Area {
        self.area
    }

    fn effect(&self) -> Effect {
        self.action.effect()
    }

    fn description(&self, _: &H) -> String {
        lang::get!(self.action.description(), per_page = PER_PAGE)
    }

    fn input_schema(&self) -> Map<String, Value> {
        self.action.schema()
    }

    fn call<'a>(&'a self, user: &'a H, arguments: Value, _: &'a McpRequest) -> Called<'a> {
        Box::pin(self.action.run(user, arguments))
    }

    fn is_switched_on(&self) -> SwitchedOn<'_> {
        Box::pin(laravel::feature::active(crate::address_book))
    }
}

/// `403` unless `user` may view contacts and do `ability`, as the routes ask.
async fn allowed<U: ContactsUser>(user: &U, ability: ContactAbility) -> laravel::Result<()> {
    let may = user.may(ContactAbility::View).await? && (ability == ContactAbility::View || user.may(ability).await?);
    laravel::abort_unless(may, 403)
}

/// The contacts the arguments name by a key, `id`, `from` or `person`, for the lock a change takes first.
fn contacts_named(input: &Value) -> Vec<ContactId> {
    ["id", "from", "person"]
        .into_iter()
        .filter_map(|key| input.get(key).and_then(Value::as_i64))
        .filter(|id| *id > 0)
        .map(ContactId::new)
        .collect()
}

/// The key `id` names.
async fn key(input: Value) -> laravel::Result<ContactId> {
    let Key { id } = arguments(input).await?;
    Ok(ContactId::new(id.unwrap_or_default()))
}

/// The contact `id` names, or `404` when there is none: a merged key isn't followed, so that nothing changes a contact
/// the client didn't mean.
async fn existing(input: Value) -> laravel::Result<ContactId> {
    let id = key(input).await?;
    Ok(Contact::query().find(id).await?.or_abort(404)?.id)
}

/// What the arguments held, or, when they don't pass, `404` for the first of the contacts `keys` name that isn't
/// there, before the messages: input is never checked against a contact that doesn't exist.
async fn found_first<T>(read: laravel::Result<T>, input: &Value, keys: &[&str]) -> laravel::Result<T> {
    let Err(error) = read else {
        return read;
    };
    if error.downcast_ref::<InvalidInput>().is_some() {
        for key in keys {
            if let Some(id) = input.get(key).and_then(Value::as_i64).filter(|id| *id > 0) {
                Contact::query().find(ContactId::new(id)).await?.or_abort(404)?;
            }
        }
    }
    Err(error)
}

/// `done`, or, for a change made on an old version, the message under the field `stale_field` names for the contact as
/// it is now, and for a change the application refused, its reason under `refused_field`: a client reads both as it
/// reads input that doesn't pass, which MCP answers with its messages, unlike a conflict.
fn told_as_input<T>(
    done: laravel::Result<T>,
    stale_field: impl Fn(&Contact) -> &'static str,
    refused_field: &'static str,
) -> laravel::Result<T> {
    let Err(error) = done else {
        return done;
    };
    if let Some(stale) = error.downcast_ref::<Stale>() {
        return Err(InvalidInput::new()
            .with(stale_field(&stale.current), lang::get!(CONTACT_CHANGED))
            .into());
    }
    let reason = error
        .downcast_ref::<DeletionRefused>()
        .map(|refused| refused.reason.clone())
        .or_else(|| {
            error
                .downcast_ref::<MergeRefused>()
                .map(|refused| refused.reason.clone())
        });
    match reason {
        Some(reason) => Err(InvalidInput::new().with(refused_field, reason).into()),
        None => Err(error),
    }
}

/// A page for a client: the numbers of the pages instead of links, which lead nowhere for it.
#[derive(Serialize)]
struct Numbered<T> {
    data: Vec<T>,
    current_page: u64,
    last_page: u64,
    total: u64,
}

impl<T> Numbered<T> {
    fn of(found: Paginator<T>) -> Self {
        Self {
            current_page: found.current_page(),
            last_page: found.last_page(),
            total: found.total(),
            data: found.into_items(),
        }
    }
}

/// What `contacts_list` reads.
#[laravel::input]
struct Listing {
    search: Option<String>,
    kind: Option<String>,
    #[validate(min_value(1))]
    page: Option<u64>,
}

/// The format `contacts_export` reads.
#[laravel::input]
struct Formatting {
    format: Option<String>,
}

/// The page `contacts_people` reads.
#[laravel::input]
struct Paging {
    #[validate(min_value(1))]
    page: Option<u64>,
}

/// The contact a tool names.
#[laravel::input]
struct Key {
    #[validate(required, min_value(1))]
    id: Option<i64>,
}

/// The person a tool places at an organization or removes from it.
#[laravel::input]
struct PersonKey {
    #[validate(required, min_value(1))]
    person: Option<i64>,
}

fn answer(value: &impl Serialize) -> laravel::Result<Value> {
    Ok(serde_json::to_value(value)?)
}

/// An object of `properties`, needing `required`.
fn object<const N: usize>(properties: [(&str, Value); N], required: &[&str]) -> Map<String, Value> {
    let properties: Map<String, Value> = properties
        .into_iter()
        .map(|(name, schema)| (name.to_owned(), schema))
        .collect();
    schema_of(properties, required)
}

fn schema_of(properties: Map<String, Value>, required: &[impl AsRef<str>]) -> Map<String, Value> {
    let required: Vec<&str> = required.iter().map(AsRef::as_ref).collect();
    Map::from_iter([
        ("type".to_owned(), json!("object")),
        ("properties".to_owned(), Value::Object(properties)),
        ("required".to_owned(), json!(required)),
    ])
}

/// The schema of a [`WrittenContact`], with `more` properties before its own, which they need as well.
fn contact_schema(more: Map<String, Value>) -> Map<String, Value> {
    let text = |length: u32| json!({ "type": ["string", "null"], "maxLength": length });
    let list = |properties: Value, required: &[&str]| {
        json!({
            "type": "array",
            "maxItems": 20,
            "items": { "type": "object", "properties": properties, "required": required },
        })
    };
    let required: Vec<String> = more.keys().cloned().chain(["kind".to_owned()]).collect();
    let mut properties = more;
    properties.extend([
        (
            "kind".to_owned(),
            json!({ "type": "string", "enum": ["individual", "org"] }),
        ),
        ("given_name".to_owned(), text(120)),
        ("family_name".to_owned(), text(120)),
        ("name".to_owned(), text(200)),
        (
            "birthday".to_owned(),
            json!({
                "type": ["string", "null"],
                "description": "a person's birthday, as 1985-04-12, or as --04-12 without the year",
            }),
        ),
        ("job_title".to_owned(), text(120)),
        (
            "emails".to_owned(),
            list(
                json!({
                    "address": { "type": "string" },
                    "kind": { "type": "string", "enum": ["work", "home", "other"] },
                }),
                &["address", "kind"],
            ),
        ),
        (
            "phones".to_owned(),
            list(
                json!({
                    "number": {
                        "type": "string",
                        "description": "without its country code, in the application's default country",
                    },
                    "kind": { "type": "string", "enum": ["work", "mobile", "home", "fax", "other"] },
                }),
                &["number", "kind"],
            ),
        ),
        (
            "urls".to_owned(),
            json!({
                "type": "array",
                "maxItems": 20,
                "items": { "type": "string", "description": "an https:// or http:// address, the first the website" },
            }),
        ),
        (
            "addresses".to_owned(),
            list(
                json!({
                    "kind": { "type": "string", "enum": ["main", "billing", "delivery", "other"] },
                    "label": text(120),
                    "street": { "type": "string", "maxLength": 200 },
                    "extended": text(200),
                    "postal_code": text(16),
                    "locality": { "type": "string", "maxLength": 120 },
                    "region": text(120),
                    "country": { "type": "string", "description": "a code of ISO 3166-1, such as DE" },
                }),
                &["kind", "street", "locality", "country"],
            ),
        ),
        ("note".to_owned(), text(10_000)),
    ]);
    schema_of(properties, &required)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::Action;
    use crate::{AddressKind, BlockReason, ContactKind, EmailKind, PhoneKind};

    /// The values a schema offers at `pointer`.
    fn offered(action: Action, pointer: &str) -> Vec<String> {
        Value::Object(action.schema())
            .pointer(pointer)
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |values| {
                values.iter().filter_map(Value::as_str).map(str::to_owned).collect()
            })
    }

    fn written(value: impl serde::Serialize) -> String {
        serde_json::to_value(value)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default()
    }

    /// A new kind fails to compile here until the schemas offer it.
    #[test]
    fn the_schemas_offer_every_kind() {
        for kind in [ContactKind::Person, ContactKind::Organization] {
            match kind {
                ContactKind::Person | ContactKind::Organization => {}
            }
            assert!(offered(Action::Create, "/properties/kind/enum").contains(&written(kind)));
            assert!(offered(Action::List, "/properties/kind/enum").contains(&written(kind)));
        }
        for kind in [EmailKind::Work, EmailKind::Home, EmailKind::Other] {
            match kind {
                EmailKind::Work | EmailKind::Home | EmailKind::Other => {}
            }
            assert!(offered(Action::Update, "/properties/emails/items/properties/kind/enum").contains(&written(kind)));
        }
        for kind in [
            PhoneKind::Work,
            PhoneKind::Mobile,
            PhoneKind::Home,
            PhoneKind::Fax,
            PhoneKind::Other,
        ] {
            match kind {
                PhoneKind::Work | PhoneKind::Mobile | PhoneKind::Home | PhoneKind::Fax | PhoneKind::Other => {}
            }
            assert!(offered(Action::Update, "/properties/phones/items/properties/kind/enum").contains(&written(kind)));
        }
        for kind in [
            AddressKind::Main,
            AddressKind::Billing,
            AddressKind::Delivery,
            AddressKind::Other,
        ] {
            match kind {
                AddressKind::Main | AddressKind::Billing | AddressKind::Delivery | AddressKind::Other => {}
            }
            assert!(
                offered(Action::Create, "/properties/addresses/items/properties/kind/enum").contains(&written(kind))
            );
        }
        for reason in [
            BlockReason::Bounce,
            BlockReason::Complaint,
            BlockReason::SendingFailure,
            BlockReason::Other,
        ] {
            match reason {
                BlockReason::Bounce | BlockReason::Complaint | BlockReason::SendingFailure | BlockReason::Other => {}
            }
            assert!(offered(Action::BlockEmail, "/properties/reason/enum").contains(&written(reason)));
        }
    }

    #[test]
    fn a_change_needs_the_key_and_version_besides_the_kind() {
        assert_eq!(offered(Action::Create, "/required"), ["kind"]);
        assert_eq!(offered(Action::Update, "/required"), ["id", "version", "kind"]);
    }
}
