//! An application translates the package's errors by the names in `MESSAGES`: each error's message is there, under
//! the package's prefix.

use laravel_rust_contacts::{
    CONTACT_CHANGED, EMAIL_ADDRESS_LISTED_TWICE, MESSAGES, ORGANIZATION_NAME_REQUIRED,
    ORGANIZATION_WITHOUT_PERSON_NAMES, PERSON_NAME_REQUIRED, PERSON_WITHOUT_ORGANIZATION_NAME,
    PHONE_NUMBER_LISTED_TWICE, ParseError,
};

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
    assert_eq!(MESSAGES.len(), 13);
}

#[test]
fn the_checks_of_a_written_contact_have_their_messages_in_the_list() {
    for (message, name) in [
        (PERSON_NAME_REQUIRED, "contacts_person_name_required"),
        (
            PERSON_WITHOUT_ORGANIZATION_NAME,
            "contacts_person_without_organization_name",
        ),
        (ORGANIZATION_NAME_REQUIRED, "contacts_organization_name_required"),
        (
            ORGANIZATION_WITHOUT_PERSON_NAMES,
            "contacts_organization_without_person_names",
        ),
        (EMAIL_ADDRESS_LISTED_TWICE, "contacts_email_address_listed_twice"),
        (PHONE_NUMBER_LISTED_TWICE, "contacts_phone_number_listed_twice"),
        (CONTACT_CHANGED, "contacts_contact_changed"),
    ] {
        assert!(MESSAGES.contains(&(name, message)), "{name}");
    }
}
