//! Contacts as the routes answer with them: a list entry with what a table shows, and a whole contact with the names
//! of its people or organizations.

use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::pagination::Paginator;
use serde::Serialize;

#[cfg(feature = "ui")]
use crate::written::{Checked, CheckedAddress};
#[cfg(feature = "ui")]
use crate::{AddressKind, BlockReason, ContactAddress, ContactEmail, EmailBlock, EmailKind};
use crate::{
    Affiliation, Contact, ContactId, ContactKind, ContactLink, ContactPhone, ContactsUser, PersonalText, PhoneKind,
    PhoneNumber, Search,
};

/// A contact in a list: what a table of contacts shows of it.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsListed"))]
pub(crate) struct Listed {
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub(crate) id: ContactId,
    pub(crate) kind: ContactKind,
    pub(crate) display_name: PersonalText,
    /// The first email address, the one to write to.
    pub(crate) email: Option<PersonalText>,
    /// The first phone number, the one to call.
    pub(crate) phone: Option<ShownPhone>,
    /// A person's organizations, by name, in the order they were added.
    pub(crate) organizations: Vec<PersonalText>,
    /// What the application shows beside the contact.
    pub(crate) links: Vec<ContactLink>,
}

impl Listed {
    /// The entry of `contact`, read with its first email address and phone number and its places at organizations,
    /// whose names `names` holds.
    pub(crate) fn of(contact: Contact, names: &HashMap<ContactId, PersonalText>, links: Vec<ContactLink>) -> Self {
        Self {
            id: contact.id,
            kind: contact.kind,
            email: contact.emails.first().map(|email| email.address.to_string().into()),
            phone: contact.phones.first().map(ShownPhone::of),
            organizations: contact
                .organizations
                .iter()
                .filter_map(|place| names.get(&place.organization_id).cloned())
                .collect(),
            display_name: contact.display_name,
            links,
        }
    }
}

/// One page of the contacts `search` finds, `per_page` of them, each as a list shows it, with what the application
/// shows beside it for `user`: in six queries beside the application's own for the links, however many contacts the
/// page holds.
pub(crate) async fn listed<U: ContactsUser>(
    user: &U,
    search: &Search,
    per_page: u64,
) -> laravel::Result<Paginator<Listed>> {
    Ok(listed_beside(user, search, per_page, None).await?.0)
}

/// The page [`listed`] gives, and beside it `chosen`, a contact read already, as the list shows it: in the same
/// queries, without reading it again.
pub(crate) async fn listed_beside<U: ContactsUser>(
    user: &U,
    search: &Search,
    per_page: u64,
    chosen: Option<&Contact>,
) -> laravel::Result<(Paginator<Listed>, Option<Listed>)> {
    let found = search.listed(per_page).await?;
    let ids: Vec<ContactId> = found.items().iter().chain(chosen).map(|contact| contact.id).collect();
    let places: Vec<&Affiliation> = found
        .items()
        .iter()
        .chain(chosen)
        .flat_map(|contact| contact.organizations.iter())
        .collect();
    let names = names_of(&places).await?;
    let mut links = user.links(&ids).await?;

    let chosen = chosen.map(|contact| {
        let links = links.remove(&contact.id).unwrap_or_default();
        Listed::of(contact.clone(), &names, links)
    });
    let found = found.map(|contact| {
        let links = links.remove(&contact.id).unwrap_or_default();
        Listed::of(contact, &names, links)
    });
    Ok((found, chosen))
}

/// The names of the contacts at the other end of `places`, in one query however many there are.
pub(crate) async fn names_of(places: &[&Affiliation]) -> laravel::Result<HashMap<ContactId, PersonalText>> {
    let mut ids: Vec<ContactId> = places
        .iter()
        .flat_map(|place| [place.person_id, place.organization_id])
        .collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(ContactId, PersonalText)> = db::table("contacts")
        .select(["id", "display_name"])
        .filter(col("id").is_in(&ids))
        .get()
        .await?;
    Ok(rows.into_iter().collect())
}

#[cfg(feature = "ui")]
/// What a contact's form holds: its kind, names, a person's birthday and job title, lists and note.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsFields"))]
pub(crate) struct Fields {
    pub(crate) kind: ContactKind,
    pub(crate) given_name: Option<PersonalText>,
    pub(crate) family_name: Option<PersonalText>,
    pub(crate) name: Option<PersonalText>,
    /// In the extended form of ISO 8601, `1985-04-12`, or `--04-12` without the year.
    pub(crate) birthday: Option<PersonalText>,
    pub(crate) job_title: Option<PersonalText>,
    pub(crate) note: Option<PersonalText>,
    pub(crate) emails: Vec<ShownEmail>,
    pub(crate) phones: Vec<ShownPhone>,
    /// The web addresses as the address book read them: only `http` and `https`, which a page may link to.
    pub(crate) urls: Vec<PersonalText>,
    pub(crate) addresses: Vec<ShownAddress>,
}

