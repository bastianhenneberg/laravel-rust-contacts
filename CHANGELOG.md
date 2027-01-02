# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows [Semantic Versioning](https://semver.org).

## Unreleased

The crate's code is that of 0.10.1; there is nothing to do when upgrading.

### Changed

- CI lints the library and its tests with every combination of the features (`scripts/check-features.sh`), so a
  break that only some of them show comes out at once.

## 0.10.1 – 2026-12-31

The crate's code is that of 0.10.0; there is nothing to do when upgrading.

### Changed

- A test holds that a change whose listener fails in its transaction, such as an audit log that can't write its entry,
  leaves the contact and its entries as they were. Until now only the deletion had one.
- The checks of the pages run with vite-plus 1.12.0, which closes five vulnerabilities `npm audit` reported in the
  development tools. An application never gets them from this crate.

## 0.10.0 – 2026-12-28

The address book runs on laravel-rust 0.7.

### Upgrading

This release requires laravel-rust 0.7. Upgrade the application to it first, as its `docs/upgrade.md` describes for
0.6 and 0.7, and raise this dependency to `0.10` in the same step, with laravel-rust-support 0.3,
laravel-rust-mcp-access 0.16 and laravel-rust-wayfinder 0.6: an application on laravel-rust 0.7 can't use a crate
built for 0.5, and `MenuItem` is one type only where every package uses the same laravel-rust-support. With `ui`, run
`laravel contacts:ui`, then `laravel wayfinder:generate`, as after every update.

- No table and no route parameter of this crate has another name: every model names its table, and the framework's
  new rules for plurals and singulars (its 0.6) give `contacts` for `contact_id` as before. There is no migration.
- The address book's code and the README's examples stay the same.

### Changed

- **Breaking:** built on laravel-rust 0.7, laravel-rust-support 0.3 (whose `MenuItem` this crate re-exports),
  laravel-rust-mcp-access 0.16 and, with `ui`, laravel-rust-wayfinder 0.6.

## 0.9.0 – 2026-12-26

The tools run on laravel-rust-mcp-access 0.15, whose areas are abilities with an English label made by `text!`.

### Upgrading

Raise laravel-rust-mcp-access to 0.15 together with laravel-rust-api-tokens 0.10, as their upgrade notes describe. The
address book's code stays the same. The README's example of `ContactsUser` with laravel-rust-permissions is written for
its 0.13: each permission is `Permission::new("contacts.view", text!("View contacts"))`, where it was
`permission!("contacts.view")`, and the group's label is `text!("Contacts")`. Translate each label in your
`lang/<locale>.json` with its English text as the key.

### Changed

- Built on laravel-rust-mcp-access 0.15 and laravel-rust-support 0.2.1.

### Documentation

- `ContactsHolder` says that an agent at an MCP entrance calls without a token, and what that means for a super
  admin's powers.

## 0.8.0 – 2026-12-25

The tools run on laravel-rust-mcp-access 0.14, whose entrances let in agents the application checks itself.

### Upgrading

Raise laravel-rust-mcp-access to 0.14 in the same step and run `laravel migrate`, as its upgrade notes describe. The
tools need nothing more: an agent acts as the person its entrance names, with that person's `may`. An agent comes
without a token, so `current_token()` is `None` for it, as in the browser. If your `may` grants a super admin's powers
when there is no token, an agent gets them too: leave them out where your entrance's `caller` builds the holder
(README, MCP).

### Changed

- Built on laravel-rust-mcp-access 0.14.

## 0.7.1 – 2026-12-25

### Fixed

- The crate documentation says what 0.7.0 left out: a function that may answer with a validation error or a
  conflict takes its text from `lang::get!`, and like it, panics outside a running application.

## 0.7.0 – 2026-12-24

The address book's messages come with their German translation, in the language of the request.

### Upgrading

