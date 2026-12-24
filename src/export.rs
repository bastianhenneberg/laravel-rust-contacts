//! Exporting a contact with everything the address book holds about it, for a request for access (GDPR Art. 15) or
//! for taking the contact elsewhere (Art. 20): as vCard 4.0 or as JSContact, both mapped as RFC 9555 converts one into
//! the other.

mod jscontact;
mod vcard;

use std::fmt;
use std::str::FromStr;

use laravel::db::{self, col};
use laravel::event::Event;
use laravel::lang;
use laravel::model::Relation;
use laravel::str::Uuid;
use laravel::validation::InvalidInput;
use serde::{Serialize, Serializer};

use crate::messages::EXPORT_TOO_LARGE;
use crate::{Contact, ContactAddress, ContactEmail, ContactKind, ContactPhone, ContactUrl, ParseError, PersonalText};

/// The format of an export: vCard 4.0 (RFC 6350) or JSContact (RFC 9553).
///
/// ```
/// use laravel_rust_contacts::ExportFormat;
///
/// let format: ExportFormat = "jscontact".parse()?;
///
/// assert_eq!(format, ExportFormat::JsContact);
/// assert_eq!(ExportFormat::VCard.media_type(), "text/vcard; charset=utf-8");
/// # Ok::<(), laravel_rust_contacts::ParseError>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExportFormat {
    /// vCard 4.0, which every address book reads: `vcard`.
    #[default]
    VCard,
    /// JSContact, vCard's successor in JSON: `jscontact`.
    JsContact,
}

impl ExportFormat {
    /// The format as it is asked for: `vcard` or `jscontact`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VCard => "vcard",
            Self::JsContact => "jscontact",
        }
    }

    /// The media type of the format, as its RFC registers it: `text/vcard` (RFC 6350, section 10.1), always in
    /// UTF-8, and `application/jscontact+json` (RFC 9553, section 3.1).
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::VCard => "text/vcard; charset=utf-8",
            Self::JsContact => "application/jscontact+json",
        }
    }

    /// The format asked for by its name, vCard without one or with an empty one, as a form sends it.
    ///
    /// # Errors
    ///
    /// A validation error (`422`) under `format`, [`EXPORT_FORMAT_UNKNOWN`](crate::EXPORT_FORMAT_UNKNOWN), for a
    /// name that is neither.
    pub(crate) fn asked(format: Option<&str>) -> laravel::Result<Self> {
        match format.filter(|format| !format.is_empty()).map(str::parse) {
            None => Ok(Self::default()),
            Some(Ok(format)) => Ok(format),
            Some(Err(error)) => Err(InvalidInput::new().with("format", lang::get!(error.message())).into()),
        }
    }

    /// The extension of a file in the format, without its dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::VCard => "vcf",
            Self::JsContact => "json",
        }
    }
}

impl FromStr for ExportFormat {
    type Err = ParseError;

    /// Reads the format as it is asked for: `vcard` or `jscontact`.
    fn from_str(text: &str) -> Result<Self, ParseError> {
        match text {
            "vcard" => Ok(Self::VCard),
            "jscontact" => Ok(Self::JsContact),
            _ => Err(ParseError::ExportFormat),
        }
    }
}

impl fmt::Display for ExportFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for ExportFormat {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// What the application holds about a contact beyond the address book, which an export carries as a note of its own.
///
/// Such as "Customer K-10023" with the customer's terms, from
/// [`ContactsUser::export_sections`](crate::ContactsUser::export_sections).
///
/// ```
/// use laravel_rust_contacts::ExportSection;
///
/// let customer = ExportSection::new("Customer K-10023", ["VAT ID DE123456789", "Payment within 14 days"]);
///
/// assert_eq!(customer.to_string(), "Customer K-10023\nVAT ID DE123456789\nPayment within 14 days");
/// ```
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExportSection {
    /// What the section is about, in the reader's language.
    pub title: String,
    /// What the application holds, a line each.
    pub lines: Vec<String>,
}

impl ExportSection {
    /// A section titled `title` with `lines`.
    pub fn new(title: impl Into<String>, lines: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            title: title.into(),
            lines: lines.into_iter().map(Into::into).collect(),
        }
    }
}

