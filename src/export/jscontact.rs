//! A contact as a JSContact card (RFC 9553), holding what RFC 9555 converts the contact's vCard into.

use laravel::time::{Dates, Timestamp};
use serde_json::{Map, Value, json};

use super::vcard::{address_type, product};
use super::{Group, Held};
use crate::{ContactKind, EmailKind, PhoneKind};

/// The card of `held`, as JSON.
pub(super) fn write(held: &Held) -> laravel::Result<String> {
    Ok(serde_json::to_string_pretty(&card(held))?)
}

fn card(held: &Held) -> Value {
    let contact = &held.contact;
    let mut card = Map::new();
    let mut set = |property: &str, value: Value| {
        if !is_empty(&value) {
            card.insert(property.to_owned(), value);
        }
    };
    set("@type", json!("Card"));
    set("version", json!("1.0"));
    set("prodId", json!(product()));
    set("uid", json!(format!("urn:uuid:{}", contact.uid)));
    set("kind", json!(contact.kind.as_str()));
    set("created", json!(timestamp(contact.created_at)));
    set("updated", json!(timestamp(contact.updated_at)));
    set("name", name(held));
    set("emails", emails(held));
    set("phones", phones(held));
    set("links", links(held));
    set("addresses", addresses(held));
    if held.is_person() {
        set("anniversaries", anniversaries(held));
        set("organizations", organizations(held));
        set("titles", titles(held));
    }
    set("relatedTo", related(held));
    set("notes", notes(held));
    set("vCardProps", Value::Array(labels(held)));
    Value::Object(card)
}

/// The card's name: an organization's, or a person's given and family name, in that order.
fn name(held: &Held) -> Value {
    let contact = &held.contact;
    let mut name = json!({ "full": contact.display_name });
    if contact.kind == ContactKind::Person {
        let components: Vec<Value> = [("given", &contact.given_name), ("surname", &contact.family_name)]
            .into_iter()
            .filter_map(|(kind, value)| Some(json!({ "kind": kind, "value": value.as_ref()? })))
            .collect();
        if !components.is_empty() {
            name["components"] = Value::Array(components);
            name["isOrdered"] = json!(true);
        }
    }
    name
}

fn emails(held: &Held) -> Value {
    let emails = held.contact.emails.iter().enumerate().map(|(at, email)| {
        let context = match email.kind {
            EmailKind::Work => Some("work"),
            EmailKind::Home => Some("private"),
            _ => None,
        };
        with_context(json!({ "address": email.address.as_str(), "pref": at + 1 }), context)
    });
    numbered("email", emails)
}

fn phones(held: &Held) -> Value {
    let phones = held.contact.phones.iter().enumerate().map(|(at, phone)| {
        let entry = json!({ "number": phone.number.uri(), "pref": at + 1 });
        match phone.kind {
            PhoneKind::Work => with_context(entry, Some("work")),
            PhoneKind::Home => with_context(entry, Some("private")),
            PhoneKind::Mobile => with_feature(entry, "mobile"),
            PhoneKind::Fax => with_feature(entry, "fax"),
            _ => entry,
        }
    });
    numbered("phone", phones)
}

fn addresses(held: &Held) -> Value {
    let addresses = held.contact.addresses.iter().enumerate().map(|(at, address)| {
        let mut components = Vec::new();
        let mut component = |kind: &str, value: Option<&str>| {
            if let Some(value) = value.filter(|value| !value.is_empty()) {
                components.push(json!({ "kind": kind, "value": value }));
            }
        };
        component("name", Some(&address.street));
        component("apartment", address.extended.as_deref());
        component("postcode", address.postal_code.as_deref());
        component("locality", Some(&address.locality));
        component("region", address.region.as_deref());
        component("country", Some(address.country.as_str()));
        let context = match address_type(held.contact.kind, address.kind) {
            Some("home") => Some("private"),
            other => other,
        };
        let entry = json!({ "components": components, "countryCode": address.country.as_str(), "pref": at + 1 });
        grouped(with_context(entry, context), held.groups.addresses[at])
    });
    numbered("address", addresses)
}

/// A person's organizations, each in the group of its place.
fn organizations(held: &Held) -> Value {
    let organizations = held
        .affiliations
        .iter()
        .zip(&held.groups.affiliations)
        .map(|(affiliated, group)| grouped(json!({ "name": affiliated.display_name }), Some(*group)));
    numbered("org", organizations)
}

