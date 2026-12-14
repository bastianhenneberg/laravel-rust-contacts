# Laravel Rust Contacts

Ein Adressbuch für Laravel-for-Rust-Anwendungen: Personen und Organisationen mit ihren E-Mail-Adressen,
Telefonnummern und Anschriften, in der eigenen Datenbank der Anwendung.

Dies ist ein Community-Paket. Es wird nicht von Laravel gemacht, gepflegt oder empfohlen. English: [README.md](README.md)

**In Entwicklung.** Es ist noch nichts veröffentlicht. Bisher enthält die Crate die Werte eines Kontakts; Tabellen,
Suche, Zusammenführen, Seiten und MCP-Werkzeuge folgen. Sicherheitslücken bitte melden, wie in
[SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-contacts/blob/main/SECURITY.md) beschrieben.

## Die Werte eines Kontakts

Jeder Wert ist ein Typ, der nur durch Einlesen des eingegebenen Texts entsteht. Ein ungültiger Wert lässt sich so
nicht speichern, und zwei Schreibweisen desselben Werts sind ein Wert:

| Typ | Standard | Beispiel |
|---|---|---|
| `ContactKind` | vCard 4.0 `KIND` (RFC 6350) | `Person` wird als `individual` gespeichert, `Organization` als `org` |
| `EmailAddress` | RFC 5321/5322, RFC 6531, UTS #46 | `Taylor@Bücher.DE` ist `Taylor@bücher.de`, in ASCII `Taylor@xn--bcher-kva.de` |
| `PhoneNumber` | E.164, Metadaten von libphonenumber | `040 123456` und `+49 (0) 40 123456` sind in Deutschland beide `+4940123456` |
| `CountryCode` | ISO 3166-1 alpha-2 | `de` ist `DE`; `XX` und `XK` werden abgelehnt |

`EmailAddress` nimmt an, was die Framework-Regel `email` annimmt; Leerzeichen davor und danach zählen nicht. Ein Text,
der sich nicht einlesen lässt, antwortet mit einem `ParseError`, dessen Meldung in `MESSAGES` steht, unter dem Namen,
über den eine Anwendung sie übersetzt.

## Grenzen

- Eine Telefonnummer, die mit der internationalen Vorwahl des Standardlands gewählt ist, etwa `0039 06 …` aus
  Deutschland, wird abgelehnt, wenn ihr Land eine führende `0` behält (Italien): phonenumber 0.3.10 lässt diese `0`
  weg. Mit `+39` geschrieben wird sie richtig gelesen.

## Entwickeln

`cargo fmt --all`, `cargo clippy --all-targets --all-features --locked -- -D warnings`,
`cargo test --all-features --locked`, `cargo deny check`. `scripts/rust-like-ci.sh` führt den Rust-Job der CI in
Docker mit der dort festgelegten Rust-Version aus.

## Lizenz

MIT
