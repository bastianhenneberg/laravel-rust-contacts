//! Adding, changing and deleting contacts: each in one transaction, in the same steps — lock the row, read what the
//! checks need, check, write — and each told to the application by an event.

use std::fmt;

use laravel::db::{self, Driver, Values, col, values};
use laravel::errors::Status;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::events::{ContactCreated, ContactDeleted, ContactUpdated, DeletingContact};
use crate::messages::{CONTACT_CHANGED, KIND_KEPT_WHILE_AFFILIATED};
use crate::reading::{loaded, with_lists};
use crate::settings::Settings;
use crate::written::{Checked, WrittenContact};
use crate::{Contact, ContactId, EmailAddress, PersonalText, PhoneNumber, Seen};

/// How often a change runs again when the database cancels its transaction for another one, such as MySQL for a
/// deadlock, or SQLite when its busy timeout runs out. The change then finds the contact changed or takes its turn.
pub(crate) const ATTEMPTS: u32 = 5;

/// A contact just added, and the contacts that may be the same one.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Created {
    /// The contact as stored.
    pub contact: Contact,
    /// Other contacts with one of its email addresses or phone numbers: perhaps someone added it before. A hint to
    /// show, not an error: two people may share an office's phone.
    pub possible_duplicates: Vec<PossibleDuplicate>,
}

/// Another contact that shares an email address or a phone number with one just added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct PossibleDuplicate {
    /// The other contact.
    pub id: ContactId,
    /// The name it is shown with.
    pub display_name: PersonalText,
    /// What both have.
    pub shares: Shared,
}

/// What two contacts have in common: in JSON `{"email_address": …}` or `{"phone_number": …}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Shared {
    /// An email address, in any case.
    EmailAddress(EmailAddress),
    /// A phone number, written in any way.
    PhoneNumber(PhoneNumber),
}

/// The answer to a change made on an old version of a contact: someone else changed it in between.
///
/// It answers `409 Conflict`, and carries the contact as it is now, so whoever made the change can see what changed
/// and make theirs again. Its message is [`CONTACT_CHANGED`].
#[derive(Debug, Status)]
#[status(409)]
#[non_exhaustive]
pub struct Stale {
    /// The contact as it is now.
    pub current: Box<Contact>,
}

impl fmt::Display for Stale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CONTACT_CHANGED)
    }
}

impl std::error::Error for Stale {}

/// Adds a contact.
///
/// # Errors
///
/// - A validation error (`422`) when the contact doesn't pass its checks, each message under its field, such as
///   `emails.1.address`.
/// - The database's error.
pub async fn create(written: WrittenContact) -> laravel::Result<Created> {
    let settings = laravel::resolve::<Settings>().await?;
    let checked = written.checked(settings.default_country).await?;

    let contact = db::transaction(async |_| {
        let row = contact_row(&checked)
            .set("uid", laravel::str::uuid7())
            .set("created_at", laravel::now());
        let id = ContactId::new(db::table("contacts").insert_get_id(row, "id").await?);
        insert_channels(id, &checked).await?;
        let contact = loaded(id).await?;
        ContactCreated {
            contact: contact.clone(),
        }
        .dispatch()
        .await?;
        Ok(contact)
    })
    .await?;
    let possible_duplicates = possible_duplicates(&contact).await?;

    Ok(Created {
        contact,
        possible_duplicates,
    })
}

/// Changes the contact `seen` into `written`, made on the version it was seen at.
///
/// The contact becomes what `written` holds, its lists included: an entry it leaves out is gone afterwards, an empty
/// field is empty. That is safe because a change made on an older version is refused.
///
/// # Errors
///
/// - `404` when the contact is not there.
/// - [`Stale`] (`409`) when the contact changed since it was seen.
/// - A validation error (`422`) when the contact doesn't pass its checks, or when it changes its kind while it has
///   people or organizations.
/// - The database's error.
pub async fn update(seen: Seen, written: WrittenContact) -> laravel::Result<Contact> {
    let default_country = laravel::resolve::<Settings>().await?.default_country;

    let id = seen.id;
    db::transaction_with_attempts(ATTEMPTS, async move |_| {
        let before = locked(seen).await?;
        let checked = written.checked(default_country).await?;
        if checked.kind != before.kind && !(before.organizations.is_empty() && before.people.is_empty()) {
            let mut errors = InvalidInput::new();
            errors.add("kind", KIND_KEPT_WHILE_AFFILIATED);
            return Err(errors.into());
        }

        let row = contact_row(&checked).set("version", col("version") + 1);
        db::table("contacts").filter(col("id").eq(id)).update(row).await?;
        for table in ["contact_emails", "contact_phones", "contact_addresses"] {
            db::table(table).filter(col("contact_id").eq(id)).delete().await?;
        }
        insert_channels(id, &checked).await?;

        let after = loaded(id).await?;
        ContactUpdated {
            before,
            after: after.clone(),
        }
        .dispatch()
        .await?;
        Ok(after)
    })
    .await
}

