# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows [Semantic Versioning](https://semver.org).

## Unreleased

### Added

- The values of a contact as types, each made only by parsing: `ContactKind` (a person or an organization, stored as
  vCard's `KIND`), `EmailAddress` (as the framework's `email` rule accepts it, with its domain in one form),
  `PhoneNumber` (E.164 and international form, from libphonenumber's metadata; in JSON its `tel:` URI in E.164 form,
  such as `tel:+16502530000;ext=12`, which stays the same when the metadata groups a number otherwise) and `CountryCode`
  (ISO 3166-1 alpha-2).
- `ParseError` and `MESSAGES`: the errors of those values under their names, for an application's translations.
