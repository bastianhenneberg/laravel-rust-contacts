//! `/contacts`: the list and search, adding a contact, a contact, changing it and deleting it.
//!
//! A client that asks for JSON gets JSON from every route. With the `ui` feature a browser gets the pages, and after a
//! change the page it leads to with a toast.

use std::collections::HashMap;

use laravel::http::{Created, NoContent};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use super::{PER_PAGE, SeenVersion, unless_stale, version_and_contact};
use crate::shown::{self, Listed};
use crate::{
    Contact, ContactId, ContactKind, ContactLink, ContactsUser, EmailBlock, ParseError, PossibleDuplicate, Seen,
    WrittenContact,
};

/// What the list and search read from the query string.
#[laravel::query]
pub(crate) struct ContactSearch {
    /// The words to search for, as [`search`](crate::search) reads them; none for every contact.
    #[default]
    pub(crate) search: String,
    /// Only people (`individual`) or only organizations (`org`); `422` for anything else but an empty value.
    pub(crate) kind: Option<String>,
}

impl ContactSearch {
    /// The kind asked for; see [`kind_asked`].
    pub(crate) fn kind(&self) -> laravel::Result<Option<ContactKind>> {
        kind_asked(self.kind.as_deref())
    }
}

/// The kind asked for, or `422` under `kind` for a value that is no kind, so that a typo doesn't list everyone.
pub(crate) fn kind_asked(kind: Option<&str>) -> laravel::Result<Option<ContactKind>> {
    let Some(kind) = kind else {
        return Ok(None);
    };
    match kind.parse() {
        Ok(kind) => Ok(Some(kind)),
        Err(error) => Err(InvalidInput::new().with("kind", ParseError::message(error)).into()),
    }
}

/// A contact with what the application shows beside it, and the blocks of its addresses.
#[derive(Serialize)]
pub(crate) struct Linked {
    #[serde(flatten)]
    contact: Contact,
    links: Vec<ContactLink>,
    email_blocks: Vec<EmailBlock>,
}

/// A contact just added, and the contacts that may be the same one.
#[derive(Serialize)]
pub(crate) struct Added {
    contact: Contact,
    possible_duplicates: Vec<PossibleDuplicate>,
}

impl From<crate::Created> for Added {
    fn from(created: crate::Created) -> Self {
        Self {
            contact: created.contact,
            possible_duplicates: created.possible_duplicates,
        }
    }
}

/// `GET /contacts`: the contacts found by `search`, of the `kind` asked for, [`PER_PAGE`] to a page (`page`), in the
/// order of their names, each as a list shows it with its links.
pub(crate) async fn index<U: ContactsUser>(
    user: Authenticated<U>,
    Query(asked): Query<ContactSearch>,
    #[cfg_attr(
        not(feature = "ui"),
        expect(unused_variables, reason = "only the pages ask what the client wants")
    )]
    request: Request,
) -> laravel::Result<Response> {
    let found = listed(&*user, &asked, PER_PAGE).await?.with_query_string();

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return Ok(pages::index_page(&*user, found, &asked).await?.into_response());
    }

    Ok(Json(found).into_response())
}

/// A page of the contacts `asked` finds, `per_page` of them, each as a list shows it with its links.
pub(crate) async fn listed<U: ContactsUser>(
    user: &U,
    asked: &ContactSearch,
    per_page: u64,
) -> laravel::Result<Paginator<Listed>> {
    let mut search = crate::search(&asked.search);
    if let Some(kind) = asked.kind()? {
        search = search.kind(kind);
    }
    shown::listed(user, &search, per_page).await
}

/// `POST /contacts`: adds the contact; `201` with it and the contacts that may be the same one, or in the browser the
/// contact's page.
#[cfg_attr(
    not(feature = "ui"),
    expect(
        clippy::extra_unused_type_parameters,
        reason = "the same route with and without the pages, which lead to the contact's page of `U`"
    )
)]
pub(crate) async fn store<U: ContactsUser>(request: Request) -> laravel::Result<Response> {
    let written = written_contact(&request)?;
    let created = crate::create(written).await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        super::Toast::Created.flash()?;
        return Ok(redirect!(show::<U>, created.contact.id).into_response());
    }

    Ok(Created(Added::from(created)).into_response())
}

