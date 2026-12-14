# Laravel Rust Contacts

Ein Adressbuch für Laravel-for-Rust-Anwendungen: Personen und Organisationen mit ihren E-Mail-Adressen,
Telefonnummern und Anschriften, in der eigenen Datenbank der Anwendung.

Dies ist ein Community-Paket. Es wird nicht von Laravel gemacht, gepflegt oder empfohlen. English: [README.md](README.md)

**In Entwicklung.** Es ist noch nichts veröffentlicht. Bisher enthält die Crate die Werte eines Kontakts, seine
Tabellen, das Anlegen, Ändern, Löschen, Lesen, Suchen und Zusammenführen von Kontakten sowie ihre JSON-Routen, Seiten
und Konsolenbefehle; MCP-Werkzeuge folgen. Sicherheitslücken bitte melden, wie in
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
`contact_phones` und `contact_addresses` mit den Listen eines Kontakts, jeder Eintrag an seiner Position,
`contact_affiliations` mit den Personen der Unternehmen und `contact_merges` mit den Schlüsseln zusammengeführter
Kontakte. Der erste Eintrag ist der, den man nimmt; bei den Anschriften der erste jeder Art. Auf PostgreSQL legt die
Migration die Erweiterung `pg_trgm` an. Die Migrationen der Anwendung brauchen dort also einen Datenbanknutzer mit dem
Recht `CREATE` auf die Datenbank, wie ihr Eigentümer es hat: Seit PostgreSQL 13 ist `pg_trgm` eine vertrauenswürdige
Erweiterung, die keinen Superuser braucht. Ein Login ohne dieses Recht, etwa eines, mit dem die Anwendung nur liest und
schreibt, wird abgelehnt.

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
Datenbank lange beschäftigt. Ein Wort aus Ziffern findet eine Telefonnummer, wie sie auch geschrieben wurde, auch mit der
Verkehrsausscheidungsziffer des Standardlands: `040 123` findet `+49 40 123456`. Die Kontakte kommen in der Reihenfolge
ihrer Namen, Nachname zuerst, bei gleichen Namen in der Reihenfolge, in der sie angelegt wurden.
`condition()` findet genau die Kontakte, die die Suche findet, gleich gefaltet und maskiert: So durchsucht eine Liste der
eigenen Datensätze der Anwendung, etwa ihrer Kunden, diese nach ihrem Kontakt wie das Adressbuch, ohne eine zweite Kopie
der Faltung.

Namen, Notizen und die Zeilen einer Anschrift sind `PersonalText`, das sich wie ein `str` liest. Die Debug-Ausgabe
eines Kontakts, seiner Ereignisse und eines `WrittenContact` zeigt nichts Persönliches; wer eines davon loggt, loggt
also nicht die Person.

### Personen in Unternehmen

Eine Person hat Plätze in Unternehmen, ein Unternehmen seine Personen, jeder eine Zeile in `contact_affiliations` mit
der Funktion der Person. Nur eine Person bekommt einen Platz, und nur in einem Unternehmen; ein Kontakt mit Plätzen
behält seine Art, und `update` lehnt den Wechsel unter `kind` ab. `affiliate` und `unaffiliate` sperren beide
Kontakte, den kleineren Schlüssel zuerst, und lassen ihre Versionen, wie sie sind: Ein Platz gehört nicht zum
Formular eines Kontakts. `AffiliationChanged` sagt es der Anwendung, mit dem Platz vorher und nachher. Ein gelesener
Kontakt bringt die ersten 50 Personen eines Unternehmens mit (`PEOPLE_LOADED`) und `people.count()`, wie viele es hat;
`people_at(organization).paginate(per_page)` liest sie alle, eine Seite nach der anderen, und gibt für eine Person
oder einen Schlüssel ohne Kontakt eine leere Seite.

### Zusammenführen

