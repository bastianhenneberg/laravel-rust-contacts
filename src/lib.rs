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
//! A value that doesn't parse answers with a [`ParseError`], whose message is one of [`MESSAGES`]: an application
//! translates them by their names.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::clone_on_ref_ptr,
    clippy::missing_errors_doc,
    clippy::must_use_candidate
)]

mod affiliation;
mod channels;
mod columns;
mod contact;
mod country;
mod email;
mod error;
mod events;
mod folding;
mod kind;
mod merging;
mod messages;
mod personal;
mod phone;
mod provider;
mod reading;
mod settings;
mod writing;
mod written;

pub use affiliation::{Affiliation, WrittenAffiliation, affiliate, unaffiliate};
pub use channels::{AddressKind, ContactAddress, ContactEmail, ContactPhone, EmailKind, PhoneKind};
pub use contact::{Contact, ContactId, Seen};
pub use country::CountryCode;
pub use email::EmailAddress;
pub use error::ParseError;
pub use events::{
    AffiliationChanged, ContactCreated, ContactDeleted, ContactUpdated, ContactsMerged, DeletingContact,
    DeletionRefused, MergeRefused, MergingContacts,
};
pub use kind::ContactKind;
pub use merging::merge;
pub use messages::{
    AFFILIATED_ORGANIZATION_REQUIRED, AFFILIATED_PERSON_REQUIRED, CONTACT_CHANGED, COUNTRY_CODE_UNKNOWN,
    EMAIL_ADDRESS_INVALID, EMAIL_ADDRESS_LISTED_TWICE, KIND_KEPT_WHILE_AFFILIATED, KIND_UNKNOWN,
    MERGED_WITH_ANOTHER_KIND, MERGED_WITH_ITSELF, MESSAGES, ORGANIZATION_NAME_REQUIRED,
    ORGANIZATION_WITHOUT_PERSON_NAMES, PERSON_NAME_REQUIRED, PERSON_WITHOUT_ORGANIZATION_NAME, PHONE_NUMBER_AMBIGUOUS,
    PHONE_NUMBER_INVALID, PHONE_NUMBER_LISTED_TWICE, PHONE_NUMBER_WITHOUT_COUNTRY,
};
pub use personal::PersonalText;
pub use phone::PhoneNumber;
pub use provider::ContactsServiceProvider;
pub use reading::{PEOPLE_LOADED, PeopleAt, Search, find, find_many, people_at, resolve, search, with_email};
pub use writing::{Created, PossibleDuplicate, Shared, Stale, create, delete, update};
pub use written::{WrittenAddress, WrittenContact, WrittenEmail, WrittenPhone};
