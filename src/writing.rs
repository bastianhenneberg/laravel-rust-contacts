//! Adding, changing and deleting contacts: each in one transaction, in the same steps — lock the row, read what the
//! checks need, check, write — and each told to the application by an event.

use std::fmt;
use std::time::Duration;

use laravel::db::{self, DatabaseError, Driver, Values, col, values};
use laravel::errors::Status;
use laravel::lang;
use laravel::task;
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
    Box::pin(db::transaction_with_attempts(ATTEMPTS, async move |_| {
        let before = locked(seen).await?;
        let checked = written.checked(default_country).await?;
        if checked.kind != before.kind && !(before.organizations.is_empty() && before.people.is_empty()) {
            let mut errors = InvalidInput::new();
            errors.add("kind", lang::get!(KIND_KEPT_WHILE_AFFILIATED));
            return Err(errors.into());
        }

        let row = contact_row(&checked).set("version", col("version") + 1);
        db::table("contacts").filter(col("id").eq(id)).update(row).await?;
        for table in ["contact_emails", "contact_phones", "contact_urls", "contact_addresses"] {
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
    }))
    .await
}

/// Deletes the contact `seen`, with its email addresses, phone numbers and postal addresses, made on the version it was
/// seen at.
///
/// Locks the organizations where the contact has a place, then the contact, the lower key first: the deletion removes
/// its places there, and a place changes only under its organization's lock.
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
        lock_with_their_organizations(&[seen.id]).await?;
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

