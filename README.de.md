# Laravel Rust Contacts

Ein Adressbuch für Anwendungen mit [Laravel for Rust](https://laravel.com/rust/docs): Personen und Organisationen mit
ihren E-Mail-Adressen, Telefonnummern und Anschriften, in der eigenen Datenbank der Anwendung.

Dies ist ein Community-Paket. Es wird nicht von Laravel gemacht, gepflegt oder empfohlen. English:
[README.md](https://github.com/bastianhenneberg/laravel-rust-contacts/blob/main/README.md).

**Frühe Version.** Das Paket ist jung, seine API kann sich vor 1.0 noch ändern. Die Versionen folgen semver: Eine
Änderung, die Ihren Code bricht, kommt mit einer neuen Minor-Version (0.x) und einem Hinweis in CHANGELOG.md. Dazu
gehört, was Ihr Code neben der Rust-API liest und schreibt: das JSON, mit dem Routen und Werkzeuge antworten, Namen und
Argumente der MCP-Werkzeuge, die englischen Texte der Meldungen als Schlüssel ihrer Übersetzung, die Props der Seiten
und die Tabellen und Spalten, die eigene Abfragen und Fremdschlüssel nutzen. Sicherheitslücken bitte vertraulich melden,
wie in [SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-contacts/blob/main/SECURITY.md) beschrieben.

```rust,ignore
use laravel_rust_contacts::ContactsServiceProvider;

providers.add(ContactsServiceProvider::new());
routing.web(|route| route.prefix("/crm").group(laravel_rust_contacts::routes::<User>));
```

- **Werte, die nicht falsch sein können.** Art, E-Mail-Adressen, Telefonnummern und Länder eines Kontakts sind Typen,
  die nur durch Einlesen entstehen: `040 123456` und `+49 (0) 40 123456` sind eine Nummer, gespeichert in E.164.
- **Eine Suche, die Menschen findet.** Groß- und Kleinschreibung und Akzente zählen nicht, `mueller` findet `Müller`,
  eine Nummer wird gefunden, wie auch immer sie geschrieben wurde, gleich auf PostgreSQL, MySQL, MariaDB und SQLite.
- **Keine verlorene Änderung.** Jede Änderung nennt die Version, auf der sie gemacht wurde, sperrt den Kontakt und wird
  abgelehnt, wenn ihn inzwischen jemand geändert hat.
- **Die Anwendung behält das Wort.** Typisierte Ereignisse in der Transaktion der Änderung: ein Löschen ablehnen, die
  eigenen Zeilen nach dem Zusammenführen auf den bleibenden Kontakt zeigen lassen, das Audit-Log schreiben.
- **Zusammenführen und Export.** Zwei Kontakte werden einer, ohne dass etwas verloren geht; ein Kontakt geht ganz als
  vCard 4.0 oder JSContact hinaus, für eine Anfrage nach der DSGVO.
- **Ihre Benutzer, Ihre Regeln.** Das Paket kennt keine Rollen: Der Benutzertyp der Anwendung sagt, wer was darf,
  gefragt, bevor eine Eingabe gelesen wird.
- **Seiten, JSON, Konsole und MCP.** Dieselben Funktionen hinter den Inertia-Seiten, den JSON-Antworten, den Befehlen
  `contacts:*` und, mit `mcp`, den Werkzeugen für MCP-Clients.

## Voraussetzungen

- Rust 1.99 oder neuer
- `laravel-rust` 0.7 mit einem Datenbanktreiber und der Tabelle `features` (`laravel::feature::table!()`), in der der
  Schalter steht
- PostgreSQL, MySQL 8.4, MariaDB 11.8 oder SQLite; die Tests laufen auf allen. Auf PostgreSQL brauchen die Migrationen
  einen Datenbankbenutzer, der die Erweiterung `pg_trgm` anlegen darf (siehe
  [Kontakte in der Datenbank der Anwendung](#kontakte-in-der-datenbank-der-anwendung))
- Mit `ui`: `laravel-rust-wayfinder` 0.6 in der Anwendung, für die Typen der Seiten, `react` 19, `@inertiajs/react` 3
  und die [shadcn/ui](https://ui.shadcn.com)-Komponenten `alert`, `badge`, `button`, `dialog`, `field`, `input`,
  `select` und `textarea`
- Mit `mcp`: [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access) 0.16

| Feature | Vorgabe | Was es tut |
| --- | --- | --- |
| `ui` | nein | Die Seiten, mit Inertia gerendert, ihre Props in Rust typisiert für `wayfinder:generate`, und `laravel contacts:ui`. Ohne es antworten dieselben Routen mit JSON. |
| `typescript` | nein | `ts_rs::TS` für die Typen, die die Seiten zeigen, mit dem Präfix `Contacts` (`ContactsListed`, `ContactsShown`, …), für eine Anwendung, die eigene Seiten gegen das JSON schreibt. `ui` bringt es mit. |
| `mcp` | nein | Die Werkzeuge des Adressbuchs für MCP-Clients, auf `laravel-rust-mcp-access`. |

## 1. Installieren

Das Paket liegt nicht auf crates.io: Man bezieht es aus seinem Repository, am Tag eines Releases.

```sh
cargo add laravel-rust-contacts --git https://github.com/bastianhenneberg/laravel-rust-contacts --tag v0.10.1                   # Werte, Tabellen, Funktionen, JSON-Routen, Konsole
cargo add laravel-rust-contacts --git https://github.com/bastianhenneberg/laravel-rust-contacts --tag v0.10.1 --features ui     # mit den Seiten
cargo add laravel-rust-contacts --git https://github.com/bastianhenneberg/laravel-rust-contacts --tag v0.10.1 --features ui,mcp # und den Werkzeugen für MCP-Clients
```

Mit `ui` danach `laravel contacts:ui` ausführen: Der Befehl schreibt die Seiten nach `resources/js` (siehe
[Seiten](#seiten)). Fehlt eine shadcn/ui-Komponente, die sie brauchen, schreibt er nichts und nennt die fehlenden, etwa:

```sh
npx shadcn@latest add alert badge button dialog field input select textarea
```

## 2. Den Provider registrieren

```rust,ignore
use laravel_rust_contacts::{ContactsServiceProvider, CountryCode};

Application::configure().with_providers(|providers| {
    providers.add(ContactsServiceProvider::new());
});
```

Eine Telefonnummer ohne Landesvorwahl gehört nach Deutschland, solange kein anderes Land genannt ist:
`ContactsServiceProvider::new().default_country(CountryCode::parse("AT")?)`.

## 3. Migrieren

```sh
laravel migrate
```

Das legt `contacts`, `contact_emails`, `contact_phones`, `contact_urls`, `contact_addresses`, `contact_affiliations`,
`contact_merges` und `contact_email_blocks` an, auf PostgreSQL dazu die Erweiterung `pg_trgm`.

## 4. Benutzer anbinden

`ContactsUser` für den Benutzertyp umsetzen. Das Paket fragt ihn auf jeder Route, in jedem Werkzeug und auf jeder
Seite, bevor es eine Eingabe liest; ein entzogenes Recht wirkt so sofort. Mit
[`laravel-rust-permissions`](https://crates.io/crates/laravel-rust-permissions) je Recht eine Berechtigung erklären und
die Gruppe in den Katalog aufnehmen:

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

Jede Beschriftung ist der englische Text der Berechtigung. Übersetzt wird sie in `lang/<locale>.json` der Anwendung,
mit diesem Text als Schlüssel, etwa `"View contacts": "Kontakte ansehen"`.

`ContactAbility` ist `#[non_exhaustive]`: Ein Recht, das eine spätere Version hinzufügt, wird abgelehnt, bis die
Anwendung es nennt. Jede Route verlangt `View`, weil jede mit Kontakten antwortet; eine Rolle, die Kontakte ändern darf,
braucht also auch `contacts.view`. `links` und `export_sections` haben eine Vorgabe;
[Wer was darf](#wer-was-darf) sagt, wofür sie da sind.

## 5. Was nur die Anwendung weiß

Wohin das Adressbuch kommt und hinter welches Präfix, entscheidet die Anwendung:

```rust,ignore
routing.web(|route| {
    route.prefix("/crm").group(laravel_rust_contacts::routes::<User>);
});
```

Unter dem Präfix liegen `/contacts` und die Routen, die [Die Routen](#die-routen) aufzählt. Sie melden Gäste über das
`Authenticate` des Frameworks an und antworten `403`, wem `may` es verweigert. Ein Client, der JSON verlangt, bekommt
JSON, mit oder ohne `ui`.

`laravel_rust_contacts::menu::<User>().await?` liefert die Seite des Adressbuchs für das Menü, mit dem
Beschriftungsschlüssel `contacts.title`, Link und Schalter, solange das Adressbuch eingeschaltet ist; zeigen, wem
`may(ContactAbility::View)` Ja sagt.

Mit `ui` die Tabelle der Anwendung einmal um jede Seite an die Seiten geben, etwa in der Komponente, die auch den
anderen Paketen ihre Tabelle gibt; die Importe sind die des React-Starter-Kits. Die beschreiben ihre Filter als Daten,
eine Suche und Auswahlen, damit die Tabelle sie als ihre eigenen zeichnet:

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

Die Texte der Toasts, die die Seiten zeigen, `toasts` aus `@/vendor/contacts/toasts`, dort laden, wo die Anwendung ihre
Toasts zeigt, wie für die anderen Pakete. Danach `laravel wayfinder:generate` ausführen.

## 6. Übersetzen

Die Seiten bringen ihre Texte auf Deutsch und Englisch mit. Was der Server sagt, die Prüfung eines Felds, ein Konflikt
und die Beschreibungen der Werkzeuge, kommt in der Sprache der Anfrage, `APP_LOCALE` oder `lang::set_locale` des
Frameworks:

- Deutsch bringt das Paket mit, `lang/de.json`. Für eine weitere Sprache oder eigenen Wortlaut kommt der englische Text
  in die eigene `lang/<locale>.json`, die vor der des Pakets gilt.
- Die Beschriftung des Menüs ist der Schlüssel `contacts.title`: ihn in den Übersetzungen nennen und seine Gruppe mit
  den Seiten teilen.
- Die Beschriftungen der Rechte, `permissions.groups.contacts`, `permissions.contacts.view` und die anderen, gehören der
  Anwendung, wie die aller ihrer Rechte.

Das Adressbuch ist von Anfang an eingeschaltet. Der [Schalter](#der-schalter) schaltet seine Routen und Werkzeuge aus.

## Die Werte eines Kontakts

Jeder Wert ist ein Typ, der nur durch Einlesen des eingegebenen Texts entsteht. Ein ungültiger Wert lässt sich so
nicht speichern, und zwei Schreibweisen desselben Werts sind ein Wert:

| Typ | Standard | Beispiel |
|---|---|---|
| `ContactKind` | vCard 4.0 `KIND` (RFC 6350) | `Person` wird als `individual` gespeichert, `Organization` als `org` |
| `EmailAddress` | RFC 5321/5322, RFC 6531, UTS #46 | `Taylor@Bücher.DE` ist `Taylor@bücher.de`, in ASCII `Taylor@xn--bcher-kva.de` |
| `PhoneNumber` | E.164, RFC 3966, Metadaten von libphonenumber | `040 123456` und `+49 (0) 40 123456` sind in Deutschland beide `+4940123456` |
| `CountryCode` | ISO 3166-1 alpha-2 | `de` ist `DE`; `XX` und `XK` werden abgelehnt |
| `Birthday` | vCard 4.0 `BDAY` (RFC 6350), ISO 8601 | `1985-04-12` und `19850412` sind ein Tag; `--04-12` ist ein Tag ohne Jahr; `1985-02-29` wird abgelehnt |
| `WebAddress` | WHATWG URL Standard | `example.com/Ada` ist `https://example.com/Ada`; `javascript:`, `data:`, `ftp:` und ein Benutzername oder Passwort werden abgelehnt |

`EmailAddress` schreibt ein Domain-Label nur dann in Unicode, wenn es bei den Schriften bleibt, die UTS #39 „highly
restrictive“ nennt, und nicht wie ein ASCII-Label aussieht, etwa `раураӏ` ganz in Kyrillisch; jedes andere, etwa
`pаypal` mit kyrillischem `а`, bleibt in ASCII, wie Browser es zeigen. Es nimmt an, was die Framework-Regel `email`
annimmt; Leerzeichen davor und danach zählen nicht. Ein Text, der sich nicht einlesen lässt, antwortet mit einem
`ParseError`, dessen Meldung ein englischer Satz ist, der Schlüssel ihrer Übersetzung.

## Kontakte in der Datenbank der Anwendung

`ContactsServiceProvider` nimmt die Tabellen in die Migrationen der Anwendung auf: `contacts` sowie `contact_emails`,
`contact_phones`, `contact_urls` und `contact_addresses` mit den Listen eines Kontakts, jeder Eintrag an seiner
Position, `contact_affiliations` mit den Personen der Unternehmen, `contact_merges` mit den Schlüsseln zusammengeführter
Kontakte und `contact_email_blocks` mit den Adressen, an die keine Mail mehr geht (siehe [Gesperrte
Adressen](#gesperrte-adressen)). Der erste Eintrag ist der, den man nimmt; bei den Anschriften der erste jeder Art. Auf
PostgreSQL legt die Migration die Erweiterung `pg_trgm` an. Die Migrationen der Anwendung brauchen dort also einen
Datenbanknutzer mit dem Recht `CREATE` auf die Datenbank, wie ihr Eigentümer es hat: Seit PostgreSQL 13 ist `pg_trgm`
eine vertrauenswürdige Erweiterung, die keinen Superuser braucht. Ein Login ohne dieses Recht, etwa eines, mit dem die
Anwendung nur liest und schreibt, wird abgelehnt.

```rust
providers.add(ContactsServiceProvider::new().default_country(CountryCode::parse("AT")?));
```

Das Land ist das, zu dem eine Telefonnummer ohne Ländervorwahl gehört; ohne Angabe Deutschland.

| Funktion | Was sie tut |
|---|---|
| `create(written)` | Legt einen `WrittenContact` an und nennt andere Kontakte mit einer seiner E-Mail-Adressen oder Telefonnummern als `possible_duplicates` |
| `update(contact.seen(), written)` | Macht den Kontakt zu dem, was `written` enthält, Listen eingeschlossen, wenn er noch auf der gesehenen Version steht; die Einträge seiner Listen werden neu geschrieben, mit neuen `id`s |
| `delete(contact.seen())` | Löscht den Kontakt mit seinen Listen, wenn er noch auf der gesehenen Version steht |
| `affiliate(person, organization, written)` | Ordnet eine Person einem Unternehmen zu, mit einer `WrittenAffiliation`: einer Funktion und ihrem Platz unter dessen Personen, die erste ist die erste Ansprechperson; oder ändert ihren Platz |
| `unaffiliate(person, organization)` | Löst die Person vom Unternehmen |
| `merge(from.seen(), into.seen())` | Führt `from` in `into` zusammen, wenn beide noch auf den gesehenen Versionen stehen, und antwortet mit `into`, wie es danach ist |
| `find(id)`, `find_many(&ids)` | Liest Kontakte mit ihren Listen, Unternehmen und ersten 50 Personen (`people_at` liest alle): sieben Abfragen je tausend Schlüssel, egal wie viele Kontakte; der Schlüssel eines zusammengeführten Kontakts findet den, in den er aufging |
| `resolve(id)` | Der Schlüssel, den ein Kontakt jetzt hat: seiner oder der des Kontakts, in den er zusammengeführt wurde |
| `with_email(&address)` | Die Kontakte mit einer E-Mail-Adresse, in beliebiger Schreibung |
| `search("müller 040").kind(..).page(..).paginate(25)` | Eine Seite der Kontakte, in denen jedes Wort des Texts vorkommt |
| `search("müller").condition()` | Dieselbe Suche als Bedingung auf der Tabelle `contacts`, für die eigenen Zeilen der Anwendung nach ihrem Kontakt: `Customer::contact.exists_where(condition)` |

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
Datenbank lange beschäftigt. Ein Wort aus Ziffern findet eine Telefonnummer, wie sie auch geschrieben wurde, auch mit
der Verkehrsausscheidungsziffer des Standardlands: `040 123` findet `+49 40 123456`. Die Kontakte kommen in der
Reihenfolge ihrer Namen, Nachname zuerst, bei gleichen Namen in der Reihenfolge, in der sie angelegt wurden.
`condition()` findet genau die Kontakte, die die Suche findet, gleich gefaltet und maskiert: So durchsucht eine Liste
der eigenen Datensätze der Anwendung, etwa ihrer Kunden, diese nach ihrem Kontakt wie das Adressbuch, ohne eine zweite
Kopie der Faltung.

Namen, Notizen und die Zeilen einer Anschrift sind `PersonalText`, das sich wie ein `str` liest. Die Debug-Ausgabe
eines Kontakts, seiner Ereignisse und eines `WrittenContact` zeigt nichts Persönliches; wer eines davon loggt, loggt
also nicht die Person.

### Personen in Unternehmen

Eine Person hat Plätze in Unternehmen, ein Unternehmen seine Personen, jeder eine Zeile in `contact_affiliations` mit
der Funktion der Person. Nur eine Person bekommt einen Platz, und nur in einem Unternehmen; ein Kontakt mit Plätzen
behält seine Art, und `update` lehnt den Wechsel unter `kind` ab. `affiliate` und `unaffiliate` sperren beide Kontakte,
das Unternehmen zuerst, und lassen ihre Versionen, wie sie sind: Ein Platz gehört nicht zum Formular eines Kontakts.
`AffiliationChanged` sagt es der Anwendung, mit dem Platz vorher und nachher. Ein gelesener Kontakt bringt die ersten 50
Personen eines Unternehmens mit (`PEOPLE_LOADED`) und `people.count()`, wie viele es hat;
`people_at(organization).paginate(per_page)` liest sie alle, eine Seite nach der anderen, und gibt für eine Person oder
einen Schlüssel ohne Kontakt eine leere Seite.

### Zusammenführen

`merge` sperrt die Unternehmen, bei denen beide Kontakte einen Platz haben, dann beide Kontakte, jeweils den kleineren
Schlüssel zuerst; zwei Zusammenführungen derselben Kontakte, auch in entgegengesetzter Richtung, warten so aufeinander,
statt sich zu verklemmen, und ebenso eine gleichzeitige Änderung ihrer Plätze. `delete` sperrt die Unternehmen einer
Person genauso, vor der Person. Beim Zusammenführen abgelehnt werden ein Kontakt mit sich selbst und eine Person mit
einem Unternehmen (`422` unter `from`) sowie ein Kontakt, der sich geändert hat, seit er gesehen wurde (`409`, `Stale`).
Nichts geht verloren: Namen, die `into` fehlen, kommen aus `from`, die Notizen werden unter einer Linie `---` verbunden
(einmal, wenn sie gleich sind), die E-Mail-Adressen, Telefonnummern und Anschriften von `from`, die `into` noch nicht
hat, kommen hinter seine eigenen, und die Plätze und Personen von `from` ziehen zu `into`; einen Platz, den beide im
selben Unternehmen haben, gibt es danach einmal. Die Listen können dann länger sein, als `update` annimmt.

Bevor etwas geschrieben wird, kommt `MergingContacts` mit beiden Kontakten, in der Transaktion der Zusammenführung:
Dort hängt die Anwendung ihre Zeilen von `from` auf `into` um, etwa `customers.contact_id`, oder lehnt mit
`MergeRefused::because("…")` (`409`) ab, was beide Kontakte stehen lässt. Danach wird `from` gelöscht, sein Schlüssel
und die der früher in ihn zusammengeführten Kontakte führen zu `into`, und `ContactsMerged` sagt der Anwendung, was
ging und was blieb. Eine Zusammenführung lässt sich nicht rückgängig machen.

Eine Anwendung zeigt auf einen Kontakt, nie auf einen Eintrag seiner Listen: `update` schreibt die Einträge neu, eine
gespeicherte `delivery_address_id` zeigte nach dem nächsten ins Leere.

Kontakte nur über diese Funktionen schreiben: Sie pflegen die Spalten, aus denen Suche und Reihenfolge lesen.

Ein Text hält kein Steuerzeichen, etwa NUL, das PostgreSQL nicht speichern kann, oder ein Escape, auf das ein Terminal
reagiert: `422` mit `contacts_text_control_character` unter seinem Feld. Eine Notiz und die Zusatzzeile einer Anschrift
behalten ihre Zeilenumbrüche und Tabs. Ein Name, einer Person wie eines Unternehmens, und eine Position halten auch
keine Bidi-Einbettung, -Überschreibung oder -Isolierung (U+202A bis U+202E, U+2066 bis U+2069), die sie als anderen
Namen zeigte: `contacts_name_turned_around`. Ebenso wenig ein Zeichen, das man nicht sieht, etwa ein Leerzeichen der
Breite null, einen Wortverbinder, einen weichen Trennstrich, einen Zeilentrenner oder einen Hangul-Füller, und sie
bestehen nicht nur aus Zeichen, die für sich nichts zeigen: `contacts_name_invisible_character`. Der Verbinder und der
Nicht-Verbinder der Breite null bleiben, weil persische und indische Namen und Emoji sie brauchen (UAX #31), und eine
Suche übergeht sie: `Ma\u{200D}ria` wird mit `maria` gefunden. NUL und Leerzeichen an beiden Enden eines Texts aus einer
Anfrage schneidet das Framework ab, wie Laravels `TrimStrings`.

Eine Person hat einen Geburtstag (`birthday`) und eine Position (`job_title`), ein Unternehmen keins von beiden
(`contacts_organization_without_personal_details` unter dem Feld, dazu eine Prüfung in der Datenbank). Ein Geburtstag
ist ein Tag, den es gibt, mit oder ohne Jahr, nie in der Zukunft (`contacts_birthday_invalid`,
`contacts_birthday_in_the_future`) und mit einem Jahr ab 1900, damit `0085` als der Vertipper abgelehnt wird, der es ist
(`BIRTHDAY_TOO_EARLY`, `Birthday::EARLIEST_YEAR`); die Datenbank hält ihn in seiner Form, als `1985-04-12` oder
`--04-12`. Jeder Kontakt hat bis zu 20 Webadressen in `urls`, die erste seine Website, jede eine `WebAddress`
(`contacts_web_address_invalid`, `contacts_web_address_listed_twice` unter `urls.{index}`). Eine Webadresse hält kein
Leer-, Steuer- oder unsichtbares Zeichen: Ein unsichtbares im Host verschwände auf dem Weg zu seinem Punycode, und die
Adresse zeigte, wohin sie nicht führt. Eine gespeicherte Adresse, die keine ist, an diesen Funktionen vorbei
geschrieben, wird nicht geladen. Die Suche findet auch die Position; eine Zusammenführung behält Geburtstag und Position
des bleibenden Kontakts, nimmt die des anderen nur, wo er keine hat, und gewinnt die Webadressen, die nur der andere
hat.

### Exportieren

`export(contact, format, by, sections)` schreibt alles, was das Adressbuch über einen Kontakt weiß, in eine Datei, für
eine Auskunft (DSGVO Art. 15) oder die Mitnahme der Daten (Art. 20): Namen, bei einer Person Geburtstag (`BDAY`, in
JSContact `anniversaries`) und Position (`TITLE`, `titles`), E-Mail-Adressen, Telefonnummern, Webadressen (`URL`,
`links`) und Anschriften mit ihrer Art und in ihrer Reihenfolge, die Notiz, bei einer Person ihre Unternehmen mit der
Funktion dort, bei einem Unternehmen seine Personen, und die UIDs der in ihn zusammengeführten Kontakte.
`ExportFormat::VCard` schreibt vCard 4.0 (RFC 6350, mit den Anschriftsarten aus RFC 9554 und dem Ländercode aus RFC
8605), `ExportFormat::JsContact` schreibt JSContact (RFC 9553), beide so abgebildet, wie RFC 9555 das eine ins andere
übersetzt; die beiden sagen also dasselbe, nur einen Zeilenumbruch schreibt die vCard wie RFC 6350 als `\n`, auch einen
als `\r\n` geschriebenen. Der Export eines Unternehmens hält höchstens `PEOPLE_EXPORTED` (10.000) Personen: Eines mit
mehr wird abgelehnt, `422` mit `contacts_export_too_large` unter `id`.

Was die Anwendung über den Kontakt jenseits des Adressbuchs weiß, kommt aus `ContactsUser::export_sections`, jeder
`ExportSection::new(title, lines)` eine eigene Notiz in der Datei, etwa „Kunde K-10023“ mit den Konditionen des
Kunden. Gefragt wird mit dem Benutzer, der exportiert, sie hält also nur, was er sehen darf; Vorgabe: keine.

Bevor der Export hinausgeht, kommt `ContactExported` mit dem Kontakt, dem Format und dem, der exportiert hat,
`ExportedBy::User` oder `ExportedBy::Console`: Dort schreibt die Anwendung ins Audit-Protokoll. Ein Listener, der
scheitert, hält den Export an; so geht kein Export hinaus, den das Protokoll nicht kennt.

Der Export liest seine Listen nacheinander, nicht als einen Stand: Eine Änderung im selben Augenblick kann sich in nur
einigen zeigen. Für den Kontakt, wie er nach der Änderung ist, erneut exportieren.

### Gesperrte Adressen

Eine Adresse, an die keine Mail mehr geht, weil ihr Server Mail endgültig abgelehnt hat oder ihr Inhaber sich beschwert
oder widersprochen hat, wird mit `block_email(&address, reason, since)` gesperrt, viele auf einmal mit `block_emails`.
Der `BlockReason` ist `Bounce`, `Complaint`, `SendingFailure` oder `Other`. Die Sperre gehört zum Postfach, nicht zu
einem Kontakt: Sie gilt für jeden Kontakt, der die Adresse führt, gleich wie sie geschrieben ist (`Ada@Bücher.de` ist
`ada@xn--bcher-kva.de`), und bleibt, wenn ein Kontakt geändert, zusammengeführt oder gelöscht wird. Eine schon gesperrte
Adresse behält ihren ersten Grund und Tag. Was einem Kontakt Mail schickt, nimmt seine Adressen aus
`deliverable_emails(&contact)`, in der Reihenfolge, die der Kontakt bevorzugt, ohne die gesperrten.
`is_blocked(&address)` fragt nach einer beliebigen Adresse, `blocks_among(&addresses)` nach vielen auf einmal, etwa
denen eines Imports, `blocks_of(&contact)` nennt die Sperren eines Kontakts mit Grund und Tag, in einer Abfrage. Die
Seite des Kontakts kennzeichnet eine gesperrte Adresse, JSON und `contacts_show` nennen sie unter `email_blocks`. Für
eine Auskunft nehmen Sie sie in `ContactsUser::export_sections` auf.

`contact_email_blocks` hält den SHA-256 jeder Adresse in ihrer Form `EmailAddress::canonical` (kleingeschrieben, Domain
in ASCII, Buchstaben zusammengesetzt nach Unicode NFC), nicht die Adresse selbst: Die Liste beantwortet, ob eine Adresse
gesperrt ist, ohne eine zu nennen. Der Hash hat kein Salz, damit sich eine Adresse nachschlagen lässt; er ist pseudonym,
nicht anonym. Die Sperre bleibt nach dem Löschen des Kontakts aus berechtigtem Interesse, damit eine Adresse, deren
Inhaber widersprochen hat, nicht wieder angeschrieben wird (DSGVO Art. 17 Abs. 3 und Art. 21).

Wer `Block` darf, sperrt eine Adresse eines Kontakts von Hand, etwa wenn ihr Inhaber am Telefon widersprochen hat, mit
`block_email_of(contact, &address, reason)`, und hebt die Sperre mit `unblock_email_of(contact, &address)` auf, auf der
Seite des Kontakts, über `POST` und `DELETE /contacts/{contact}/email-blocks` und über die MCP-Werkzeuge
`contacts_block_email` und `contacts_unblock_email`. Der Kontakt wird zuerst gesperrt, und die Adresse muss eine sein,
die er führt (`contacts_email_address_not_listed`); eine schon gesperrte oder nicht gesperrte Adresse wird unter
`address` abgelehnt (`contacts_email_address_blocked_already`, `contacts_email_address_not_blocked`). Der Grund ist
einer aus `BlockReason`, nie freier Text, denn ein Grund in Worten trüge personenbezogene Daten in die Liste.
`EmailBlocked` und `EmailUnblocked` kommen mit dem Schlüssel des Kontakts und der Sperre in derselben Transaktion:
Schreiben Sie sie dort ins Audit-Log und nennen Sie die Adresse über `EmailBlock::address_hash`, nicht die Adresse.

## Wer was darf

Das Paket kennt keine Rollen. Es fragt den Benutzertyp der Anwendung, der `ContactsUser` umsetzt (siehe
[4. Benutzer anbinden](#4-benutzer-anbinden)), bei jeder Anfrage, bevor es eine Eingabe liest. Wer `View` darf, sieht
alle Kontakte, und jede Route verlangt `View`, weil jede mit Kontakten antwortet: Die anderen Rechte kommen dazu. Drei
Methoden haben eine Vorgabe:

- `links(&ids)`: was die Anwendung neben jedem Kontakt zeigt, etwa „Kunde K-10023“ mit dem Weg zum Kunden, als
  `ContactLink::new(label, href)`. Einmal für eine ganze Seite gefragt, also mit einer Abfrage je Art von Link
  antworten; sie hängt davon ab, wer fragt, also einen Link nur dem zeigen, der ihm folgen darf. Vorgabe: keine.
- `export_sections(contact)`: was die Anwendung über einen Kontakt für seinen Export weiß, als `ExportSection`s (siehe
  [Exportieren](#exportieren)). Vorgabe: keine.

## Die Routen

`routes::<User>` antwortet mit JSON unter `/contacts`, unter dem Präfix, unter dem die Anwendung sie einhängt:

```rust
routing.web(|route| {
    route.prefix("/crm").group(laravel_rust_contacts::routes::<User>);
});
```

| Methode | Pfad | Recht | Antwort |
|---|---|---|---|
| `GET` | `/contacts` | `View` | die Kontakte zu `search`, der Art `kind` (`individual` oder `org`, sonst `422`), 25 je Seite (`page`), jeder, wie eine Liste ihn zeigt: `email` und `phone` jeweils die erste, `organizations` mit Namen, und seine `links` |
| `POST` | `/contacts` | `View`, `Create` | `201` mit `contact` und `possible_duplicates` |
| `GET` | `/contacts/{contact}` | `View` | der Kontakt mit seinen `links` und `email_blocks`; ein zusammengeführter Schlüssel zeigt den Kontakt, in den er ging |
| `PUT` | `/contacts/{contact}` | `View`, `Update` | der Kontakt, geändert in den Body, einen `WrittenContact` mit seiner `version` |
| `DELETE` | `/contacts/{contact}` | `View`, `Delete` | `204`; der Body nennt die `version` |
| `POST` | `/contacts/{contact}/merges` | `View`, `Merge` | der Kontakt, nachdem `from` (bei `from_version`) in ihn (bei `version`) ging |
| `GET` | `/contacts/{contact}/export` | `View`, `Export` | der Kontakt als Datei: vCard (`format=vcard`, die Vorgabe) oder JSContact (`format=jscontact`, sonst `422`), benannt `contact-{id}.vcf` oder `.json`, mit `Cache-Control: no-store` |
| `POST` | `/contacts/{contact}/email-blocks` | `View`, `Block` | `201` mit der Sperre der `address` aus dem Body, einer, die der Kontakt führt, für ihren `reason` |
| `DELETE` | `/contacts/{contact}/email-blocks` | `View`, `Block` | `204`, nachdem die Sperre der `address` aus dem Body aufgehoben ist |
| `GET` | `/contacts/{contact}/people` | `View` | die Personen eines Unternehmens, 25 je Seite; keine bei einer Person |
| `PUT` | `/contacts/{contact}/people/{person}` | `View`, `Update` | der Platz der Person im Unternehmen, aus einer `WrittenAffiliation` |
| `DELETE` | `/contacts/{contact}/people/{person}` | `View`, `Update` | `204` |

Jede Route antwortet in derselben Reihenfolge: `404`, solange das Adressbuch ausgeschaltet ist, ein Gast abgewiesen wie
von `Authenticate` des Frameworks, `403` für jemanden, der nicht darf, `404` für einen Kontakt, den es nicht gibt, und
erst dann `422` mit jeder Meldung unter ihrem Feld. Nur `GET /contacts/{contact}` folgt dem Schlüssel eines
zusammengeführten Kontakts zu dem, in den er ging; jede andere Route antwortet dafür `404`, damit nichts einen
Kontakt ändert, den der Client nicht meinte. Eine Änderung auf einer älteren Version antwortet `409` mit
`message` und dem Kontakt, wie er jetzt ist, unter `current`; eine Absage der Anwendung, etwa `DeletionRefused`, `409`
mit ihrem Grund. Ein Body darf höchstens 256 KiB groß sein.

## MCP

Mit dem Feature `mcp` gibt `laravel_rust_contacts::mcp::tools::<User>(area)` die Werkzeuge des Adressbuchs für einen
Bereich Ihres [`laravel-rust-mcp-access`](https://crates.io/crates/laravel-rust-mcp-access), eines je Route, für
dieselben Menschen und über dieselben Funktionen.

Ihr Token-Inhaber nennt über `ContactsHolder` die Person hinter einem Token; die Werkzeuge fragen deren `may`, wie die
Routen. Ein Inhaber, der keine Person ist, etwa ein Dienstkonto, darf sie nicht nutzen:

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

Der Bereich ist einer der Anwendung, wie die ihrer eigenen Werkzeuge: Ihr `McpHolder` sagt in `may_reach`, wer ihn
erreicht, etwa wer `contacts.view` hat, und ein Dienstkonto, das keine Person ist, braucht ihn nicht. Die Werkzeuge
fragen die Person, nicht den Token. Lassen Ihre Tokens jemanden weniger tun als im Browser, etwa einen
Super-Admin, der seine Sonderrechte nur über einen Token hat, der ihm dafür einen Bereich öffnet, antworten Sie in
`may`, `links` und `export_sections` so, wie der Token der laufenden Anfrage ihn handeln lässt.
`laravel_rust_api_tokens::current_token()` gibt diesen Token, mit den Fähigkeiten, die sein Inhaber noch vergeben darf,
und `None` in einer Anfrage ohne Token, etwa im Browser. Hier hat ein Super-Admin seine Sonderrechte über einen Token
nur, wenn der den Bereich `super_admin` der Anwendung öffnet, sonst nur, was seine Rollen geben:

```rust,ignore
use laravel_rust_api_tokens::current_token;

impl ContactsUser for User {
    async fn may(&self, ability: ContactAbility) -> laravel::Result<bool> {
        let permission = /* die Berechtigung zu `ability`, wie in 4. Benutzer anbinden */;
        // Über einen Token die Sonderrechte nur mit dem Bereich `super_admin`; `permissions()` hält die der Rollen.
        if self.is_super_admin && current_token().await.is_none_or(|token| token.can(SUPER_ADMIN)) {
            return Ok(true);
        }
        Ok(self.permissions().await?.contains(permission))
    }
}
```

Ein Agent an einem Eingang (`McpEntrance`) von laravel-rust-mcp-access kommt ohne Token: `current_token()` ist für ihn
`None` wie im Browser, und diese Prüfung gäbe ihm die Sonderrechte. Lassen Sie sie dort weg, wo der `caller` Ihres
Eingangs den Inhaber baut, etwa mit `is_super_admin: false`; ein Agent handelt dann mit dem, was die Rollen der Person
geben.

| Werkzeug | Recht | Argumente | Antwort |
|---|---|---|---|
| `contacts_list` | `View` | `search`, `kind`, `page` | `data`, jeder Kontakt, wie die Liste ihn zeigt, mit seinen `links`, und `current_page`, `last_page`, `total` |
| `contacts_show` | `View` | `id` | der Kontakt mit seinen `links` und `email_blocks`; ein zusammengeführter Schlüssel zeigt den Kontakt, in den er ging |
| `contacts_create` | `View`, `Create` | ein `WrittenContact` | `contact` und `possible_duplicates` |
| `contacts_update` | `View`, `Update` | `id`, `version` und ein `WrittenContact` | der geänderte Kontakt |
| `contacts_delete` | `View`, `Delete` | `id`, `version` | `deleted` |
| `contacts_merge` | `View`, `Merge` | `id`, `version`, `from`, `from_version` | der Kontakt, nachdem `from` in ihn ging |
| `contacts_export` | `View`, `Export` | `id`, `format` (`vcard` oder `jscontact`) | `format`, `file_name` und `content` des Exports |
| `contacts_people` | `View` | `id`, `page` | die Personen eines Unternehmens, seitenweise wie bei `contacts_list` |
| `contacts_affiliate` | `View`, `Update` | `id` (das Unternehmen), `person`, `function`, `position` | der Platz der Person |
| `contacts_unaffiliate` | `View`, `Update` | `id` (das Unternehmen), `person` | `removed` |
| `contacts_block_email` | `View`, `Block` | `id`, `address`, `reason` (`bounce`, `complaint`, `sending_failure` oder `other`) | die Sperre |
| `contacts_unblock_email` | `View`, `Block` | `id`, `address` | `unblocked`, die Sperre, wie sie war |

Jedes Werkzeug antwortet in der Reihenfolge der Routen: Es fehlt, solange das Adressbuch ausgeschaltet ist; dann „Sie
dürfen das nicht“ für jemanden, der nicht darf, bevor es seine Argumente liest; dann „nicht gefunden“ für eine `id`, ein
`from` oder eine `person` ohne Kontakt; und erst dann die Meldungen der Argumente, die nicht passen, je Feld. Nur
`contacts_show` folgt dem Schlüssel eines zusammengeführten Kontakts. MCP kennt keine Antwort wie `409`: Eine Änderung
auf einer älteren Version antwortet wie eine Eingabe, die nicht passt, mit der Meldung `CONTACT_CHANGED` unter `version`
(oder `from_version`), eine Absage der Anwendung mit ihrem Grund unter `id` (oder `from`); den Kontakt, wie er jetzt
ist, liest der Client mit `contacts_show`. Tokens, die nur lesen, sehen die vier lesenden Werkzeuge. Die Beschreibungen
der Werkzeuge kommen in der Sprache, die `McpHolder::speaking` setzt. Lassen Sie `:per_page` in einer Übersetzung
stehen: Das Werkzeug setzt ein, wie viele Einträge eine Seite hat.

### Personenbezogene Daten im MCP-Protokoll

laravel-rust-mcp-access schreibt jeden Aufruf eines Werkzeugs, das etwas ändert, in sein Protokoll, mit den Argumenten,
die sein Schema nennt: Namen, Geburtstag und Position, E-Mail-Adressen, Telefonnummern, Webadressen, Anschriften und den
Anfang einer Notiz eines Kontakts sowie die E-Mail-Adresse einer Sperre. Sie bleiben dort auch nach dem Löschen des
Kontakts, bis die Anwendung das Protokoll aufräumt. Nennen Sie dieses Protokoll im Verzeichnis der
Verarbeitungstätigkeiten (DSGVO Art. 30) und in den Informationen an die Betroffenen, und bewahren Sie es nicht länger
auf, als Sie es brauchen.

## Seiten

Mit dem Feature `ui` bekommt ein Browser von denselben Routen Seiten, mit Inertia gerendert, und ein Client, der JSON
verlangt, weiter JSON: die Liste mit ihrer Suche, einen Kontakt mit seinen möglichen Dubletten und seinem Export, die
Formulare zum Anlegen und Ändern und das Zusammenführen, das beide Kontakte nebeneinander zeigt und was aus ihnen wird,
bevor etwas zusammengeführt ist. Drei Routen zeigen nur Formulare und kommen mit dem Feature:

| Methode | Pfad | Recht | Seite |
|---|---|---|---|
| `GET` | `/contacts/create` | `View`, `Create` | das Formular für einen neuen Kontakt |
| `GET` | `/contacts/{contact}/edit` | `View`, `Update` | das Formular für den Kontakt, wie er jetzt ist |
| `GET` | `/contacts/{contact}/merges/create` | `View`, `Merge` | den Kontakt zum Zusammenführen über `search` finden; mit `from` beide und was aus ihnen wird |

Nach dem Installieren und nach jedem Update `laravel contacts:ui` ausführen: Der Befehl schreibt die Seiten nach
`resources/js/pages/vendor/contacts` und `resources/js/vendor/contacts`, ersetzt, was eine frühere Version schrieb, und
Vite baut sie mit den eigenen Seiten. Die Dateien einchecken. Der Befehl ersetzt und entfernt nur Dateien, die mit
seiner Zeile `// Generated by laravel-rust-contacts …` beginnen, und nennt eine shadcn/ui-Komponente, die die Seiten
brauchen und der Anwendung fehlt, bevor er etwas schreibt: `alert`, `badge`, `button`, `dialog`, `field`, `input`,
`select` und `textarea`. `assert_ui_current` lässt einen Test der Anwendung scheitern, wenn die Dateien älter als die
Crate sind.

Die Seiten lesen ihre Props aus `@/wayfinder/pages`, das `laravel wayfinder:generate` aus den Rust-Typen der Crate
schreibt; ihre Namen beginnen mit `Contacts`. `WayfinderServiceProvider` registrieren und nach `laravel contacts:ui`
`laravel wayfinder:generate` ausführen, wie für die eigenen Seiten. Ihre Liste zeichnen sie mit der Tabelle der
Anwendung, die `ContactsUi` ihnen gibt (siehe [5. Was nur die Anwendung weiß](#5-was-nur-die-anwendung-weiß)): Sie
bekommt die Spalten, Zeilen, `query`, `pages` und Filter (`search` und `select`), die die Liste ihr gibt. Nach einer
Änderung trägt die Seite, zu der sie führt, `flash.toast`, etwa `{ "type": "success", "message": "contacts.toasts.saved"
}`; `vendor/contacts/toasts.ts` hält die Texte für die Stelle, an der die Anwendung ihre Toasts zeigt. Eine Änderung auf
einer älteren Version kommt mit dem Konflikt unter `errors.version` zu ihrem Formular zurück, und eine, die die
Anwendung abgelehnt hat, bleibt mit einem Fehler-Toast samt Grund auf ihrer Seite. `menu::<User>()` liefert den Eintrag
für die Navigation, solange das Adressbuch eingeschaltet ist; seine Beschriftung ist der Schlüssel `contacts.title`, den
die Übersetzungen der Anwendung nennen. `contact_url::<User>(id)` ist die Adresse der Seite eines Kontakts, für einen
Link aus einem eigenen Datensatz. Die Texte der Seiten gibt es auf Deutsch und Englisch (`vendor/contacts/i18n`); jeder
lässt sich unter demselben Schlüssel in den Übersetzungen überschreiben, die die Seiten der Anwendung teilen. Die
Meldungen des Servers, darunter die Prüfung eines Felds und ein Konflikt, kommen in der Sprache der Anfrage, Deutsch aus
dem Paket. Ohne das Feature bringt die Crate weder Inertia noch TypeScript mit; das Feature `typescript` allein gibt den
Typen `ts_rs::TS`.

## Konsole

| Befehl | Was er tut |
|---|---|
| `contacts:enable`, `contacts:disable` | Schaltet die Routen ein oder aus |
| `contacts:delete {id}` | Löscht einen Kontakt, nachdem er ihn genannt und gefragt hat; `--force` ohne Frage |
| `contacts:merge {from} {into}` | Führt `from` in `into` zusammen, nachdem er beide genannt und gefragt hat; `--force` ohne Frage |
| `contacts:export {id}` | Schreibt den Export des Kontakts auf die Standardausgabe, als vCard oder mit `--format jscontact` |

Sie handeln als Betreiber, über dieselben Funktionen wie die Routen: Die Listener der Anwendung erfahren von jeder
Änderung und können sie ablehnen, was der Befehl sagt. `ContactExported` nennt die Konsole als den, der exportiert hat
(`ExportedBy::Console`), und der Export hält keine Abschnitte der Anwendung, da es keinen Benutzer zu fragen gibt.

## Der Schalter

Die Routen und Werkzeuge des Adressbuchs haben einen Schalter, das Feature-Flag `contacts` (`address_book`), an, bis
es ausgeschaltet wird. Aus antwortet jede Route `404`, und die Werkzeuge fehlen; die Kontakte bleiben, und die
Funktionen oben arbeiten trotzdem.

## Ohne Inertia

Das Feature `ui` weglassen: Dieselben Routen antworten mit JSON für eigene Seiten (siehe [Die Routen](#die-routen)), und
`find`, `search`, `people_at`, `create`, `update`, `delete`, `merge`, `affiliate` und `export` stehen eigenen Handlern
zur Verfügung, jeweils so, wie die Routen sie nutzen. Mit `typescript` kommen die Typen, die die Seiten zeigen, auch als
TypeScript. Die Crate bringt dann kein Inertia, keine Seiten und kein `contacts:ui` mit.

## Aktualisieren

Nach `cargo update` mit `ui` erst `laravel contacts:ui`, dann `laravel wayfinder:generate` ausführen, damit die Seiten
in `resources/js` zur neuen Version passen; `assert_ui_current` scheitert, bis das geschehen ist. Eine neue
Minor-Version sagt unter „Upgrading“ in CHANGELOG.md, was zu ändern ist.

## Grenzen

- Ein Export liest die Listen eines Kontakts nacheinander, nicht in einem Schnappschuss: Das Framework bietet für eine
  Transaktion keine Isolationsstufe wie `REPEATABLE READ` an, eine Änderung im selben Moment kann also nur in einem Teil
  der Listen stehen. Nach der Änderung noch einmal exportieren. - Ein Text enthält kein Steuerzeichen, ein Name kein
  Bidi-Steuerzeichen und kein unsichtbares Zeichen: Daten von anderswo, die welche haben, etwa aus einem älteren
  Adressbuch, werden unter dem Feld abgelehnt (`contacts_text_control_character`, `contacts_name_turned_around`,
  `contacts_name_invisible_character`), bis sie bereinigt sind. Zeilenumbrüche und Tabs bleiben in einer Notiz und der
  Zusatzzeile einer Anschrift. - Auf PostgreSQL nutzt eine Suche einen Trigramm-Index. MySQL, MariaDB und SQLite haben
  keinen Index für eine Suche innerhalb von Wörtern und lesen jeden Kontakt; bei Zehntausenden Kontakten PostgreSQL
  nehmen. - Kontakte werden nach ihren gefalteten Namen in der Sortierung der Datenbank geordnet: Namen mit Satzzeichen
  oder in verschiedenen Schriften können auf einer anderen Datenbank anders stehen. - Ein kyrillisches Label, das wie
  ein ASCII-Label aussieht, erscheint unter einer kyrillischen Top-Level-Domain in Unicode, wie Browser es zeigen:
  `a@раураӏ.com.рф` erscheint als `a@раураӏ.com.рф` und liest sich wie `paypal.com` mit `.рф` dahinter. - `EmailAddress`
  lehnt eine Art Adresse ab, die die `email`-Regel des Frameworks annimmt: eine mit einem Zeichen, das man nicht sieht
  oder das den Text umdreht, etwa ein Leerzeichen ohne Breite oder ein Rechts-nach-links-Override, weil sie als andere
  Adresse erschiene. - `PhoneNumber` liest nur ASCII-Ziffern: Ziffern voller Breite (`０４０`) und arabisch-indische
  Ziffern (`٠٤٠`), die libphonenumber selbst liest, lehnt phonenumber 0.3.10 ab. - Eine mit `00` gewählte Telefonnummer
  wird als mehrdeutig abgelehnt, wenn sie zwei verschiedene Nummern in Gebrauch ergibt: Wo die internationale Vorwahl
  des Standardlands eine Ziffer des Netzbetreibers mitnimmt oder nicht `00` ist, etwa in Kolumbien und Nigeria (`009`),
  Guyana und der Mongolei (`001`), Hongkong, Thailand, Singapur, Kambodscha, Indonesien, Brasilien, Südkorea oder
  Taiwan, kann `001 212 …` `+1 212 …` oder `+212 …` sein. Mit `+` geschrieben wird sie gelesen. Anderswo, Europa
  eingeschlossen, wird so keine Nummer in Gebrauch abgelehnt. - Die erste gelesene Telefonnummer lädt die Metadaten von
  libphonenumber, was etwa 100 ms dauert; jede weitere dauert Mikrosekunden. - Eine Zusammenführung oder Löschung einer
  Person liest auf einer zweiten Verbindung des Pools, auf dem Schreib-Server und außerhalb ihrer Transaktion, bei
  welchen Unternehmen die Person einen Platz hat, und sperrt diese Unternehmen vor der Person. Mit
  `DB_MAX_CONNECTIONS=1`, oder wenn innerhalb einer Sekunde oder der Wartezeit des Pools keine andere Verbindung frei
  wird, sperrt sie nur die Kontakte, die sie nennt, wie 0.1.1: Zwei gleichzeitige Änderungen an den Plätzen der Person
  können dann auf MariaDB scheitern („record has changed since last read“) oder auf MySQL in einer Verklemmung enden.
  Die Routen wiederholen sie, die MCP-Werkzeuge höchstens dreimal, bevor sie mit `mcp-access.conflict` antworten. Ein
  Pool mit mindestens 2 Verbindungen, und mehr, als Änderungen gleichzeitig laufen, vermeidet das. - Ziehen die Plätze
  einer Person weiter zu anderen Unternehmen, während eine Zusammenführung oder Löschung auf sie wartet, etwa weil ein
  Unternehmen nach dem anderen in das nächste zusammengeführt wird, sperrt die Änderung sie drei Runden lang und wird
  dann mit `409` beantwortet (`Stale`, `CONTACT_CHANGED`), um sie noch einmal zu machen. Auf MySQL und MariaDB
  kann ein Platz nicht mehr ziehen, sobald die Person gesperrt ist; das braucht also PostgreSQL. Auf ein Unternehmen,
  das sich erst nach der Sperre der Personen zeigt, wartet sie nicht, weil jemand, der dort einen Platz bekommt, auf die
  Person wartet: Solange eine andere Änderung es hält, wird sie ebenso mit `409` beantwortet. Über die MCP-Werkzeuge
  antworten beide wie eine Änderung auf einer älteren Version, mit `CONTACT_CHANGED` unter `version`.

## Entwickeln

`cargo fmt --all`, `cargo clippy --all-targets --all-features --locked -- -D warnings`,
`cargo test --all-features --locked` mit `DATABASE_URL` auf eine PostgreSQL-, MySQL-, MariaDB- oder SQLite-Datenbank,
`cargo deny check`. `scripts/check-features.sh` prüft die Bibliothek mit clippy in jeder Kombination der Features,
wie der Job Features der CI. `scripts/rust-like-ci.sh` führt die Jobs Rust, Core alone, Features und die Datenbank-Jobs
der CI in Docker mit der dort festgelegten Rust-Version aus. Die Seiten: `npm ci`, dann `npm test`,
`npm run types:check` und `npm run check`; nach einer Änderung an den Props einer Seite schreibt
`CONTACTS_BLESS=1 cargo test --all-features the_types_of_the_pages` `resources/js/wayfinder` neu.
Die Tests zweier gleichzeitiger Änderungen, über die MCP-Werkzeuge und die Routen, leeren ihre Datenbank: Die Suite
lässt sie aus, und sie laufen nur, wenn `CONTACTS_CONCURRENCY` dieselbe Datenbank nennt wie `DATABASE_URL`. Die CI
führt sie neben den Tests jeder Datenbank auf einer eigenen aus, ebenso `scripts/rust-like-ci.sh`;
`scripts/concurrency.sh` auf eigenen PostgreSQL-, MySQL-, MariaDB- und SQLite-Datenbanken (Docker unter Linux). Sie
schlagen fehl, wenn eine Änderung scheitert, statt auf die andere zu warten, oder schreibt, was sie vor der Änderung der
anderen gelesen hat.

## Lizenz

MIT
