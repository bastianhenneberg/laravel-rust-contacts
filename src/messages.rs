//! The messages of the package's own errors, as English sentences.
//!
//! The English text is the key of its translation in `lang`, which the framework looks up with `lang::get!`.

/// The error for a contact's kind that is neither a person nor an organization.
pub const KIND_UNKNOWN: &str = "Choose a person or an organization.";
/// The error for text that isn't an email address.
pub const EMAIL_ADDRESS_INVALID: &str = "Enter a valid email address.";
/// The error for text that isn't a phone number in use, in its own country or in the default one.
pub const PHONE_NUMBER_INVALID: &str = "Enter a valid phone number.";
/// The error for a phone number without its country code when the default country has no numbering plan, such as
/// Antarctica.
pub const PHONE_NUMBER_WITHOUT_COUNTRY: &str = "Enter the phone number with its country code, such as +49.";
/// The error for a phone number dialed with `00` that, from the default country, could be two different numbers.
pub const PHONE_NUMBER_AMBIGUOUS: &str = "This phone number could be two different numbers. \
    Enter it with + and its country code, such as +49.";
/// The error for text that isn't a birthday, or a day no calendar has.
pub const BIRTHDAY_INVALID: &str = "Enter a birthday that exists, as year-month-day, such as 1985-04-12, or without the year, such \
    as --04-12.";
/// The error under `birthday` for a birthday after today.
pub const BIRTHDAY_IN_THE_FUTURE: &str = "A birthday can't be in the future.";
/// The error under `birthday` for a year before [`Birthday::EARLIEST_YEAR`](crate::Birthday::EARLIEST_YEAR), such
/// as 0085 for 1985, or of fewer than four digits, such as 85.
pub const BIRTHDAY_TOO_EARLY: &str = "Enter the year with four digits, from 1900 on, such as 1985.";
/// The error for text that isn't a web address a browser opens as a page.
pub const WEB_ADDRESS_INVALID: &str =
    "Enter a web address starting with https:// or http://, without a user name or password.";
/// The error for a web address that a contact lists twice, in any way of writing it.
pub const WEB_ADDRESS_LISTED_TWICE: &str = "This web address is listed twice.";
/// The error for text that isn't a country code of ISO 3166-1.
pub const COUNTRY_CODE_UNKNOWN: &str = "Enter a two-letter country code of ISO 3166-1, such as DE.";
/// The error for a text with a control character, such as NUL or an escape: a line break or a tab only in a note
/// and an address's extra line.
pub const TEXT_CONTROL_CHARACTER: &str = "Remove the control character from this text.";
/// The error for a name with a character that turns the text around, such as a right-to-left override: it would
/// show as another name.
pub const NAME_TURNED_AROUND: &str = "Remove the character that turns this name around.";
/// The error for a name or a job title with a character that can't be seen, such as a zero width space, or made
/// only of such characters: it would look like another name, or like none.
pub const NAME_INVISIBLE_CHARACTER: &str = "Remove the invisible character from this name.";
/// The error under `format` for an export in a format that is neither vCard nor JSContact.
pub const EXPORT_FORMAT_UNKNOWN: &str = "Choose vCard (`vcard`) or JSContact (`jscontact`).";
/// The error under `id` for an export of an organization with more people than
/// [`PEOPLE_EXPORTED`](crate::PEOPLE_EXPORTED).
pub const EXPORT_TOO_LARGE: &str = "This organization has more than 10,000 people, more than one export holds. Export its people \
    one by one.";
/// The error under `given_name` for a person with neither a given nor a family name nor an email address.
pub const PERSON_NAME_REQUIRED: &str = "Enter a given name, a family name or an email address.";
/// The error under `name` for a person written with an organization's name.
pub const PERSON_WITHOUT_ORGANIZATION_NAME: &str =
    "A person has a given and a family name, not an organization's name.";
/// The error under `name` for an organization without its name.
pub const ORGANIZATION_NAME_REQUIRED: &str = "Enter the organization's name.";
/// The error under `given_name` for an organization written with a person's given or family name.
pub const ORGANIZATION_WITHOUT_PERSON_NAMES: &str = "An organization has one name, not a given and a family name.";
/// The error under `birthday` or `job_title` for an organization written with either.
pub const ORGANIZATION_WITHOUT_PERSONAL_DETAILS: &str = "Only a person has a birthday and a job title.";
/// The error for an email address that a contact lists twice, in any case.
pub const EMAIL_ADDRESS_LISTED_TWICE: &str = "This email address is listed twice.";
/// The error for a phone number that a contact lists twice, in any way of writing it.
pub const PHONE_NUMBER_LISTED_TWICE: &str = "This phone number is listed twice.";
/// The error under `kind` for a change of the kind of a contact that has people or organizations.
pub const KIND_KEPT_WHILE_AFFILIATED: &str =
    "A contact with people or organizations keeps its kind. Remove them first.";