1. `MESSAGES` and `ContactsMessage` are gone, and with them the names an application translated the messages under.
   Delete the translations under `validation.contacts_…`: German comes with the package. For another language or your
   own wording, add the English text to your `lang/<locale>.json`, which wins over the package's; keep `:per_page` in
   the description of `contacts_list`. The language is the framework's, `APP_LOCALE` or `lang::set_locale`, which
   laravel-rust-localization sets from 0.8.1 on.
2. `ContactsUser::translate` is gone: delete it from your user. A tool's description comes in the language
   `McpHolder::speaking` sets, from the same translations.

### Added

- The German translation of every message, `lang/de.json`, looked up by the framework.

### Changed

- Built on laravel-rust-support 0.2 and, with `mcp`, laravel-rust-mcp-access 0.13; the lockfile takes
  laravel-rust-wayfinder 0.5.1. The `MenuItem` this crate passes on is laravel-rust-support 0.2's, the type the
  other packages of this author give from now on, so one list holds all their entries. An application raises
  laravel-rust-mcp-access to 0.13 and laravel-rust-api-tokens to 0.9 in the same step, as their upgrade notes describe.
  A tool's refusal with a reason other than `403`, `404` and a validation error, such as a listener's `409`, now
  reaches the client with that reason and is logged as `denied`.
- A validation error (`422`), the conflict of a change made on an old version (`409`) and a tool's description come in
  the request's language, through `lang::get!`, instead of in English for the application to translate afterwards,
  which laravel-rust-localization 0.9 no longer does.

### Fixed

- The address book's pages show the wording an application overrides with laravel-rust-localization 0.9 as well, which
  shares every text by its whole key (`"contacts.title"`) instead of in groups. Both forms work.

### Removed

- `MESSAGES`, `ContactsMessage` and `ContactsUser::translate`.

## 0.6.0 – 2026-12-23

### Changed

- Built on laravel-rust 0.5, laravel-rust-wayfinder 0.5 with `ui` and laravel-rust-mcp-access 0.12 with `mcp`; the
  lockfile takes laravel-rust-support 0.1.4. An application moves to laravel-rust 0.5 together with the packages; an
  address book for 0.4 doesn't fit beside them.

## 0.5.1 – 2026-12-18

### Changed

- The lockfile takes laravel-rust-api-tokens 0.7.2, laravel-rust-mcp-access 0.11.2, laravel-rust-wayfinder 0.4.1,
  rmcp 3.16, tracing 0.1.45 and mail-builder 2.0.2. What the crate asks for stays the same.
- The agent skills under `.agents/skills` are those of laravel-rust 0.4.0, which find the framework's documentation
  with `docs-path.mjs`.

## 0.5.0 – 2026-12-17

### Changed

- Built on laravel-rust 0.4, laravel-rust-wayfinder 0.4 with `ui` and laravel-rust-mcp-access 0.11 with `mcp`. The
  address book's own behavior stays the same.

### Upgrading

- Breaking: raise laravel-rust to `0.4` as its `docs/upgrade.md` describes, with `ui` laravel-rust-wayfinder to `0.4`
  and with `mcp` laravel-rust-mcp-access to `0.11`, and take this crate with the tag `v0.5.0`. An application on
  laravel-rust 0.3 stays on `v0.4.0`.

## 0.4.0 – 2026-12-16

### Changed

- Built on laravel-rust-mcp-access 0.10, a public dependency of the feature `mcp`. A tool call that the database ends
  for a conflict with another at the same time, such as a deadlock on MySQL or a changed record on MariaDB, runs again,
  three times at most, and then answers `mcp-access.conflict`; before, it failed at once.

### Upgrading

- Breaking, with `mcp`: raise laravel-rust-mcp-access to `0.10` with the tag `v0.4.0`, as its CHANGELOG describes:
  `McpHolder::may_reach` takes a `Reach`, `resource` takes the issuer, and `mcp-access.conflict` needs a translation.
  The address book's tools do nothing outside the database that a call run again would do twice.

