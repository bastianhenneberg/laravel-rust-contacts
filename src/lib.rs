//! An address book for Laravel for Rust applications: people and organizations with their email addresses, phone
//! numbers and postal addresses.
//!
//! Early release: the API may still change before 1.0. Versions follow semver, so a change that breaks your code
//! comes with a new minor version (0.x) and a note in CHANGELOG.md. Report vulnerabilities privately as described in
//! [SECURITY.md].
//!
//! [SECURITY.md]: https://github.com/bastianhenneberg/laravel-rust-contacts/blob/main/SECURITY.md
//!
//! A contact's values are types rather than strings, each made only by parsing the text people enter, so a value
//! that isn't valid can't be stored, and two ways of writing the same value are one:
//!
//! - [`ContactKind`]: a person or an organization, stored as vCard's `KIND`.
//! - [`EmailAddress`]: accepted as the framework's `email` rule accepts it, with its domain in one form.
//! - [`PhoneNumber`]: in E.164 form for finding it and in international form for showing it.
//! - [`CountryCode`]: a code of ISO 3166-1, such as `DE`.
//! - [`Birthday`]: a day of a month as vCard's `BDAY` holds it, with the year when it is known.
//! - [`WebAddress`]: an `http` or `https` URL, as browsers parse it.
//!
//! ```
//! use laravel_rust_contacts::{CountryCode, EmailAddress, PhoneNumber};
//!
//! let germany = CountryCode::parse("de")?;
//!
//! assert_eq!(PhoneNumber::parse("040 123456", germany)?, PhoneNumber::parse("+49 (0) 40 123456", germany)?);
//! assert_eq!(EmailAddress::parse("info@Bücher.de")?, EmailAddress::parse("info@xn--bcher-kva.de")?);
//! # Ok::<(), laravel_rust_contacts::ParseError>(())
//! ```
//!
//! A value that doesn't parse answers with a [`ParseError`], whose message is an English sentence, the key of its
//! translation: the address book's answers give it in the current language, German from the package's `lang/de.json`,
//! and an application's own `lang/<locale>.json` wins.
//!
//! A validation error or a conflict of the address book takes its text from `lang::get!`, and like it, a function that
//! may answer with one panics outside a running application: call it in a request, a console command, a job or a test
//! of the application. Parsing a value translates nothing and runs anywhere.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::clone_on_ref_ptr,
    clippy::missing_errors_doc,
    clippy::must_use_candidate
)]

mod affiliation;
mod birthday;
mod blocks;
mod channels;
mod columns;
mod commands;
mod contact;
mod country;
mod email;
mod error;
mod events;
mod export;
mod folding;
mod http;
mod kind;
#[cfg(feature = "mcp")]
pub mod mcp;
mod menu;
mod merging;
mod messages;
mod personal;
mod phone;
mod provider;
mod reading;
mod settings;
mod shown;
mod switch;
mod text;
#[cfg(feature = "ui")]
mod ui;
mod user;
mod web;
mod writing;
mod written;

use laravel::auth::Authenticate;
use laravel::http::middleware::LimitBody;
use laravel::prelude::*;