/// `GET /contacts/{contact}`: the contact with its lists and links. The key of a contact merged into another shows
/// that one.
pub(crate) async fn show<U: ContactsUser>(
    user: Authenticated<U>,
    Params(id): Params<ContactId>,
    #[cfg_attr(
        not(feature = "ui"),
        expect(unused_variables, reason = "only the pages ask what the client wants")
    )]
    request: Request,
) -> laravel::Result<Response> {
    let contact = crate::find(id).await?.or_abort(404)?;
    let mut links = user.links(&[contact.id]).await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        let links = links.remove(&contact.id).unwrap_or_default();
        return Ok(pages::show_page(&*user, contact, links).await?.into_response());
    }

    Ok(Json(linked(contact, &mut links).await?).into_response())
}

/// The contact with its links out of `links`, and the blocks of its addresses.
pub(crate) async fn linked(
    contact: Contact,
    links: &mut HashMap<ContactId, Vec<ContactLink>>,
) -> laravel::Result<Linked> {
    Ok(Linked {
        links: links.remove(&contact.id).unwrap_or_default(),
        email_blocks: crate::blocks_of(&contact).await?,
        contact,
    })
}

/// `PUT /contacts/{contact}`: changes the contact into what the body holds, made on its `version`; `409` with the
/// contact as it is now when someone changed it since. The browser goes to the contact's page, or back to the form
/// with the conflict under `version`.
pub(crate) async fn update<U: ContactsUser>(
    user: Authenticated<U>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Response> {
    let changed = async {
        let (version, written) = version_and_contact(request.parse(), written_contact(&request)).await?;
        let contact = crate::update(Seen::new(contact.id, version), written).await?;

        #[cfg(feature = "ui")]
        if !request.wants_json() {
            super::Toast::Saved.flash()?;
            return Ok(redirect!(show::<U>, contact.id).into_response());
        }

        Ok(Json(contact).into_response())
    };
    let answer = changed.await;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return super::in_the_browser(&*user, answer);
    }

    unless_stale(&*user, answer)
}

/// `DELETE /contacts/{contact}`: deletes the contact, made on its `version`; `204`, `409` with the contact as it is
/// now when someone changed it since, or `409` with the application's reason when it keeps the contact. The browser
/// goes to the list, or stays with the conflict under `version` or the reason in a toast.
pub(crate) async fn destroy<U: ContactsUser>(
    user: Authenticated<U>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Response> {
    let deleted = async {
        let SeenVersion { version } = request.parse()?;
        crate::delete(Seen::new(contact.id, version)).await?;

        #[cfg(feature = "ui")]
        if !request.wants_json() {
            super::Toast::Deleted.flash()?;
            return Ok(redirect!(index::<U>).into_response());
        }

        Ok(NoContent.into_response())
    };
    let answer = deleted.await;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return super::in_the_browser(&*user, answer);
    }

    unless_stale(&*user, answer)
}

/// `GET /contacts/create`: the form for a new contact.
#[cfg(feature = "ui")]
pub(crate) async fn create<U: ContactsUser>() -> laravel::Result<Response> {
    Ok(pages::create_page::<U>().await?.into_response())
}

/// `GET /contacts/{contact}/edit`: the form for the contact as it is now.
#[cfg(feature = "ui")]
pub(crate) async fn edit<U: ContactsUser>(Params(id): Params<ContactId>) -> laravel::Result<Response> {
    let contact = crate::reading::loaded(id).await?;

    Ok(pages::edit_page::<U>(contact).await?.into_response())
}

/// The contact the body writes; see [`with_kind_message`].
fn written_contact(request: &Request) -> laravel::Result<WrittenContact> {
    request.parse().map_err(with_kind_message)
}

/// The messages of a written contact that doesn't pass, where a kind that is none hears what the list's `kind` says,
/// not the framework's words for a value that is no variant.
pub(crate) fn with_kind_message(error: laravel::Error) -> laravel::Error {
    let Some(input) = error.downcast_ref::<InvalidInput>() else {
        return error;
    };
    let mut own = InvalidInput::new();
    for (field, messages) in input.errors() {
        if field == "kind" {
            own.add("kind", ParseError::Kind.message());
        } else {
            for message in messages {
                own.add(field.clone(), message.clone());
            }
        }
    }
    own.into()
}

/// The contacts' pages.
#[cfg(feature = "ui")]
pub(crate) mod pages {
    use super::*;
    use crate::country::ASSIGNED;
    use crate::settings::Settings;
    use crate::shown::{Fields, Shown, ShownBlock, names_of};
    use crate::{ContactAbility, ExportFormat, Shared};
    use laravel::inertia::Page;

