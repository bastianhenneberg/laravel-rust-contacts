# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows [Semantic Versioning](https://semver.org).

## 0.1.1 – 2026-12-14

### Fixed

- An MCP tool that changes a contact locks the contacts it names before it asks the application who may do it. It
  asked first, in the transaction the MCP server opens around a tool, and an application that reads the rights from
  its database fixed with that read what the transaction sees. On MariaDB, the second of two changes of one contact at
  the same time failed with "record has changed since last read" instead of hearing that the contact changed; on
  MySQL, two people placed at one organization at the same time got the same position. The routes weren't affected.
- The tests of changes at the same time run in every CI run, on each database on a database of their own, through the
  MCP tools and the routes, with accounts that read their rights from the database. MariaDB runs as MariaDB there.

## 0.1.0 – 2026-12-14

First release.

### Added

- The values of a contact as types, each made only by parsing: `ContactKind` (a person or an organization, stored as
  vCard's `KIND`), `EmailAddress` (as the framework's `email` rule accepts it, with its domain in one form),
  `PhoneNumber` (E.164 and international form, from libphonenumber's metadata; in JSON its `tel:` URI in E.164 form,
  such as `tel:+16502530000;ext=12`, which stays the same when the metadata groups a number otherwise) and `CountryCode`
  (ISO 3166-1 alpha-2).
- `ParseError` and `MESSAGES`: the errors of those values under their names, for an application's translations.
- The tables of a contact and its lists, added by `ContactsServiceProvider`: `contacts`, `contact_emails`,
  `contact_phones` and `contact_addresses`, with checks in the database for what each column may hold, and on
  PostgreSQL a trigram index for searching.
- `create`, `update` and `delete`, each in one transaction that locks the contact before it reads, checks and writes:
  `update` and `delete` name the contact as it was seen, with `Contact::seen`, and a change made on an older version
  is refused with `Stale` (`409`), input that doesn't pass with each message under
  its field (`422`). `create` names other contacts with the same email address or phone number as possible
  duplicates. `ContactCreated`, `ContactUpdated` and `ContactDeleted` tell the application; a listener of
  `DeletingContact` refuses a deletion before anything is deleted, such as with `DeletionRefused`.
- `find`, `find_many`, `with_email` and `search`: contacts with their lists in one query per table, and a search that
  ignores case and accents, finds `Müller` by `mueller`, a phone number however it was written, and pages in a fixed
  order.
- `PersonalText` for a contact's names, note and postal address lines: it reads as a `str`, and its debug output, as
  that of the email addresses, phone numbers and a `WrittenContact`, shows nothing personal.
- People at organizations: `affiliate` places a person at an organization with a `WrittenAffiliation`, a function and
  a place among its people, or changes it; `unaffiliate` removes it; `AffiliationChanged` tells the application. A
  contact's `organizations` and first 50 `people` are read with it, with how many people there are, and
  `people_at` reads them all a page at a time; a contact with either keeps its kind.
- `merge`, which merges one contact into another at the versions seen (`Seen`, from `Contact::seen`), locking both,
  the lower key first: names filled in, notes joined, lists united without duplicates, places and people moved.
  `MergingContacts` lets the application point its rows to the contact that stays, or refuse with `MergeRefused`
  (`409`), before anything is written; `ContactsMerged` tells it afterwards. The table `contact_merges` keeps the keys
  of merged contacts: `find`, `find_many` and the new `resolve` follow them.
- A text a contact is written with holds no control character, a note and an address's extra line no other than line
  breaks and tabs, and a name no bidi embedding, override or isolate: `422` with `contacts_text_control_character` or
  `contacts_name_turned_around` under the field, also through MCP.
- `export`: everything the address book holds about a contact as one file, for a request for access (GDPR Art. 15) or
  for taking the data elsewhere (Art. 20), as vCard 4.0 (RFC 6350) or JSContact (RFC 9553), mapped as RFC 9555
  converts one into the other: names, channels with kind and order, postal addresses, note, organizations with the
  function there or an organization's people (at most `PEOPLE_EXPORTED`), and the UIDs of the contacts merged into it.
  `ContactsUser::export_sections` adds what the application holds, `ContactExported` tells it who exported in which
  format before the file leaves. The ability `ContactAbility::Export`, the route `GET /contacts/{contact}/export`
  (`Cache-Control: no-store`, a file name without personal data), the MCP tool `contacts_export`, the command
  `contacts:export` and, with `ui`, the button "Export" on a contact's page.
- `Search::condition`: a search as a condition on the table `contacts`, which finds exactly what the search finds,
  folded and escaped alike, for an application's own records by their contact, such as
  `Customer::contact.exists_where(search("müller").condition().await?)`.
- `contact_url::<U>(id)`: the address of a contact's page, for a link from an application's own record.
- `routes::<User>`: the address book as JSON under `/contacts`, to list and search, show, add, change, delete and merge
  contacts and to place people at organizations, 25 to a page in a fixed order; the list finds by `search` and gives
  each contact as a list shows it, with its first email address and phone number and its organizations by name. Each
  route asks the application's `ContactsUser` whether the user `may` `View`, and a route that changes something whether
  they may do its own `ContactAbility` as well, before it reads the contact or the input (`403`), then answers `404` for
  a contact that isn't there and only then `422`; a change on an older version answers `409` with the contact as it is
  now, a refusal of the application `409` with its reason. A body may be at most 256 KiB.
- `ContactsUser::links`, what the application shows beside each contact, asked once for a page, and
  `ContactsUser::translate` for the package's messages in the user's language.
- The feature flag `contacts` (`address_book`) switches the routes off and on, also with `contacts:disable` and
  `contacts:enable`; `contacts:delete` and `contacts:merge` name the contacts and ask before they write, or not with
  `--force`, and the application's listeners may refuse them as on the routes.
- With the feature `mcp`, `mcp::tools` gives the address book's tools for MCP clients on laravel-rust-mcp-access, one
  for each route (`contacts_list`, `contacts_show`, `contacts_create`, `contacts_update`, `contacts_delete`,
  `contacts_merge`, `contacts_export`, `contacts_people`, `contacts_affiliate`, `contacts_unaffiliate`), asking the
  person behind the token, through `mcp::ContactsHolder`, what the routes ask, in the same order: the abilities before
  the arguments, the contact before the rest of them. A change on an older version or a refusal of the application
  answers as input that doesn't pass, under `version` or `from_version`, `id` or `from`. Their descriptions are in
  `MESSAGES`. `contacts_list` finds by `search` and gives each contact as the list shows it. Two changes at the same
  time wait for each other as on the routes; `scripts/concurrency.sh` checks it on PostgreSQL, MySQL, MariaDB and
  SQLite.
- The `ui` feature: the address book's pages, rendered with Inertia from the same routes, which still answer JSON to a
  client that asks for it. The list with its search and a filter by kind, a contact with the names of its
  organizations or people and its possible duplicates, the forms to add and to change a contact, and the merge, which
  shows both contacts and what they become before anything is merged; `GET /contacts/create`,
  `GET /contacts/{contact}/edit` and `GET /contacts/{contact}/merges/create` show the forms. A change in the browser
  leads to the page it concerns with a toast, comes back to its form with the conflict when it was made on an older
  version, and stays with the reason when the application refuses it. `laravel contacts:ui` writes the pages into the
  application and `assert_ui_current` checks them; their wording comes in German and English, their props as types for
  `laravel wayfinder:generate`. `menu::<User>()` gives the entry for the application's navigation.
- The `typescript` feature: `ts_rs::TS` for the types the pages show, `PersonalText` among them.
