# laravel-rust-contacts

An open-source Laravel for Rust package for an address book: people and organizations with their email addresses,
phone numbers and postal addresses, in the application's own database, with pages and MCP tools for the people the
application lets use them. The crate is meant to be read and reused by others, so it is held to library standards, not
application standards. It follows the `laravel-rust-packages` pattern of all our packages: a headless core, optional
features for the pages and MCP, one switch, the same layout, CI and README as the others.

## Layout

- The crate is the repository root: `src/`, tests of the public API in `tests/`, inner workings in the modules' own
  tests.
- `.agents/skills/` — agent skills (see Skills below).

## Commands

- Lint: `cargo clippy --all-targets --all-features --locked -- -D warnings`
- Test: `cargo test --all-features --locked`, against the database `DATABASE_URL` names: PostgreSQL, MySQL, MariaDB
  or SQLite (`-- --test-threads=1`), each test on a copy of its own. The SQL is meant for all four; CI tests each.
- Format: `cargo fmt --all`
- Docs: `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --features laravel-rust/database-postgres --locked`
- Package: `cargo package --locked --features laravel-rust/database-postgres` (the framework's database crate needs a
  driver to build)
- Dependencies: `cargo deny check`; `scripts/deny-like-ci.sh` runs it as CI does (needs Docker). `cargo shear
  --deny-warnings --locked` finds crates nothing uses.
- Every combination of the features: `scripts/check-features.sh` lints the library and its tests with each, as CI's
  job Features.
- CI's Rust: `scripts/rust-like-ci.sh` runs the Rust, Core alone, Features and database jobs with the Rust CI pins
  (`.github/rust-version`), in Docker, against databases of its own. Run it on a clean checkout: `cargo package` refuses
  uncommitted changes.

## Skills

Load the relevant skill under `.agents/skills/` (Claude Code finds them through `.claude/skills`; `skills-lock.json`
pins the ones installed with `npx skills add`):

- `writing-laravel-rust-apps` — locating the version-matched framework docs (`node scripts/docs-path.mjs`), structure and
  Rust style. Never guess a Laravel for Rust API from Laravel for PHP.
- `database-and-models`, `validation-and-input`, `auth-and-authorization`, `inertia-frontend`,
  `testing-laravel-rust-apps` — the framework parts this crate builds on.
- `rust-best-practices` — general Rust: borrowing, errors, clippy, docs.

When skills disagree, the Laravel for Rust skills win for anything the framework covers.

## Rules for the crate

- Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html) and the
  [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/). The public API reads like Laravel's:
  names say the effect, no boolean arguments, every public item documented.
- Lints live in `Cargo.toml` (the Pragmatic Rust Guidelines' set, plus: no `unsafe`, no
  `unwrap`/`expect`/`panic!`/`todo!` outside tests, no `#[allow]`); `lib.rs` adds `missing_docs` and
  `missing_debug_implementations`. Fix a lint rather than silencing it; when silencing is right, use
  `#[expect(.., reason = "..")]`.
- Standards first: a value follows its standard (RFC 5321/5322/6531 and UTS #46 for email addresses, E.164 with
  libphonenumber's metadata for phone numbers, ISO 3166-1 for countries, vCard 4.0, RFC 6350, for a contact's kind),
  and a test names the case the standard decides.
- A value is a type made only by parsing, never a string checked later: what isn't valid can't be stored, and two ways
  of writing the same value are one.
- Every text the package answers with goes through `laravel::lang`, its English as the key, and its German is in
  `lang/de.json`.
- The package knows nothing of an application's roles, customers or files: who may do what, and what else points at
  a contact, the application answers through the package's traits and events.
- Every new dependency is justified (license, maintenance, why the framework doesn't cover it) in a comment next to
  it; `cargo deny check` stays green, and an ignored advisory says why and when it goes.
- Every change of a contact keeps one order: transaction, lock the contact's row, read, check, write. An MCP tool that
  changes something locks the contacts it names before it asks the application who may do it: a read in the transaction
  the MCP server opens, before the lock, would fix what MySQL's and MariaDB's transaction sees, and SQLite's read, to
  the time before the change it waits for. A place at an organization is guarded by the organization's lock: a merge or
  a deletion locks the organizations of a person's places before the person, as placing someone locks the organization
  before the person (MySQL and MariaDB lock the person when a place moves), each in the order of their keys, after
  reading which they are on a connection outside the transaction. Tests with `db::listen` hold the order, and the
  ignored tests in `tests/contacts/concurrency.rs` run changes at the same time on each database, in CI and with
  `scripts/concurrency.sh`.
- The database checks each kind column against the variants of its enum (`contacts_kind_check` and the entries'
  `*_kind_check`). A new variant of `ContactKind`, `EmailKind`, `PhoneKind` or `AddressKind`, which are
  `#[non_exhaustive]` for it, comes with a new migration that replaces the check; the old migrations stay as they are.
- No dead code, leftovers or comments that narrate the code; comments only for a non-obvious *why*.
- Every text exists in English and German.
- The country codes in `src/country.rs` follow Debian's iso-codes (`iso_3166-1.json`), which follows the ISO 3166
  Maintenance Agency. When a release of iso-codes assigns or withdraws a code, update `ASSIGNED` and its version in
  the comment above it, and name the change in `CHANGELOG.md`; the tests check that the list stays sorted and complete.
- Semver: anything public (types, functions, routes, page props, translation keys, tables) changes only in a new minor
  version while the crate is 0.x, with a `CHANGELOG.md` entry.
