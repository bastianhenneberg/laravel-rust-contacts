//! How the value types are stored: as the text they stand for, read back through their own parsing, so a row that
//! someone changed by hand into something the type refuses fails to load instead of passing as valid.

use laravel::db::{Decode, Nullable, Row, Value};

use crate::{CountryCode, EmailAddress, ParseError, PhoneNumber};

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
