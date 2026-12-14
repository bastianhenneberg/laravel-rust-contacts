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
}