    /// A contact in the list, with the page it leads to.
    #[derive(Debug, Serialize, ts_rs::TS)]
    #[ts(rename = "ContactsRow")]
    struct Row {
        #[serde(flatten)]
        contact: Listed,
        href: String,
    }

    /// The links to the pages of a list, and where it stands.
    #[derive(Debug, Serialize, ts_rs::TS)]
    #[ts(rename = "ContactsPages")]
    pub(crate) struct Pages {
        current: u64,
        last: u64,
        total: u64,
        previous: Option<String>,
        next: Option<String>,
    }

    impl Pages {
        pub(crate) fn of<T>(page: &Paginator<T>) -> Self {
            Self {
                current: page.current_page(),
                last: page.last_page(),
                total: page.total(),
                previous: page.previous_page_url(),
                next: page.next_page_url(),
            }
        }
    }

    /// What the list was asked for, as the server understood it.
    #[derive(Debug, Serialize, ts_rs::TS)]
    #[ts(rename = "ContactsQuery")]
    struct Asked {
        search: crate::PersonalText,
        kind: Option<ContactKind>,
    }

    /// The contacts found, a page at a time.
    #[derive(laravel_rust_wayfinder::Page)]
    #[page("vendor/contacts/Index")]
    struct IndexPage {
        contacts: Vec<Row>,
        pages: Pages,
        query: Asked,
        /// The form for a new contact, for someone who may add one.
        create: Option<String>,
    }

    pub(super) async fn index_page<U: ContactsUser>(
        user: &U,
        found: Paginator<Listed>,
        asked: &ContactSearch,
    ) -> laravel::Result<Page> {
        let pages = Pages::of(&found);
        let contacts = found
            .into_items()
            .into_iter()
            .map(|contact| {
                Ok(Row {
                    href: route!(show::<U>, contact.id)?,
                    contact,
                })
            })
            .collect::<laravel::Result<_>>()?;
        let page = IndexPage {
            contacts,
            pages,
            query: Asked {
                search: asked.search.as_str().into(),
                kind: asked.kind()?,
            },
            create: if user.may(ContactAbility::Create).await? {
                Some(route!(create::<U>)?)
            } else {
                None
            },
        };
        Ok(page.render())
    }

    /// Another contact with one of the contact's email addresses or phone numbers.
    #[derive(Debug, Serialize, ts_rs::TS)]
    #[ts(rename = "ContactsDuplicate")]
    struct Duplicate {
        #[ts(type = "number")]
        id: ContactId,
        display_name: crate::PersonalText,
        /// The email address or phone number both have, as it is shown.
        shares: crate::PersonalText,
        href: String,
        /// Merging it into this contact, for someone who may merge.
        merge: Option<String>,
    }

    /// A contact with everything it holds, and what the reader may do with it.
    #[derive(laravel_rust_wayfinder::Page)]
    #[page("vendor/contacts/Show")]
    struct ShowPage {
        contact: Shown,
        /// The contact's addresses no mail goes to.
        email_blocks: Vec<ShownBlock>,
        /// What the application shows beside the contact.
        contact_links: Vec<ContactLink>,
        /// Other contacts that may be the same one.
        possible_duplicates: Vec<Duplicate>,
        /// The form to change it, for someone who may.
        edit: Option<String>,
        /// Where deleting it goes, for someone who may.
        destroy: Option<String>,
        /// Merging another contact into it, for someone who may.
        merge: Option<String>,
        /// Its export in each format, for someone who may.
        export: Option<Exports>,
        /// Where blocking mail to one of its addresses goes, and lifting a block, for someone who may.
        email_blocks_action: Option<String>,
        index: String,
    }

    /// Where a contact's export is, in each format.
    #[derive(Debug, Serialize, ts_rs::TS)]
    #[ts(rename = "ContactsExports")]
    struct Exports {
        /// As vCard 4.0.
        vcard: String,
        /// As JSContact.
        jscontact: String,
    }

    impl Exports {
        fn of<U: ContactsUser>(id: ContactId) -> laravel::Result<Self> {
            let export = route!(crate::http::exports::show::<U>, id)?;
            Ok(Self {
                vcard: format!("{export}?format={}", ExportFormat::VCard),
                jscontact: format!("{export}?format={}", ExportFormat::JsContact),
            })
        }
    }

