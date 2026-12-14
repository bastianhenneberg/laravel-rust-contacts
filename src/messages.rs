//! The messages of the package's own errors, as English sentences.

laravel_rust_support::messages! {
    prefix = "contacts_";

    /// The error for a contact's kind that is neither a person nor an organization.
    KIND_UNKNOWN = "Choose a person or an organization.";
    /// The error for text that isn't an email address.
    EMAIL_ADDRESS_INVALID = "Enter a valid email address.";
    /// The error for text that isn't a phone number in use, in its own country or in the default one.
    PHONE_NUMBER_INVALID = "Enter a valid phone number.";
    /// The error for a phone number without its country code when the default country has no numbering plan, such as
    /// Antarctica.
    PHONE_NUMBER_WITHOUT_COUNTRY = "Enter the phone number with its country code, such as +49.";
    /// The error for a phone number dialed with `00` that, from the default country, could be two different numbers.
    PHONE_NUMBER_AMBIGUOUS = "This phone number could be two different numbers. \
        Enter it with + and its country code, such as +49.";
    /// The error for text that isn't a country code of ISO 3166-1.
    COUNTRY_CODE_UNKNOWN = "Enter a two-letter country code of ISO 3166-1, such as DE.";
    /// The error under `given_name` for a person with neither a given nor a family name nor an email address.
    PERSON_NAME_REQUIRED = "Enter a given name, a family name or an email address.";
    /// The error under `name` for a person written with an organization's name.
    PERSON_WITHOUT_ORGANIZATION_NAME = "A person has a given and a family name, not an organization's name.";
    /// The error under `name` for an organization without its name.
    ORGANIZATION_NAME_REQUIRED = "Enter the organization's name.";
    /// The error under `given_name` for an organization written with a person's given or family name.
    ORGANIZATION_WITHOUT_PERSON_NAMES = "An organization has one name, not a given and a family name.";
    /// The error for an email address that a contact lists twice, in any case.
    EMAIL_ADDRESS_LISTED_TWICE = "This email address is listed twice.";
    /// The error for a phone number that a contact lists twice, in any way of writing it.
    PHONE_NUMBER_LISTED_TWICE = "This phone number is listed twice.";
    /// The error under `kind` for a change of the kind of a contact that has people or organizations.
    KIND_KEPT_WHILE_AFFILIATED = "A contact with people or organizations keeps its kind. Remove them first.";
    /// The error under `person` for a place at an organization given to a contact that isn't a person.
    AFFILIATED_PERSON_REQUIRED = "Choose a person.";
    /// The error under `organization` for a place at a contact that isn't an organization.
    AFFILIATED_ORGANIZATION_REQUIRED = "Choose an organization.";
    /// The error under `from` for a contact merged with itself.
    MERGED_WITH_ITSELF = "Choose another contact to merge with.";
    /// The error under `from` for a person merged with an organization, or an organization with a person.
    MERGED_WITH_ANOTHER_KIND = "Only two people or two organizations can be merged.";
    /// The answer to a change of a contact that someone else changed since it was read.
    CONTACT_CHANGED = "Someone else has changed this contact in the meantime. Reload it to see their change.";
}
