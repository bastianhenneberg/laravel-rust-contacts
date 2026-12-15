//! A contact: a person or an organization, with its email addresses, phone numbers and postal addresses, and its
//! places at organizations or its people.

use std::fmt;

use laravel::Newtype;
use laravel::model::{HasMany, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{Affiliation, Birthday, ContactAddress, ContactEmail, ContactKind, ContactPhone, ContactUrl, PersonalText};

/// The key of a contact, which an application stores where it points at one (`customers.contact_id`).
///
/// A type of its own, so a contact's key can't be passed where a user's or a customer's belongs.
///
/// ```
/// use laravel_rust_contacts::ContactId;
///
/// let id = ContactId::new(42);
///
/// assert_eq!(id.get(), 42);
/// assert_eq!(id.to_string(), "42");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct ContactId(i64);

impl ContactId {
    /// The key `id`, as an application stored it.
    #[must_use]
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    /// The key as a number.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl fmt::Display for ContactId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A person or an organization in the address book.
///
/// Read it through [`find`](crate::find), [`find_many`](crate::find_many), [`search`](crate::search) or
/// [`with_email`](crate::with_email), which load its email addresses, phone numbers, web addresses and postal
/// addresses, each in the order the contact prefers. Change it only through [`create`](crate::create),
/// [`update`](crate::update) and [`delete`](crate::delete), its places at organizations only through
/// [`affiliate`](crate::affiliate) and [`unaffiliate`](crate::unaffiliate), and merge it through
/// [`merge`](crate::merge): they keep its version, its folded name and its search words in step, and tell the
/// application what changed.
#[model(table = "contacts")]
#[derive(PartialEq)]
#[non_exhaustive]
pub struct Contact {
    /// The contact's key.
    pub id: ContactId,
    /// The contact's UID of vCard, for the world outside: an export carries it, and an import finds the contact by it.
    pub uid: Uuid,
    /// A person or an organization.
    pub kind: ContactKind,
    /// A person's given name.
    pub given_name: Option<PersonalText>,
    /// A person's family name.
    pub family_name: Option<PersonalText>,
    /// An organization's name.
    pub name: Option<PersonalText>,
    /// The name the contact is shown with: an organization's name, a person's given and family name, or, for a person
    /// without either, the first email address.
    pub display_name: PersonalText,
    /// A person's birthday.
    pub birthday: Option<Birthday>,
    /// A person's job title, such as "Head of Purchasing"; what they do at an organization is their place's
    /// [`function`](crate::Affiliation::function).
    pub job_title: Option<PersonalText>,
    /// A note about the contact.
    pub note: Option<PersonalText>,
    /// Counts the contact's changes. A change names the version it was made on, and is refused when the contact has
    /// changed since: no one overwrites what someone else saved in between.
    pub version: i64,
    /// When the contact was added.
    pub created_at: Timestamp,
    /// When the contact last changed.
    pub updated_at: Timestamp,
    /// The email addresses, the first the one to write to.
    #[has_many]
    pub emails: HasMany<ContactEmail>,
    /// The phone numbers, the first the one to call.
    #[has_many]
    pub phones: HasMany<ContactPhone>,
    /// The web addresses, the first its website.
    #[has_many]
    pub urls: HasMany<ContactUrl>,
    /// The postal addresses; the first of a kind is the one used for it.
    #[has_many]
    pub addresses: HasMany<ContactAddress>,
    /// A person's places at organizations, in the order they were added.
    #[has_many(foreign_key = "person_id")]
    pub organizations: HasMany<Affiliation>,
    /// An organization's people, the first the one to turn to: the first [`PEOPLE_LOADED`](crate::PEOPLE_LOADED) of
    /// them, `people.count()` of them in all, which [`people_at`](crate::people_at) reads a page at a time.
    #[has_many(foreign_key = "organization_id")]
    pub people: HasMany<Affiliation>,
}

impl Contact {
    /// The contact as it is now, to change, delete or merge it: [`update`](crate::update), [`delete`](crate::delete)
    /// and [`merge`](crate::merge) refuse it once it changed.
    #[must_use]
    pub const fn seen(&self) -> Seen {
        Seen::new(self.id, self.version)
    }
}

/// A contact at the version someone saw, which a change of it names: the change is refused when the contact changed
/// since.
///
/// ```
/// use laravel_rust_contacts::{ContactId, Seen};
///
/// let seen = Seen::new(ContactId::new(42), 3);
///
/// assert_eq!((seen.id, seen.version), (ContactId::new(42), 3));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Seen {
    /// The contact.
    pub id: ContactId,
    /// The version it was at.
    pub version: i64,
}

impl Seen {
    /// The contact `id` at `version`.
    #[must_use]
    pub const fn new(id: ContactId, version: i64) -> Self {
        Self { id, version }
    }
}
