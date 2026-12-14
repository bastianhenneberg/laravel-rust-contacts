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
| `PhoneNumber` | E.164, libphonenumber's metadata | `040 123456` and `+49 (0) 40 123456` in Germany are both `+4940123456` |
| `CountryCode` | ISO 3166-1 alpha-2 | `de` is `DE`; `XX` and `XK` are refused |

`EmailAddress` accepts what the framework's `email` rule accepts, with spaces around it ignored. A text that doesn't
parse answers with a `ParseError`, whose message is one of `MESSAGES`, under the name an application translates it by.

## Limitations

- A phone number dialed abroad with the default country's international prefix, such as `0039 06 …` from Germany, is
  refused when its own country keeps a leading `0` (Italy): phonenumber 0.3.10 drops that `0`. Written with `+39`, it
  is read correctly.

## Developing

`cargo fmt --all`, `cargo clippy --all-targets --all-features --locked -- -D warnings`,
`cargo test --all-features --locked`, `cargo deny check`. `scripts/rust-like-ci.sh` runs CI's Rust job in Docker with
the Rust CI pins.

## License

MIT
