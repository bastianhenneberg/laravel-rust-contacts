//! A contact as someone writes it, in a form, as JSON, through MCP or on the console, and the checks it passes before
//! it is stored.

use std::fmt;

use laravel::lang;
use laravel::validation::{InvalidInput, Validate};

use crate::folding::{fold, fold_umlauts};
use crate::messages::{
    BIRTHDAY_IN_THE_FUTURE, BIRTHDAY_TOO_EARLY, EMAIL_ADDRESS_LISTED_TWICE, ORGANIZATION_NAME_REQUIRED,
    ORGANIZATION_WITHOUT_PERSON_NAMES, ORGANIZATION_WITHOUT_PERSONAL_DETAILS, PERSON_NAME_REQUIRED,
    PERSON_WITHOUT_ORGANIZATION_NAME, PHONE_NUMBER_LISTED_TWICE, WEB_ADDRESS_LISTED_TWICE,
};
use crate::text::Text;
use crate::{
    AddressKind, Birthday, ContactKind, CountryCode, EmailAddress, EmailKind, PhoneKind, PhoneNumber, WebAddress,
};

/// The longest a sort key is: the column's length.
const SORT_KEY_LENGTH: usize = 254;

/// A contact as someone writes it, in a form, as JSON, through MCP or on the console.
///
/// Its kind, its names, a person's birthday and job title, its email addresses, phone numbers, web addresses and postal
/// addresses, and a note. Each list is in the order the contact prefers; the first entry is the one to use.
///
/// It is the whole contact, as a form shows it: what it leaves out or leaves empty, the contact doesn't have after
/// [`update`](crate::update). Text arrives as people typed it; the package reads the values into their types and
/// answers what it can't read under the field's path, such as `emails.1.address`.
///
/// ```
/// use laravel_rust_contacts::{ContactKind, EmailKind, WrittenContact, WrittenEmail};
///
/// let contact = WrittenContact {
///     given_name: Some("Ada".to_owned()),
///     family_name: Some("Lovelace".to_owned()),
///     emails: vec![WrittenEmail { address: "ada@example.com".to_owned(), kind: EmailKind::Work }],
///     ..WrittenContact::new(ContactKind::Person)
/// };
/// ```
#[laravel::input]
#[derive(Clone)]
pub struct WrittenContact {
    /// A person or an organization.
    pub kind: ContactKind,
    /// A person's given name.
    #[validate(max_length(120), Text::Name)]
    pub given_name: Option<String>,
    /// A person's family name.
    #[validate(max_length(120), Text::Name)]
    pub family_name: Option<String>,
    /// An organization's name.
    #[validate(max_length(200), Text::Name)]
    pub name: Option<String>,
    /// A person's birthday, such as `1985-04-12`, or `--04-12` without the year; see [`Birthday`].
    pub birthday: Option<String>,
    /// A person's job title, such as "Head of Purchasing".
    #[validate(max_length(120), Text::Name)]
    pub job_title: Option<String>,
    /// The email addresses, the first the one to write to.
    #[validate(max_items(20))]
    #[serde(default)]
    pub emails: Vec<WrittenEmail>,
    /// The phone numbers, the first the one to call. A number without its country code belongs to the default
    /// country the application chose.
    #[validate(max_items(20))]
    #[serde(default)]
    pub phones: Vec<WrittenPhone>,
    /// The web addresses, such as `https://example.com`, the first the contact's website; see [`WebAddress`].
    #[validate(max_items(20))]
    #[serde(default)]
    pub urls: Vec<String>,
    /// The postal addresses; the first of a kind is the one used for it.
    #[validate(max_items(20))]
    #[serde(default)]
    pub addresses: Vec<WrittenAddress>,
    /// A note about the contact.
    #[validate(max_length(10_000), Text::Lines)]
    pub note: Option<String>,
}

impl WrittenContact {
    /// A contact of `kind` with nothing written yet, to fill in field by field.
    #[must_use]
    pub const fn new(kind: ContactKind) -> Self {
        Self {
            kind,
            given_name: None,
            family_name: None,
            name: None,
            birthday: None,
            job_title: None,
            emails: Vec::new(),
            phones: Vec::new(),
            urls: Vec::new(),
            addresses: Vec::new(),
            note: None,
        }
    }
}

/// An email address as someone writes it.
#[laravel::input]
#[derive(Clone)]
pub struct WrittenEmail {
    /// The address, such as `ada@example.com`.
    #[validate(required)]
    pub address: String,
    /// What it is for.
    pub kind: EmailKind,
}