    pub(super) async fn show_page<U: ContactsUser>(
        user: &U,
        contact: Contact,
        links: Vec<ContactLink>,
    ) -> laravel::Result<Page> {
        let id = contact.id;
        let may = |ability| user.may(ability);
        let (may_update, may_delete, may_merge, may_export, may_block) = (
            may(ContactAbility::Update).await?,
            may(ContactAbility::Delete).await?,
            may(ContactAbility::Merge).await?,
            may(ContactAbility::Export).await?,
            may(ContactAbility::Block).await?,
        );
        let merge_with = |from: Option<ContactId>| -> laravel::Result<Option<String>> {
            if !may_merge {
                return Ok(None);
            }
            let merge = route!(crate::http::merges::create::<U>, id)?;
            Ok(Some(match from {
                Some(from) => format!("{merge}?from={from}"),
                None => merge,
            }))
        };
        let possible_duplicates = crate::writing::possible_duplicates(&contact)
            .await?
            .into_iter()
            .map(|duplicate| {
                let shares = match &duplicate.shares {
                    Shared::EmailAddress(address) => address.to_string().into(),
                    Shared::PhoneNumber(number) => number.display().into(),
                };
                Ok(Duplicate {
                    href: route!(show::<U>, duplicate.id)?,
                    merge: merge_with(Some(duplicate.id))?,
                    id: duplicate.id,
                    display_name: duplicate.display_name,
                    shares,
                })
            })
            .collect::<laravel::Result<_>>()?;
        let names = names_of(&Shown::places(&contact)).await?;
        let email_blocks = crate::blocks_of(&contact).await?.iter().map(ShownBlock::of).collect();

        let page = ShowPage {
            email_blocks,
            contact: Shown::of(contact, &names, |other| route!(show::<U>, other))?,
            contact_links: links,
            possible_duplicates,
            edit: if may_update { Some(route!(edit::<U>, id)?) } else { None },
            destroy: if may_delete {
                Some(route!(destroy::<U>, id)?)
            } else {
                None
            },
            merge: merge_with(None)?,
            export: if may_export { Some(Exports::of::<U>(id)?) } else { None },
            email_blocks_action: if may_block {
                Some(route!(crate::http::email_blocks::store::<U>, id)?)
            } else {
                None
            },
            index: route!(index::<U>)?,
        };
        Ok(page.render())
    }

    /// The choices of the form that come from the server.
    #[derive(Debug, Serialize, ts_rs::TS)]
    #[ts(rename = "ContactsChoices")]
    struct Choices {
        /// The codes of ISO 3166-1 a postal address may name, which the page names in the reader's language.
        countries: Vec<&'static str>,
        /// The country a new postal address starts with, the application's default.
        default_country: &'static str,
    }

    impl Choices {
        async fn now() -> laravel::Result<Self> {
            let settings = laravel::resolve::<Settings>().await?;
            Ok(Self {
                countries: ASSIGNED.to_vec(),
                default_country: settings.default_country.as_str(),
            })
        }
    }

    /// The form for a new contact.
    #[derive(laravel_rust_wayfinder::Page)]
    #[page("vendor/contacts/Create")]
    struct CreatePage {
        choices: Choices,
        /// Where the form goes.
        action: String,
        index: String,
    }

    pub(super) async fn create_page<U: ContactsUser>() -> laravel::Result<Page> {
        let page = CreatePage {
            choices: Choices::now().await?,
            action: route!(store::<U>)?,
            index: route!(index::<U>)?,
        };
        Ok(page.render())
    }

    /// The form for a contact as it is now.
    #[derive(laravel_rust_wayfinder::Page)]
    #[page("vendor/contacts/Edit")]
    struct EditPage {
        contact: Fields,
        /// The name it is shown with now.
        display_name: crate::PersonalText,
        /// The version the change is made on.
        version: i64,
        /// Whether its kind stays as it is: a contact with people or organizations keeps it.
        kind_locked: bool,
        choices: Choices,
        /// Where the form goes.
        action: String,
        /// The contact's page.
        back: String,
    }

    pub(super) async fn edit_page<U: ContactsUser>(contact: Contact) -> laravel::Result<Page> {
        let id = contact.id;
        let page = EditPage {
            contact: Fields::of(&contact),
            display_name: contact.display_name.clone(),
            version: contact.version,
            kind_locked: !(contact.organizations.is_empty() && contact.people.is_empty()),
            choices: Choices::now().await?,
            action: route!(update::<U>, id)?,
            back: route!(show::<U>, id)?,
        };
        Ok(page.render())
    }
}
