//! Exporting a contact as vCard and JSContact: everything the address book holds about it, written as the standards
//! say, on every way there is to it, and each export told to the application.

use laravel::db::{self, values};
use laravel::event::{self, Event};
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    AddressKind, Contact, ContactAbility, ContactExported, ContactKind, EXPORT_FORMAT_UNKNOWN, EXPORT_TOO_LARGE,
    EmailKind, ExportFormat, ExportSection, ExportedBy, PEOPLE_EXPORTED, PhoneKind, WrittenAddress, WrittenAffiliation,
    WrittenContact, WrittenEmail, WrittenPhone, affiliate, export, merge,
};
use serde_json::Value;

use crate::common::{self, User, added, field_errors, organization, person, recording};

/// A person whose names, entries and note hold what vCard escapes, folds or keeps apart: umlauts, commas,
/// semicolons, backslashes and line breaks, and a note longer than a line.
fn jurgen() -> WrittenContact {
    WrittenContact {
        given_name: Some("Jürgen".to_owned()),
        family_name: Some("Müller-Lüdenscheidt, Jr.; III".to_owned()),
        emails: vec![
            WrittenEmail {
                address: "juergen@example.com".to_owned(),
                kind: EmailKind::Work,
            },
            WrittenEmail {
                address: "j.mueller@bücher.de".to_owned(),
                kind: EmailKind::Other,
            },
        ],
        phones: vec![
            WrittenPhone {
                number: "040 123456".to_owned(),
                kind: PhoneKind::Work,
            },
            WrittenPhone {
                number: "+49 170 1234567".to_owned(),
                kind: PhoneKind::Mobile,
            },
        ],
        addresses: vec![
            WrittenAddress {
                kind: AddressKind::Main,
                label: None,
                street: "Hauptstraße 1, Hinterhaus".to_owned(),
                extended: Some("c/o Ärztekammer\nEtage 3".to_owned()),
                postal_code: Some("20095".to_owned()),
                locality: "Hamburg".to_owned(),
                region: None,
                country: "de".to_owned(),
            },
            WrittenAddress {
                kind: AddressKind::Billing,
                label: Some("Lager Nord; Tor 3".to_owned()),
                street: "Am Kai 7".to_owned(),
                extended: None,
                postal_code: Some("1010".to_owned()),
                locality: "Wien".to_owned(),
                region: Some("Wien".to_owned()),
                country: "AT".to_owned(),
            },
        ],
        note: Some(format!(
            "Erster Termin: Dienstag, 10 Uhr; Raum \\3.\r\nZweite Zeile mit Ümläuten: {}",
            "äöü".repeat(30)
        )),
        ..WrittenContact::new(ContactKind::Person)
    }
}

/// Jürgen at an organization, with a contact merged into him, and a customer.
async fn jurgen_with_all() -> laravel::Result<(Contact, Contact, Contact)> {
    let jurgen = added(jurgen()).await?;
    let engines = added(organization("Analytical Engines, Ltd.")).await?;
    let place = WrittenAffiliation {
        function: Some("Einkauf; Leitung".to_owned()),
        ..WrittenAffiliation::at(0)
    };
    affiliate(jurgen.id, engines.id, place).await?;
    let twin = added(person("Jürgen", "Müller")).await?;
    let jurgen = merge(twin.seen(), jurgen.seen()).await?;
    db::table("customers").insert(values! { contact_id: jurgen.id }).await?;
    Ok((jurgen, engines, twin))
}

/// The contact row as the routes read it, without its lists.
async fn row(contact: &Contact) -> laravel::Result<Contact> {
    Contact::query().find_or_fail(contact.id).await
}