pub use affiliation::{Affiliation, WrittenAffiliation, affiliate, unaffiliate};
pub use birthday::Birthday;
pub use blocks::{
    BlockReason, EmailBlock, block_email, block_email_of, block_emails, blocks_among, blocks_of, deliverable_emails,
    is_blocked, unblock_email_of,
};
pub use channels::{AddressKind, ContactAddress, ContactEmail, ContactPhone, ContactUrl, EmailKind, PhoneKind};
pub use contact::{Contact, ContactId, Seen};
pub use country::CountryCode;
pub use email::EmailAddress;
pub use error::ParseError;
pub use events::{
    AffiliationChanged, ContactCreated, ContactDeleted, ContactUpdated, ContactsMerged, DeletingContact,
    DeletionRefused, EmailBlocked, EmailUnblocked, MergeRefused, MergingContacts,
};
pub use export::{ContactExported, ExportFormat, ExportSection, Exported, ExportedBy, PEOPLE_EXPORTED, export};
pub use http::PER_PAGE;
pub use kind::ContactKind;
pub use menu::{MenuItem, contact_url, menu};
pub use merging::merge;
pub use messages::{
    AFFILIATED_ORGANIZATION_REQUIRED, AFFILIATED_PERSON_REQUIRED, BIRTHDAY_IN_THE_FUTURE, BIRTHDAY_INVALID,
    BIRTHDAY_TOO_EARLY, CONTACT_CHANGED, COUNTRY_CODE_UNKNOWN, EMAIL_ADDRESS_BLOCKED_ALREADY, EMAIL_ADDRESS_INVALID,
    EMAIL_ADDRESS_LISTED_TWICE, EMAIL_ADDRESS_NOT_BLOCKED, EMAIL_ADDRESS_NOT_LISTED, EXPORT_FORMAT_UNKNOWN,
    EXPORT_TOO_LARGE, KIND_KEPT_WHILE_AFFILIATED, KIND_UNKNOWN, MERGED_WITH_ANOTHER_KIND, MERGED_WITH_ITSELF,
    NAME_INVISIBLE_CHARACTER, NAME_TURNED_AROUND, ORGANIZATION_NAME_REQUIRED, ORGANIZATION_WITHOUT_PERSON_NAMES,
    ORGANIZATION_WITHOUT_PERSONAL_DETAILS, PERSON_NAME_REQUIRED, PERSON_WITHOUT_ORGANIZATION_NAME,
    PHONE_NUMBER_AMBIGUOUS, PHONE_NUMBER_INVALID, PHONE_NUMBER_LISTED_TWICE, PHONE_NUMBER_WITHOUT_COUNTRY,
    TEXT_CONTROL_CHARACTER, WEB_ADDRESS_INVALID, WEB_ADDRESS_LISTED_TWICE,
};
pub use personal::PersonalText;
pub use phone::PhoneNumber;
pub use provider::ContactsServiceProvider;
pub use reading::{PEOPLE_LOADED, PeopleAt, Search, find, find_many, people_at, resolve, search, with_email};
pub use switch::address_book;
#[cfg(feature = "ui")]
pub use ui::assert_ui_current;
pub use user::{ContactAbility, ContactLink, ContactsUser};
pub use web::WebAddress;
pub use writing::{Created, PossibleDuplicate, Shared, Stale, create, delete, update};
pub use written::{WrittenAddress, WrittenContact, WrittenEmail, WrittenPhone};