#[cfg(feature = "ui")]
impl Fields {
    pub(crate) fn of(contact: &Contact) -> Self {
        Self {
            kind: contact.kind,
            given_name: contact.given_name.clone(),
            family_name: contact.family_name.clone(),
            name: contact.name.clone(),
            birthday: contact.birthday.map(|birthday| birthday.to_string().into()),
            job_title: contact.job_title.clone(),
            note: contact.note.clone(),
            emails: contact.emails.iter().map(ShownEmail::of).collect(),
            phones: contact.phones.iter().map(ShownPhone::of).collect(),
            urls: contact.urls.iter().map(|url| url.url.to_string().into()).collect(),
            addresses: contact.addresses.iter().map(ShownAddress::of).collect(),
        }
    }
}

#[cfg(feature = "ui")]
/// A contact with everything it holds, its people or organizations by name.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsShown"))]
pub(crate) struct Shown {
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub(crate) id: ContactId,
    pub(crate) display_name: PersonalText,
    /// The version a change of it names.
    pub(crate) version: i64,
    #[serde(flatten)]
    pub(crate) fields: Fields,
    /// A person's places at organizations, or an organization's first people.
    pub(crate) affiliations: Vec<ShownAffiliation>,
    /// How many people an organization has in all; for a person, how many organizations.
    pub(crate) affiliation_count: u64,
}

#[cfg(feature = "ui")]
impl Shown {
    /// `contact` with the names of its people or organizations from `names`, each leading to `href` of its key.
    pub(crate) fn of(
        contact: Contact,
        names: &HashMap<ContactId, PersonalText>,
        href: impl Fn(ContactId) -> laravel::Result<String>,
    ) -> laravel::Result<Self> {
        let is_person = contact.kind == ContactKind::Person;
        let places = if is_person {
            contact.organizations.iter()
        } else {
            contact.people.iter()
        };
        let affiliations = places
            .map(|place| {
                let other = if is_person {
                    place.organization_id
                } else {
                    place.person_id
                };
                Ok(ShownAffiliation {
                    id: other,
                    display_name: names.get(&other).cloned().unwrap_or_default(),
                    function: place.function.clone(),
                    href: href(other)?,
                })
            })
            .collect::<laravel::Result<Vec<_>>>()?;
        let affiliation_count = if is_person {
            u64::try_from(affiliations.len())?
        } else {
            contact.people.count()
        };

        Ok(Self {
            id: contact.id,
            fields: Fields::of(&contact),
            affiliations,
            affiliation_count,
            display_name: contact.display_name,
            version: contact.version,
        })
    }

    /// The places of `contact` whose other end [`Shown::of`] names.
    pub(crate) fn places(contact: &Contact) -> Vec<&Affiliation> {
        contact.organizations.iter().chain(contact.people.iter()).collect()
    }
}

#[cfg(feature = "ui")]
/// An email address of a contact.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsEmail"))]
pub(crate) struct ShownEmail {
    pub(crate) address: PersonalText,
    pub(crate) kind: EmailKind,
}

#[cfg(feature = "ui")]
impl ShownEmail {
    fn of(email: &ContactEmail) -> Self {
        Self {
            address: email.address.to_string().into(),
            kind: email.kind,
        }
    }
}

/// A phone number of a contact: how it is shown, and the link that calls it.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsPhone"))]
pub(crate) struct ShownPhone {
    /// In international form, such as `+49 40 123456`.
    pub(crate) display: PersonalText,
    /// A `tel:` link.
    pub(crate) uri: PersonalText,
    pub(crate) kind: PhoneKind,
}

impl ShownPhone {
    fn of(phone: &ContactPhone) -> Self {
        Self::number(&phone.number, phone.kind)
    }

    fn number(number: &PhoneNumber, kind: PhoneKind) -> Self {
        Self {
            display: number.display().into(),
            uri: number.uri().into(),
            kind,
        }
    }
}

#[cfg(feature = "ui")]
/// An address of a contact no mail goes to.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsEmailBlock"))]
pub(crate) struct ShownBlock {
    /// The address as the contact's list shows it.
    pub(crate) address: PersonalText,
    pub(crate) reason: BlockReason,
    /// Since when, in RFC 3339, which the page shows as a date in the reader's language.
    pub(crate) since: String,
}

