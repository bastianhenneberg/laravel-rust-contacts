//! How the value types are stored: as the text they stand for, read back through their own parsing, so a row that
//! someone changed by hand into something the type refuses fails to load instead of passing as valid.

use laravel::db::{Decode, Nullable, Row, Value};

use crate::{Birthday, CountryCode, EmailAddress, ParseError, PersonalText, PhoneNumber, WebAddress};

/// A value bound as text.
fn text(value: &str) -> Value<'_> {
    Value::Text(Some(value.into()))
}

/// The error for a stored value its type refuses. It doesn't name the value: it is personal data.
fn unreadable(column: &str, error: ParseError) -> laravel::Error {
    laravel::Error::msg(format!("a stored {column} no longer reads: {error}"))
}

impl Decode for EmailAddress {
    fn decode(row: &Row, index: usize) -> laravel::Result<Self> {
        Self::parse(&String::decode(row, index)?).map_err(|error| unreadable("email address", error))
    }
}

impl<'a> From<&'a EmailAddress> for Value<'a> {
    fn from(address: &'a EmailAddress) -> Self {
        text(address.as_str())
    }
}

impl From<EmailAddress> for Value<'static> {
    fn from(address: EmailAddress) -> Self {
        text(address.as_str()).into_owned()
    }
}

impl Nullable for EmailAddress {
    fn null() -> Value<'static> {
        String::null()
    }
}

/// A phone number is stored as its `tel:` URI, which keeps the extension.
impl Decode for PhoneNumber {
    fn decode(row: &Row, index: usize) -> laravel::Result<Self> {
        Self::parse_international(&String::decode(row, index)?).map_err(|error| unreadable("phone number", error))
    }
}

impl<'a> From<&'a PhoneNumber> for Value<'a> {
    fn from(number: &'a PhoneNumber) -> Self {
        text(number.uri())
    }
}

impl From<PhoneNumber> for Value<'static> {
    fn from(number: PhoneNumber) -> Self {
        text(number.uri()).into_owned()
    }
}

impl Nullable for PhoneNumber {
    fn null() -> Value<'static> {
        String::null()
    }
}

impl Decode for CountryCode {
    fn decode(row: &Row, index: usize) -> laravel::Result<Self> {
        Self::parse(&String::decode(row, index)?).map_err(|error| unreadable("country code", error))
    }
}

impl From<CountryCode> for Value<'static> {
    fn from(country: CountryCode) -> Self {
        text(country.as_str())
    }
}

impl<'a> From<&'a CountryCode> for Value<'a> {
    fn from(country: &'a CountryCode) -> Self {
        text(country.as_str())
    }
}

impl Nullable for CountryCode {
    fn null() -> Value<'static> {
        String::null()
    }
}

/// A birthday is stored in the extended form of ISO 8601, `1985-04-12` or `--04-12`, which the table's check knows.
impl Decode for Birthday {
    fn decode(row: &Row, index: usize) -> laravel::Result<Self> {
        Self::parse(&String::decode(row, index)?).map_err(|error| unreadable("birthday", error))
    }
}

impl From<Birthday> for Value<'static> {
    fn from(birthday: Birthday) -> Self {
        Value::Text(Some(birthday.to_string().into()))
    }
}

impl<'a> From<&'a Birthday> for Value<'a> {
    fn from(birthday: &'a Birthday) -> Self {
        Value::Text(Some(birthday.to_string().into()))
    }
}

impl Nullable for Birthday {
    fn null() -> Value<'static> {
        String::null()
    }
}

impl Decode for WebAddress {
    fn decode(row: &Row, index: usize) -> laravel::Result<Self> {
        Self::parse(&String::decode(row, index)?).map_err(|error| unreadable("web address", error))
    }
}

impl<'a> From<&'a WebAddress> for Value<'a> {
    fn from(address: &'a WebAddress) -> Self {
        text(address.as_str())
    }
}

impl From<WebAddress> for Value<'static> {
    fn from(address: WebAddress) -> Self {
        text(address.as_str()).into_owned()
    }
}

impl Nullable for WebAddress {
    fn null() -> Value<'static> {
        String::null()
    }
}

impl Decode for PersonalText {
    fn decode(row: &Row, index: usize) -> laravel::Result<Self> {
        String::decode(row, index).map(Self::from)
    }
}

impl<'a> From<&'a PersonalText> for Value<'a> {
    fn from(text_about: &'a PersonalText) -> Self {
        text(text_about.as_str())
    }
}

impl From<PersonalText> for Value<'static> {
    fn from(text_about: PersonalText) -> Self {
        Value::Text(Some(text_about.into_string().into()))
    }
}

impl Nullable for PersonalText {
    fn null() -> Value<'static> {
        String::null()
    }
}