/// The web addresses, each with its preference.
fn links(held: &Held) -> Value {
    let links = held
        .contact
        .urls
        .iter()
        .enumerate()
        .map(|(at, url)| json!({ "uri": url.url.as_str(), "pref": at + 1 }));
    numbered("link", links)
}

/// A person's birthday, a date without its year when the year isn't known (RFC 9553, section 2.8.1).
fn anniversaries(held: &Held) -> Value {
    let Some(birthday) = held.contact.birthday else {
        return json!({});
    };
    let mut date = json!({ "@type": "PartialDate", "month": birthday.month(), "day": birthday.day() });
    if let Some(year) = birthday.year() {
        date["year"] = json!(year);
    }
    json!({ "birthday": { "kind": "birth", "date": date } })
}

/// A person's job title, and their function at each organization as a role there.
fn titles(held: &Held) -> Value {
    let job_title = held
        .contact
        .job_title
        .as_ref()
        .map(|job_title| ("title".to_owned(), json!({ "kind": "title", "name": job_title })));
    let roles = held
        .affiliations
        .iter()
        .zip(&held.groups.affiliations)
        .enumerate()
        .filter_map(|(at, (affiliated, group))| {
            let function = affiliated.function.as_ref()?;
            let title = json!({ "kind": "role", "name": function, "organizationId": format!("org{}", at + 1) });
            Some((format!("title{}", at + 1), grouped(title, Some(*group))))
        });
    Value::Object(job_title.into_iter().chain(roles).collect())
}

/// A person's organizations, an organization's people as its contacts, and the contacts merged into this one as the
/// same one under another UID.
fn related(held: &Held) -> Value {
    let mut related = Map::new();
    for (affiliated, group) in held.affiliations.iter().zip(&held.groups.affiliations) {
        let relation = if held.is_person() {
            json!({})
        } else {
            json!({ "contact": true })
        };
        related.insert(
            format!("urn:uuid:{}", affiliated.uid),
            grouped(json!({ "relation": relation }), Some(*group)),
        );
    }
    for uid in &held.merged {
        related.insert(format!("urn:uuid:{uid}"), json!({ "relation": { "me": true } }));
    }
    Value::Object(related)
}

/// The contact's note, and a note for each of the application's sections.
fn notes(held: &Held) -> Value {
    let mut notes = Map::new();
    if let Some(note) = &held.contact.note {
        notes.insert("note".to_owned(), json!({ "note": note }));
    }
    for (at, section) in held.sections.iter().enumerate() {
        notes.insert(format!("section-{}", at + 1), json!({ "note": section.to_string() }));
    }
    Value::Object(notes)
}

/// The vCard's `X-ABLabel` properties in jCard form (RFC 7095), which JSContact has no property for: an address's
/// label, and the name of an organization's person.
fn labels(held: &Held) -> Vec<Value> {
    let addresses = held
        .contact
        .addresses
        .iter()
        .zip(&held.groups.addresses)
        .filter_map(|(address, group)| Some(label(address.label.as_ref()?, (*group)?)));
    let people = held
        .affiliations
        .iter()
        .zip(&held.groups.affiliations)
        .filter(|_| !held.is_person())
        .map(|(affiliated, group)| label(&affiliated.display_name, *group));
    addresses.chain(people).collect()
}

fn label(text: &str, group: Group) -> Value {
    json!(["x-ablabel", { "group": group.to_string() }, "text", text])
}

/// `entries` keyed as JSContact's `Id`s: `email1`, `email2`, …
fn numbered(prefix: &str, entries: impl Iterator<Item = Value>) -> Value {
    Value::Object(
        entries
            .enumerate()
            .map(|(at, entry)| (format!("{prefix}{}", at + 1), entry))
            .collect(),
    )
}

/// `entry` with the vCard group it comes from, as RFC 9555's `vCardParams` keeps it.
fn grouped(mut entry: Value, group: Option<Group>) -> Value {
    if let Some(group) = group {
        entry["vCardParams"] = json!({ "group": group.to_string() });
    }
    entry
}

fn with_context(mut entry: Value, context: Option<&str>) -> Value {
    if let Some(context) = context {
        entry["contexts"] = json!({ context: true });
    }
    entry
}

fn with_feature(mut entry: Value, feature: &str) -> Value {
    entry["features"] = json!({ feature: true });
    entry
}

/// A JSContact `UTCDateTime`, `2026-12-14T09:30:00Z`: to the second, as the vCard has it.
fn timestamp(at: Timestamp) -> String {
    at.format("%Y-%m-%dT%H:%M:%SZ")
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.is_empty(),
        Value::Array(values) => values.is_empty(),
        _ => false,
    }
}
