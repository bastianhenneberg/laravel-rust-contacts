//! A person's place at an organization: what they do there, and where they stand among its people.

use std::fmt;

use laravel::db::{self, col, values};
use laravel::lang;
use laravel::model::model;
use laravel::validation::{InvalidInput, Validate};

use crate::text::Text;

use crate::events::AffiliationChanged;
use crate::messages::{AFFILIATED_ORGANIZATION_REQUIRED, AFFILIATED_PERSON_REQUIRED};
use crate::writing::{ATTEMPTS, locked_together};
use crate::{Contact, ContactId, ContactKind, PersonalText};

/// A person at an organization, as vCard's `ORG` and schema.org's `worksFor` name it.
#[model(table = "contact_affiliations")]
#[derive(PartialEq)]
#[non_exhaustive]
pub struct Affiliation {
    /// The row's key.
    pub id: i64,
    /// The person.
    pub person_id: ContactId,
    /// The organization.
    pub organization_id: ContactId,
    /// What the person does there, such as "Purchasing".
    pub function: Option<PersonalText>,
    /// Where the person stands among the organization's people: the first is the one to turn to. Only the order
    /// counts; a deletion may leave a gap.
    pub position: i32,
}

/// A person's place at an organization as someone writes it.
///
/// ```
/// use laravel_rust_contacts::WrittenAffiliation;
///
/// let first_to_ask = WrittenAffiliation {
///     function: Some("Purchasing".to_owned()),
///     ..WrittenAffiliation::at(0)
/// };
/// ```
#[laravel::input]
#[derive(Clone, Default)]
pub struct WrittenAffiliation {
    /// What the person does there, such as "Purchasing".
    #[validate(max_length(120), Text::Line)]
    pub function: Option<String>,
    /// Where the person stands among the organization's other people, from 0, the one to turn to first. Past the end,
    /// or without one for a person not yet there, the person comes last; without one for a person already there, the
    /// person keeps their place.
    pub position: Option<u32>,
}

impl WrittenAffiliation {
    /// A place at `position` among the organization's other people, without a function.
    #[must_use]
    pub const fn at(position: u32) -> Self {
        Self {
            function: None,
            position: Some(position),
        }
    }
}

/// Shows only the place: the function is personal data.
impl fmt::Debug for WrittenAffiliation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WrittenAffiliation")
            .field("position", &self.position)
            .finish_non_exhaustive()
    }
}

/// Places the person `person` at the organization `organization` as `written` says, or changes their place there.
///
/// Locks both contacts, the organization first, so it waits for a merge or a deletion of either. The contacts' versions
/// stay as they are: a place at an organization is no part of a contact's form.
///
/// # Errors
///
/// - `404` when either contact isn't there.
/// - A validation error (`422`) when `person` isn't a person (under `person`), `organization` isn't an organization
///   (under `organization`), or the function is too long.
/// - The database's error.
pub async fn affiliate(
    person: ContactId,
    organization: ContactId,
    written: WrittenAffiliation,
) -> laravel::Result<Affiliation> {
    Box::pin(db::transaction_with_attempts(ATTEMPTS, async move |_| {
        let (person_contact, organization_contact) = locked_together(person, organization).await?;
        written.validate().await?;
        refuse_wrong_kinds(&person_contact, &organization_contact)?;

        let before = between(person, organization).first().await?;
        let position = match (written.position, &before) {
            (None, Some(before)) => before.position,
            (position, _) => make_room(person, organization, position).await?,
        };
        let function = written
            .function
            .as_deref()
            .map(str::trim)
            .filter(|function| !function.is_empty());
        match &before {
            Some(before) => {
                db::table("contact_affiliations")
                    .filter(col("id").eq(before.id))
                    .update(values! { function: function, position: position })
                    .await?;
            }
            None => {
                db::table("contact_affiliations")
                    .insert(values! {
                        person_id: person,
                        organization_id: organization,
                        function: function,
                        position: position,
                    })
                    .await?;
            }
        }

        let after = between(person, organization).first().await?;
        AffiliationChanged {
            person,
            organization,
            before,
            after: after.clone(),
        }
        .dispatch()
        .await?;
        after.ok_or_else(|| laravel::abort(404))
    }))
    .await
}

/// Removes the person `person` from the organization `organization`.
///
/// # Errors
///
/// - `404` when either contact isn't there, or the person isn't at the organization.
/// - The database's error.
pub async fn unaffiliate(person: ContactId, organization: ContactId) -> laravel::Result<()> {
    db::transaction_with_attempts(ATTEMPTS, async |_| {
        locked_together(person, organization).await?;
        let before = between(person, organization)
            .first()
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        db::table("contact_affiliations")
            .filter(col("id").eq(before.id))
            .delete()
            .await?;
        AffiliationChanged {
            person,
            organization,
            before: Some(before),
            after: None,
        }
        .dispatch()
        .await
    })
    .await
}

/// The row of the person `person` at the organization `organization`.
fn between(person: ContactId, organization: ContactId) -> db::Builder<Affiliation> {
    Affiliation::query()
        .filter(Affiliation::person_id.eq(person))
        .filter(Affiliation::organization_id.eq(organization))
}

/// Refuses a person who isn't one, and an organization that isn't one, each under its field.
fn refuse_wrong_kinds(person: &Contact, organization: &Contact) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();
    if person.kind != ContactKind::Person {
        errors.add("person", lang::get!(AFFILIATED_PERSON_REQUIRED));
    }
    if organization.kind != ContactKind::Organization {
        errors.add("organization", lang::get!(AFFILIATED_ORGANIZATION_REQUIRED));
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// The position for the person `person` at `index` among the organization's other people, with the people from there
/// on moved one down; past the end, or without an index, the position after the last.
async fn make_room(person: ContactId, organization: ContactId, index: Option<u32>) -> laravel::Result<i32> {
    let others = Affiliation::query()
        .filter(Affiliation::organization_id.eq(organization))
        .filter(Affiliation::person_id.ne(person));
    let taken: Option<i32> = match index {
        Some(index) => {
            others
                .clone()
                .order_by(Affiliation::position)
                .order_by(Affiliation::id)
                .offset(u64::from(index))
                .value(Affiliation::position)
                .await?
        }
        None => None,
    };
    if let Some(position) = taken {
        // By their keys: an update by organization would lock the next row of that index too, another organization's
        // place, which MariaDB refuses when another change wrote it after this transaction began to read.
        let moving_down: Vec<i64> = others
            .filter(Affiliation::position.ge(position))
            .pluck(Affiliation::id)
            .await?;
        Affiliation::query()
            .filter(Affiliation::id.is_in(&moving_down))
            .increment(Affiliation::position, 1)
            .await?;
        return Ok(position);
    }
    let last: Option<i32> = others.max(Affiliation::position).await?;
    Ok(last.map_or(0, |last| last + 1))
}