/// Deletes the contact `seen`, with its email addresses, phone numbers and postal addresses, made on the version it was
/// seen at.
///
/// # Errors
///
/// - `404` when the contact is not there.
/// - [`Stale`] (`409`) when the contact changed since it was seen: someone changed what is about to be deleted.
/// - The error a listener of [`DeletingContact`](crate::DeletingContact) answers with, such as
///   [`DeletionRefused`](crate::DeletionRefused) (`409`).
/// - The database's error.
pub async fn delete(seen: Seen) -> laravel::Result<()> {
    db::transaction_with_attempts(ATTEMPTS, async |_| {
        let contact = locked(seen).await?;
        let id = contact.id;
        DeletingContact {
            contact: contact.clone(),
        }
        .dispatch()
        .await?;
        db::table("contacts").filter(col("id").eq(id)).delete().await?;
        ContactDeleted { contact }.dispatch().await?;
        Ok(())
    })
    .await
}

/// The contact `seen` locked against other changes until the transaction ends, when it is still at the version seen.
async fn locked(seen: Seen) -> laravel::Result<Contact> {
    lock_on_sqlite(seen.id).await?;
    let contact = with_lists().lock_for_update().find_or_fail(seen.id).await?;
    unchanged_since(contact, seen.version)
}

/// The contacts `first` and `second`, locked against other changes until the transaction ends.
///
/// The lower key is locked first, whichever comes first here: two changes of the same two contacts then wait for each
/// other, instead of each holding one lock and waiting for the other's.
pub(crate) async fn locked_together(first: ContactId, second: ContactId) -> laravel::Result<(Contact, Contact)> {
    let (lower, higher) = if first < second {
        (first, second)
    } else {
        (second, first)
    };
    lock_on_sqlite(lower).await?;
    let lower = Contact::query().lock_for_update().find_or_fail(lower).await?;
    lock_on_sqlite(higher).await?;
    let higher = Contact::query().lock_for_update().find_or_fail(higher).await?;
    Ok(if lower.id == first {
        (lower, higher)
    } else {
        (higher, lower)
    })
}

/// The contact, when it is still at `seen_version`; [`Stale`] with the contact as it is otherwise.
pub(crate) fn unchanged_since(contact: Contact, seen_version: i64) -> laravel::Result<Contact> {
    if contact.version != seen_version {
        return Err(Stale {
            current: Box::new(contact),
        }
        .into());
    }
    Ok(contact)
}

/// Locks the contacts `named`, those that are there, the lower key first, as the first thing a transaction does. An MCP
/// tool that changes something runs in a transaction its server opened: a read before the lock, such as the
/// application asking who may do it, would fix what MySQL's and MariaDB's transaction sees, and open SQLite's read,
/// before the tool waits for the lock. The change would then read what was true before the one it waited for, and on
/// MariaDB fail with "record has changed since last read". With no contact named, SQLite's lock is taken all the
/// same; a contact that isn't there leaves the answer to the change itself.
#[cfg(feature = "mcp")]
pub(crate) async fn lock_ahead(mut named: Vec<ContactId>) -> laravel::Result<()> {
    named.sort_unstable();
    named.dedup();
    lock_on_sqlite(named.first().copied().unwrap_or(ContactId::new(0))).await?;
    for id in named {
        Contact::query().lock_for_update().find(id).await?;
    }
    Ok(())
}