/// A phone number as someone writes it.
#[laravel::input]
#[derive(Clone)]
pub struct WrittenPhone {
    /// The number, such as `040 123456` or `+49 40 123456`.
    #[validate(required)]
    pub number: String,
    /// What it is for.
    pub kind: PhoneKind,
}

/// A postal address as someone writes it.
#[laravel::input]
#[derive(Clone)]
pub struct WrittenAddress {
    /// What it is for.
    pub kind: AddressKind,
    /// A name for the address, such as "Warehouse North".
    #[validate(max_length(120), Text::Line)]
    pub label: Option<String>,
    /// Street and number.
    #[validate(required, max_length(200), Text::Line)]
    pub street: String,
    /// A line more, such as a floor or "c/o".
    #[validate(max_length(200), Text::Lines)]
    pub extended: Option<String>,
    /// The postal code, where the country has them.
    #[validate(max_length(16), Text::Line)]
    pub postal_code: Option<String>,
    /// The town or city.
    #[validate(required, max_length(120), Text::Line)]
    pub locality: String,
    /// The state, province or region, where the country writes one.
    #[validate(max_length(120), Text::Line)]
    pub region: Option<String>,
    /// The country as a code of ISO 3166-1, such as `DE`.
    #[validate(required)]
    pub country: String,
}

/// Shows the kind and how many entries each list holds, nothing that was written: it is personal data, and debug
/// output ends up in logs.
impl fmt::Debug for WrittenContact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WrittenContact")
            .field("kind", &self.kind)
            .field("emails", &self.emails.len())
            .field("phones", &self.phones.len())
            .field("urls", &self.urls.len())
            .field("addresses", &self.addresses.len())
            .finish_non_exhaustive()
    }
}

/// Shows only the kind: the address is personal data.
impl fmt::Debug for WrittenEmail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WrittenEmail")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Shows only the kind: the number is personal data.
impl fmt::Debug for WrittenPhone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WrittenPhone")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Shows only the kind: the address is personal data.
impl fmt::Debug for WrittenAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WrittenAddress")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// A written contact whose values are read into their types, with what the package derives from them.
pub(crate) struct Checked {
    pub(crate) kind: ContactKind,
    pub(crate) given_name: Option<String>,
    pub(crate) family_name: Option<String>,
    pub(crate) name: Option<String>,
    pub(crate) birthday: Option<Birthday>,
    pub(crate) job_title: Option<String>,
    pub(crate) note: Option<String>,
    pub(crate) emails: Vec<(EmailAddress, EmailKind)>,
    pub(crate) phones: Vec<(PhoneNumber, PhoneKind)>,
    pub(crate) urls: Vec<WebAddress>,
    pub(crate) addresses: Vec<CheckedAddress>,
    pub(crate) display_name: String,
    pub(crate) sort_key: String,
    pub(crate) search_text: String,
}

/// A written postal address with its country read.
pub(crate) struct CheckedAddress {
    pub(crate) kind: AddressKind,
    pub(crate) label: Option<String>,
    pub(crate) street: String,
    pub(crate) extended: Option<String>,
    pub(crate) postal_code: Option<String>,
    pub(crate) locality: String,
    pub(crate) region: Option<String>,
    pub(crate) country: CountryCode,
}