/// The title and the lines, one below the other, as the note of the export shows them.
impl fmt::Display for ExportSection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.title)?;
        for line in &self.lines {
            write!(f, "\n{line}")?;
        }
        Ok(())
    }
}

/// Shows only how many lines it has: what an application holds about a contact is personal data.
impl fmt::Debug for ExportSection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExportSection")
            .field("lines", &self.lines.len())
            .finish_non_exhaustive()
    }
}

/// Who exported a contact, as [`ContactExported`] tells the application's audit log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExportedBy {
    /// A user, through a route or an MCP tool: the one the application's audit log attributes the request to.
    User,
    /// The operator, through `contacts:export` on the console.
    Console,
}

/// How many people of an organization an export holds at most: an export is one file, written in one go.
pub const PEOPLE_EXPORTED: usize = 10_000;

/// A contact exported: the text of the file, and how to offer it.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Exported {
    /// The format of the text.
    pub format: ExportFormat,
    /// The name of the file, such as `contact-42.vcf`.
    pub file_name: String,
    /// The text of the file.
    pub content: String,
}

/// Shows the file's name, not what it holds: personal data.
impl fmt::Debug for Exported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exported")
            .field("format", &self.format)
            .field("file_name", &self.file_name)
            .finish_non_exhaustive()
    }
}

/// A contact was exported: the application's moment to note who took its data where, as for a request for access.
///
/// Every listener runs before the export is handed out: a listener that answers with an error, such as an audit log
/// that can't be written, keeps the export from leaving.
#[derive(Clone, Debug, Event)]
#[event(at_dispatch)]
#[non_exhaustive]
pub struct ContactExported {
    /// The contact as it was exported, with its email addresses, phone numbers and postal addresses.
    pub contact: Contact,
    /// The format it was exported in.
    pub format: ExportFormat,
    /// Who exported it.
    pub by: ExportedBy,
}

/// Exports `contact` with everything the address book holds about it, and `sections` of what the application holds,
/// in `format`, for `by`. Tells the application by [`ContactExported`] before handing the export out.
///
/// It holds the contact's names, kind, email addresses, phone numbers and postal addresses with their kinds and in
/// their order, its note, a person's organizations with the person's function there or an organization's people (all
/// of them), the UIDs of the contacts merged into it, and when it was added and last changed. Read in five queries,
/// however many people an organization has, one after another and not as one snapshot: a change made in the same
/// moment may show in some of the lists only, and `contact.version` names the version the contact was read at. Export
/// again for the contact as it is after the change.
///
/// The vCard follows RFC 6350, with the address kinds `billing` and `delivery` and the property `CREATED` of RFC 9554
/// and the country code `CC` of RFC 8605; the JSContact follows RFC 9553 and holds what RFC 9555 converts the vCard
/// into. A postal address that is the contact's main one is `home` for a person and `work` for an organization; the
/// UID of a contact merged into this one is related as `me`, the same one under another key.
///
/// ```no_run
/// use laravel_rust_contacts::{Contact, ContactId, ExportFormat, ExportedBy, export};
///
/// # async fn access(id: ContactId) -> laravel::Result<()> {
/// let contact = Contact::query().find_or_fail(id).await?;
/// let exported = export(contact, ExportFormat::VCard, ExportedBy::User, Vec::new()).await?;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// - A validation error (`422`) under `id`, [`EXPORT_TOO_LARGE`](crate::EXPORT_TOO_LARGE), for an organization with
///   more than [`PEOPLE_EXPORTED`] people.
/// - The error of a listener of [`ContactExported`].
/// - The database's error.
pub async fn export(
    contact: Contact,
    format: ExportFormat,
    by: ExportedBy,
    sections: Vec<ExportSection>,
) -> laravel::Result<Exported> {
    let held = Held::of(contact, sections).await?;
    let content = match format {
        ExportFormat::VCard => vcard::write(&held),
        ExportFormat::JsContact => jscontact::write(&held)?,
    };
    let file_name = format!("contact-{}.{}", held.contact.id, format.extension());

    ContactExported {
        contact: held.contact,
        format,
        by,
    }
    .dispatch()
    .await?;

    Ok(Exported {
        format,
        file_name,
        content,
    })
}

