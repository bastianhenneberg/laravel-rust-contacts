//! Who may do what in the address book, and what the application shows beside a contact: the application answers both.

use std::collections::HashMap;

use laravel::auth::Authenticatable;
use serde::Serialize;

use crate::{ContactId, ExportSection};

/// What someone may do in the address book, as the application decides through [`ContactsUser::may`].
///
/// Everyone who may [`View`](Self::View) sees every contact: the address book is shared, not divided among its users.
/// Every route needs `View`, as each answers with contacts: the other abilities come on top of it, so give a role that
/// may change contacts `View` as well.
///
/// | Ability | Routes |
/// |---|---|
/// | `View` | every route; alone, the list and search, a contact, an organization's people |
/// | `Create` | adding a contact |
/// | `Update` | changing a contact, placing a person at an organization and removing them |
/// | `Delete` | deleting a contact |
/// | `Merge` | merging a contact into another |
/// | `Export` | exporting a contact as vCard or JSContact, such as for a request for access |
/// | `Block` | blocking mail to an address of a contact and lifting the block |
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ContactAbility {
    /// Reading contacts.
    View,
    /// Adding contacts.
    Create,
    /// Changing contacts and their people at organizations.
    Update,
    /// Deleting contacts.
    Delete,
    /// Merging two contacts into one.
    Merge,
    /// Exporting a contact with everything the address book holds about it.
    Export,
    /// Blocking mail to an address of a contact, and lifting the block.
    Block,
}

/// The application's user, whom the address book asks what they may do and what to show beside a contact for them.
///
/// ```ignore
/// use laravel_rust_contacts::{ContactAbility, ContactsUser};
///
/// impl ContactsUser for User {
///     async fn may(&self, ability: ContactAbility) -> laravel::Result<bool> {
///         let permission = match ability {
///             ContactAbility::View => &VIEW_CONTACTS,
///             ContactAbility::Create => &CREATE_CONTACTS,
///             ContactAbility::Update => &UPDATE_CONTACTS,
///             ContactAbility::Delete => &DELETE_CONTACTS,
///             ContactAbility::Merge => &MERGE_CONTACTS,
///             ContactAbility::Export => &EXPORT_CONTACTS,
///             ContactAbility::Block => &BLOCK_CONTACT_EMAILS,
///             _ => return Ok(false),
///         };
///         self.has_permission(permission).await
///     }
/// }
/// ```
pub trait ContactsUser: Authenticatable {
    /// Whether they may do `ability`. Asked on every request before its input is read, so that losing a right takes
    /// effect at once; someone who may not gets `403`.
    fn may(&self, ability: ContactAbility) -> impl Future<Output = laravel::Result<bool>> + Send;

    /// What the application shows beside each of `contacts` for them, such as "Customer K-10023" leading to the
    /// customer: asked once for a whole page of contacts, so answer with one query per kind of link. A contact without
    /// links may be left out of the map. None unless the application says.
    fn links(
        &self,
        contacts: &[ContactId],
    ) -> impl Future<Output = laravel::Result<HashMap<ContactId, Vec<ContactLink>>>> + Send {
        let _ = contacts;
        std::future::ready(Ok(HashMap::new()))
    }

    /// What the application holds about `contact` beyond the address book, which an export carries for them, each
    /// section as a note of its own: such as "Customer K-10023" with the customer's terms, in their language. Asked
    /// only of someone who may export the contact; leave out what they may not see. None unless the application says.
    fn export_sections(&self, contact: ContactId) -> impl Future<Output = laravel::Result<Vec<ExportSection>>> + Send {
        let _ = contact;
        std::future::ready(Ok(Vec::new()))
    }
}

/// A link the application shows beside a contact, from [`ContactsUser::links`]: such as "Customer K-10023" leading
/// to the customer.
///
/// ```
/// use laravel_rust_contacts::ContactLink;
///
/// let customer = ContactLink::new("Customer K-10023", "/customers/23");
///
/// assert_eq!((customer.label.as_str(), customer.href.as_str()), ("Customer K-10023", "/customers/23"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsLink"))]
#[non_exhaustive]
pub struct ContactLink {
    /// The words shown, in the reader's language.
    pub label: String,
    /// Where it leads.
    pub href: String,
}

impl ContactLink {
    /// A link reading `label` that leads to `href`.
    pub fn new(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
        }
    }
}
