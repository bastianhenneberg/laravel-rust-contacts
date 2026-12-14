# Laravel Rust Contacts

An address book for Laravel for Rust applications: people and organizations with their email addresses, phone numbers
and postal addresses, in the application's own database.

This is a community package. It is not made, maintained or endorsed by Laravel. Deutsch: [README.de.md](README.de.md)

**In development.** Nothing is released yet. So far the crate holds a contact's values; tables, search, merging,
pages and MCP tools follow. Report vulnerabilities as described in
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

## Limitations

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
`cargo test --all-features --locked`, `cargo deny check`. `scripts/rust-like-ci.sh` runs CI's Rust job in Docker with
the Rust CI pins.

## License

MIT