/// The error under `person` for a place at an organization given to a contact that isn't a person.
pub const AFFILIATED_PERSON_REQUIRED: &str = "Choose a person.";
/// The error under `organization` for a place at a contact that isn't an organization.
pub const AFFILIATED_ORGANIZATION_REQUIRED: &str = "Choose an organization.";
/// The error under `address` for an address to block or to unblock that the contact doesn't list.
pub const EMAIL_ADDRESS_NOT_LISTED: &str = "The contact doesn't list this email address.";
/// The error under `address` for an address to block that is blocked already.
pub const EMAIL_ADDRESS_BLOCKED_ALREADY: &str = "No mail goes to this email address already.";
/// The error under `address` for an address to unblock that isn't blocked.
pub const EMAIL_ADDRESS_NOT_BLOCKED: &str = "Mail goes to this email address already.";
/// The error under `from` for a contact merged with itself.
pub const MERGED_WITH_ITSELF: &str = "Choose another contact to merge with.";
/// The error under `from` for a person merged with an organization, or an organization with a person.
pub const MERGED_WITH_ANOTHER_KIND: &str = "Only two people or two organizations can be merged.";
/// The answer to a change of a contact that someone else changed since it was read.
pub const CONTACT_CHANGED: &str =
    "Someone else has changed this contact in the meantime. Reload it to see their change.";
/// What the MCP tool `contacts_list` does; `:per_page` stands for [`PER_PAGE`](crate::PER_PAGE).
#[cfg(feature = "mcp")]
pub const LIST_TOOL: &str = "Lists contacts, :per_page to a page in the order of their names: with `search`, those with each of \
    its words in a name, an email address or a phone number; with `kind`, only people (`individual`) or only \
    organizations (`org`).";
/// What the MCP tool `contacts_show` does.
#[cfg(feature = "mcp")]
pub const SHOW_TOOL: &str = "Shows a contact with its email addresses, phone numbers, web addresses, postal addresses, a person's \
    birthday and job title, organizations or people, links, the addresses no mail goes to (`email_blocks`) and \
    `version`. The key of a merged contact shows the \
    contact it went into.";
/// What the MCP tool `contacts_create` does.
#[cfg(feature = "mcp")]
pub const CREATE_TOOL: &str = "Adds a person or an organization with its email addresses, phone numbers, web addresses and postal \
    addresses, a person with a birthday and a job title, and names the contacts that may be the same one.";
/// What the MCP tool `contacts_update` does.
#[cfg(feature = "mcp")]
pub const UPDATE_TOOL: &str = "Changes a contact into what the arguments hold, made on the `version` it was read at: what they \
    leave out or leave empty, the contact no longer has.";
/// What the MCP tool `contacts_delete` does.
#[cfg(feature = "mcp")]
pub const DELETE_TOOL: &str = "Deletes a contact, made on the `version` it was read at.";
/// What the MCP tool `contacts_merge` does.
#[cfg(feature = "mcp")]
pub const MERGE_TOOL: &str = "Merges the contact `from` into the contact `id`, each at the version it was read at: nothing either \
    holds is lost, and `from` is gone afterwards.";
/// What the MCP tool `contacts_people` does; `:per_page` stands for [`PER_PAGE`](crate::PER_PAGE).
#[cfg(feature = "mcp")]
pub const PEOPLE_TOOL: &str = "Lists an organization's people, :per_page to a page, in its order.";
/// What the MCP tool `contacts_affiliate` does.
#[cfg(feature = "mcp")]
pub const AFFILIATE_TOOL: &str = "Places the person `person` at the organization `id`, with a function and a place among its \
    people, or changes their place there.";
/// What the MCP tool `contacts_export` does.
#[cfg(feature = "mcp")]
pub const EXPORT_TOOL: &str = "Exports a contact with everything the address book holds about it, for a request for access or to \
    take it elsewhere: as vCard 4.0 (`vcard`, the default) or as JSContact (`jscontact`). The export is noted.";
/// What the MCP tool `contacts_block_email` does.
#[cfg(feature = "mcp")]
pub const BLOCK_EMAIL_TOOL: &str = "Blocks mail to the email address `address` of the contact `id` for a `reason`: no mail goes to \
    it any more, for every contact that lists it.";
/// What the MCP tool `contacts_unblock_email` does.
#[cfg(feature = "mcp")]
pub const UNBLOCK_EMAIL_TOOL: &str =
    "Lifts the block of the email address `address` of the contact `id`: mail goes to it again.";
/// What the MCP tool `contacts_unaffiliate` does.
#[cfg(feature = "mcp")]
pub const UNAFFILIATE_TOOL: &str = "Removes the person `person` from the organization `id`.";