## 0.3.0 – 2026-12-15

### Added

- A person's birthday and job title: `Contact::birthday`, a `Birthday` read from vCard's `1985-04-12` or `19850412`, or
  `--04-12` without the year, never in the future and with a year from 1900 on (`contacts_birthday_invalid`,
  `contacts_birthday_in_the_future`, `contacts_birthday_too_early`), and
  `Contact::job_title`, checked as a name. An organization has neither
  (`contacts_organization_without_personal_details`), and the database refuses both for it and keeps a birthday to its
  form, on every database, past the package's functions as well. The job title is searched with the names.
- Web addresses: `Contact::urls`, up to 20 `ContactUrl`s in their order, the first the website, in the table
  `contact_urls`. A `WebAddress` is an `http` or `https` URL with a host, without a user name or password, a space, a
  control or an invisible character, at most 2048 characters, written without its scheme as `https://`
  (`contacts_web_address_invalid`, `contacts_web_address_listed_twice`). A stored address that isn't one doesn't load.
- `WrittenContact` takes `birthday`, `job_title` and `urls`; the routes, the MCP tools `contacts_create`,
  `contacts_update` and `contacts_show`, the pages and the previews of a merge carry them. A merge keeps the birthday
  and job title of the contact that stays, takes the other's where it has none, and gains the web addresses only the
  other has.
