//! A contact as vCard 4.0 (RFC 6350): its lines end in CRLF and fold before 75 octets, and its text is escaped.

use laravel::time::{Dates, Timestamp};

use super::{Group, Held};
use crate::{AddressKind, Contact, ContactKind, EmailKind, PhoneKind};

/// How many octets a line holds at most, without its CRLF (RFC 6350, section 3.2).
const LINE_OCTETS: usize = 75;

/// The vCard of `held`.
pub(super) fn write(held: &Held) -> String {
    let contact = &held.contact;
    let mut card = Card::default();
    card.line("BEGIN:VCARD");
    card.line("VERSION:4.0");
    card.line(&format!("PRODID:{}", text(&product())));
    card.line(&format!("UID:urn:uuid:{}", contact.uid));
    card.line(&format!("KIND:{}", contact.kind.as_str()));
    card.line(&format!("FN:{}", text(&contact.display_name)));
    if contact.kind == ContactKind::Person {
        let family = contact.family_name.as_deref().unwrap_or_default();
        let given = contact.given_name.as_deref().unwrap_or_default();
        card.line(&format!("N:{};{};;;", text(family), text(given)));
    }
    personal_details(&mut card, contact);

    for (at, email) in contact.emails.iter().enumerate() {
        let kind = match email.kind {
            EmailKind::Work => Some("work"),
            EmailKind::Home => Some("home"),
            _ => None,
        };
        card.line(&format!(
            "EMAIL{}{}:{}",
            types(kind),
            pref(at),
            text(email.address.as_str())
        ));
    }
    for (at, phone) in contact.phones.iter().enumerate() {
        let kind = match phone.kind {
            PhoneKind::Work => Some("work"),
            PhoneKind::Home => Some("home"),
            PhoneKind::Mobile => Some("cell"),
            PhoneKind::Fax => Some("fax"),
            _ => None,
        };
        card.line(&format!(
            "TEL;VALUE=uri{}{}:{}",
            types(kind),
            pref(at),
            phone.number.uri()
        ));
    }
    for (at, url) in contact.urls.iter().enumerate() {
        card.line(&format!("URL{}:{}", pref(at), url.url));
    }
    for (at, address) in contact.addresses.iter().enumerate() {
        let group = held.groups.addresses[at];
        let components = [
            "",
            address.extended.as_deref().unwrap_or_default(),
            &address.street,
            &address.locality,
            address.region.as_deref().unwrap_or_default(),
            address.postal_code.as_deref().unwrap_or_default(),
            address.country.as_str(),
        ];
        card.line(&format!(
            "{}ADR{}{};CC={}:{}",
            prefix(group),
            types(address_type(contact.kind, address.kind)),
            pref(at),
            address.country,
            structured(&components)
        ));
        if let (Some(group), Some(label)) = (group, &address.label) {
            card.line(&format!("{group}.X-ABLabel:{}", text(label)));
        }
    }

    for (affiliated, group) in held.affiliations.iter().zip(&held.groups.affiliations) {
        if held.is_person() {
            card.line(&format!("{group}.ORG:{}", text(&affiliated.display_name)));
            if let Some(function) = &affiliated.function {
                card.line(&format!("{group}.ROLE:{}", text(function)));
            }
            card.line(&format!("{group}.RELATED:urn:uuid:{}", affiliated.uid));
        } else {
            card.line(&format!("{group}.RELATED;TYPE=contact:urn:uuid:{}", affiliated.uid));
            card.line(&format!("{group}.X-ABLabel:{}", text(&affiliated.display_name)));
        }
    }
    for uid in &held.merged {
        card.line(&format!("RELATED;TYPE=me:urn:uuid:{uid}"));
    }

    if let Some(note) = &contact.note {
        card.line(&format!("NOTE;PROP-ID=note:{}", text(note)));
    }
    for (at, section) in held.sections.iter().enumerate() {
        card.line(&format!(
            "NOTE;PROP-ID=section-{}:{}",
            at + 1,
            text(&section.to_string())
        ));
    }
    card.line(&format!("CREATED:{}", timestamp(contact.created_at)));
    card.line(&format!("REV:{}", timestamp(contact.updated_at)));
    card.line("END:VCARD");
    card.text
}

/// The name and version of the package, as `PRODID` and JSContact's `prodId` name the product that wrote a card.
pub(super) fn product() -> String {
    format!("-//{}//{}//EN", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
}

/// The vCard `TYPE` of a postal address: a contact's main address is where a person lives or an organization has its
/// seat; billing and delivery are RFC 9554's.
pub(super) fn address_type(contact: ContactKind, address: AddressKind) -> Option<&'static str> {
    match (address, contact) {
        (AddressKind::Main, ContactKind::Organization) => Some("work"),
        (AddressKind::Main, _) => Some("home"),
        (AddressKind::Billing, _) => Some("billing"),
        (AddressKind::Delivery, _) => Some("delivery"),
        _ => None,
    }
}

