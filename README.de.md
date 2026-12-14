# Laravel Rust Contacts

Ein Adressbuch für Laravel-for-Rust-Anwendungen: Personen und Organisationen mit ihren E-Mail-Adressen,
Telefonnummern und Anschriften, in der eigenen Datenbank der Anwendung.

Dies ist ein Community-Paket. Es wird nicht von Laravel gemacht, gepflegt oder empfohlen. English: [README.md](README.md)

**In Entwicklung.** Es ist noch nichts veröffentlicht. Bisher enthält die Crate die Werte eines Kontakts, seine
Tabellen und das Anlegen, Ändern, Löschen, Lesen und Suchen von Kontakten; Zusammenführen, Seiten und MCP-Werkzeuge
folgen. Sicherheitslücken bitte melden, wie in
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

## Kontakte in der Datenbank der Anwendung

`ContactsServiceProvider` nimmt die Tabellen in die Migrationen der Anwendung auf: `contacts` sowie `contact_emails`,
`contact_phones` und `contact_addresses` mit den Listen eines Kontakts, jeder Eintrag an seiner Position. Der erste
Eintrag ist der, den man nimmt; bei den Anschriften der erste jeder Art. Auf PostgreSQL legt die Migration die
Erweiterung `pg_trgm` an. Die Migrationen der Anwendung brauchen dort also einen Datenbanknutzer mit dem Recht `CREATE` auf
die Datenbank, wie ihr Eigentümer es hat: Seit PostgreSQL 13 ist `pg_trgm` eine vertrauenswürdige Erweiterung, die
keinen Superuser braucht. Ein Login ohne dieses Recht, etwa eines, mit dem die Anwendung nur liest und schreibt, wird
abgelehnt.

```rust
providers.add(ContactsServiceProvider::new().default_country(CountryCode::parse("AT")?));
```

Das Land ist das, zu dem eine Telefonnummer ohne Ländervorwahl gehört; ohne Angabe Deutschland.

| Funktion | Was sie tut |
|---|---|
| `create(written)` | Legt einen `WrittenContact` an und nennt andere Kontakte mit einer seiner E-Mail-Adressen oder Telefonnummern als `possible_duplicates` |
| `update(id, seen_version, written)` | Macht den Kontakt zu dem, was `written` enthält, Listen eingeschlossen, wenn er noch auf `seen_version` steht; die Einträge seiner Listen werden neu geschrieben, mit neuen `id`s |
| `delete(id, seen_version)` | Löscht den Kontakt mit seinen Listen, wenn er noch auf `seen_version` steht |
| `find(id)`, `find_many(&ids)` | Liest Kontakte mit ihren Listen: vier Abfragen je tausend Schlüssel, egal wie viele Kontakte |
| `with_email(&address)` | Die Kontakte mit einer E-Mail-Adresse, in beliebiger Schreibung |
| `search("müller 040").kind(..).page(..).paginate(25)` | Eine Seite der Kontakte, in denen jedes Wort des Texts vorkommt |

Jede Änderung läuft in einer Transaktion, die zuerst die Zeile des Kontakts sperrt, dann prüft, dann schreibt. Eine
Änderung auf einer älteren Version wird mit `Stale` abgelehnt; das antwortet `409 Conflict` und trägt den Kontakt, wie
er jetzt ist. Ein Kontakt, den es nicht gibt, antwortet `404`, bevor seine Eingabe gelesen wird; eine Eingabe, die
nicht besteht, antwortet `422` mit jeder Meldung unter ihrem Feld, etwa `emails.1.address`. `ContactCreated`,
`ContactUpdated` und `ContactDeleted` sagen es der Anwendung; ein Listener mit `#[listener(at_dispatch)]` läuft in der
Transaktion der Änderung, und sein Fehler macht sie rückgängig. Wer ein Löschen absagen will, etwa weil der Kontakt
noch Kunde ist, hört auf `DeletingContact`: Es kommt, bevor etwas gelöscht wird, und der Fehler eines Listeners, etwa
`DeletionRefused::because("…")` (`409`), lässt den Kontakt stehen. Eine Tabelle der Anwendung, die mit
`ON DELETE RESTRICT` auf Kontakte zeigt, bleibt das Netz darunter.

Eine Suche übergeht Groß- und Kleinschreibung und Akzente und liest `ß` als `ss`: `muller` und `mueller` finden
`Müller`. Nur die ersten zehn Wörter ihres Texts zählen, jedes mit seinen ersten hundert Zeichen, damit kein Text die
Datenbank lange beschäftigt. Ein Wort aus Ziffern findet eine Telefonnummer, wie sie auch geschrieben wurde, auch mit der
Verkehrsausscheidungsziffer des Standardlands: `040 123` findet `+49 40 123456`. Die Kontakte kommen in der Reihenfolge
ihrer Namen, Nachname zuerst, bei gleichen Namen in der Reihenfolge, in der sie angelegt wurden.

Namen, Notizen und die Zeilen einer Anschrift sind `PersonalText`, das sich wie ein `str` liest. Die Debug-Ausgabe
eines Kontakts, seiner Ereignisse und eines `WrittenContact` zeigt nichts Persönliches; wer eines davon loggt, loggt
also nicht die Person.

Eine Anwendung zeigt auf einen Kontakt, nie auf einen Eintrag seiner Listen: `update` schreibt die Einträge neu, eine
gespeicherte `delivery_address_id` zeigte nach dem nächsten ins Leere.

Kontakte nur über diese Funktionen schreiben: Sie pflegen die Spalten, aus denen Suche und Reihenfolge lesen.

## Grenzen

- Auf PostgreSQL nutzt eine Suche einen Trigramm-Index. MySQL, MariaDB und SQLite haben keinen Index für eine Suche
  innerhalb von Wörtern und lesen jeden Kontakt; bei Zehntausenden Kontakten PostgreSQL nehmen.
- Kontakte werden nach ihren gefalteten Namen in der Sortierung der Datenbank geordnet: Namen mit Satzzeichen oder in
  verschiedenen Schriften können auf einer anderen Datenbank anders stehen.
- Ein kyrillisches Label, das wie ein ASCII-Label aussieht, erscheint unter einer kyrillischen Top-Level-Domain in
  Unicode, wie Browser es zeigen: `a@раураӏ.com.рф` erscheint als `a@раураӏ.com.рф` und liest sich wie `paypal.com`
  mit `.рф` dahinter.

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
`cargo test --all-features --locked` mit `DATABASE_URL` auf eine PostgreSQL-, MySQL-, MariaDB- oder SQLite-Datenbank,
`cargo deny check`. `scripts/rust-like-ci.sh` führt den Rust-Job und die Datenbank-Jobs der CI in Docker mit der dort
festgelegten Rust-Version aus.

## Lizenz

MIT
