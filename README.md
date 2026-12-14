# Laravel Rust Contacts

An address book for Laravel for Rust applications: people and organizations with their email addresses, phone numbers
and postal addresses, in the application's own database.

This is a community package. It is not made, maintained or endorsed by Laravel. Deutsch: [README.de.md](README.de.md)

**In development.** Nothing is released yet. So far the crate holds a contact's values, its tables, and adding,
changing, deleting, reading and searching contacts; merging, pages and MCP tools follow. Report vulnerabilities as described in
[SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-contacts/blob/main/SECURITY.md).

## A contact's values

Each value is a type made only by parsing the text people enter, so a value that isn't valid can't be stored, and two
ways of writing the same value are one:

| Type | Standard | Example |
|---|---|---|
| `ContactKind` | vCard 4.0 `KIND` (RFC 6350) | `Person` is stored as `individual`, `Organization` as `org` |
| `EmailAddress` | RFC 5321/5322, RFC 6531, UTS #46 | `Taylor@Bücher.DE` is `Taylor@bücher.de`, or `Taylor@xn--bcher-kva.de` in ASCII |
| `PhoneNumber` | E.164, RFC 3966, libphonenumber's metadata | `040 123456` and `+49 (0) 40 123456` in Germany are both `+4940123456` |
| `CountryCode` | ISO 3166-1 alpha-2 | `de` is `DE`; `XX` and `XK` are refused |

`EmailAddress` writes a domain label in Unicode only when it keeps to the scripts UTS #39 calls highly restrictive and
doesn't look like an ASCII label, such as `раураӏ` in Cyrillic alone; any other label, such as `pаypal` with a Cyrillic
`а`, stays in its ASCII form, as browsers show it. It accepts what the framework's `email` rule accepts, with spaces
around it ignored. A text that doesn't parse answers with a `ParseError`, whose message is one of `MESSAGES`, under the
name an application translates it by.

## Contacts in the application's database

`ContactsServiceProvider` adds the tables to the application's migrations: `contacts`, and `contact_emails`,
`contact_phones` and `contact_addresses` with a contact's lists, each entry at its position, `contact_affiliations`
with the people of organizations, and `contact_merges` with the keys of merged contacts. The first entry is the one to
use; of the postal addresses, the first of each kind. On PostgreSQL the migration creates the `pg_trgm` extension, so
the application's migrations need a database user with the `CREATE` privilege on the database, as its owner has:
since PostgreSQL 13 `pg_trgm` is a trusted extension, which needs no superuser. A login without that privilege, such as
one the application only reads and writes with, is refused.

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

Each change runs in one transaction that first locks the contact's row, then checks, then writes. A change made on an
older version is refused with `Stale`, which answers `409 Conflict` and carries the contact as it is now; a contact that
isn't there answers `404` before its input is read; input that doesn't pass answers `422` with each message under its
field, such as `emails.1.address`. `ContactCreated`, `ContactUpdated` and `ContactDeleted` tell the application;
a listener with `#[listener(at_dispatch)]` runs in the change's transaction, and its error undoes the change. To refuse
a deletion, such as of a contact that is still a customer, listen to `DeletingContact`: it comes before anything is
deleted, and a listener's error, such as `DeletionRefused::because("…")` (`409`), keeps the contact. A table of the
application that points at contacts with `ON DELETE RESTRICT` stays the net under it.

A search ignores case and accents and reads `ß` as `ss`: `muller` and `mueller` find `Müller`. Only the first ten
words of its text count, each with its first hundred characters, so that no text keeps the database busy. A word of digits finds a
phone number however it was written, also with the default country's trunk prefix: `040 123` finds `+49 40 123456`.
Contacts come in the order of their names, family name first, and among equal names in the order they were added.

Names, notes and the lines of a postal address are `PersonalText`, which reads as a `str`. The debug output of a
contact, of its events and of a `WrittenContact` shows nothing personal, so that logging one doesn't log the person.

### People at organizations

A person has places at organizations, an organization its people, each a row of `contact_affiliations` with the
person's function. Only a person is placed, and only at an organization; a contact with places keeps its kind, and
`update` refuses to change it under `kind`. `affiliate` and `unaffiliate` lock both contacts, the lower key first, and
leave their versions as they are: a place is no part of a contact's form. `AffiliationChanged` tells the application,
with the place before and after. A contact read comes with an organization's first 50 people (`PEOPLE_LOADED`) and
with `people.count()`, how many it has; `people_at(organization).paginate(per_page)` reads them all, a page at a time.

### Merging

`merge` locks both contacts, the lower key first, so two merges of the same contacts, even in opposite directions,
wait for each other instead of deadlocking. It refuses a contact merged with itself and a person merged with an
organization (`422` under `from`), and a contact changed since it was seen (`409`, `Stale`). Nothing is lost: names
`into` lacks come from `from`, the notes are joined below a line `---` (once when they are the same), the email
addresses, phone numbers and postal addresses of `from` that `into` doesn't have come after its own, and the places
and people of `from` move to `into`, a place both have at the same organization kept once. The lists may then be
longer than `update` accepts.

Before anything is written, `MergingContacts` comes with both contacts, in the merge's transaction: the application
points its rows at `from` to `into` there, such as `customers.contact_id`, or refuses with
`MergeRefused::because("…")` (`409`), which keeps both contacts as they are. Then `from` is deleted, its key and those
of contacts merged into it before lead to `into`, and `ContactsMerged` tells the application what went and what
stayed. A merge can't be undone.

An application points at a contact, never at an entry of its lists: an `update` writes the entries anew, so a
stored `delivery_address_id` would point at nothing after the next one.

Write contacts only through these functions: they keep the columns a search and the order read from.

## Limitations

- On PostgreSQL a search uses a trigram index. MySQL, MariaDB and SQLite have no index for a search inside words and
  read every contact; with tens of thousands of contacts, use PostgreSQL.
- Contacts are sorted by their folded names in the database's collation: names with punctuation or in different
  scripts may come in another order on another database.
- A label in Cyrillic that looks like an ASCII one is shown in Unicode under a Cyrillic top-level domain, as browsers
  show it: `a@раураӏ.com.рф` appears as `a@раураӏ.com.рф`, which reads like `paypal.com` followed by `.рф`.

- `EmailAddress` refuses one kind of address the framework's `email` rule accepts: one with a character that can't be
  seen or that turns the text around, such as a zero-width space or a right-to-left override, as it would show as
  another address.
- `PhoneNumber` reads digits in ASCII only: full-width digits (`０４０`) and Arabic-Indic digits (`٠٤٠`), which
  libphonenumber itself reads, are refused by phonenumber 0.3.10.
- A phone number dialed with `00` is refused as ambiguous when it reads as two different numbers in use: where the
  default country's international prefix takes a carrier's digit or isn't `00`, as in Colombia and Nigeria (`009`),
  Guyana and Mongolia (`001`), Hong Kong, Thailand, Singapore, Cambodia, Indonesia, Brazil, South Korea or Taiwan,
  `001 212 …` can be `+1 212 …` or `+212 …`. Written with `+`, it is read. Elsewhere, Europe included, no number in
  use is refused this way.
- The first phone number read loads libphonenumber's metadata, which takes about 100 ms; every one after it takes
  microseconds.

## Developing

`cargo fmt --all`, `cargo clippy --all-targets --all-features --locked -- -D warnings`,
`cargo test --all-features --locked` with `DATABASE_URL` naming a PostgreSQL, MySQL, MariaDB or SQLite database,
`cargo deny check`. `scripts/rust-like-ci.sh` runs CI's Rust and database jobs in Docker with the Rust CI pins.

## License

MIT