/// The lines of a card.
#[derive(Default)]
struct Card {
    text: String,
}

impl Card {
    /// Adds the content line `line`, folded.
    fn line(&mut self, line: &str) {
        fold(line, &mut self.text);
    }
}

/// A person's birthday, in vCard's basic form, and job title.
fn personal_details(card: &mut Card, contact: &Contact) {
    if let Some(birthday) = contact.birthday {
        card.line(&format!("BDAY:{}", birthday.basic()));
    }
    if let Some(job_title) = &contact.job_title {
        card.line(&format!("TITLE:{}", text(job_title)));
    }
}

fn prefix(group: Option<Group>) -> String {
    group.map_or_else(String::new, |group| format!("{group}."))
}

fn types(kind: Option<&str>) -> String {
    kind.map_or_else(String::new, |kind| format!(";TYPE={kind}"))
}

/// The preference of the entry at `at` of its list: 1 for the first, as each list is in the order the contact
/// prefers.
fn pref(at: usize) -> String {
    format!(";PREF={}", at + 1)
}

/// A timestamp of vCard, `20261214T093000Z`: in UTC, and to the second, as vCard has no fractions of one.
fn timestamp(at: Timestamp) -> String {
    at.format("%Y%m%dT%H%M%SZ")
}

/// The components of a structured value, each escaped, separated by `;`.
fn structured(components: &[&str]) -> String {
    components
        .iter()
        .map(|component| text(component))
        .collect::<Vec<_>>()
        .join(";")
}

/// `value` as vCard's text (RFC 6350, section 3.4): backslash, comma, semicolon and line breaks escaped. A control
/// character, which a value can't hold, is the replacement character instead; a tab stays.
pub(super) fn text(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    let mut characters = value.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            ',' => escaped.push_str("\\,"),
            ';' => escaped.push_str("\\;"),
            '\r' => {
                characters.next_if_eq(&'\n');
                escaped.push_str("\\n");
            }
            '\n' => escaped.push_str("\\n"),
            '\t' => escaped.push('\t'),
            control if control.is_control() => escaped.push(char::REPLACEMENT_CHARACTER),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Writes `line` to `out` with CRLF, folded into lines of at most 75 octets, each further one starting with a space
/// (RFC 6350, section 3.2). A fold never splits a character's UTF-8 octets.
fn fold(line: &str, out: &mut String) {
    let mut room = LINE_OCTETS;
    for character in line.chars() {
        if character.len_utf8() > room {
            out.push_str("\r\n ");
            room = LINE_OCTETS - 1;
        }
        out.push(character);
        room -= character.len_utf8();
    }
    out.push_str("\r\n");
}

#[cfg(test)]
mod tests {
    use super::{fold, text};

    fn folded(line: &str) -> String {
        let mut out = String::new();
        fold(line, &mut out);
        out
    }

    #[test]
    fn text_escapes_what_vcard_reads_as_structure() {
        assert_eq!(text(r"a\b,c;d"), r"a\\b\,c\;d");
        assert_eq!(text("one\ntwo\r\nthree\rfour"), r"one\ntwo\nthree\nfour");
        assert_eq!(text("tab\tbell\u{7}"), "tab\tbell\u{fffd}");
        assert_eq!(text("Müller & Söhne"), "Müller & Söhne");
    }

    #[test]
    fn a_short_line_stays_whole() {
        let line = "N".repeat(75);
        assert_eq!(folded(&line), format!("{line}\r\n"));
    }

    #[test]
    fn a_long_line_folds_at_75_octets() {
        let line = "x".repeat(200);
        let out = folded(&line);
        let lines: Vec<&str> = out.trim_end_matches("\r\n").split("\r\n").collect();

        assert_eq!(lines.iter().map(|line| line.len()).collect::<Vec<_>>(), [75, 75, 52]);
        assert!(lines[1..].iter().all(|line| line.starts_with(' ')));
        assert_eq!(out.replace("\r\n ", ""), format!("{line}\r\n"));
    }

    #[test]
    fn a_fold_never_splits_a_character() {
        // 74 octets, then an umlaut of two octets, which no longer fits on the first line.
        let line = format!("{}ü{}", "x".repeat(74), "€".repeat(30));
        let out = folded(&line);

        for physical in out.split("\r\n").filter(|line| !line.is_empty()) {
            assert!(physical.len() <= 75, "{physical:?}");
        }
        assert!(out.starts_with(&format!("{}\r\n ü", "x".repeat(74))));
        assert_eq!(out.replace("\r\n ", ""), format!("{line}\r\n"));
    }
}
