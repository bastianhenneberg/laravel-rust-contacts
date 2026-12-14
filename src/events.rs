//! What the package tells the application when a contact changes.
//!
//! The package writes no audit log of its own. An application that keeps one listens with `#[listener(at_dispatch)]`
//! and writes its entry in the same transaction as the change: when the change rolls back, so does the entry.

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

/// A contact was deleted, with its email addresses, phone numbers and postal addresses: the contact as it was.
#[derive(Clone, Debug, Event)]
#[non_exhaustive]
pub struct ContactDeleted {
    /// The contact as it was.
    pub contact: Contact,
}
