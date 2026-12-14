//! What the package tells the application when a contact changes, and how the application refuses a deletion.
//!
//! The package writes no audit log of its own. An application that keeps one listens with `#[listener(at_dispatch)]`
//! and writes its entry in the same transaction as the change: when the change rolls back, so does the entry.

use std::fmt;

use laravel::errors::Status;
use laravel::event::Event;

use crate::Contact;

/// A contact was added: the contact as stored, with its email addresses, phone numbers and postal addresses.
#[derive(Clone, Debug, Event)]
#[non_exhaustive]
pub struct ContactCreated {
    /// The contact as stored.
    pub contact: Contact,
}

/// A contact changed: as it was before the change and as it is after it.
#[derive(Clone, Debug, Event)]
#[non_exhaustive]
pub struct ContactUpdated {
    /// The contact before the change.
    pub before: Contact,
    /// The contact after the change.
    pub after: Contact,
}

/// A contact is about to be deleted: the application's moment to say no, as Laravel's `deleting` is.
///
/// Every listener runs in the deletion's transaction, with the contact locked, before anything is deleted. A listener
/// that answers with an error, such as [`DeletionRefused`] when a customer still points at the contact, keeps the
/// contact as it is, and [`delete`](crate::delete) answers with that error.
#[derive(Clone, Debug, Event)]
#[event(at_dispatch)]
#[non_exhaustive]
pub struct DeletingContact {
    /// The contact about to be deleted.
    pub contact: Contact,
}

/// A deletion refused by the application, with its reason: it answers `409 Conflict` with the reason as its message.
///
/// ```
/// use laravel_rust_contacts::DeletionRefused;
///
/// let refused = DeletionRefused::because("The contact is a customer.");
/// assert_eq!(refused.to_string(), "The contact is a customer.");
/// ```
#[derive(Debug, Status)]
#[status(409)]
#[non_exhaustive]
pub struct DeletionRefused {
    /// Why the contact stays, in the words the application shows.
    pub reason: String,
}

impl DeletionRefused {
    /// A refusal for `reason`.
    pub fn because(reason: impl Into<String>) -> Self {
        Self { reason: reason.into() }
    }
}

impl fmt::Display for DeletionRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for DeletionRefused {}

/// A contact was deleted, with its email addresses, phone numbers and postal addresses: the contact as it was.
///
/// Only to take note of, such as for an audit log; to refuse a deletion, listen to [`DeletingContact`].
#[derive(Clone, Debug, Event)]
#[non_exhaustive]
pub struct ContactDeleted {
    /// The contact as it was.
    pub contact: Contact,
}