`merge` sperrt beide Kontakte, den kleineren Schlüssel zuerst; zwei Zusammenführungen derselben Kontakte, auch in
entgegengesetzter Richtung, warten so aufeinander, statt sich zu verklemmen. Abgelehnt werden ein Kontakt mit sich
selbst und eine Person mit einem Unternehmen (`422` unter `from`) sowie ein Kontakt, der sich geändert hat, seit er
gesehen wurde (`409`, `Stale`). Nichts geht verloren: Namen, die `into` fehlen, kommen aus `from`, die Notizen werden
unter einer Linie `---` verbunden (einmal, wenn sie gleich sind), die E-Mail-Adressen, Telefonnummern und Anschriften
von `from`, die `into` noch nicht hat, kommen hinter seine eigenen, und die Plätze und Personen von `from` ziehen zu
`into`; einen Platz, den beide im selben Unternehmen haben, gibt es danach einmal. Die Listen können dann länger sein,
als `update` annimmt.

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
behalten ihre Zeilenumbrüche und Tabs. Ein Name, einer Person wie eines Unternehmens, hält auch keine Bidi-Einbettung,
-Überschreibung oder -Isolierung (U+202A bis U+202E, U+2066 bis U+2069), die ihn als anderen Namen zeigte:
`contacts_name_turned_around`. NUL und Leerzeichen an beiden Enden eines Texts aus einer Anfrage schneidet das Framework
ab, wie Laravels `TrimStrings`.

### Exportieren

`export(contact, format, by, sections)` schreibt alles, was das Adressbuch über einen Kontakt weiß, in eine Datei, für
eine Auskunft (DSGVO Art. 15) oder die Mitnahme der Daten (Art. 20): Namen, E-Mail-Adressen, Telefonnummern und
Anschriften mit ihrer Art und in ihrer Reihenfolge, die Notiz, bei einer Person ihre Unternehmen mit der Funktion
dort, bei einem Unternehmen seine Personen, und die UIDs der in ihn zusammengeführten Kontakte. `ExportFormat::VCard`
schreibt vCard 4.0 (RFC 6350, mit den Anschriftsarten aus RFC 9554 und dem Ländercode aus RFC 8605),
`ExportFormat::JsContact` schreibt JSContact (RFC 9553), beide so abgebildet, wie RFC 9555 das eine ins andere
übersetzt; die beiden sagen also dasselbe, nur einen Zeilenumbruch schreibt die vCard wie RFC 6350 als `\n`, auch
einen als `\r\n` geschriebenen. Der Export eines Unternehmens hält höchstens `PEOPLE_EXPORTED` (10.000)
Personen: Eines mit mehr wird abgelehnt, `422` mit `contacts_export_too_large` unter `id`.

Was die Anwendung über den Kontakt jenseits des Adressbuchs weiß, kommt aus `ContactsUser::export_sections`, jeder
`ExportSection::new(title, lines)` eine eigene Notiz in der Datei, etwa „Kunde K-10023“ mit den Konditionen des
Kunden. Gefragt wird mit dem Benutzer, der exportiert, sie hält also nur, was er sehen darf; Vorgabe: keine.

Bevor der Export hinausgeht, kommt `ContactExported` mit dem Kontakt, dem Format und dem, der exportiert hat,
`ExportedBy::User` oder `ExportedBy::Console`: Dort schreibt die Anwendung ins Audit-Protokoll. Ein Listener, der
scheitert, hält den Export an; so geht kein Export hinaus, den das Protokoll nicht kennt.

Der Export liest seine Listen nacheinander, nicht als einen Stand: Eine Änderung im selben Augenblick kann sich in nur
einigen zeigen. Für den Kontakt, wie er nach der Änderung ist, erneut exportieren.

## Wer was darf

Das Paket kennt keine Rollen. Es fragt den Benutzertyp der Anwendung, der `ContactsUser` umsetzt, bei jeder Anfrage,
bevor es eine Eingabe liest:

```rust
impl ContactsUser for User {
    async fn may(&self, ability: ContactAbility) -> laravel::Result<bool> {
        let permission = match ability {
            ContactAbility::View => &VIEW_CONTACTS,
            ContactAbility::Create => &CREATE_CONTACTS,
            ContactAbility::Update => &UPDATE_CONTACTS,
            ContactAbility::Delete => &DELETE_CONTACTS,
            ContactAbility::Merge => &MERGE_CONTACTS,
            ContactAbility::Export => &EXPORT_CONTACTS,
            _ => return Ok(false),
        };
        self.has_permission(permission).await
    }
}
```

Mit laravel-rust-permissions beantwortet das eine Gruppe `contacts` mit `contacts.view`, `contacts.create`,
`contacts.update`, `contacts.delete`, `contacts.merge` und `contacts.export`. Wer `View` darf, sieht alle Kontakte, und
jede Route verlangt `View`, weil jede mit Kontakten antwortet: Die anderen Rechte kommen dazu, eine Rolle, die Kontakte
ändern darf, braucht also auch `contacts.view`. Drei weitere Methoden haben eine Vorgabe:

