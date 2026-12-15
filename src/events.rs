//! What the package tells the application when a contact changes, and how the application refuses a deletion or a
//! merge.
//!
//! The package writes no audit log of its own. An application that keeps one listens with `#[listener(at_dispatch)]`
//! and writes its entry in the same transaction as the change: when the change rolls back, so does the entry.

use std::fmt;

use laravel::errors::Status;
use laravel::event::Event;

use crate::{Affiliation, Contact, ContactId, EmailBlock};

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

/// Two contacts are about to be merged: the application's moment to point what it holds at `from` to `into`, or to
/// say no.
///
/// Every listener runs in the merge's transaction, with both contacts locked, before anything is written: what a
/// listener changes in the database commits or rolls back with the merge. A listener that answers with an error, such
/// as [`MergeRefused`] when both contacts are customers of their own, keeps both contacts as they are, and
/// [`merge`](crate::merge) answers with that error.
#[derive(Clone, Debug, Event)]
#[event(at_dispatch)]
#[non_exhaustive]
pub struct MergingContacts {
    /// The contact that goes into the other one, as it is now.
    pub from: Contact,
    /// The contact that stays, as it is now.
    pub into: Contact,
}

/// A merge refused by the application, with its reason: it answers `409 Conflict` with the reason as its message.
///
/// ```
/// use laravel_rust_contacts::MergeRefused;
///
/// let refused = MergeRefused::because("Both contacts are customers.");
/// assert_eq!(refused.to_string(), "Both contacts are customers.");
/// ```
#[derive(Debug, Status)]
#[status(409)]
#[non_exhaustive]
pub struct MergeRefused {
    /// Why the contacts stay apart, in the words the application shows.
    pub reason: String,
}

impl MergeRefused {
    /// A refusal for `reason`.
    pub fn because(reason: impl Into<String>) -> Self {
        Self { reason: reason.into() }
    }
}

impl fmt::Display for MergeRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for MergeRefused {}

/// Two contacts were merged into one: the contact that went, as it was, and the one that stayed, as it is now.
///
/// Only to take note of, such as for an audit log; to refuse a merge or to point at the contact that stays, listen to
/// [`MergingContacts`].
#[derive(Clone, Debug, Event)]
#[non_exhaustive]
pub struct ContactsMerged {
    /// The contact that went, as it was before the merge. Its key now leads to `into`.
    pub from: Contact,
    /// The contact that stayed, as it is after the merge.
    pub into: Contact,
}

/// A person's place at an organization was added, changed or removed: as it was before and as it is after.
#[derive(Clone, Debug, Event)]
#[non_exhaustive]
pub struct AffiliationChanged {
    /// The person.
    pub person: ContactId,
    /// The organization.
    pub organization: ContactId,
    /// The place before the change; nothing when the person wasn't at the organization.
    pub before: Option<Affiliation>,
    /// The place after the change; nothing when the person was removed from the organization.
    pub after: Option<Affiliation>,
}

/// Mail to an address of a contact was blocked by hand, through [`block_email_of`](crate::block_email_of): the contact
/// and the block. Blocks from bounces and imports, through [`block_emails`](crate::block_emails), aren't told.
///
/// Name the address in an audit log by [`EmailBlock::address_hash`], not by itself: the block outlives the contact.
#[derive(Clone, Debug, Event)]
#[non_exhaustive]
pub struct EmailBlocked {
    /// The contact whose address it is.
    pub contact: ContactId,
    /// The block.
    pub block: EmailBlock,
}

/// The block of an address of a contact was lifted, through [`unblock_email_of`](crate::unblock_email_of): the contact
/// and the block as it was.
#[derive(Clone, Debug, Event)]
#[non_exhaustive]
pub struct EmailUnblocked {
    /// The contact whose address it is.
    pub contact: ContactId,
    /// The block as it was.
    pub block: EmailBlock,
}
