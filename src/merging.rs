//! Merging two contacts that are the same person or organization into one, without losing what either holds.

use std::collections::HashMap;

use laravel::db::{self, col, values};
use laravel::lang;
use laravel::validation::InvalidInput;

use crate::events::{ContactsMerged, MergingContacts};
use crate::folding::fold;
use crate::messages::{MERGED_WITH_ANOTHER_KIND, MERGED_WITH_ITSELF};
use crate::reading::{loaded, with_lists};
use crate::writing::{ATTEMPTS, contact_row, insert_channels, lock_with_their_organizations, unchanged_since};
use crate::written::{About, Checked, CheckedAddress, Lists, Names};
use crate::{
    Affiliation, Contact, ContactAddress, ContactId, ContactKind, EmailAddress, EmailKind, PersonalText, Seen,
};

/// Merges the contact `from` into the contact `into`, each at the version someone saw, and answers `into` as it is
/// afterwards.
///
/// Nothing either holds is lost:
///
/// - A name, a person's birthday or job title `into` leaves empty comes from `from`; a note of `from` is added below
///   the note of `into`, after a line `---`, unless both notes are the same.
/// - `into` keeps its email addresses, phone numbers, web addresses and postal addresses first, in their order, and
///   gets those of `from` that it doesn't have yet. Its lists may grow longer than [`update`](crate::update) accepts.
/// - The places of a person at organizations, or the people of an organization, move to `into`. Where both have one at
///   the same organization or with the same person, the one of `into` stays and gets the function of the other when
///   it has none; the people of `from` come after those of `into`.
/// - The key of `from` leads to `into` from then on: [`find`](crate::find), [`find_many`](crate::find_many) and
///   [`resolve`](crate::resolve) follow it, also after `into` is merged into a third contact.
///
/// The organizations where both contacts have a place are locked, then both contacts, each the lower key first. Before
/// anything is written, the listeners of [`MergingContacts`] point what the application holds at `from` to `into`, or
/// refuse the merge. Then `from` is deleted, and [`ContactsMerged`] tells the application.
///
/// ```no_run
/// use laravel_rust_contacts::{ContactId, find, merge};
///
/// # async fn merging(duplicate: ContactId, original: ContactId) -> laravel::Result<()> {
/// let (Some(duplicate), Some(original)) = (find(duplicate).await?, find(original).await?) else {
///     return Err(laravel::abort(404));
/// };
/// let merged = merge(duplicate.seen(), original.seen()).await?;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// - A validation error (`422`) under `from` when both are the same contact, or a person and an organization.
/// - `404` when either contact isn't there.
/// - [`Stale`](crate::Stale) (`409`) with the contact as it is, when either is no longer at the version seen.
/// - The error a listener of [`MergingContacts`] answers with, such as [`MergeRefused`](crate::MergeRefused) (`409`).
/// - The database's error.
pub async fn merge(from: Seen, into: Seen) -> laravel::Result<Contact> {
    if from.id == into.id {
        return Err(refused(MERGED_WITH_ITSELF));
    }
    // On the heap: the merge holds two contacts with all their lists, more than a thread's stack keeps beside what
    // calls it.
    Box::pin(db::transaction_with_attempts(ATTEMPTS, async |_| {
        // Both are locked before their lists are read, with the organizations of their places: on MariaDB, a
        // transaction that has read may not lock a row another changed since, and fails instead of waiting.
        lock_with_their_organizations(&[from.id, into.id]).await?;
        let from_contact = unchanged_since(with_lists().find_or_fail(from.id).await?, from.version)?;
        let into_contact = unchanged_since(with_lists().find_or_fail(into.id).await?, into.version)?;
        if from_contact.kind != into_contact.kind {
            return Err(refused(MERGED_WITH_ANOTHER_KIND));
        }
        MergingContacts {
            from: from_contact.clone(),
            into: into_contact.clone(),
        }
        .dispatch()
        .await?;

        let checked = merged(&from_contact, &into_contact);
        let row = contact_row(&checked).set("version", col("version") + 1);
        db::table("contacts").filter(col("id").eq(into.id)).update(row).await?;
        for table in ["contact_emails", "contact_phones", "contact_urls", "contact_addresses"] {
            db::table(table).filter(col("contact_id").eq(into.id)).delete().await?;
        }
        insert_channels(into.id, &checked).await?;
        move_affiliations(&from_contact, &into_contact).await?;
        leave_trail(&from_contact, into.id).await?;
        db::table("contacts").filter(col("id").eq(from.id)).delete().await?;

        let after = loaded(into.id).await?;
        ContactsMerged {
            from: from_contact,
            into: after.clone(),
        }
        .dispatch()
        .await?;
        Ok(after)
    }))
    .await
}

/// What stands between the note of the contact that stays and the note of the one that goes.
const NOTES_APART: &str = "\n\n---\n\n";

/// The validation error `message` under `from`, in the current language.
fn refused(message: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("from", lang::get!(message));
    errors.into()
}

