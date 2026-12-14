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
| `PhoneNumber` | E.164, RFC 3966, Metadaten von libphonenumber | `040 123456` und `+49 (0) 40 123456` sind in Deutschland beide `+4940123456` |
| `CountryCode` | ISO 3166-1 alpha-2 | `de` ist `DE`; `XX` und `XK` werden abgelehnt |

`EmailAddress` schreibt ein Domain-Label nur dann in Unicode, wenn es bei den Schriften bleibt, die UTS #39 „highly
restrictive“ nennt, und nicht wie ein ASCII-Label aussieht, etwa `раураӏ` ganz in Kyrillisch; jedes andere, etwa
`pаypal` mit kyrillischem `а`, bleibt in ASCII, wie Browser es zeigen. Es nimmt an, was die Framework-Regel `email`
annimmt; Leerzeichen davor und danach zählen nicht. Ein Text, der sich nicht einlesen lässt, antwortet mit einem
`ParseError`, dessen Meldung in `MESSAGES` steht, unter dem Namen, über den eine Anwendung sie übersetzt.

## Grenzen

- `EmailAddress` lehnt eine Art Adresse ab, die die `email`-Regel des Frameworks annimmt: eine mit einem Zeichen, das
  man nicht sieht oder das den Text umdreht, etwa ein Leerzeichen ohne Breite oder ein Rechts-nach-links-Override, weil
  sie als andere Adresse erschiene.
- `PhoneNumber` liest nur ASCII-Ziffern: Ziffern voller Breite (`０４０`) und arabisch-indische Ziffern (`٠٤٠`), die
  libphonenumber selbst liest, lehnt phonenumber 0.3.10 ab.
- Eine mit `00` gewählte Telefonnummer wird als mehrdeutig abgelehnt, wenn sie zwei verschiedene Nummern in Gebrauch
  ergibt: Wo die internationale Vorwahl des Standardlands eine Ziffer des Netzbetreibers mitnimmt oder nicht `00`
  ist, etwa in Kolumbien und Nigeria (`009`), Guyana und der Mongolei (`001`), Hongkong, Thailand, Singapur,
  Kambodscha, Indonesien, Brasilien, Südkorea oder Taiwan, kann `001 212 …` `+1 212 …` oder `+212 …` sein. Mit `+`
  geschrieben wird sie gelesen. Anderswo, Europa eingeschlossen, wird so keine Nummer in Gebrauch abgelehnt.
- Die erste gelesene Telefonnummer lädt die Metadaten von libphonenumber, was etwa 100 ms dauert; jede weitere dauert
  Mikrosekunden.

## Entwickeln

`cargo fmt --all`, `cargo clippy --all-targets --all-features --locked -- -D warnings`,
`cargo test --all-features --locked`, `cargo deny check`. `scripts/rust-like-ci.sh` führt den Rust-Job der CI in
Docker mit der dort festgelegten Rust-Version aus.

## Lizenz

MIT
