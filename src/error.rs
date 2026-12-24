use std::fmt;

use crate::messages::{
    BIRTHDAY_INVALID, COUNTRY_CODE_UNKNOWN, EMAIL_ADDRESS_INVALID, EXPORT_FORMAT_UNKNOWN, KIND_UNKNOWN,
    PHONE_NUMBER_AMBIGUOUS, PHONE_NUMBER_INVALID, PHONE_NUMBER_WITHOUT_COUNTRY, WEB_ADDRESS_INVALID,
};

/// Why a text isn't one of the package's values. It displays as its message in English, the key of its translation.
///
/// ```
/// use laravel_rust_contacts::{EmailAddress, ParseError};
///
/// let error = EmailAddress::parse("taylor@").unwrap_err();
///
/// assert_eq!(error, ParseError::EmailAddress);
/// assert_eq!(error.to_string(), "Enter a valid email address.");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ParseError {
    /// Not a [`ContactKind`](crate::ContactKind).
    Kind,
    /// Not an [`EmailAddress`](crate::EmailAddress).
    EmailAddress,
    /// Not a [`PhoneNumber`](crate::PhoneNumber) in use.
    PhoneNumber,
    /// A phone number without its country code, where the default country can't stand in for it.
    PhoneNumberWithoutCountry,
    /// A phone number dialed with `00` that, from the default country, reads as two different numbers: one where
    /// the international prefix also takes a carrier's digit, as Thailand's `00[1-9]` does, and one where `00`
    /// stands for `+`.
    PhoneNumberAmbiguous,
    /// Not a [`CountryCode`](crate::CountryCode).
    CountryCode,
    /// Not an [`ExportFormat`](crate::ExportFormat).
    ExportFormat,
    /// Not a [`Birthday`](crate::Birthday).
    Birthday,
    /// Not a [`WebAddress`](crate::WebAddress).
    WebAddress,
}

impl ParseError {
    /// The error's message: an English sentence, the key of its translation, which the package's answers give in the
    /// current language.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Kind => KIND_UNKNOWN,
            Self::EmailAddress => EMAIL_ADDRESS_INVALID,
            Self::PhoneNumber => PHONE_NUMBER_INVALID,
            Self::PhoneNumberWithoutCountry => PHONE_NUMBER_WITHOUT_COUNTRY,
            Self::PhoneNumberAmbiguous => PHONE_NUMBER_AMBIGUOUS,
            Self::CountryCode => COUNTRY_CODE_UNKNOWN,
            Self::ExportFormat => EXPORT_FORMAT_UNKNOWN,
            Self::Birthday => BIRTHDAY_INVALID,
            Self::WebAddress => WEB_ADDRESS_INVALID,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for ParseError {}