- The export writes them: `BDAY`, `TITLE` and `URL` in vCard, `anniversaries` (a `PartialDate` without the year when it
  isn't known), `titles` and `links` in JSContact.
- Blocking by hand: `block_email_of(contact, &address, reason)` blocks an address the contact lists and
  `unblock_email_of(contact, &address)` lifts the block, with the contact locked first
  (`contacts_email_address_not_listed`, `contacts_email_address_blocked_already`, `contacts_email_address_not_blocked`).
  The block is written or locked before anything else, so of two contacts listing one address that are blocked or
  unblocked at the same time, one does it and the other is refused.
  The ability `ContactAbility::Block`, the routes `POST` and `DELETE /contacts/{contact}/email-blocks`, the MCP tools
  `contacts_block_email` and `contacts_unblock_email`, and on the contact's page a dialog for each address with the
  reason to choose, all with a toast (`contacts.toasts.blocked`, `contacts.toasts.unblocked`). `EmailBlocked` and
  `EmailUnblocked` tell the application in the same transaction, for its audit log; `EmailBlock::address_hash` names the
  address there.

### Changed

- A name and a job title hold no character that can't be seen, such as a zero width space, a word joiner, a soft hyphen,
  a line or paragraph separator or a Hangul filler, and aren't made only of characters that show nothing:
  `contacts_name_invisible_character`. The zero width joiner and non-joiner stay (UAX #31), and a search folds them away
  instead of reading them as a space, so a name with one is found as one word.
- The page of a contact links a web address only when it starts with `http://` or `https://`, opened without the page's
  referrer.
- `SHOW_TOOL` and `CREATE_TOOL` name the new fields.

### Upgrading

- Breaking: `WrittenContact` has the public fields `birthday`, `job_title` and `urls`. A `WrittenContact { .. }` written
  out field by field no longer compiles; add the three, or start from `..WrittenContact::new(kind)`.
- Take the tag `v0.3.0`; run `laravel migrate` for the new columns and `contact_urls`; with `ui`, `laravel contacts:ui`
  and `laravel wayfinder:generate` for the pages' new props.
- Map `ContactAbility::Block` to a permission of its own in `ContactsUser::may`, such as `contacts.block`; until then
  nobody may block by hand.
- Write `EmailBlocked` and `EmailUnblocked` to the audit log.
- Translate the new messages, `contacts_block_email_tool` and `contacts_unblock_email_tool`, and the changed
  `contacts_show_tool` and `contacts_create_tool`.
- A name with an invisible character that was stored before is refused at its next change, under its field, until it is
  cleaned.

## 0.2.0 – 2026-12-15

### Added

- Blocked addresses: `block_email(&address, reason, since)` blocks mail to an address, for a `BlockReason` (`Bounce`,
  `Complaint`, `SendingFailure` or `Other`), and `block_emails` many at once. The block belongs to the mailbox, not to
  a contact: it holds for every contact that lists the address, however it is written, and stays through a change, a
  merge or a deletion of the contact; an address blocked already keeps its first reason and day.
  `deliverable_emails(&contact)` gives a contact's addresses mail may go to, `is_blocked(&address)` asks for any
  address, `blocks_among(&addresses)` for many at once, `blocks_of(&contact)` names a contact's blocks with reason and
  day (`EmailBlock`), in one query.
- `EmailAddress::canonical()`: the one form of an address however it was written, in lowercase, with its domain in
  ASCII and its letters composed (Unicode NFC).
- The table `contact_email_blocks` holds the SHA-256 of each address in its canonical form, not the address. The
  block is kept after the contact is deleted, on the ground of legitimate interest (GDPR Art. 17(3) and Art. 21).
- The contact's page marks a blocked address with why and since when (`email_blocks`, `ContactsEmailBlock`). The JSON
  of `GET /contacts/{contact}` and the MCP tool `contacts_show` name the blocks under `email_blocks`.

### Changed

- The package isn't published on crates.io any more (`publish = false`): an application takes it from the repository,
  at the tag of a release.
- `SHOW_TOOL` names the blocks.

### Upgrading

- Take the crate from the repository:
  `laravel-rust-contacts = { git = "https://github.com/bastianhenneberg/laravel-rust-contacts", tag = "v0.2.0" }`.
- Run `laravel migrate` for `contact_email_blocks`; with `ui`, `laravel contacts:ui` and `laravel wayfinder:generate`
  for the page's new prop.
- Translate the changed `contacts_show_tool`.

## 0.1.2 – 2026-12-15

### Fixed

- A merge or a deletion of a person locks the organizations where the person has a place, in the order of their keys,
  then the person, before it reads anything. It changed those places without the organizations' locks, which placing
  someone at an organization takes, and waited for them only after it had read: through the MCP tools, MariaDB failed a
  merge or a deletion of a person with "record has changed since last read" while someone was placed at their
  organization, or their organization was deleted or merged, at the same time, and MySQL ended a merge of people in a
  deadlock while their organizations were merged. The organizations are read on a second connection, on the writer and
  outside the transaction, and read again after the locks: a place moved to another organization in between is locked,
  too, without waiting for it, as someone being placed there waits for the person. When places keep moving, or such an
  organization stays held, the change is answered `409` (`Stale`) after three rounds, to be made again, and through the
  MCP tools with `contacts_contact_changed` under `version`, after the rights are checked. Without a second connection
  within a second or the pool's wait, as with a pool of one, only the contacts named are locked, as before.
- Placing someone at an organization and removing them lock the organization before the person, on the routes and
  through the MCP tools, instead of the lower key first: on MySQL and MariaDB, moving a place to another organization
  locks its person, too, so a merge that held the person while it waited for the organization could wait for a change
  that waited for it.
- A merge moves the places of its contacts, and placing someone at a position moves the others there down, by the
  places' keys. Changed by person or by organization, MySQL and MariaDB also locked the next place of that index,
  another contact's, and MariaDB failed the change with "record has changed since last read" through the MCP tools when
  that contact's place had changed at the same time.
- The tests of changes at the same time cover changes across contacts, merges in both directions, changes of
  neighboring contacts, people added before their organizations, a place that moves while a merge waits, an
  organization held while a merge finds it, the order in which a place locks its contacts, and pools of one and of two
  connections, one of them giving up on a connection first, through the MCP tools and the routes.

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