impl WrittenContact {
    /// Checks the contact and reads its values. What fails, it answers as the framework's validation does, with each
    /// message under its field.
    pub(crate) async fn checked(self, default_country: CountryCode) -> laravel::Result<Checked> {
        self.validate().await?;
        let mut errors = InvalidInput::new();

        let given_name = filled(self.given_name);
        let family_name = filled(self.family_name);
        let name = filled(self.name);
        let birthday = read_birthday(self.birthday, &mut errors);
        let job_title = filled(self.job_title);
        let emails = read_emails(self.emails, &mut errors);
        let phones = read_phones(self.phones, default_country, &mut errors);
        let urls = read_urls(self.urls, &mut errors);
        let addresses = read_addresses(self.addresses, &mut errors);

        match self.kind {
            ContactKind::Organization => {
                if name.is_none() {
                    errors.add("name", lang::get!(ORGANIZATION_NAME_REQUIRED));
                }
                if given_name.is_some() || family_name.is_some() {
                    errors.add("given_name", lang::get!(ORGANIZATION_WITHOUT_PERSON_NAMES));
                }
                if birthday.is_some() {
                    errors.add("birthday", lang::get!(ORGANIZATION_WITHOUT_PERSONAL_DETAILS));
                }
                if job_title.is_some() {
                    errors.add("job_title", lang::get!(ORGANIZATION_WITHOUT_PERSONAL_DETAILS));
                }
            }
            ContactKind::Person => {
                if name.is_some() {
                    errors.add("name", lang::get!(PERSON_WITHOUT_ORGANIZATION_NAME));
                }
                if given_name.is_none() && family_name.is_none() && emails.is_empty() {
                    errors.add("given_name", lang::get!(PERSON_NAME_REQUIRED));
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors.into());
        }

        Ok(Checked::new(
            Names {
                kind: self.kind,
                given_name,
                family_name,
                name,
            },
            About {
                birthday,
                job_title,
                note: filled(self.note),
            },
            Lists {
                emails,
                phones,
                urls,
                addresses,
            },
        ))
    }
}

/// A contact's kind and names, as they are stored.
pub(crate) struct Names {
    pub(crate) kind: ContactKind,
    pub(crate) given_name: Option<String>,
    pub(crate) family_name: Option<String>,
    pub(crate) name: Option<String>,
}

/// What a contact holds beyond its names and lists.
pub(crate) struct About {
    pub(crate) birthday: Option<Birthday>,
    pub(crate) job_title: Option<String>,
    pub(crate) note: Option<String>,
}

/// A contact's lists, each in the order the contact prefers.
pub(crate) struct Lists {
    pub(crate) emails: Vec<(EmailAddress, EmailKind)>,
    pub(crate) phones: Vec<(PhoneNumber, PhoneKind)>,
    pub(crate) urls: Vec<WebAddress>,
    pub(crate) addresses: Vec<CheckedAddress>,
}

impl Checked {
    /// A contact of values already read, with what the package derives from them: the name it is shown and sorted
    /// with, and the words a search looks in.
    pub(crate) fn new(names: Names, about: About, lists: Lists) -> Self {
        let Names {
            kind,
            given_name,
            family_name,
            name,
        } = names;
        let About {
            birthday,
            job_title,
            note,
        } = about;
        let Lists {
            emails,
            phones,
            urls,
            addresses,
        } = lists;
        let (display_name, sort_key) = match (kind, &name) {
            (ContactKind::Organization, Some(name)) => (name.clone(), fold(name)),
            _ => person_names(given_name.as_deref(), family_name.as_deref(), &emails),
        };
        let search_text = search_text([&given_name, &family_name, &name, &job_title], &emails, &phones);

        Self {
            kind,
            given_name,
            family_name,
            name,
            birthday,
            job_title,
            note,
            emails,
            phones,
            urls,
            addresses,
            display_name,
            sort_key: sort_key
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(SORT_KEY_LENGTH)
                .collect(),
            search_text,
        }
    }
}

/// The text without the spaces around it, or nothing when that leaves nothing.
fn filled(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

fn read_emails(written: Vec<WrittenEmail>, errors: &mut InvalidInput) -> Vec<(EmailAddress, EmailKind)> {
    let mut emails: Vec<(EmailAddress, EmailKind)> = Vec::new();
    for (index, email) in written.into_iter().enumerate() {
        let field = format!("emails.{index}.address");
        match EmailAddress::parse(&email.address) {
            Ok(address)
                if emails
                    .iter()
                    .any(|(listed, _)| listed.to_lowercase() == address.to_lowercase()) =>
            {
                errors.add(field, lang::get!(EMAIL_ADDRESS_LISTED_TWICE));
            }
            Ok(address) => emails.push((address, email.kind)),
            Err(error) => {
                errors.add(field, lang::get!(error.message()));
            }
        }
    }
    emails
}

/// The birthday written, read; none when empty. A birthday after today, before 1900 or with a year of fewer than four
/// digits is refused.
fn read_birthday(written: Option<String>, errors: &mut InvalidInput) -> Option<Birthday> {
    let written = filled(written)?;
    match Birthday::parse(&written) {
        Ok(birthday) if birthday.is_after(laravel::time::today()) => {
            errors.add("birthday", lang::get!(BIRTHDAY_IN_THE_FUTURE));
            None
        }
        Ok(birthday) if birthday.year().is_some_and(|year| year < Birthday::EARLIEST_YEAR) => {
            errors.add("birthday", lang::get!(BIRTHDAY_TOO_EARLY));
            None
        }
        Ok(birthday) => Some(birthday),
        Err(_) if has_a_short_year(&written) => {
            errors.add("birthday", lang::get!(BIRTHDAY_TOO_EARLY));
            None
        }
        Err(error) => {
            errors.add("birthday", lang::get!(error.message()));
            None
        }
    }
}

/// Whether `written` is a day of a year written with fewer than four digits, such as `85-04-12`: a year mistyped,
/// rather than no date.
fn has_a_short_year(written: &str) -> bool {
    written.split_once('-').is_some_and(|(year, day)| {
        (1..4).contains(&year.len())
            && year.bytes().all(|byte| byte.is_ascii_digit())
            && Birthday::parse(&format!("2000-{day}")).is_ok()
    })
}

fn read_urls(written: Vec<String>, errors: &mut InvalidInput) -> Vec<WebAddress> {
    let mut urls: Vec<WebAddress> = Vec::new();
    for (index, url) in written.into_iter().enumerate() {
        match WebAddress::parse(&url) {
            Ok(url) if urls.contains(&url) => {
                errors.add(format!("urls.{index}"), lang::get!(WEB_ADDRESS_LISTED_TWICE));
            }
            Ok(url) => urls.push(url),
            Err(error) => {
                errors.add(format!("urls.{index}"), lang::get!(error.message()));
            }
        }
    }
    urls
}

fn read_phones(
    written: Vec<WrittenPhone>,
    default_country: CountryCode,
    errors: &mut InvalidInput,
) -> Vec<(PhoneNumber, PhoneKind)> {
    let mut phones: Vec<(PhoneNumber, PhoneKind)> = Vec::new();
    for (index, phone) in written.into_iter().enumerate() {
        let field = format!("phones.{index}.number");
        match PhoneNumber::parse(&phone.number, default_country) {
            Ok(number) if phones.iter().any(|(listed, _)| *listed == number) => {
                errors.add(field, lang::get!(PHONE_NUMBER_LISTED_TWICE));
            }
            Ok(number) => phones.push((number, phone.kind)),
            Err(error) => {
                errors.add(field, lang::get!(error.message()));
            }
        }
    }
    phones
}

fn read_addresses(written: Vec<WrittenAddress>, errors: &mut InvalidInput) -> Vec<CheckedAddress> {
    let mut addresses = Vec::new();
    for (index, address) in written.into_iter().enumerate() {
        match CountryCode::parse(&address.country) {
            Ok(country) => addresses.push(CheckedAddress {
                kind: address.kind,
                label: filled(address.label),
                street: address.street.trim().to_owned(),
                extended: filled(address.extended),
                postal_code: filled(address.postal_code),
                locality: address.locality.trim().to_owned(),
                region: filled(address.region),
                country,
            }),
            Err(error) => {
                errors.add(format!("addresses.{index}.country"), lang::get!(error.message()));
            }
        }
    }
    addresses
}

/// A person's display name and sort key: given and family name, sorted by the family name; without either, the
/// first email address.
fn person_names(given: Option<&str>, family: Option<&str>, emails: &[(EmailAddress, EmailKind)]) -> (String, String) {
    match (given, family) {
        (None, None) => {
            let address = emails.first().map_or("", |(address, _)| address.as_str());
            (address.to_owned(), fold(address))
        }
        (given, family) => {
            let shown = [given, family].into_iter().flatten().collect::<Vec<_>>().join(" ");
            let sorted = [family, given].into_iter().flatten().collect::<Vec<_>>().join(" ");
            (shown, fold(&sorted))
        }
    }
}

/// The words a search looks in: the names, a person's job title and the email addresses folded, also with their umlauts
/// spelled out, and the phone numbers as their digits.
fn search_text(
    names: [&Option<String>; 4],
    emails: &[(EmailAddress, EmailKind)],
    phones: &[(PhoneNumber, PhoneKind)],
) -> String {
    let names = names.into_iter().flatten().map(String::as_str);
    let addresses = emails.iter().map(|(address, _)| address.as_str());
    let folded = names
        .chain(addresses)
        .flat_map(|text| [Some(fold(text)), fold_umlauts(text)])
        .flatten();
    let digits = phones
        .iter()
        .map(|(number, _)| number.e164().trim_start_matches('+').to_owned());
    folded.chain(digits).collect::<Vec<_>>().join(" ")
}
