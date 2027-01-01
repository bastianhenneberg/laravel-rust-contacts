# Laravel Rust Contacts

An address book for applications built with [Laravel for Rust](https://laravel.com/rust/docs): people and
organizations with their email addresses, phone numbers and postal addresses, in the application's own database.

This is a community package. It is not made, maintained or endorsed by Laravel. Deutsch:
[README.de.md](https://github.com/bastianhenneberg/laravel-rust-contacts/blob/main/README.de.md).

**Early release.** This package is young, and its API may still change before 1.0. Versions follow semver: a change that
breaks your code comes with a new minor version (0.x) and a note in CHANGELOG.md. That covers what your code reads and
writes besides the Rust API: the JSON the routes and tools answer, the MCP tools' names and arguments, the English texts
of the messages, the keys of their translation, the pages' props, and the tables and columns your own queries and
foreign keys use. Report vulnerabilities privately as described in
[SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-contacts/blob/main/SECURITY.md).

```rust,ignore
use laravel_rust_contacts::ContactsServiceProvider;

providers.add(ContactsServiceProvider::new());
routing.web(|route| route.prefix("/crm").group(laravel_rust_contacts::routes::<User>));
```

- **Values that can't be wrong.** A contact's kind, email addresses, phone numbers and countries are types made only
  by parsing: `040 123456` and `+49 (0) 40 123456` are one number, stored in E.164.
- **A search that finds people.** Case and accents don't count, `mueller` finds `Müller`, a number is found however it
  was written, the same on PostgreSQL, MySQL, MariaDB and SQLite.
- **No lost update.** Every change names the version it was made on, locks the contact, and is refused when someone
  changed it in the meantime.
- **Your application keeps its say.** Typed events in the change's transaction: refuse a deletion, point your rows to
  the contact that stays after a merge, write the audit log.
- **Merging and export.** Two contacts become one without losing anything; a contact goes out whole as vCard 4.0 or
  JSContact, for a request under the GDPR.
- **Your users, your rules.** The package knows no roles: your user type says who may do what, asked before any input
  is read.
- **Pages, JSON, console and MCP.** The same functions behind the Inertia pages, the JSON answers, the `contacts:*`
  commands and, with `mcp`, the tools for MCP clients.

## Requirements

- Rust 1.99 or newer
- `laravel-rust` 0.7 with a database driver, and the `features` table (`laravel::feature::table!()`), where the switch
  is kept
- PostgreSQL, MySQL 8.4, MariaDB 11.8 or SQLite; the tests run on all of them. On PostgreSQL the migrations need a
  database user that may create the `pg_trgm` extension (see [Contacts in the application's
  database](#contacts-in-the-applications-database))
- With `ui`: `laravel-rust-wayfinder` 0.6 in the application, for the pages' types, `react` 19, `@inertiajs/react` 3 and
  the [shadcn/ui](https://ui.shadcn.com) components `alert`, `badge`, `button`, `dialog`, `field`, `input`, `select` and
  `textarea`
- With `mcp`: [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) 0.16

| Feature | Default | What it does |
| --- | --- | --- |
| `ui` | no | The pages, rendered with Inertia, their props typed in Rust for `wayfinder:generate`, and `laravel contacts:ui`. Without it the same routes answer JSON. |
| `typescript` | no | `ts_rs::TS` for the types the pages show, with a `Contacts` prefix (`ContactsListed`, `ContactsShown`, …), for an application that writes its own pages against the JSON. `ui` brings it along. |
| `mcp` | no | The address book's tools for MCP clients, on `laravel-rust-mcp-access`. |

## 1. Install

The package isn't on crates.io: take it from its repository, at the tag of a release.

```sh
cargo add laravel-rust-contacts --git https://github.com/bastianhenneberg/laravel-rust-contacts --tag v0.10.1                   # values, tables, functions, JSON routes, console
cargo add laravel-rust-contacts --git https://github.com/bastianhenneberg/laravel-rust-contacts --tag v0.10.1 --features ui     # with the pages
cargo add laravel-rust-contacts --git https://github.com/bastianhenneberg/laravel-rust-contacts --tag v0.10.1 --features ui,mcp # and the tools for MCP clients
```

With `ui`, run `laravel contacts:ui` afterwards: it writes the pages into `resources/js` (see [Pages](#pages)). While a
shadcn/ui component they need is missing, it writes nothing and names the ones to add, such as:

```sh
npx shadcn@latest add alert badge button dialog field input select textarea
```

## 2. Register the provider

```rust,ignore
use laravel_rust_contacts::{ContactsServiceProvider, CountryCode};

Application::configure().with_providers(|providers| {
    providers.add(ContactsServiceProvider::new());
});
```

A phone number written without its country code belongs to Germany unless you name another country:
`ContactsServiceProvider::new().default_country(CountryCode::parse("AT")?)`.

## 3. Migrate

```sh
laravel migrate
```

This creates `contacts`, `contact_emails`, `contact_phones`, `contact_urls`, `contact_addresses`,
`contact_affiliations`, `contact_merges` and `contact_email_blocks`, and on PostgreSQL the extension `pg_trgm`.

## 4. Connect users

Implement `ContactsUser` for your user type. The package asks it on every route, tool and page before it reads any
input, so taking a right away takes effect at once. With
[`laravel-rust-permissions`](https://crates.io/crates/laravel-rust-permissions), declare a permission for each ability
and add the group to your catalog:

```rust,ignore
use laravel_rust_contacts::{ContactAbility, ContactsUser};
use laravel_rust_permissions::{HasPermissions, Permission, PermissionGroup, text};

pub const VIEW_CONTACTS: Permission = Permission::new("contacts.view", text!("View contacts"));
pub const CREATE_CONTACTS: Permission = Permission::new("contacts.create", text!("Create contacts"));
pub const UPDATE_CONTACTS: Permission = Permission::new("contacts.update", text!("Edit contacts"));
pub const DELETE_CONTACTS: Permission = Permission::new("contacts.delete", text!("Delete contacts"));
pub const MERGE_CONTACTS: Permission = Permission::new("contacts.merge", text!("Merge contacts"));
pub const EXPORT_CONTACTS: Permission = Permission::new("contacts.export", text!("Export contacts"));
pub const BLOCK_CONTACT_EMAILS: Permission = Permission::new("contacts.block", text!("Block contact emails"));

pub const CONTACTS: PermissionGroup = PermissionGroup::new(
    text!("Contacts"),
    &[
        VIEW_CONTACTS,
        CREATE_CONTACTS,
        UPDATE_CONTACTS,
        DELETE_CONTACTS,
        MERGE_CONTACTS,
        EXPORT_CONTACTS,
        BLOCK_CONTACT_EMAILS,
    ],
);

impl ContactsUser for User {
    async fn may(&self, ability: ContactAbility) -> laravel::Result<bool> {
        let permission = match ability {
            ContactAbility::View => &VIEW_CONTACTS,
            ContactAbility::Create => &CREATE_CONTACTS,
            ContactAbility::Update => &UPDATE_CONTACTS,
            ContactAbility::Delete => &DELETE_CONTACTS,
            ContactAbility::Merge => &MERGE_CONTACTS,
            ContactAbility::Export => &EXPORT_CONTACTS,
            ContactAbility::Block => &BLOCK_CONTACT_EMAILS,
            _ => return Ok(false),
        };
        self.has_permission(permission).await
    }
}
```

Each label is the permission's English text. Translate it in your `lang/<locale>.json` with that text as the key, such
as `"View contacts": "Kontakte ansehen"`.

`ContactAbility` is `#[non_exhaustive]`: an ability a later version adds is refused until you name it. Every route needs
`View`, as each answers with contacts, so a role that may change contacts needs `contacts.view` as well. `links` and
`export_sections` have defaults; [Who may do what](#who-may-do-what) says what they are for.

## 5. What only your application knows

Where the address book goes, and behind which prefix, is yours to choose:

```rust,ignore
routing.web(|route| {
    route.prefix("/crm").group(laravel_rust_contacts::routes::<User>);
});
```

Under the prefix come `/contacts` and the routes [The routes](#the-routes) lists. They sign guests in through the
framework's `Authenticate` and answer `403` to anyone `may` refuses. A client that asks for JSON gets JSON, with or
without `ui`.

`laravel_rust_contacts::menu::<User>().await?` lists the address book's page for your menu, with its label key
`contacts.title`, link and flag, while the address book is switched on; show it to whom `may(ContactAbility::View)` says
yes.

With `ui`, hand your application's table to the pages once, around every page, such as in the component that hands
the other packages their table; the imports are those of the React starter kit. They describe their filters as data,
a search and selects, so your table draws them as its own:

```tsx
import { DataTable } from '@/components/data-table/data-table';
import { DataTableSearch, DataTableSelect } from '@/components/data-table/filters';
import { type ContactsTableProps, ContactsUi } from '@/vendor/contacts/ui';

function ContactsTable<T extends object>({ filters, ...table }: ContactsTableProps<T>) {
    return (
        <DataTable
            {...table}
            filters={filters?.map((filter) =>
                filter.kind === 'search' ? (
                    <DataTableSearch key="search" label={filter.label} />
                ) : (
                    <DataTableSelect
                        key={filter.name}
                        name={filter.name}
                        label={filter.label}
                        options={filter.options}
                        clears={filter.clears}
                    />
                ),
            )}
        />
    );
}

<ContactsUi DataTable={ContactsTable}>{page}</ContactsUi>;
```

Load the wording of the toasts the pages flash, `toasts` from `@/vendor/contacts/toasts`, where your application shows
its toasts, as for the other packages. Then run `laravel wayfinder:generate`.

## 6. Translate

The pages bring their wording in German and English. What the server says, a field's validation, a conflict and the
tools' descriptions, comes in the request's language, the framework's `APP_LOCALE` or `lang::set_locale`:

- German comes with the package, `lang/de.json`. For another language or your own wording, add the English text to
  your `lang/<locale>.json`, which wins over the package's.
- The menu's label is the key `contacts.title`: name it in your translations and share its group with the pages.
- The permissions' labels, `permissions.groups.contacts` and `permissions.contacts.view` and the others, are your
  application's, as all of its permissions'.

The address book is on from the start. The [switch](#the-switch) turns its routes and tools off.

## A contact's values

Each value is a type made only by parsing the text people enter, so a value that isn't valid can't be stored, and two
ways of writing the same value are one:

| Type | Standard | Example |
|---|---|---|
| `ContactKind` | vCard 4.0 `KIND` (RFC 6350) | `Person` is stored as `individual`, `Organization` as `org` |
| `EmailAddress` | RFC 5321/5322, RFC 6531, UTS #46 | `Taylor@Bücher.DE` is `Taylor@bücher.de`, or `Taylor@xn--bcher-kva.de` in ASCII |
| `PhoneNumber` | E.164, RFC 3966, libphonenumber's metadata | `040 123456` and `+49 (0) 40 123456` in Germany are both `+4940123456` |
| `CountryCode` | ISO 3166-1 alpha-2 | `de` is `DE`; `XX` and `XK` are refused |
| `Birthday` | vCard 4.0 `BDAY` (RFC 6350), ISO 8601 | `1985-04-12` and `19850412` are one day; `--04-12` is a day without its year; `1985-02-29` is refused |
| `WebAddress` | WHATWG URL Standard | `example.com/Ada` is `https://example.com/Ada`; `javascript:`, `data:`, `ftp:` and a user name or password are refused |

`EmailAddress` writes a domain label in Unicode only when it keeps to the scripts UTS #39 calls highly restrictive and
doesn't look like an ASCII label, such as `раураӏ` in Cyrillic alone; any other label, such as `pаypal` with a Cyrillic
`а`, stays in its ASCII form, as browsers show it. It accepts what the framework's `email` rule accepts, with spaces
around it ignored. A text that doesn't parse answers with a `ParseError`, whose message is an English sentence, the key
of its translation.

## Contacts in the application's database

`ContactsServiceProvider` adds the tables to the application's migrations: `contacts`, and `contact_emails`,
`contact_phones`, `contact_urls` and `contact_addresses` with a contact's lists, each entry at its position,
`contact_affiliations` with the people of organizations, `contact_merges` with the keys of merged contacts, and
`contact_email_blocks` with the addresses no mail goes to (see [Blocked addresses](#blocked-addresses)). The first entry
is the one to use; of the postal addresses, the first of each kind. On PostgreSQL the migration creates the `pg_trgm`
extension, so the application's migrations need a database user with the `CREATE` privilege on the database, as its
owner has: since PostgreSQL 13 `pg_trgm` is a trusted extension, which needs no superuser. A login without that
privilege, such as one the application only reads and writes with, is refused.

```rust
providers.add(ContactsServiceProvider::new().default_country(CountryCode::parse("AT")?));
```

The country is the one a phone number without its country code belongs to; without one, Germany.

| Function | What it does |
|---|---|
| `create(written)` | Adds a `WrittenContact`, and names other contacts with one of its email addresses or phone numbers as `possible_duplicates` |
| `update(contact.seen(), written)` | Makes the contact what `written` holds, its lists included, when it is still at the version seen; the entries of its lists are written anew, with new `id`s |
| `delete(contact.seen())` | Deletes the contact with its lists, when it is still at the version seen |
| `affiliate(person, organization, written)` | Places a person at an organization with a `WrittenAffiliation`: a function, and where they stand among its people, the first the one to turn to; or changes their place |
| `unaffiliate(person, organization)` | Removes the person from the organization |
| `merge(from.seen(), into.seen())` | Merges `from` into `into`, when both are still at the versions seen, and answers `into` as it is afterwards |
| `find(id)`, `find_many(&ids)` | Reads contacts with their lists, organizations and first 50 people (`people_at` reads them all): seven queries for each thousand keys, however many contacts; the key of a merged contact finds the one it went into |
| `resolve(id)` | The key a contact has now: its own, or that of the contact it was merged into |
| `with_email(&address)` | The contacts with an email address, in any case |
| `search("müller 040").kind(..).page(..).paginate(25)` | A page of the contacts each word of the text is found in |
| `search("müller").condition()` | The same search as a condition on the table `contacts`, for the application's own rows by their contact: `Customer::contact.exists_where(condition)` |

Each change runs in one transaction that first locks the contact's row, then checks, then writes. A change made on an
older version is refused with `Stale`, which answers `409 Conflict` and carries the contact as it is now; a contact that
isn't there answers `404` before its input is read; input that doesn't pass answers `422` with each message under its
field, such as `emails.1.address`. `ContactCreated`, `ContactUpdated` and `ContactDeleted` tell the application;
a listener with `#[listener(at_dispatch)]` runs in the change's transaction, and its error undoes the change. To refuse
a deletion, such as of a contact that is still a customer, listen to `DeletingContact`: it comes before anything is
deleted, and a listener's error, such as `DeletionRefused::because("…")` (`409`), keeps the contact. A table of the
application that points at contacts with `ON DELETE RESTRICT` stays the net under it.

A search ignores case and accents and reads `ß` as `ss`: `muller` and `mueller` find `Müller`. Only the first ten words
of its text count, each with its first hundred characters, so that no text keeps the database busy. A word of digits
finds a phone number however it was written, also with the default country's trunk prefix: `040 123` finds `+49 40
123456`. Contacts come in the order of their names, family name first, and among equal names in the order they were
added. `condition()` finds exactly the contacts the search finds, folded and escaped alike, so an application's list of
its own records, such as its customers, is searched by their contacts the way the address book is, without a second copy
of the folding.

Names, notes and the lines of a postal address are `PersonalText`, which reads as a `str`. The debug output of a
contact, of its events and of a `WrittenContact` shows nothing personal, so that logging one doesn't log the person.

### People at organizations

A person has places at organizations, an organization its people, each a row of `contact_affiliations` with the person's
function. Only a person is placed, and only at an organization; a contact with places keeps its kind, and `update`
refuses to change it under `kind`. `affiliate` and `unaffiliate` lock both contacts, the organization first, and leave
their versions as they are: a place is no part of a contact's form. `AffiliationChanged` tells the application, with the
place before and after. A contact read comes with an organization's first 50 people (`PEOPLE_LOADED`) and with
`people.count()`, how many it has; `people_at(organization).paginate(per_page)` reads them all, a page at a time, and an
empty page for a person or a key without a contact.

### Merging

`merge` locks the organizations where both contacts have a place, then both contacts, each the lower key first, so two
merges of the same contacts, even in opposite directions, wait for each other instead of deadlocking, and so does a
change of their places at the same time. `delete` locks a person's organizations the same way, before the person.
`merge` refuses a contact merged with itself and a person merged with an organization (`422` under `from`), and a
contact changed since it was seen (`409`, `Stale`). Nothing is lost: names `into` lacks come from `from`, the notes are
joined below a line `---` (once when they are the same), the email addresses, phone numbers and postal addresses of
`from` that `into` doesn't have come after its own, and the places and people of `from` move to `into`, a place both
have at the same organization kept once. The lists may then be longer than `update` accepts.

Before anything is written, `MergingContacts` comes with both contacts, in the merge's transaction: the application
points its rows at `from` to `into` there, such as `customers.contact_id`, or refuses with
`MergeRefused::because("…")` (`409`), which keeps both contacts as they are. Then `from` is deleted, its key and those
of contacts merged into it before lead to `into`, and `ContactsMerged` tells the application what went and what
stayed. A merge can't be undone.

An application points at a contact, never at an entry of its lists: an `update` writes the entries anew, so a
stored `delivery_address_id` would point at nothing after the next one.

Write contacts only through these functions: they keep the columns a search and the order read from.

A text holds no control character, such as NUL, which PostgreSQL can't store, or an escape a terminal acts on: `422`
with `contacts_text_control_character` under its field. A note and an address's extra line keep their line breaks and
tabs. A name, a person's or an organization's, and a job title hold no bidi embedding, override or isolate either
(U+202A to U+202E, U+2066 to U+2069), which would show them as another name: `contacts_name_turned_around`. Nor do they
hold a character that can't be seen, such as a zero width space, a word joiner, a soft hyphen, a line separator or a
Hangul filler, nor are they made only of characters that show nothing on their own: `contacts_name_invisible_character`.
The zero width joiner and non-joiner stay, as Persian and Indic names and emoji need them (UAX #31), and a search
ignores them, so `Ma\u{200D}ria` is found by `maria`. The framework trims NUL and spaces at both ends of a text it reads
from a request, as Laravel's `TrimStrings` does.

A person has a `birthday` and a `job_title`, an organization neither (`contacts_organization_without_personal_details`
under the field, and a check in the database). A birthday is a day that exists, with or without its year, never in the
future (`contacts_birthday_invalid`, `contacts_birthday_in_the_future`) and with a year from 1900 on, so that `0085` is
refused as the slip it is (`BIRTHDAY_TOO_EARLY`, `Birthday::EARLIEST_YEAR`); the database keeps it to its form, as
`1985-04-12` or `--04-12`. Every contact has up to 20 web addresses in `urls`, the first its website, each a
`WebAddress` (`contacts_web_address_invalid`, `contacts_web_address_listed_twice` under `urls.{index}`). A web address
holds no space, control or invisible character: an invisible one in a host would vanish on the way to its punycode, and
the address would show what it doesn't lead to. A stored address that isn't one, written past these functions, isn't
loaded. The job title is searched with the names; a merge keeps the birthday and job title of the contact that stays and
takes the other's only where it has none, and gains the web addresses only the other has.

### Exporting

`export(contact, format, by, sections)` writes everything the address book holds about a contact into one file, for a
request for access (GDPR Art. 15) or for taking the data elsewhere (Art. 20): its names, a person's birthday (`BDAY`,
JSContact's `anniversaries`) and job title (`TITLE`, `titles`), its email addresses, phone numbers, web addresses
(`URL`, `links`) and postal addresses with their kinds and in their order, its note, a person's organizations with the
function there or an organization's people, and the UIDs of the contacts merged into it. `ExportFormat::VCard` writes
vCard 4.0 (RFC 6350, with RFC 9554's address types and RFC 8605's country code), `ExportFormat::JsContact` writes
JSContact (RFC 9553), both mapped as RFC 9555 converts one into the other, so the two say the same; only a line break
the vCard writes as RFC 6350 does, `\n`, also for one written `\r\n`. An organization's export holds at most
`PEOPLE_EXPORTED` (10,000) people: one with more is refused, `422` with `contacts_export_too_large` under `id`.

What the application holds about the contact beyond the address book comes from `ContactsUser::export_sections`, each
`ExportSection::new(title, lines)` a note of its own in the file, such as "Customer K-10023" with the customer's terms.
It is asked with the user who exports, so it holds only what they may see; none by default.

Before the export leaves, `ContactExported` comes with the contact, the format and who exported it, `ExportedBy::User`
or `ExportedBy::Console`: write it to the audit log there. A listener that fails stops the export, so no export leaves
that the log doesn't hold.

The export reads its lists one after another, not as one snapshot: a change made in the same moment may show in some of
them only. Export again for the contact as it is after the change.

### Blocked addresses

An address no mail goes to any more, because its server refused mail for good, or its owner complained or objected, is
blocked with `block_email(&address, reason, since)`, many at once with `block_emails`, the `BlockReason` being `Bounce`,
`Complaint`, `SendingFailure` or `Other`. The block belongs to the mailbox, not to a contact: it holds for every contact
that lists the address, however it is written (`Ada@Bücher.de` is `ada@xn--bcher-kva.de`), and stays when a contact is
changed, merged or deleted; an address blocked already keeps its first reason and day. Whatever sends mail to a contact
takes its addresses from `deliverable_emails(&contact)`, in the order the contact prefers them, without the blocked
ones; `is_blocked(&address)` asks for any address, `blocks_among(&addresses)` for many at once, such as an import's, and
`blocks_of(&contact)` names a contact's blocks with reason and day, in one query. The contact's page marks a blocked
address, and the JSON and `contacts_show` name them under `email_blocks`. For a request for access, add them in
`ContactsUser::export_sections`.

`contact_email_blocks` holds the SHA-256 of each address in its `EmailAddress::canonical` form (lowercase, domain in
ASCII, letters composed as Unicode NFC), not the address: it answers whether an address is blocked without naming any.
The hash has no salt, so that an address can be looked up; it is pseudonymous, not anonymous. The block is kept after
the contact is deleted on the ground of legitimate interest, so that an address whose owner objected isn't written to
again (GDPR Art. 17(3) and Art. 21).

Someone who may `Block` blocks an address of a contact by hand, such as when its owner objected on the phone, with
`block_email_of(contact, &address, reason)`, and lifts the block with `unblock_email_of(contact, &address)`, on the
contact's page, through `POST` and `DELETE /contacts/{contact}/email-blocks` and through the MCP tools
`contacts_block_email` and `contacts_unblock_email`. The contact is locked first, and the address must be one it lists
(`contacts_email_address_not_listed`); an address blocked already or not blocked is refused under `address`
(`contacts_email_address_blocked_already`, `contacts_email_address_not_blocked`). The reason is one of `BlockReason`,
never free text, as a reason in words would carry personal data into the list. `EmailBlocked` and `EmailUnblocked` come
with the contact's key and the block in the same transaction: write them to the audit log there, naming the address by
`EmailBlock::address_hash`, not the address.

## Who may do what

The package knows no roles. It asks the application's user type, which implements `ContactsUser` (see
[4. Connect users](#4-connect-users)), on every request before it reads any input. Everyone who may `View` sees every
contact, and every route needs `View`, as each answers with contacts: the other abilities come on top of it. Three
methods have a default:

- `links(&ids)`: what the application shows beside each contact, such as "Customer K-10023" leading to the customer, as
  `ContactLink::new(label, href)`. Asked once for a whole page, so answer with one query per kind of link; it depends on
  who asks, so show a link only to someone who may follow it. None by default.
- `export_sections(contact)`: what the application holds about a contact for its export, as `ExportSection`s (see
  [Exporting](#exporting)). None by default.

## The routes

`routes::<User>` answers as JSON under `/contacts`, below the prefix the application mounts it at:

```rust
routing.web(|route| {
    route.prefix("/crm").group(laravel_rust_contacts::routes::<User>);
});
```

| Method | Path | Ability | Answer |
|---|---|---|---|
| `GET` | `/contacts` | `View` | the contacts found by `search`, of `kind` (`individual` or `org`, else `422`), 25 to a page (`page`), each as a list shows it: `email` and `phone` the first of each, `organizations` by name, and its `links` |
| `POST` | `/contacts` | `View`, `Create` | `201` with `contact` and `possible_duplicates` |
| `GET` | `/contacts/{contact}` | `View` | the contact with its `links` and `email_blocks`; a merged key shows the contact it went into |
| `PUT` | `/contacts/{contact}` | `View`, `Update` | the contact changed into the body, a `WrittenContact` with its `version` |
| `DELETE` | `/contacts/{contact}` | `View`, `Delete` | `204`; the body names the `version` |
| `POST` | `/contacts/{contact}/merges` | `View`, `Merge` | the contact after `from` (at `from_version`) went into it (at `version`) |
| `GET` | `/contacts/{contact}/export` | `View`, `Export` | the contact as a file: vCard (`format=vcard`, the default) or JSContact (`format=jscontact`, else `422`), named `contact-{id}.vcf` or `.json`, with `Cache-Control: no-store` |
| `POST` | `/contacts/{contact}/email-blocks` | `View`, `Block` | `201` with the block of the body's `address`, one the contact lists, for its `reason` |
| `DELETE` | `/contacts/{contact}/email-blocks` | `View`, `Block` | `204` after lifting the block of the body's `address` |
| `GET` | `/contacts/{contact}/people` | `View` | an organization's people, 25 to a page; none for a person |
| `PUT` | `/contacts/{contact}/people/{person}` | `View`, `Update` | the person's place at the organization, from a `WrittenAffiliation` |
| `DELETE` | `/contacts/{contact}/people/{person}` | `View`, `Update` | `204` |

Every route answers in the same order: `404` while the address book is switched off, a guest turned away as the
framework's `Authenticate` does, `403` to someone who may not, `404` for a contact that isn't there, and only then `422`
with each message under its field. Only `GET /contacts/{contact}` follows the key of a merged contact to the one it went
into; every other route answers `404` for it, so that nothing changes a contact the client didn't mean. A change made on
an older version answers `409` with `message` and the contact as it is now under `current`; a refusal of the
application, such as `DeletionRefused`, `409` with its reason. A body may be at most 256 KiB.

## MCP

With the feature `mcp`, `laravel_rust_contacts::mcp::tools::<User>(area)` gives the address book's tools for one area
of your [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) setup, one for each route, for the
same people and through the same functions.

Your token holder names the person behind a token through `ContactsHolder`; the tools ask that person's `may`, as the
routes do. A holder who is no person, such as a service account, may not use them:

```rust,ignore
use laravel_rust_contacts::mcp::ContactsHolder;

impl ContactsHolder for User {
    type User = User;

    fn contacts_user(&self) -> Option<&User> {
        Some(self)
    }
}

let mut tools = my_tools();
tools.extend(laravel_rust_contacts::mcp::tools::<User>(Area::Contacts));
```

The area is one of yours, as the tools of your own: your `McpHolder` says in `may_reach` who reaches it, such as
whoever holds `contacts.view`, and a service account, which isn't a person, needn't. The tools ask the person, not the
token. If your tokens let someone do less than in the browser, such as a super admin
who holds their super powers only through a token that opens an area for them, answer in `may`, `links` and
`export_sections` as the token of the current request lets them act. `laravel_rust_api_tokens::current_token()` gives
that token, with the abilities its holder may still give, and `None` in a request without one, such as in the browser.
Here a super admin, whose token must open your area `super_admin` for their super powers, otherwise holds only what
their roles give:

```rust,ignore
use laravel_rust_api_tokens::current_token;

impl ContactsUser for User {
    async fn may(&self, ability: ContactAbility) -> laravel::Result<bool> {
        let permission = /* the permission for `ability`, as in 4. Connect users */;
        // Through a token, the super powers only with the area `super_admin`; `permissions()` holds the roles'.
        if self.is_super_admin && current_token().await.is_none_or(|token| token.can(SUPER_ADMIN)) {
            return Ok(true);
        }
        Ok(self.permissions().await?.contains(permission))
    }
}
```

An agent at one of your laravel-rust-mcp-access entrances (`McpEntrance`) comes without a token, so `current_token()` is
`None` for it as in the browser, and this check would give it the super powers. Leave them out where your entrance's
`caller` builds the holder, such as with `is_super_admin: false`: an agent then acts with what the person's roles give.

| Tool | Ability | Arguments | Answer |
|---|---|---|---|
| `contacts_list` | `View` | `search`, `kind`, `page` | `data`, each contact as the list shows it with its `links`, and `current_page`, `last_page`, `total` |
| `contacts_show` | `View` | `id` | the contact with its `links` and `email_blocks`; a merged key shows the contact it went into |
| `contacts_create` | `View`, `Create` | a `WrittenContact` | `contact` and `possible_duplicates` |
| `contacts_update` | `View`, `Update` | `id`, `version` and a `WrittenContact` | the changed contact |
| `contacts_delete` | `View`, `Delete` | `id`, `version` | `deleted` |
| `contacts_merge` | `View`, `Merge` | `id`, `version`, `from`, `from_version` | the contact after `from` went into it |
| `contacts_export` | `View`, `Export` | `id`, `format` (`vcard` or `jscontact`) | `format`, `file_name` and `content` of the export |
| `contacts_people` | `View` | `id`, `page` | an organization's people, as `contacts_list` pages |
| `contacts_affiliate` | `View`, `Update` | `id` (the organization), `person`, `function`, `position` | the person's place |
| `contacts_unaffiliate` | `View`, `Update` | `id` (the organization), `person` | `removed` |
| `contacts_block_email` | `View`, `Block` | `id`, `address`, `reason` (`bounce`, `complaint`, `sending_failure` or `other`) | the block |
| `contacts_unblock_email` | `View`, `Block` | `id`, `address` | `unblocked`, the block as it was |

Every tool answers in the order the routes do: it is gone while the address book is switched off; then "you may not do
that" to someone who may not, before it reads its arguments; then "not found" for an `id`, `from` or `person` without a
contact; and only then the messages of the arguments that don't pass, by field. Only `contacts_show` follows the key of
a merged contact. MCP has no answer like `409`: a change made on an older version answers as input that doesn't pass,
with the message `CONTACT_CHANGED` under `version` (or `from_version`), and a refusal of the application with
its reason under `id` (or `from`); the client reads the contact as it is now with `contacts_show`. Tokens that only read
see the four tools that read. The tools' descriptions come in the language `McpHolder::speaking` sets. Keep
`:per_page` in a translation: the tool puts in how many entries a page holds.

### Personal data in the MCP log

laravel-rust-mcp-access writes each call of a tool that changes something to its log, with the arguments its schema
declares: names, a birthday and job title, email addresses, phone numbers, web addresses, postal addresses and the start
of a note of a contact, and the email address of a block. They stay there after the contact is deleted, until the
application prunes the log. Name this log in the records of processing (GDPR Art. 30) and in what you tell people about
their data, and keep it no longer than you need it.

## Pages

With the `ui` feature a browser gets pages from the same routes, rendered with Inertia, and a client that asks for JSON
still gets JSON: the list with its search, a contact with its possible duplicates and its export, the forms to add and
to change a contact, and the merge, which shows both contacts side by side and what they become before anything is
merged. Three routes show only forms and come with the feature:

| Method | Path | Ability | Page |
|---|---|---|---|
| `GET` | `/contacts/create` | `View`, `Create` | the form for a new contact |
| `GET` | `/contacts/{contact}/edit` | `View`, `Update` | the form for the contact as it is now |
| `GET` | `/contacts/{contact}/merges/create` | `View`, `Merge` | finding the contact to merge by `search`; with `from`, both and what they become |

Run `laravel contacts:ui` after installing and after every update: it writes the pages to
`resources/js/pages/vendor/contacts` and `resources/js/vendor/contacts`, replacing what an earlier version wrote, and
Vite builds them with your own pages. Check the files in. The command replaces and removes only files that start with
its line `// Generated by laravel-rust-contacts …`, and names a shadcn/ui component the pages need that your
application lacks, before it writes anything: `alert`, `badge`, `button`, `dialog`, `field`, `input`, `select` and
`textarea`. `assert_ui_current` in a test of your application fails when the files are older than the crate.

The pages read their props from `@/wayfinder/pages`, which `laravel wayfinder:generate` writes from the crate's Rust
types; their names begin with `Contacts`. Register `WayfinderServiceProvider` and run `laravel wayfinder:generate`
after `laravel contacts:ui`, as for your own pages. They draw their list with your application's table, handed to them
with `ContactsUi` (see [5. What only your application knows](#5-what-only-your-application-knows)): it gets the
columns, rows, `query`, `pages` and filters (`search` and `select`) the list gives it. After a change
the page it leads to carries `flash.toast`, `{ "type": "success", "message": "contacts.toasts.saved" }` and the like;
`vendor/contacts/toasts.ts` holds the texts, for the place your application shows its toasts. A change made on an older
version comes back to its form with the conflict under `errors.version`, and one the application refused stays on its
page with an error toast naming the reason. `menu::<User>()` gives the entry for your navigation while the address book
is switched on; its label is the key `contacts.title`, which your translations name. `contact_url::<User>(id)` is the
address of a contact's page, for a link from a record of your own. The pages' wording comes in German
and English (`vendor/contacts/i18n`); any text can be overridden under the same key in the translations your pages
share. The messages from the server, a field's validation and a conflict among them, come in the request's language,
German from the package. Without the feature
the crate brings no Inertia and no TypeScript; the `typescript` feature alone gives the types `ts_rs::TS`.

## Console

| Command | What it does |
|---|---|
| `contacts:enable`, `contacts:disable` | Switches the routes on or off |
| `contacts:delete {id}` | Deletes a contact, after naming it and asking; `--force` without asking |
| `contacts:merge {from} {into}` | Merges `from` into `into`, after naming both and asking; `--force` without asking |
| `contacts:export {id}` | Writes the contact's export to standard output, as vCard or with `--format jscontact` |

They act as the operator, through the same functions as the routes: the application's listeners hear of each change
and may refuse it, which the command says. `ContactExported` names the console as who exported (`ExportedBy::Console`),
and the export holds no sections of the application, as there is no user to ask.

## The switch

The address book's routes and tools have one switch, the feature flag `contacts` (`address_book`), on until switched
off. Off, every route answers `404` and the tools are gone; the contacts stay, and the functions above work either way.

## Without Inertia

Leave the `ui` feature off: the same routes answer JSON for pages of your own (see [The routes](#the-routes)), and
`find`, `search`, `people_at`, `create`, `update`, `delete`, `merge`, `affiliate` and `export` are there for your own
handlers, each as the routes use it. With `typescript` the types the pages show come as TypeScript too. The crate
then brings no Inertia, no pages and no `contacts:ui`.

## Updating

After `cargo update`, run `laravel contacts:ui` with `ui`, then `laravel wayfinder:generate`, so the pages in
`resources/js` match the new version; `assert_ui_current` fails until you do. A new minor version says under
"Upgrading" in CHANGELOG.md what to change.

## Limitations

- An export reads a contact's lists one after another, not in one snapshot: the framework offers no isolation level such
  as `REPEATABLE READ` for a transaction, so a change made in the same moment may show in some of the lists only. Export
  again after the change. - A text holds no control character, a name no bidi control and no invisible character: data
  from elsewhere with them, such as an older address book, is refused under the field
  (`contacts_text_control_character`, `contacts_name_turned_around`, `contacts_name_invisible_character`) until it is
  cleaned. Line breaks and tabs stay in a note and an address's extra line. - On PostgreSQL a search uses a trigram
  index. MySQL, MariaDB and SQLite have no index for a search inside words and read every contact; with tens of
  thousands of contacts, use PostgreSQL. - Contacts are sorted by their folded names in the database's collation: names
  with punctuation or in different scripts may come in another order on another database. - A label in Cyrillic that
  looks like an ASCII one is shown in Unicode under a Cyrillic top-level domain, as browsers show it: `a@раураӏ.com.рф`
  appears as `a@раураӏ.com.рф`, which reads like `paypal.com` followed by `.рф`. - `EmailAddress` refuses one kind of
  address the framework's `email` rule accepts: one with a character that can't be seen or that turns the text around,
  such as a zero-width space or a right-to-left override, as it would show as another address. - `PhoneNumber` reads
  digits in ASCII only: full-width digits (`０４０`) and Arabic-Indic digits (`٠٤٠`), which libphonenumber itself reads,
  are refused by phonenumber 0.3.10. - A phone number dialed with `00` is refused as ambiguous when it reads as two
  different numbers in use: where the default country's international prefix takes a carrier's digit or isn't `00`, as
  in Colombia and Nigeria (`009`), Guyana and Mongolia (`001`), Hong Kong, Thailand, Singapore, Cambodia, Indonesia,
  Brazil, South Korea or Taiwan, `001 212 …` can be `+1 212 …` or `+212 …`. Written with `+`, it is read. Elsewhere,
  Europe included, no number in use is refused this way. - The first phone number read loads libphonenumber's metadata,
  which takes about 100 ms; every one after it takes microseconds. - A merge or a deletion of a person reads at which
  organizations the person has a place on a second connection of the pool, on the writer and outside its transaction,
  and locks those organizations before the person. With `DB_MAX_CONNECTIONS=1`, or when no other connection is free
  within a second or the pool's own wait for one, it locks only the contacts it names, as 0.1.1 did: two changes of the
  person's places at the same time may then fail on MariaDB ("record has changed since last read") or end in a deadlock
  on MySQL. The routes run it again, the MCP tools three times at most before they answer `mcp-access.conflict`. A pool
  of at least 2 connections, and more than changes run at the same time, avoids it. - When a person's places keep moving
  to other organizations while a merge or a deletion waits for them, as when one organization after another is merged
  into the next, the change locks them for three rounds and is then answered `409` (`Stale`,
  `CONTACT_CHANGED`), to be made again. On MySQL and MariaDB a place can't move once the person is locked, so
  this needs PostgreSQL. An organization found only once the people are locked isn't waited for, as someone being placed
  there waits for the person: while another change holds it, the change is answered `409` the same way. Through the MCP
  tools both answer as a change made on an older version does, with `CONTACT_CHANGED` under `version`.

## Developing

`cargo fmt --all`, `cargo clippy --all-targets --all-features --locked -- -D warnings`,
`cargo test --all-features --locked` with `DATABASE_URL` naming a PostgreSQL, MySQL, MariaDB or SQLite database,
`cargo deny check`. `scripts/check-features.sh` lints the library with every combination of the features, as CI's job
Features does. `scripts/rust-like-ci.sh` runs CI's Rust, Core alone, Features and database jobs in Docker with the Rust
CI pins. The pages: `npm ci`, then `npm test`, `npm run types:check` and `npm run check`; after a change of a page's
props, `CONTACTS_BLESS=1 cargo test --all-features the_types_of_the_pages` writes `resources/js/wayfinder` anew.
The tests of two changes at the same time, through the MCP tools and the routes, empty their database: the suite leaves
them out, and they run only when `CONTACTS_CONCURRENCY` names the same database as `DATABASE_URL`. CI runs them on a
database of their own next to each database's tests, and so does `scripts/rust-like-ci.sh`; `scripts/concurrency.sh`
runs them on PostgreSQL, MySQL, MariaDB and SQLite of its own (Docker on Linux). They fail when a change fails instead
of waiting for the other, or writes what it read before the other's change.

## License

MIT
