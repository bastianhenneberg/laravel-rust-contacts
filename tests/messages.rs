//! An application translates the package's errors by the names in `MESSAGES`: each error's message is there, under
//! the package's prefix.

use laravel_rust_contacts::{MESSAGES, ParseError};

#[test]
fn every_error_has_its_message_in_the_list() {
    for (error, name) in [
        (ParseError::Kind, "contacts_kind_unknown"),
        (ParseError::EmailAddress, "contacts_email_address_invalid"),
        (ParseError::PhoneNumber, "contacts_phone_number_invalid"),
        (
            ParseError::PhoneNumberWithoutCountry,
            "contacts_phone_number_without_country",
        ),
        (ParseError::PhoneNumberAmbiguous, "contacts_phone_number_ambiguous"),
        (ParseError::CountryCode, "contacts_country_code_unknown"),
    ] {
        assert!(MESSAGES.contains(&(name, error.message())), "{error:?}");
        assert_eq!(error.to_string(), error.message());
    }
    assert_eq!(MESSAGES.len(), 6);
}
