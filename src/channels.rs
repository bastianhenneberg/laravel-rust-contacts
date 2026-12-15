//! A contact's email addresses, phone numbers, web addresses and postal addresses, each list in the order the contact
//! prefers.

use laravel::Enum;
use laravel::model::model;
use serde::{Deserialize, Serialize};

use crate::{ContactId, CountryCode, EmailAddress, PersonalText, PhoneNumber, WebAddress};

/// What an email address is for, as vCard's `TYPE` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsEmailKind"))]
#[non_exhaustive]
pub enum EmailKind {
    /// At work.
    Work,
    /// At home.
    Home,
    /// Anything else.
    Other,
}

/// What a phone number is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsPhoneKind"))]
#[non_exhaustive]
pub enum PhoneKind {
    /// At work.
    Work,
    /// A mobile phone.
    Mobile,
    /// At home.
    Home,
    /// A fax machine.
    Fax,
    /// Anything else.
    Other,
}

/// What a postal address is for. The first address of a kind is the one used for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsAddressKind"))]
#[non_exhaustive]
pub enum AddressKind {
    /// Where the contact lives or has its seat.
    Main,
    /// Where invoices go.
    Billing,
    /// Where goods go.
    Delivery,
    /// Anything else.
    Other,
}

/// One of a contact's email addresses.
#[model(table = "contact_emails")]
#[derive(PartialEq)]
#[non_exhaustive]
pub struct ContactEmail {
    /// The row's key, which changes with every [`update`](crate::update) of the contact, as the entries are written
    /// anew: point at the contact, not at an entry.
    pub id: i64,
    /// The contact it belongs to.
    pub contact_id: ContactId,
    /// The address.
    pub address: EmailAddress,
    /// The address in lowercase, as addresses are compared.
    #[serde(skip)]
    pub address_lower: PersonalText,
    /// What the address is for.
    pub kind: EmailKind,
    /// Where it stands in the contact's list, from 0: the first is the one to write to.
    pub position: i16,
}

/// One of a contact's phone numbers.
#[model(table = "contact_phones")]
#[derive(PartialEq)]
#[non_exhaustive]
pub struct ContactPhone {
    /// The row's key, which changes with every [`update`](crate::update) of the contact, as the entries are written
    /// anew: point at the contact, not at an entry.
    pub id: i64,
    /// The contact it belongs to.
    pub contact_id: ContactId,
    /// The number.
    pub number: PhoneNumber,
    /// The number in E.164 form, without its extension, as numbers are compared.
    #[serde(skip)]
    pub e164: PersonalText,
    /// What the number is for.
    pub kind: PhoneKind,
    /// Where it stands in the contact's list, from 0: the first is the one to call.
    pub position: i16,
}

/// One of a contact's web addresses.
#[model(table = "contact_urls")]
#[derive(PartialEq)]
#[non_exhaustive]
pub struct ContactUrl {
    /// The row's key, which changes with every [`update`](crate::update) of the contact, as the entries are written
    /// anew: point at the contact, not at an entry.
    pub id: i64,
    /// The contact it belongs to.
    pub contact_id: ContactId,
    /// The address.
    pub url: WebAddress,
    /// Where it stands in the contact's list, from 0: the first is the contact's website.
    pub position: i16,
}

/// One of a contact's postal addresses.
#[model(table = "contact_addresses")]
#[derive(PartialEq)]
#[non_exhaustive]
pub struct ContactAddress {
    /// The row's key, which changes with every [`update`](crate::update) of the contact, as the entries are written
    /// anew: point at the contact, not at an entry.
    pub id: i64,
    /// The contact it belongs to.
    pub contact_id: ContactId,
    /// What the address is for.
    pub kind: AddressKind,
    /// A name for the address, such as "Warehouse North".
    pub label: Option<PersonalText>,
    /// Street and number.
    pub street: PersonalText,
    /// A line more, such as a floor or "c/o".
    pub extended: Option<PersonalText>,
    /// The postal code, where the country has them.
    pub postal_code: Option<PersonalText>,
    /// The town or city.
    pub locality: PersonalText,
    /// The state, province or region, where the country writes one.
    pub region: Option<PersonalText>,
    /// The country.
    pub country: CountryCode,
    /// Where it stands in the contact's list, from 0.
    pub position: i16,
}