/// The person `person` and the organization `organization`, locked against other changes until the transaction ends.
///
/// The organization is locked first, as by every change of a place: on MySQL and MariaDB, moving a place to another
/// organization also takes a shared lock on its person, so a change that held the person while it waited for the
/// organization would wait for one that waits for it.
pub(crate) async fn locked_together(person: ContactId, organization: ContactId) -> laravel::Result<(Contact, Contact)> {
    lock_on_sqlite(organization).await?;
    let organization = Contact::query().lock_for_update().find_or_fail(organization).await?;
    let person = Contact::query().lock_for_update().find_or_fail(person).await?;
    Ok((person, organization))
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

/// Locks the contacts `named`, those that are there, in the order named, as the first thing a transaction does: the
/// organization an MCP tool names under `id` before the person it names under `person`, as [`locked_together`] does.
/// An MCP tool that changes something runs in a transaction its server opened: a read before the lock, such as the
/// application asking who may do it, would fix what MySQL's and MariaDB's transaction sees, and open SQLite's read,
/// before the tool waits for the lock. The change would then read what was true before the one it waited for, and on
/// MariaDB fail with "record has changed since last read". With no contact named, SQLite's lock is taken all the
/// same; a contact that isn't there leaves the answer to the change itself.
#[cfg(feature = "mcp")]
pub(crate) async fn lock_ahead(named: Vec<ContactId>) -> laravel::Result<()> {
    lock_on_sqlite(named.first().copied().unwrap_or(ContactId::new(0))).await?;
    for id in named {
        Contact::query().lock_for_update().find(id).await?;
    }
    Ok(())
}

/// Locks the organizations where the people `named` have a place, then the contacts `named`, those that are there, each
/// the lower key first, before the transaction reads anything: for a change that moves or removes the places of a
/// person, such as a merge or a deletion.
///
/// A place at an organization is guarded by the organization's lock: whoever changes one holds it, as placing someone
/// there does, who moves the others down. The organizations come before the people, as with every change of a place
/// (see [`locked_together`]). Read inside the transaction, which organizations those are would fix what MariaDB's
/// transaction sees before it waits for their locks, so they are read on a connection of their own. They are read
/// again after the locks, and one that is new is locked, too: an organization merged into another in between moves a
/// place to one not yet locked. With the people already held, such an organization is locked only when no other
/// change holds it, as placing someone there does, who waits for the person next: waiting for it would close a
/// circle. When the places still move, or an organization stays held, after [`LOCK_ROUNDS`] rounds, the change is
/// answered [`Stale`] for the first contact named, to be made again. Without that connection, the contacts named are
/// locked alone.
pub(crate) async fn lock_with_their_organizations(named: &[ContactId]) -> laravel::Result<()> {
    let connection = db::default_connection()?;
    lock_on_sqlite(named.iter().min().copied().unwrap_or(ContactId::new(0))).await?;
    if connection.driver() == Driver::Sqlite {
        // SQLite's one lock holds the whole database, organizations included.
        lock_in_order(named.to_vec()).await?;
        return Ok(());
    }
    let Some(&first) = named.first() else {
        return Ok(());
    };
    let mut locked = lock_in_order(organizations_of(&connection, named).await?).await?;
    let named_not_locked: Vec<ContactId> = named.iter().copied().filter(|id| !locked.contains(id)).collect();
    locked.extend(lock_in_order(named_not_locked).await?);
    for round in 1..=LOCK_ROUNDS {
        let moved_to: Vec<ContactId> = organizations_of(&connection, named)
            .await?
            .into_iter()
            .filter(|id| !locked.contains(id))
            .collect();
        if moved_to.is_empty() {
            return Ok(());
        }
        if round == LOCK_ROUNDS {
            break;
        }
        locked.extend(lock_those_free(moved_to).await?);
    }
    Err(Stale {
        current: Box::new(loaded(first).await?),
    }
    .into())
}

/// How many rounds a change locks the organizations it finds a person's places at, before it gives up on places that
/// keep moving to others or on an organization another change holds. A place moves to another organization once the
/// people are locked only on PostgreSQL; MySQL and MariaDB lock a place's person, too, when it moves.
const LOCK_ROUNDS: usize = 3;

/// How long a change waits for a connection outside its transaction, to read the organizations of a person's places
/// on: past it, as when every other connection of the pool is in a transaction, it reads none and locks only the
/// contacts it names.
const OUTSIDE_READ_LIMIT: Duration = Duration::from_secs(1);

/// The organizations where the people `named` have a place, read on a connection outside the transaction, on the
/// writer, as a replica may lag behind. None with a pool of one connection, which the transaction holds, or when no
/// other comes within [`OUTSIDE_READ_LIMIT`] or the pool's own time for it.
async fn organizations_of(connection: &db::Connection, named: &[ContactId]) -> laravel::Result<Vec<ContactId>> {
    if connection.configuration().max_connections < 2 {
        return Ok(Vec::new());
    }
    let read = connection
        .clone()
        .outside_transaction()
        .table("contact_affiliations")
        .filter(col("person_id").is_in(named))
        .use_write_connection()
        .pluck("organization_id");
    match task::timeout(OUTSIDE_READ_LIMIT, read).await {
        Ok(Err(error)) if matches!(error.downcast_ref(), Some(DatabaseError::PoolTimedOut)) => Ok(Vec::new()),
        Ok(organizations) => organizations,
        Err(_) => Ok(Vec::new()),
    }
}

/// Locks those of the contacts `ids` that no other change holds, without waiting, and answers their keys.
async fn lock_those_free(ids: Vec<ContactId>) -> laravel::Result<Vec<ContactId>> {
    Contact::query()
        .filter(Contact::id.is_in(&ids))
        .skip_locked()
        .pluck(Contact::id)
        .await
}

/// Locks the contacts `ids`, those that are there, the lower key first, and answers the keys in that order: two changes
/// that lock the same contacts then wait for each other, instead of each holding one lock and waiting for the other's.
async fn lock_in_order(mut ids: Vec<ContactId>) -> laravel::Result<Vec<ContactId>> {
    ids.sort_unstable();
    ids.dedup();
    for &id in &ids {
        Contact::query().lock_for_update().find(id).await?;
    }
    Ok(ids)
}

/// Takes SQLite's lock for the contact `id`'s change. SQLite has no row locks and ignores `for update`, and a
/// transaction that reads first and writes later is canceled when another wrote in between. A write that changes
/// nothing takes the database's lock first, waiting for it as long as the busy timeout allows.
pub(crate) async fn lock_on_sqlite(id: ContactId) -> laravel::Result<()> {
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
        birthday: checked.birthday,
        job_title: checked.job_title.as_deref(),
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
    let urls: Vec<Values> = checked
        .urls
        .iter()
        .zip(0_i16..)
        .map(|(url, position)| {
            values! {
                contact_id: id,
                url: url,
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
        ("contact_urls", urls),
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