/// The address book's routes, answered as JSON, and with the `ui` feature as pages to a browser.
///
/// Mount them among the application's web routes, under the prefix it chooses; they answer under `/contacts`:
///
/// Every route needs [`View`](ContactAbility::View), and a route that changes something, or shows its form, its own
/// ability as well: each answers with contacts.
///
/// | Method | Path | Ability | With `ui` | As JSON |
/// |---|---|---|---|---|
/// | `GET` | `/contacts` | `View` | the list | a page of contacts found by `search`, of `kind` (`individual` or `org`, else `422`), each as a list shows it, with its links |
/// | `GET` | `/contacts/create` | `View` and `Create` | the form for a new contact | — |
/// | `POST` | `/contacts` | `View` and `Create` | to the contact's page | `201` with the contact and its possible duplicates |
/// | `GET` | `/contacts/{contact}` | `View` | the contact's page | the contact with its links and the blocks of its addresses (`email_blocks`); a merged key shows the contact it went into |
/// | `GET` | `/contacts/{contact}/edit` | `View` and `Update` | the form for the contact | — |
/// | `PUT` | `/contacts/{contact}` | `View` and `Update` | to the contact's page | the changed contact |
/// | `DELETE` | `/contacts/{contact}` | `View` and `Delete` | to the list | `204` |
/// | `GET` | `/contacts/{contact}/merges/create` | `View` and `Merge` | finding the contact to merge, by `search`, and both side by side with `from` | — |
/// | `POST` | `/contacts/{contact}/merges` | `View` and `Merge` | to the merged contact's page | the contact after `from` went into it |
/// | `GET` | `/contacts/{contact}/export` | `View` and `Export` | the file | the file: the contact with everything the address book holds about it and [`ContactsUser::export_sections`], as vCard (`format=vcard`, the default) or JSContact (`format=jscontact`, else `422`); see [`export`] |
/// | `POST` | `/contacts/{contact}/email-blocks` | `View` and `Block` | to the contact's page | `201` with the block of the `address` the contact lists, for the `reason` the body names; see [`block_email_of`] |
/// | `DELETE` | `/contacts/{contact}/email-blocks` | `View` and `Block` | to the contact's page | `204` after lifting the block of the `address` the body names; see [`unblock_email_of`] |
/// | `GET` | `/contacts/{contact}/people` | `View` | — | a page of an organization's people |
/// | `PUT` | `/contacts/{contact}/people/{person}` | `View` and `Update` | — | the person's place at the organization |
/// | `DELETE` | `/contacts/{contact}/people/{person}` | `View` and `Update` | — | `204` |
///
/// With `ui`, a browser that changed something gets `flash.toast` on the page it goes to:
/// `{ "type": "success", "message": … }`, the message a key of `toasts.ts`, such as `contacts.toasts.saved`. A change
/// made on an old version comes back to its form with the conflict under `errors.version`, and one the application
/// refused stays on its page with `{ "type": "error", "message": "contacts.toasts.refused", "replace": { "reason": … } }`.
///
/// A change of a contact names the `version` it was made on, and a merge the `from_version` of the contact that goes;
/// when either changed since, the route answers `409` with `message` and the contact as it is now under `current`.
/// Before anything else, a route answers `404` while the address book is [switched off](address_book), turns a guest
/// away as the framework's `Authenticate` does, and answers `403` to someone who may not do what it does, as
/// [`ContactsUser::may`] says; then `404` for a contact that isn't there, and only then `422` for input that doesn't
/// pass. Only showing a contact follows the key of a merged contact to the one it went into; every other route answers
/// `404` for it, so that nothing changes a contact the client didn't mean. A body may be at most 256 KiB.
///
/// ```ignore
/// routing.web(|route| {
///     route.prefix("/crm").group(laravel_rust_contacts::routes::<User>);
/// });
/// ```
pub fn routes<U: ContactsUser>(route: &mut Router) {
    use ContactAbility::{Block, Create, Delete, Export, Merge, Update, View};
    use http::{Allows, contacts, email_blocks, exports, merges, people};

    route
        .prefix("/contacts")
        .middleware(switch::while_switched_on())
        .middleware(Authenticate)
        .middleware(LimitBody::bytes(http::BODY_LIMIT))
        .middleware(Allows::<U>::to(View))
        .group(|route| {
            route.get("", contacts::index::<U>);
            #[cfg(feature = "ui")]
            route
                .get("/create", contacts::create::<U>)
                .middleware(Allows::<U>::to(Create));
            route.post("", contacts::store::<U>).middleware(Allows::<U>::to(Create));
            route.get("/{contact}", contacts::show::<U>);
            #[cfg(feature = "ui")]
            route
                .get("/{contact}/edit", contacts::edit::<U>)
                .middleware(Allows::<U>::to(Update));
            route
                .put("/{contact}", contacts::update::<U>)
                .middleware(Allows::<U>::to(Update));
            route
                .delete("/{contact}", contacts::destroy::<U>)
                .middleware(Allows::<U>::to(Delete));
            #[cfg(feature = "ui")]
            route
                .get("/{contact}/merges/create", merges::create::<U>)
                .middleware(Allows::<U>::to(Merge));
            route
                .post("/{contact}/merges", merges::store::<U>)
                .middleware(Allows::<U>::to(Merge));
            route
                .get("/{contact}/export", exports::show::<U>)
                .middleware(Allows::<U>::to(Export));
            route
                .post("/{contact}/email-blocks", email_blocks::store::<U>)
                .middleware(Allows::<U>::to(Block));
            route
                .delete("/{contact}/email-blocks", email_blocks::destroy::<U>)
                .middleware(Allows::<U>::to(Block));
            route.get("/{contact}/people", people::index);
            route
                .put("/{contact}/people/{person}", people::update)
                .middleware(Allows::<U>::to(Update));
            route
                .delete("/{contact}/people/{person}", people::destroy)
                .middleware(Allows::<U>::to(Update));
        });
}