- `links(&ids)`: was die Anwendung neben jedem Kontakt zeigt, etwa „Kunde K-10023“ mit dem Weg zum Kunden, als
  `ContactLink::new(label, href)`. Einmal für eine ganze Seite gefragt, also mit einer Abfrage je Art von Link
  antworten; sie hängt davon ab, wer fragt, also einen Link nur dem zeigen, der ihm folgen darf. Vorgabe: keine.
- `export_sections(contact)`: was die Anwendung über einen Kontakt für seinen Export weiß, als `ExportSection`s (siehe
  [Exportieren](#exportieren)). Vorgabe: keine.
- `translate(message)`: eine `ContactsMessage` aus `MESSAGES`, nach ihrem `name`, in der Sprache des Benutzers;
  Vorgabe Englisch. Validierungsfehler übersetzt die Anwendung unter denselben Namen, wie ihre eigenen.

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
| `GET` | `/contacts/{contact}` | `View` | der Kontakt mit seinen `links`; ein zusammengeführter Schlüssel zeigt den Kontakt, in den er ging |
| `PUT` | `/contacts/{contact}` | `View`, `Update` | der Kontakt, geändert in den Body, einen `WrittenContact` mit seiner `version` |
| `DELETE` | `/contacts/{contact}` | `View`, `Delete` | `204`; der Body nennt die `version` |
| `POST` | `/contacts/{contact}/merges` | `View`, `Merge` | der Kontakt, nachdem `from` (bei `from_version`) in ihn (bei `version`) ging |
| `GET` | `/contacts/{contact}/export` | `View`, `Export` | der Kontakt als Datei: vCard (`format=vcard`, die Vorgabe) oder JSContact (`format=jscontact`, sonst `422`), benannt `contact-{id}.vcf` oder `.json`, mit `Cache-Control: no-store` |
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

Die Werkzeuge fragen die Person, nicht den Token. Lassen Ihre Tokens jemanden weniger tun als im Browser, etwa einen
Super-Admin, der seine Sonderrechte nur über einen Token hat, der ihm dafür einen Bereich öffnet, antworten Sie in
`may`, `links` und `export_sections` so, wie der Token der laufenden Anfrage ihn handeln lässt.

| Werkzeug | Recht | Argumente | Antwort |
|---|---|---|---|
| `contacts_list` | `View` | `search`, `kind`, `page` | `data`, jeder Kontakt, wie die Liste ihn zeigt, mit seinen `links`, und `current_page`, `last_page`, `total` |
| `contacts_show` | `View` | `id` | der Kontakt mit seinen `links`; ein zusammengeführter Schlüssel zeigt den Kontakt, in den er ging |
| `contacts_create` | `View`, `Create` | ein `WrittenContact` | `contact` und `possible_duplicates` |
| `contacts_update` | `View`, `Update` | `id`, `version` und ein `WrittenContact` | der geänderte Kontakt |
| `contacts_delete` | `View`, `Delete` | `id`, `version` | `deleted` |
| `contacts_merge` | `View`, `Merge` | `id`, `version`, `from`, `from_version` | der Kontakt, nachdem `from` in ihn ging |
| `contacts_export` | `View`, `Export` | `id`, `format` (`vcard` oder `jscontact`) | `format`, `file_name` und `content` des Exports |
| `contacts_people` | `View` | `id`, `page` | die Personen eines Unternehmens, seitenweise wie bei `contacts_list` |
| `contacts_affiliate` | `View`, `Update` | `id` (das Unternehmen), `person`, `function`, `position` | der Platz der Person |
| `contacts_unaffiliate` | `View`, `Update` | `id` (das Unternehmen), `person` | `removed` |

Jedes Werkzeug antwortet in der Reihenfolge der Routen: Es fehlt, solange das Adressbuch ausgeschaltet ist; dann „Sie
dürfen das nicht“ für jemanden, der nicht darf, bevor es seine Argumente liest; dann „nicht gefunden“ für eine `id`, ein
`from` oder eine `person` ohne Kontakt; und erst dann die Meldungen der Argumente, die nicht passen, je Feld. Nur
`contacts_show` folgt dem Schlüssel eines zusammengeführten Kontakts. MCP kennt keine Antwort wie `409`: Eine Änderung
auf einer älteren Version antwortet wie eine Eingabe, die nicht passt, mit der Meldung `contacts_contact_changed` unter
`version` (oder `from_version`), eine Absage der Anwendung mit ihrem Grund unter `id` (oder `from`); den Kontakt, wie er
jetzt ist, liest der Client mit `contacts_show`. Tokens, die nur lesen, sehen die vier lesenden Werkzeuge. Die
Beschreibungen der Werkzeuge stehen in `MESSAGES`, unter dem Namen des Werkzeugs mit `_tool`, etwa `contacts_list_tool`;
`ContactsUser::translate` gibt sie in der Sprache der Person. Lassen Sie `:per_page` in einer Übersetzung stehen: Das
Werkzeug setzt ein, wie viele Einträge eine Seite hat.

### Personenbezogene Daten im MCP-Protokoll

laravel-rust-mcp-access schreibt jeden Aufruf eines Werkzeugs, das etwas ändert, in sein Protokoll, mit den Argumenten,
die sein Schema nennt: Namen, E-Mail-Adressen, Telefonnummern, Anschriften und den Anfang einer Notiz eines Kontakts.
Sie bleiben dort auch nach dem Löschen des Kontakts, bis die Anwendung das Protokoll aufräumt. Nennen Sie dieses
Protokoll im Verzeichnis der Verarbeitungstätigkeiten (DSGVO Art. 30) und in den Informationen an die Betroffenen, und
bewahren Sie es nicht länger auf, als Sie es brauchen.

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
Anwendung; die einmal um jede Seite geben:

```tsx
import { ContactsUi } from '@/vendor/contacts/ui';

<ContactsUi DataTable={DataTable}>{page}</ContactsUi>;
```

Die Tabelle bekommt die Spalten, Zeilen, `query`, `pages` und Filter (`search` und `select`), die die Liste ihr gibt.
Nach einer Änderung trägt die Seite, zu der sie führt, `flash.toast`, etwa `{ "type": "success", "message":
"contacts.toasts.saved" }`; `vendor/contacts/toasts.ts` hält die Texte für die Stelle, an der die Anwendung ihre Toasts
zeigt. Eine Änderung auf einer älteren Version kommt mit dem Konflikt unter `errors.version` zu ihrem Formular zurück,
und eine, die die Anwendung abgelehnt hat, bleibt mit einem Fehler-Toast samt Grund auf ihrer Seite. `menu::<User>()`
liefert den Eintrag für die Navigation, solange das Adressbuch eingeschaltet ist; seine Beschriftung ist der Schlüssel
`contacts.title`, den die Übersetzungen der Anwendung nennen. `contact_url::<User>(id)` ist die Adresse der Seite eines
Kontakts, für einen Link aus einem eigenen Datensatz. Die Texte der Seiten gibt es auf Deutsch und Englisch
(`vendor/contacts/i18n`); jeder lässt sich unter demselben Schlüssel in den Übersetzungen überschreiben, die die Seiten
der Anwendung teilen. Die Meldungen des Servers, darunter die Prüfung eines Felds und ein Konflikt, kommen nur so in der
Sprache des Benutzers, wie `ContactsUser::translate` sie gibt: Die Anwendung übersetzt jeden Namen aus `MESSAGES`, sonst
erscheinen sie englisch. Ohne das Feature bringt die Crate weder Inertia noch TypeScript mit; das Feature `typescript`
allein gibt den Typen `ts_rs::TS`.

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
`cargo deny check`. `scripts/rust-like-ci.sh` führt die Jobs Rust, Core alone und die Datenbank-Jobs der CI in Docker
mit der dort festgelegten Rust-Version aus. Die Seiten: `npm ci`, dann `npm test`, `npm run types:check` und
`npm run check`; nach einer Änderung an den Props einer Seite schreibt
`CONTACTS_BLESS=1 cargo test --all-features the_types_of_the_pages` `resources/js/wayfinder` neu.
Nach einer Änderung daran, wie eine Änderung ihre Kontakte sperrt, macht `scripts/concurrency.sh` zwei MCP-Änderungen
gleichzeitig auf eigenen PostgreSQL-, MySQL-, MariaDB- und SQLite-Datenbanken (Docker unter Linux), was die Suite nicht
kann: Es schlägt fehl, wenn eine davon scheitert, statt auf die andere zu warten, wie auf SQLite ohne die Sperre, die
ein Werkzeug als Erstes nimmt.

## Lizenz

MIT