#[cfg(feature = "ui")]
impl ShownBlock {
    pub(crate) fn of(block: &EmailBlock) -> Self {
        Self {
            address: block.address.to_string().into(),
            reason: block.reason,
            since: block.since.to_string(),
        }
    }
}

#[cfg(feature = "ui")]
/// A postal address of a contact.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsAddress"))]
pub(crate) struct ShownAddress {
    pub(crate) kind: AddressKind,
    pub(crate) label: Option<PersonalText>,
    pub(crate) street: PersonalText,
    pub(crate) extended: Option<PersonalText>,
    pub(crate) postal_code: Option<PersonalText>,
    pub(crate) locality: PersonalText,
    pub(crate) region: Option<PersonalText>,
    /// A code of ISO 3166-1, such as `DE`, which a page names in its reader's language.
    pub(crate) country: String,
}

#[cfg(feature = "ui")]
impl ShownAddress {
    fn of(address: &ContactAddress) -> Self {
        Self {
            kind: address.kind,
            label: address.label.clone(),
            street: address.street.clone(),
            extended: address.extended.clone(),
            postal_code: address.postal_code.clone(),
            locality: address.locality.clone(),
            region: address.region.clone(),
            country: address.country.as_str().to_owned(),
        }
    }

    fn checked(address: &CheckedAddress) -> Self {
        Self {
            kind: address.kind,
            label: address.label.clone().map(PersonalText::from),
            street: address.street.clone().into(),
            extended: address.extended.clone().map(PersonalText::from),
            postal_code: address.postal_code.clone().map(PersonalText::from),
            locality: address.locality.clone().into(),
            region: address.region.clone().map(PersonalText::from),
            country: address.country.as_str().to_owned(),
        }
    }
}

#[cfg(feature = "ui")]
/// A person at an organization, seen from the other end: the organization a person is at, or a person an
/// organization has.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsAffiliation"))]
pub(crate) struct ShownAffiliation {
    /// The contact at the other end.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub(crate) id: ContactId,
    pub(crate) display_name: PersonalText,
    /// What the person does there.
    pub(crate) function: Option<PersonalText>,
    pub(crate) href: String,
}

#[cfg(feature = "ui")]
/// The contact two contacts become when merged, as [`merge`](crate::merge) writes it.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsMerged"))]
pub(crate) struct Preview {
    pub(crate) display_name: PersonalText,
    /// In the extended form of ISO 8601, `1985-04-12`, or `--04-12` without the year.
    pub(crate) birthday: Option<PersonalText>,
    pub(crate) job_title: Option<PersonalText>,
    pub(crate) note: Option<PersonalText>,
    pub(crate) emails: Vec<ShownEmail>,
    pub(crate) phones: Vec<ShownPhone>,
    pub(crate) urls: Vec<PersonalText>,
    pub(crate) addresses: Vec<ShownAddress>,
}

#[cfg(feature = "ui")]
impl Preview {
    pub(crate) fn of(merged: &Checked) -> Self {
        Self {
            display_name: merged.display_name.clone().into(),
            birthday: merged.birthday.map(|birthday| birthday.to_string().into()),
            job_title: merged.job_title.clone().map(PersonalText::from),
            note: merged.note.clone().map(PersonalText::from),
            emails: merged
                .emails
                .iter()
                .map(|(address, kind)| ShownEmail {
                    address: address.to_string().into(),
                    kind: *kind,
                })
                .collect(),
            phones: merged
                .phones
                .iter()
                .map(|(number, kind)| ShownPhone::number(number, *kind))
                .collect(),
            urls: merged.urls.iter().map(|url| url.to_string().into()).collect(),
            addresses: merged.addresses.iter().map(ShownAddress::checked).collect(),
        }
    }
}

#[cfg(all(test, feature = "ui"))]
mod tests {
    use super::*;

    #[test]
    fn debug_output_keeps_addresses_and_numbers_to_their_first_character() {
        let shown = format!(
            "{:?} {:?} {:?}",
            ShownEmail {
                address: "ada@example.com".into(),
                kind: EmailKind::Work,
            },
            ShownPhone {
                display: "+49 40 123456".into(),
                uri: "tel:+49-40-123456".into(),
                kind: PhoneKind::Work,
            },
            ShownAddress {
                kind: AddressKind::Main,
                label: Some("Office".into()),
                street: "Jungfernstieg 1".into(),
                extended: None,
                postal_code: Some("20095".into()),
                locality: "Hamburg".into(),
                region: None,
                country: "DE".to_owned(),
            },
        );

        for written in ["ada@", "123456", "Office", "Jungfernstieg", "20095", "Hamburg"] {
            assert!(!shown.contains(written), "{shown}");
        }
    }
}