/// Everything the address book holds about a contact, as an export writes it.
struct Held {
    contact: Contact,
    /// A person's organizations, or an organization's people, in their order.
    affiliations: Vec<Affiliated>,
    /// The UIDs of the contacts merged into this one, in the order they were merged.
    merged: Vec<Uuid>,
    sections: Vec<ExportSection>,
    /// The vCard groups of the entries that belong together, which the JSContact keeps as RFC 9555 converts them.
    groups: Groups,
}

/// The vCard groups in the order the card gives them out: one for each labeled address, then one for each place at
/// an organization, with its name, function and contact.
struct Groups {
    /// Each address's group, for an address with a label.
    addresses: Vec<Option<Group>>,
    /// Each place's group.
    affiliations: Vec<Group>,
}

impl Groups {
    fn of(contact: &Contact, affiliations: &[Affiliated]) -> Self {
        let mut given = 0;
        let mut next = || {
            given += 1;
            Group(given)
        };
        let addresses = contact
            .addresses
            .iter()
            .map(|address| address.label.as_ref().map(|_| next()))
            .collect();
        let affiliations = affiliations.iter().map(|_| next()).collect();
        Self {
            addresses,
            affiliations,
        }
    }
}

/// A vCard group: `item1`, `item2`, …
#[derive(Clone, Copy)]
struct Group(usize);

impl fmt::Display for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "item{}", self.0)
    }
}

/// The contact at the other end of a place at an organization.
struct Affiliated {
    uid: Uuid,
    display_name: PersonalText,
    /// What the person does at the organization.
    function: Option<PersonalText>,
}

impl Held {
    async fn of(mut contact: Contact, sections: Vec<ExportSection>) -> laravel::Result<Self> {
        contact
            .load((
                Contact::emails.query(|emails| emails.order_by(ContactEmail::position)),
                Contact::phones.query(|phones| phones.order_by(ContactPhone::position)),
                Contact::urls.query(|urls| urls.order_by(ContactUrl::position)),
                Contact::addresses.query(|addresses| addresses.order_by(ContactAddress::position)),
            ))
            .await?;
        let affiliations = affiliated(&contact).await?;
        let merged = db::table("contact_merges")
            .select(["from_uid"])
            .filter(col("into_id").eq(contact.id))
            .order_by("merged_at")
            .order_by("from_id")
            .pluck("from_uid")
            .await?;
        let groups = Groups::of(&contact, &affiliations);
        Ok(Self {
            contact,
            affiliations,
            merged,
            sections,
            groups,
        })
    }

    fn is_person(&self) -> bool {
        self.contact.kind == ContactKind::Person
    }
}

/// A person's organizations in the order they were added, or an organization's people in its order: all of them, up to
/// [`PEOPLE_EXPORTED`], in one query.
async fn affiliated(contact: &Contact) -> laravel::Result<Vec<Affiliated>> {
    let (own, other) = match contact.kind {
        ContactKind::Organization => ("a.organization_id", "a.person_id"),
        _ => ("a.person_id", "a.organization_id"),
    };
    let mut query = db::table("contact_affiliations as a")
        .join("contacts as c", col("c.id").eq(col(other)))
        .select(["c.uid", "c.display_name", "a.function"])
        .filter(col(own).eq(contact.id));
    if contact.kind == ContactKind::Organization {
        query = query.order_by("a.position");
    }
    let rows: Vec<(Uuid, PersonalText, Option<PersonalText>)> = query
        .order_by("a.id")
        .limit(u64::try_from(PEOPLE_EXPORTED + 1)?)
        .get()
        .await?;
    if rows.len() > PEOPLE_EXPORTED {
        return Err(InvalidInput::new().with("id", lang::get!(EXPORT_TOO_LARGE)).into());
    }
    Ok(rows
        .into_iter()
        .map(|(uid, display_name, function)| Affiliated {
            uid,
            display_name,
            function,
        })
        .collect())
}