/// The logical lines of a vCard: its folds undone.
fn unfolded(card: &str) -> Vec<String> {
    card.replace("\r\n ", "")
        .split("\r\n")
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

#[laravel::test(app = common::create_app)]
async fn a_vcard_holds_everything_escaped_and_folded(_app: Application) -> laravel::Result<()> {
    let (jurgen, engines, twin) = Box::pin(jurgen_with_all()).await?;

    let exported = export(row(&jurgen).await?, ExportFormat::VCard, ExportedBy::User, Vec::new()).await?;
    let card = &exported.content;

    assert_eq!(exported.file_name, format!("contact-{}.vcf", jurgen.id));
    assert!(card.ends_with("END:VCARD\r\n"));
    assert!(!card.replace("\r\n", "").contains('\n'), "a bare line feed");
    for physical in card.split("\r\n") {
        assert!(physical.len() <= 75, "{} octets: {physical:?}", physical.len());
    }
    let lines = unfolded(card);
    let uid = |contact: &Contact| format!("urn:uuid:{}", contact.uid);
    for expected in [
        "BEGIN:VCARD".to_owned(),
        "VERSION:4.0".to_owned(),
        format!("UID:{}", uid(&jurgen)),
        "KIND:individual".to_owned(),
        r"FN:Jürgen Müller-Lüdenscheidt\, Jr.\; III".to_owned(),
        r"N:Müller-Lüdenscheidt\, Jr.\; III;Jürgen;;;".to_owned(),
        "EMAIL;TYPE=work;PREF=1:juergen@example.com".to_owned(),
        "EMAIL;PREF=2:j.mueller@bücher.de".to_owned(),
        "TEL;VALUE=uri;TYPE=work;PREF=1:tel:+4940123456".to_owned(),
        "TEL;VALUE=uri;TYPE=cell;PREF=2:tel:+491701234567".to_owned(),
        r"ADR;TYPE=home;PREF=1;CC=DE:;c/o Ärztekammer\nEtage 3;Hauptstraße 1\, Hinterhaus;Hamburg;;20095;DE".to_owned(),
        "item1.ADR;TYPE=billing;PREF=2;CC=AT:;;Am Kai 7;Wien;Wien;1010;AT".to_owned(),
        r"item1.X-ABLabel:Lager Nord\; Tor 3".to_owned(),
        r"item2.ORG:Analytical Engines\, Ltd.".to_owned(),
        r"item2.ROLE:Einkauf\; Leitung".to_owned(),
        format!("item2.RELATED:{}", uid(&engines)),
        format!("RELATED;TYPE=me:{}", uid(&twin)),
        format!(
            r"NOTE;PROP-ID=note:Erster Termin: Dienstag\, 10 Uhr\; Raum \\3.\nZweite Zeile mit Ümläuten: {}",
            "äöü".repeat(30)
        ),
        "END:VCARD".to_owned(),
    ] {
        assert!(lines.contains(&expected), "missing {expected:?} in\n{card}");
    }
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("CREATED:") && line.ends_with('Z'))
    );
    assert!(lines.iter().any(|line| line.starts_with("REV:")));
    // Without sections of the application, nor any other note.
    assert_eq!(lines.iter().filter(|line| line.starts_with("NOTE")).count(), 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_jscontact_card_holds_the_same(_app: Application) -> laravel::Result<()> {
    let (jurgen, engines, twin) = Box::pin(jurgen_with_all()).await?;

    let exported = export(
        row(&jurgen).await?,
        ExportFormat::JsContact,
        ExportedBy::User,
        Vec::new(),
    )
    .await?;
    let card: Value = serde_json::from_str(&exported.content)?;

    assert_eq!(exported.file_name, format!("contact-{}.json", jurgen.id));
    assert_eq!(card["@type"], json!("Card"));
    assert_eq!(card["version"], json!("1.0"));
    assert_eq!(card["uid"], json!(format!("urn:uuid:{}", jurgen.uid)));
    assert_eq!(card["kind"], json!("individual"));
    assert_eq!(
        card["name"],
        json!({
            "full": "Jürgen Müller-Lüdenscheidt, Jr.; III",
            "components": [
                { "kind": "given", "value": "Jürgen" },
                { "kind": "surname", "value": "Müller-Lüdenscheidt, Jr.; III" },
            ],
            "isOrdered": true,
        })
    );
    assert_eq!(
        card["emails"],
        json!({
            "email1": { "address": "juergen@example.com", "contexts": { "work": true }, "pref": 1 },
            "email2": { "address": "j.mueller@bücher.de", "pref": 2 },
        })
    );
    assert_eq!(
        card["phones"],
        json!({
            "phone1": { "number": "tel:+4940123456", "contexts": { "work": true }, "pref": 1 },
            "phone2": { "number": "tel:+491701234567", "features": { "mobile": true }, "pref": 2 },
        })
    );
    assert_eq!(
        card["addresses"]["address1"],
        json!({
            "components": [
                { "kind": "name", "value": "Hauptstraße 1, Hinterhaus" },
                { "kind": "apartment", "value": "c/o Ärztekammer\nEtage 3" },
                { "kind": "postcode", "value": "20095" },
                { "kind": "locality", "value": "Hamburg" },
                { "kind": "country", "value": "DE" },
            ],
            "countryCode": "DE",
            "contexts": { "private": true },
            "pref": 1,
        })
    );
    assert_eq!(card["addresses"]["address2"]["contexts"], json!({ "billing": true }));
    assert_eq!(
        card["addresses"]["address2"]["vCardParams"],
        json!({ "group": "item1" })
    );
    assert_eq!(
        card["organizations"],
        json!({ "org1": { "name": "Analytical Engines, Ltd.", "vCardParams": { "group": "item2" } } })
    );
    assert_eq!(
        card["titles"],
        json!({
            "title1": {
                "kind": "role",
                "name": "Einkauf; Leitung",
                "organizationId": "org1",
                "vCardParams": { "group": "item2" },
            },
        })
    );
    assert_eq!(
        card["relatedTo"],
        json!({
            format!("urn:uuid:{}", engines.uid): { "relation": {}, "vCardParams": { "group": "item2" } },
            format!("urn:uuid:{}", twin.uid): { "relation": { "me": true } },
        })
    );
    assert_eq!(
        card["vCardProps"],
        json!([["x-ablabel", { "group": "item1" }, "text", "Lager Nord; Tor 3"]])
    );
    assert!(
        card["notes"]["note"]["note"]
            .as_str()
            .unwrap()
            .contains("Raum \\3.\r\nZweite")
    );
    let created = card["created"].as_str().unwrap();
    assert!(created.ends_with('Z') && created.len() == 20, "{created}");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_organization_names_all_of_its_people_in_its_order(_app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;
    let charles = added(person("Charles", "Babbage")).await?;
    affiliate(ada.id, engines.id, WrittenAffiliation::at(0)).await?;
    affiliate(charles.id, engines.id, WrittenAffiliation::at(0)).await?;
    db::table("contact_addresses")
        .insert(values! {
            contact_id: engines.id, kind: "main", street: "Strand 1", locality: "London", country: "GB", position: 0
        })
        .await?;

    let vcard = export(row(&engines).await?, ExportFormat::VCard, ExportedBy::User, Vec::new()).await?;
    let lines = unfolded(&vcard.content);
    let related: Vec<&String> = lines.iter().filter(|line| line.contains("RELATED")).collect();
    assert_eq!(
        related,
        [
            &format!("item1.RELATED;TYPE=contact:urn:uuid:{}", charles.uid),
            &format!("item2.RELATED;TYPE=contact:urn:uuid:{}", ada.uid),
        ]
    );
    assert!(lines.contains(&"item1.X-ABLabel:Charles Babbage".to_owned()));
    assert!(lines.contains(&"KIND:org".to_owned()));
    assert!(lines.contains(&"ADR;TYPE=work;PREF=1;CC=GB:;;Strand 1;London;;;GB".to_owned()));
    assert!(
        !lines
            .iter()
            .any(|line| line.starts_with("N:") || line.contains(".ORG:"))
    );

    let jscontact = export(
        row(&engines).await?,
        ExportFormat::JsContact,
        ExportedBy::User,
        Vec::new(),
    )
    .await?;
    let card: Value = serde_json::from_str(&jscontact.content)?;
    assert_eq!(card["name"], json!({ "full": "Analytical Engines Ltd" }));
    assert_eq!(
        card["relatedTo"][format!("urn:uuid:{}", ada.uid)],
        json!({ "relation": { "contact": true }, "vCardParams": { "group": "item2" } })
    );
    assert_eq!(card["addresses"]["address1"]["contexts"], json!({ "work": true }));
    assert!(card.get("organizations").is_none() && card.get("titles").is_none());
    assert_eq!(
        card["vCardProps"][1],
        json!(["x-ablabel", { "group": "item2" }, "text", "Ada Lovelace"])
    );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn every_export_is_told_with_who_made_it(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let events = event::fake().only::<ContactExported>();

    export(row(&ada).await?, ExportFormat::VCard, ExportedBy::User, Vec::new()).await?;
    export(
        row(&ada).await?,
        ExportFormat::JsContact,
        ExportedBy::Console,
        Vec::new(),
    )
    .await?;

    events.assert_dispatched_where::<ContactExported>(|event| {
        event.contact.id == ada.id && event.format == ExportFormat::VCard && event.by == ExportedBy::User
    });
    events.assert_dispatched_where::<ContactExported>(|event| {
        event.format == ExportFormat::JsContact && event.by == ExportedBy::Console
    });
    events.assert_dispatched_times::<ContactExported>(2);
    Ok(())
}

/// The application with an audit log that can't be written.
fn failing_audit() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.listen(async |_: Event<ContactExported>| -> laravel::Result<()> { Err(laravel::abort(503)) });
        })
        .create()
}

