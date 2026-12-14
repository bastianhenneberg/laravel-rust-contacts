//! An application translates the package's errors by the names in `MESSAGES`: each error's message is there, under
//! the package's prefix.

use laravel_rust_contacts::{
    AFFILIATED_ORGANIZATION_REQUIRED, AFFILIATED_PERSON_REQUIRED, CONTACT_CHANGED, EMAIL_ADDRESS_LISTED_TWICE,
    EXPORT_TOO_LARGE, KIND_KEPT_WHILE_AFFILIATED, MERGED_WITH_ANOTHER_KIND, MERGED_WITH_ITSELF, MESSAGES,
    NAME_TURNED_AROUND, ORGANIZATION_NAME_REQUIRED, ORGANIZATION_WITHOUT_PERSON_NAMES, PEOPLE_EXPORTED,
    PERSON_NAME_REQUIRED, PERSON_WITHOUT_ORGANIZATION_NAME, PHONE_NUMBER_LISTED_TWICE, ParseError,
    TEXT_CONTROL_CHARACTER,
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
        (ParseError::ExportFormat, "contacts_export_format_unknown"),
    ] {
        assert!(MESSAGES.contains(&(name, error.message())), "{error:?}");
        assert_eq!(error.to_string(), error.message());
    }
    assert_eq!(MESSAGES.len(), 32);
}

#[test]
fn the_checks_of_a_change_have_their_messages_in_the_list() {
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
        (KIND_KEPT_WHILE_AFFILIATED, "contacts_kind_kept_while_affiliated"),
        (AFFILIATED_PERSON_REQUIRED, "contacts_affiliated_person_required"),
        (
            AFFILIATED_ORGANIZATION_REQUIRED,
            "contacts_affiliated_organization_required",
        ),
        (MERGED_WITH_ITSELF, "contacts_merged_with_itself"),
        (MERGED_WITH_ANOTHER_KIND, "contacts_merged_with_another_kind"),
        (EXPORT_TOO_LARGE, "contacts_export_too_large"),
        (TEXT_CONTROL_CHARACTER, "contacts_text_control_character"),
        (NAME_TURNED_AROUND, "contacts_name_turned_around"),
    ] {
        assert!(MESSAGES.contains(&(name, message)), "{name}");
    }
    // The limit the message names is the one the export holds to.
    assert!(EXPORT_TOO_LARGE.contains("10,000") && PEOPLE_EXPORTED == 10_000);
}