/// Takes SQLite's lock for the contact `id`'s change. SQLite has no row locks and ignores `for update`, and a
/// transaction that reads first and writes later is canceled when another wrote in between. A write that changes
/// nothing takes the database's lock first, waiting for it as long as the busy timeout allows.
async fn lock_on_sqlite(id: ContactId) -> laravel::Result<()> {
    if db::default_connection()?.driver() == Driver::Sqlite {
        db::table("contacts")
            .filter(col("id").eq(id))
            .update(values! { version: col("version") })
            .await?;
    }
    Ok(())
}

/// The contact's own columns as `checked` has them.
pub(crate) fn contact_row(checked: &Checked) -> Values {
    values! {
        kind: checked.kind,
        given_name: checked.given_name.as_deref(),
        family_name: checked.family_name.as_deref(),
        name: checked.name.as_deref(),
        display_name: checked.display_name.as_str(),
        sort_key: checked.sort_key.as_str(),
        search_text: checked.search_text.as_str(),
        note: checked.note.as_deref(),
        updated_at: laravel::now(),
    }
}

/// Stores the lists of `checked` for the contact `id`, each in its order.
pub(crate) async fn insert_channels(id: ContactId, checked: &Checked) -> laravel::Result<()> {
    let emails: Vec<Values> = checked
        .emails
        .iter()
        .zip(0_i16..)
        .map(|((address, kind), position)| {
            values! {
                contact_id: id,
                address: address,
                address_lower: address.to_lowercase(),
                kind: *kind,
                position: position,
            }
        })
        .collect();
    let phones: Vec<Values> = checked
        .phones
        .iter()
        .zip(0_i16..)
        .map(|((number, kind), position)| {
            values! {
                contact_id: id,
                number: number,
                e164: number.e164(),
                kind: *kind,
                position: position,
            }
        })
        .collect();
    let addresses: Vec<Values> = checked
        .addresses
        .iter()
        .zip(0_i16..)
        .map(|(address, position)| {
            values! {
                contact_id: id,
                kind: address.kind,
                label: address.label.as_deref(),
                street: address.street.as_str(),
                extended: address.extended.as_deref(),
                postal_code: address.postal_code.as_deref(),
                locality: address.locality.as_str(),
                region: address.region.as_deref(),
                country: address.country,
                position: position,
            }
        })
        .collect();

    for (table, rows) in [
        ("contact_emails", emails),
        ("contact_phones", phones),
        ("contact_addresses", addresses),
    ] {
        if !rows.is_empty() {
            db::table(table).insert(rows).await?;
        }
    }
    Ok(())
}

/// The other contacts that have one of the contact's email addresses or phone numbers, in the order of their names.
pub(crate) async fn possible_duplicates(contact: &Contact) -> laravel::Result<Vec<PossibleDuplicate>> {
    let addresses: Vec<&str> = contact
        .emails
        .iter()
        .map(|email| email.address_lower.as_str())
        .collect();
    let numbers: Vec<&str> = contact.phones.iter().map(|phone| phone.e164.as_str()).collect();
    let mut found = Vec::new();

    if !addresses.is_empty() {
        let rows: Vec<(ContactId, PersonalText, EmailAddress)> = db::table("contact_emails")
            .join("contacts", col("contacts.id").eq(col("contact_emails.contact_id")))
            .filter(col("contact_emails.address_lower").is_in(&addresses))
            .filter(col("contacts.id").ne(contact.id))
            .select(["contacts.id", "contacts.display_name", "contact_emails.address"])
            .order_by("contacts.sort_key")
            .order_by("contacts.id")
            .get()
            .await?;
        found.extend(rows.into_iter().map(|(id, display_name, address)| PossibleDuplicate {
            id,
            display_name,
            shares: Shared::EmailAddress(address),
        }));
    }
    if !numbers.is_empty() {
        let rows: Vec<(ContactId, PersonalText, PhoneNumber)> = db::table("contact_phones")
            .join("contacts", col("contacts.id").eq(col("contact_phones.contact_id")))
            .filter(col("contact_phones.e164").is_in(&numbers))
            .filter(col("contacts.id").ne(contact.id))
            .select(["contacts.id", "contacts.display_name", "contact_phones.number"])
            .order_by("contacts.sort_key")
            .order_by("contacts.id")
            .get()
            .await?;
        found.extend(rows.into_iter().map(|(id, display_name, number)| PossibleDuplicate {
            id,
            display_name,
            shares: Shared::PhoneNumber(number),
        }));
    }
    Ok(found)
}