/// The contact `into` with the gaps filled from `from` and the lists of both.
pub(crate) fn merged(from: &Contact, into: &Contact) -> Checked {
    let either = |kept: &Option<PersonalText>, other: &Option<PersonalText>| {
        kept.as_ref().or(other.as_ref()).map(ToString::to_string)
    };
    let note = match (&into.note, &from.note) {
        (Some(kept), Some(other)) if kept != other => Some(format!("{kept}{NOTES_APART}{other}")),
        (kept, other) => either(kept, other),
    };

    let mut emails = Vec::new();
    for email in into.emails.iter().chain(from.emails.iter()) {
        if !emails
            .iter()
            .any(|(address, _): &(EmailAddress, EmailKind)| address.to_lowercase() == email.address.to_lowercase())
        {
            emails.push((email.address.clone(), email.kind));
        }
    }
    let mut phones = Vec::new();
    for phone in into.phones.iter().chain(from.phones.iter()) {
        if !phones.iter().any(|(number, _)| *number == phone.number) {
            phones.push((phone.number.clone(), phone.kind));
        }
    }
    let mut urls = Vec::new();
    for url in into.urls.iter().chain(from.urls.iter()) {
        if !urls.contains(&url.url) {
            urls.push(url.url.clone());
        }
    }
    let mut addresses: Vec<CheckedAddress> = Vec::new();
    for address in into.addresses.iter().chain(from.addresses.iter()) {
        if !addresses.iter().any(|kept| same_place(kept, address)) {
            addresses.push(checked_address(address));
        }
    }

    Checked::new(
        Names {
            kind: into.kind,
            given_name: either(&into.given_name, &from.given_name),
            family_name: either(&into.family_name, &from.family_name),
            name: either(&into.name, &from.name),
        },
        About {
            birthday: into.birthday.or(from.birthday),
            job_title: either(&into.job_title, &from.job_title),
            note,
        },
        Lists {
            emails,
            phones,
            urls,
            addresses,
        },
    )
}

/// Whether two postal addresses are the same place for the same purpose, however they were written: the same kind,
/// street, postal code, town and country, folded.
fn same_place(kept: &CheckedAddress, other: &ContactAddress) -> bool {
    kept.kind == other.kind
        && kept.country == other.country
        && fold(&kept.street) == fold(&other.street)
        && fold(&kept.locality) == fold(&other.locality)
        && kept.postal_code.as_deref().map(fold) == other.postal_code.as_deref().map(fold)
}

fn checked_address(address: &ContactAddress) -> CheckedAddress {
    let text = |text: &Option<PersonalText>| text.as_ref().map(ToString::to_string);
    CheckedAddress {
        kind: address.kind,
        label: text(&address.label),
        street: address.street.to_string(),
        extended: text(&address.extended),
        postal_code: text(&address.postal_code),
        locality: address.locality.to_string(),
        region: text(&address.region),
        country: address.country,
    }
}

/// Moves the places of the person `from` at organizations, or the people of the organization `from`, to `into`. A
/// place `into` already has stays, with the function of the other when it has none; the people of `from` come after
/// those of `into`.
///
/// The places are read again here, locked, rather than taken from the contacts read before: a merge of the other side
/// at the same time, such as of two organizations while two of their people are merged, moves them in between. They
/// are locked by their own keys: a locked read by person or organization would lock the next row of that index too,
/// another contact's place, which MariaDB refuses when another change wrote it after this transaction began to read.
async fn move_affiliations(from: &Contact, into: &Contact) -> laravel::Result<()> {
    let is_organization = from.kind == ContactKind::Organization;
    let (own_side, other_side): (Side, Side) = if is_organization {
        (|place| place.organization_id, |place| place.person_id)
    } else {
        (|place| place.person_id, |place| place.organization_id)
    };
    let side = if is_organization {
        Affiliation::organization_id
    } else {
        Affiliation::person_id
    };
    let keys: Vec<i64> = Affiliation::query()
        .filter(side.is_in([from.id, into.id]))
        .pluck(Affiliation::id)
        .await?;
    if keys.is_empty() {
        return Ok(());
    }
    let places: Vec<Affiliation> = Affiliation::query()
        .filter(Affiliation::id.is_in(&keys))
        .filter(side.is_in([from.id, into.id]))
        .order_by(Affiliation::id)
        .lock_for_update()
        .get()
        .await?;
    let (moving, kept): (Vec<&Affiliation>, Vec<&Affiliation>) =
        places.iter().partition(|place| own_side(place) == from.id);
    if moving.is_empty() {
        return Ok(());
    }
    let kept: HashMap<ContactId, &Affiliation> = kept.into_iter().map(|place| (other_side(place), place)).collect();

    let mut twice = Vec::new();
    let mut moved = Vec::new();
    for place in moving {
        let Some(kept) = kept.get(&other_side(place)) else {
            moved.push(place.id);
            continue;
        };
        twice.push(place.id);
        if kept.function.is_none() && place.function.is_some() {
            db::table("contact_affiliations")
                .filter(col("id").eq(kept.id))
                .update(values! { function: place.function.as_deref() })
                .await?;
        }
    }
    if !twice.is_empty() {
        db::table("contact_affiliations")
            .filter(col("id").is_in(&twice))
            .delete()
            .await?;
    }
    if moved.is_empty() {
        return Ok(());
    }

    let to_into = if is_organization {
        let after_the_last = kept.values().map(|place| place.position + 1).max().unwrap_or(0);
        values! { organization_id: into.id, position: col("position") + after_the_last }
    } else {
        values! { person_id: into.id }
    };
    db::table("contact_affiliations")
        .filter(col("id").is_in(&moved))
        .update(to_into)
        .await?;
    Ok(())
}

/// One side of a place: its person or its organization.
type Side = fn(&Affiliation) -> ContactId;

/// Leads the key of `from`, and of every contact merged into it before, to `into`.
async fn leave_trail(from: &Contact, into: ContactId) -> laravel::Result<()> {
    // The new row first: on MySQL and MariaDB, an update that finds no row locks the gap where it would be, and two
    // merges that each hold that gap before they insert into it wait for each other.
    db::table("contact_merges")
        .insert(values! {
            from_id: from.id,
            from_uid: from.uid,
            into_id: into,
            merged_at: laravel::now(),
        })
        .await?;
    db::table("contact_merges")
        .filter(col("into_id").eq(from.id))
        .update(values! { into_id: into })
        .await?;
    Ok(())
}