#[laravel::test(app = failing_audit)]
async fn an_export_the_application_cant_note_doesnt_leave(app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let user = User::admin().await?;

    let refused = export(row(&ada).await?, ExportFormat::VCard, ExportedBy::User, Vec::new()).await;
    assert_eq!(
        refused.map_err(|error| error.status()).err(),
        Some(StatusCode::SERVICE_UNAVAILABLE)
    );

    let response = app
        .get(format!("/crm/contacts/{}/export", ada.id))
        .header("accept", "application/json")
        .acting_as(&user)
        .await;
    response.assert_status(StatusCode::SERVICE_UNAVAILABLE);
    assert!(!response.text().contains("Lovelace"), "{}", response.text());
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_route_hands_out_a_file_without_personal_data_in_its_headers(app: Application) -> laravel::Result<()> {
    let (jurgen, _, twin) = Box::pin(jurgen_with_all()).await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Export]).await?;
    let customer: i64 = db::table("customers").value("id").await?.unwrap();
    let events = event::fake().only::<ContactExported>();

    let vcard = app
        .get(format!("/crm/contacts/{}/export", jurgen.id))
        .acting_as(&user)
        .await;
    vcard
        .assert_ok()
        .assert_header("content-type", "text/vcard; charset=utf-8")
        .assert_header_contains("content-disposition", "attachment")
        .assert_header_contains("cache-control", "no-store")
        .assert_header("x-content-type-options", "nosniff")
        .assert_download(&format!("contact-{}.vcf", jurgen.id));
    let text = vcard.text();
    assert!(text.starts_with("BEGIN:VCARD\r\n"));
    assert!(
        unfolded(&text).contains(&format!(
            r"NOTE;PROP-ID=section-1:Customer {customer}\nPayment within 14 days\; by transfer"
        )),
        "{text}"
    );

    let jscontact = app
        .get(format!("/crm/contacts/{}/export?format=jscontact", jurgen.id))
        .acting_as(&user)
        .await;
    jscontact
        .assert_ok()
        .assert_header("content-type", "application/jscontact+json")
        .assert_header_contains("cache-control", "no-store")
        .assert_download(&format!("contact-{}.json", jurgen.id));
    let card: Value = serde_json::from_str(&jscontact.text())?;
    assert_eq!(
        card["notes"]["section-1"]["note"],
        json!(format!("Customer {customer}\nPayment within 14 days; by transfer"))
    );
    for response in [&vcard, &jscontact] {
        for header in ["content-disposition", "content-type"] {
            let value = response.header(header).unwrap_or_default();
            assert!(
                !value.contains("Müller") && !value.contains("Jürgen"),
                "{header}: {value}"
            );
        }
    }
    events.assert_dispatched_times::<ContactExported>(2);
    events.assert_dispatched_where::<ContactExported>(|event| event.by == ExportedBy::User);
    events.assert_not_dispatched_where::<ContactExported>(|event| event.by == ExportedBy::Console);

    // A merged key leads nowhere: only showing a contact follows it.
    app.get(format!("/crm/contacts/{}/export", twin.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_format_that_is_none_is_refused(app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Export]).await?;
    let events = event::fake().only::<ContactExported>();

    for format in ["pdf", "VCARD", "json"] {
        let response = app
            .get(format!("/crm/contacts/{}/export?format={format}", ada.id))
            .header("accept", "application/json")
            .acting_as(&user)
            .await;
        response.assert_unprocessable();
        assert_eq!(
            response.json()["errors"]["format"],
            json!([EXPORT_FORMAT_UNKNOWN]),
            "{format}"
        );
    }
    // An empty one, as a form sends it, is the default.
    app.get(format!("/crm/contacts/{}/export?format=", ada.id))
        .acting_as(&user)
        .await
        .assert_download(&format!("contact-{}.vcf", ada.id));
    events.assert_dispatched_times::<ContactExported>(1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_export_reads_as_many_queries_for_a_thousand_people_as_for_one(_app: Application) -> laravel::Result<()> {
    let small = added(organization("Small Ltd")).await?;
    let one = added(person("Ada", "Lovelace")).await?;
    affiliate(one.id, small.id, WrittenAffiliation::at(0)).await?;
    let large = added(organization("Large Ltd")).await?;
    with_people(&large, 1_000).await?;

    let mut counted = Vec::new();
    for organization in [&small, &large] {
        let contact = row(organization).await?;
        let statements = recording();
        let exported = export(contact, ExportFormat::VCard, ExportedBy::User, Vec::new()).await?;
        counted.push(statements.lock().unwrap().len());
        assert!(exported.content.contains("RELATED;TYPE=contact"));
    }

    assert_eq!(counted, [6, 6]);
    let people = export(
        row(&large).await?,
        ExportFormat::JsContact,
        ExportedBy::User,
        Vec::new(),
    )
    .await?;
    let card: Value = serde_json::from_str(&people.content)?;
    assert_eq!(card["relatedTo"].as_object().map(serde_json::Map::len), Some(1_000));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_organization_past_the_limit_is_refused_with_its_reason(app: Application) -> laravel::Result<()> {
    let large = added(organization("Large Ltd")).await?;
    with_people(&large, PEOPLE_EXPORTED + 1).await?;
    let user = User::admin().await?;
    let events = event::fake().only::<ContactExported>();

    let refused = export(row(&large).await?, ExportFormat::VCard, ExportedBy::User, Vec::new())
        .await
        .unwrap_err();
    assert_eq!(
        field_errors(&refused),
        [("id".to_owned(), vec![EXPORT_TOO_LARGE.to_owned()])]
    );
    let response = app
        .get(format!("/crm/contacts/{}/export", large.id))
        .header("accept", "application/json")
        .acting_as(&user)
        .await;
    response.assert_unprocessable();
    assert_eq!(response.json()["errors"]["id"], json!([EXPORT_TOO_LARGE]));
    // In the browser, the page the link was on tells why.
    app.get(format!("/crm/contacts/{}/export", large.id))
        .from(&format!("/crm/contacts/{}", large.id))
        .acting_as(&user)
        .await
        .assert_redirect_back_with_errors(&["id"]);
    events.assert_dispatched_times::<ContactExported>(0);

    // At the limit, all of them.
    let first: Option<i64> = db::table("contact_affiliations").order_by("id").value("id").await?;
    db::table("contact_affiliations")
        .filter(db::col("id").eq(first))
        .delete()
        .await?;
    export(row(&large).await?, ExportFormat::VCard, ExportedBy::User, Vec::new()).await?;
    Ok(())
}

/// Places `count` new people at `organization`, written straight into the tables, a thousand at a time.
async fn with_people(organization: &Contact, count: usize) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    for chunk in (0..count).collect::<Vec<_>>().chunks(1_000) {
        let rows: Vec<_> = chunk
            .iter()
            .map(|at| {
                let name = format!("Person {at:05}");
                values! {
                    uid: laravel::str::uuid7(),
                    kind: "individual",
                    family_name: name.clone(),
                    display_name: name.clone(),
                    sort_key: name.to_lowercase(),
                    search_text: name.to_lowercase(),
                    created_at: now,
                    updated_at: now,
                }
            })
            .collect();
        db::table("contacts").insert(rows).await?;
    }
    let people: Vec<i64> = db::table("contacts")
        .filter(db::col("display_name").like("Person %"))
        .order_by("id")
        .pluck("id")
        .await?;
    for (chunk_at, chunk) in people.chunks(1_000).enumerate() {
        let rows: Vec<_> = chunk
            .iter()
            .enumerate()
            .map(|(at, person)| {
                let position = i32::try_from(chunk_at * 1_000 + at).unwrap_or(i32::MAX);
                values! { person_id: *person, organization_id: organization.id, position: position }
            })
            .collect();
        db::table("contact_affiliations").insert(rows).await?;
    }
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn no_text_starts_a_property_or_a_card_of_its_own(_app: Application) -> laravel::Result<()> {
    // Line breaks are kept only in a note, an address's extra line and the application's sections; a line of its own
    // holds no control character, but what else vCard reads as structure.
    let breaks = "\r\nEND:VCARD\r\nBEGIN:VCARD\nFN:Mallory\rEMAIL:mallory@example.com\tNOTE:x";
    let structure = ",; \\ END:VCARD\u{2028}FN:Mallory\u{2029}NOTE:x";
    // A name holds no line or paragraph separator, which breaks a line as a line break does.
    let named = ",; \\ END:VCARD FN:Mallory NOTE:x";
    let eve = added(WrittenContact {
        addresses: vec![WrittenAddress {
            label: Some(format!("Label{structure}")),
            extended: Some(format!("Floor{breaks}")),
            ..common::address(&format!("Street{structure}"), &format!("Town{structure}"), "de")
        }],
        note: Some(format!("Note{breaks}")),
        ..person(&format!("Eve{named}"), "Example")
    })
    .await?;
    let engines = added(organization(&format!("Engines{named}"))).await?;
    let place = WrittenAffiliation {
        function: Some(format!("Role{structure}")),
        ..WrittenAffiliation::at(0)
    };
    affiliate(eve.id, engines.id, place).await?;
    let sections = vec![ExportSection::new(
        format!("Section{breaks}\u{85}\u{0b}\u{0c}"),
        [format!("Line{breaks}\u{0}")],
    )];

    for contact in [&eve, &engines] {
        let card = export(
            row(contact).await?,
            ExportFormat::VCard,
            ExportedBy::User,
            sections.clone(),
        )
        .await?
        .content;
        let lines = unfolded(&card);
        let starting = |prefix: &str| lines.iter().filter(|line| line.starts_with(prefix)).count();

        assert!(!card.replace("\r\n", "").contains(['\r', '\n']), "{card}");
        assert_eq!((starting("BEGIN:"), starting("END:")), (1, 1), "{card}");
        assert_eq!(
            (starting("FN:"), starting("EMAIL"), starting("NOTE:")),
            (1, 0, 0),
            "{card}"
        );
    }
    // An organization's people are named in labels of their own, escaped as every other text.
    let card = export(row(&engines).await?, ExportFormat::VCard, ExportedBy::User, Vec::new()).await?;
    let escaped = "Eve\\,\\; \\\\ END:VCARD FN:Mallory NOTE:x Example";
    assert!(
        unfolded(&card.content).contains(&format!("item1.X-ABLabel:{escaped}")),
        "{}",
        card.content
    );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_person_names_their_organizations_in_the_order_they_were_added(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let zeta = added(organization("Zeta Works")).await?;
    let alpha = added(organization("Alpha Mills")).await?;
    affiliate(ada.id, zeta.id, WrittenAffiliation::at(0)).await?;
    affiliate(ada.id, alpha.id, WrittenAffiliation::at(0)).await?;

    let card = export(row(&ada).await?, ExportFormat::VCard, ExportedBy::User, Vec::new()).await?;
    let organizations: Vec<String> = unfolded(&card.content)
        .into_iter()
        .filter(|line| line.contains(".ORG:"))
        .collect();
    assert_eq!(organizations, ["item1.ORG:Zeta Works", "item2.ORG:Alpha Mills"]);
    Ok(())
}
