//! A person's birthday and job title, and the web addresses of every contact: read, kept, merged, found and exported,
//! and what the database refuses of them past the package's functions.

use laravel::db::{self, col, values};
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    BIRTHDAY_IN_THE_FUTURE, BIRTHDAY_INVALID, BIRTHDAY_TOO_EARLY, Birthday, ExportFormat, ExportedBy,
    NAME_INVISIBLE_CHARACTER, ORGANIZATION_WITHOUT_PERSONAL_DETAILS, WEB_ADDRESS_INVALID, WEB_ADDRESS_LISTED_TWICE,
    WrittenContact, create, export, find, merge, search,
};
use serde_json::{Value, json};

use crate::common::{self, added, count, field_errors, organization, person};

/// Ada with her birthday, her job title and two web addresses, the second written without its scheme.
fn ada() -> WrittenContact {
    WrittenContact {
        birthday: Some("1985-12-10".to_owned()),
        job_title: Some("Analyst".to_owned()),
        urls: vec!["https://ada.example/".to_owned(), "Example.ORG/ada".to_owned()],
        ..person("Ada", "Lovelace")
    }
}

#[laravel::test(app = common::create_app)]
async fn a_person_keeps_birthday_job_title_and_web_addresses(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;

    assert_eq!(contact.birthday, Some(Birthday::parse("1985-12-10").unwrap()));
    assert_eq!(contact.job_title.as_deref(), Some("Analyst"));
    let urls: Vec<_> = contact.urls.iter().map(|url| url.url.as_str()).collect();
    assert_eq!(urls, ["https://ada.example/", "https://example.org/ada"]);
    let positions: Vec<_> = contact.urls.iter().map(|url| url.position).collect();
    assert_eq!(positions, [0, 1]);
    assert_eq!(find(contact.id).await?, Some(contact.clone()));
    let stored: Option<String> = db::table("contacts")
        .filter(col("id").eq(contact.id))
        .value("birthday")
        .await?;
    assert_eq!(stored.as_deref(), Some("1985-12-10"));

    let without_year = added(WrittenContact {
        birthday: Some("--0229".to_owned()),
        ..person("Leap", "Day")
    })
    .await?;
    assert_eq!(
        without_year.birthday.map(|birthday| birthday.to_string()).as_deref(),
        Some("--02-29")
    );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn details_that_dont_read_are_answered_under_their_fields(_app: Application) -> laravel::Result<()> {
    let next_year = laravel::time::today().year() + 1;
    for (birthday, message) in [
        ("1985-02-30", BIRTHDAY_INVALID),
        ("1985-02-29", BIRTHDAY_INVALID),
        ("--13-01", BIRTHDAY_INVALID),
        ("12.04.1985", BIRTHDAY_INVALID),
        ("0000-01-01", BIRTHDAY_INVALID),
        (&format!("{next_year}-01-01"), BIRTHDAY_IN_THE_FUTURE),
        // Two digits of a year, as a form that filled them up would send them, or a slip of the first digit.
        ("0085-04-12", BIRTHDAY_TOO_EARLY),
        ("1899-12-31", BIRTHDAY_TOO_EARLY),
        ("85-04-12", BIRTHDAY_TOO_EARLY),
        ("85-02-30", BIRTHDAY_INVALID),
        ("-04-12", BIRTHDAY_INVALID),
    ] {
        let error = create(WrittenContact {
            birthday: Some(birthday.to_owned()),
            ..person("Ada", "Lovelace")
        })
        .await
        .unwrap_err();
        assert_eq!(
            field_errors(&error),
            [("birthday".to_owned(), vec![message.to_owned()])],
            "{birthday}"
        );
    }
    let error = create(WrittenContact {
        urls: vec![
            "https://ada.example/".to_owned(),
            "javascript:alert(1)".to_owned(),
            "HTTPS://ADA.example".to_owned(),
            "https://user:secret@ada.example/".to_owned(),
        ],
        ..person("Ada", "Lovelace")
    })
    .await
    .unwrap_err();
    assert_eq!(
        field_errors(&error),
        [
            ("urls.1".to_owned(), vec![WEB_ADDRESS_INVALID.to_owned()]),
            ("urls.2".to_owned(), vec![WEB_ADDRESS_LISTED_TWICE.to_owned()]),
            ("urls.3".to_owned(), vec![WEB_ADDRESS_INVALID.to_owned()]),
        ]
    );

    for (written, field) in [
        (
            WrittenContact {
                birthday: Some("1985-04-12".to_owned()),
                ..organization("Analytical Engines Ltd")
            },
            "birthday",
        ),
        (
            WrittenContact {
                job_title: Some("Analyst".to_owned()),
                ..organization("Analytical Engines Ltd")
            },
            "job_title",
        ),
    ] {
        let error = create(written).await.unwrap_err();
        assert_eq!(
            field_errors(&error),
            [(field.to_owned(), vec![ORGANIZATION_WITHOUT_PERSONAL_DETAILS.to_owned()])]
        );
    }
    assert_eq!(count("contacts").await?, 0);
    assert_eq!(count("contact_urls").await?, 0);

    let earliest = create(WrittenContact {
        birthday: Some("1900-01-01".to_owned()),
        ..person("Ada", "Lovelace")
    })
    .await?;
    assert_eq!(
        earliest
            .contact
            .birthday
            .map(|birthday| birthday.to_string())
            .as_deref(),
        Some("1900-01-01"),
        "the earliest year is taken"
    );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_organization_keeps_its_web_addresses(_app: Application) -> laravel::Result<()> {
    let engines = added(WrittenContact {
        urls: vec!["https://bücher.example/".to_owned()],
        ..organization("Analytical Engines Ltd")
    })
    .await?;

    assert_eq!(engines.urls[0].url.as_str(), "https://xn--bcher-kva.example/");
    assert_eq!((engines.birthday, engines.job_title), (None, None));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_name_hides_no_invisible_character_but_keeps_its_joiners(_app: Application) -> laravel::Result<()> {
    for (given, family) in [
        ("Ada\u{200B}", "Lovelace"),
        ("Ada", "\u{2060}Lovelace"),
        ("\u{3164}", "Lovelace"),
        ("Ada", "\u{FEFF}"),
    ] {
        let error = create(person(given, family)).await.unwrap_err();
        let fields: Vec<String> = field_errors(&error).into_iter().map(|(field, _)| field).collect();
        let messages: Vec<Vec<String>> = field_errors(&error).into_iter().map(|(_, messages)| messages).collect();
        assert_eq!(
            messages,
            [vec![NAME_INVISIBLE_CHARACTER.to_owned()]],
            "{given:?} {family:?}: {fields:?}"
        );
    }
    let error = create(WrittenContact {
        job_title: Some("Ana\u{200B}lyst".to_owned()),
        ..person("Ada", "Lovelace")
    })
    .await
    .unwrap_err();
    assert_eq!(
        field_errors(&error),
        [("job_title".to_owned(), vec![NAME_INVISIBLE_CHARACTER.to_owned()])]
    );
    assert_eq!(count("contacts").await?, 0);

    // The joiners shape Persian and Indic script and emoji.
    let joined = added(person("می\u{200C}خواهم", "क्\u{200D}ष")).await?;
    assert_eq!(joined.given_name.as_deref(), Some("می\u{200C}خواهم"));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_job_title_finds_the_person_and_a_joiner_doesnt_part_a_word(_app: Application) -> laravel::Result<()> {
    added(ada()).await?;
    added(person("Ma\u{200D}ria", "Sibylla")).await?;

    let found = |text: &'static str| async move {
        let page = search(text).paginate(50).await?;
        Ok::<_, laravel::Error>(
            page.into_items()
                .into_iter()
                .map(|contact| contact.display_name.into_string())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(found("analyst").await?, ["Ada Lovelace"]);
    assert_eq!(found("maria").await?, ["Ma\u{200D}ria Sibylla"]);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_merge_keeps_the_details_of_the_one_that_stays_and_gains_the_rest(_app: Application) -> laravel::Result<()> {
    let into = added(WrittenContact {
        urls: vec!["https://ada.example/".to_owned()],
        ..person("Ada", "Lovelace")
    })
    .await?;
    let from = added(ada()).await?;

    let merged = merge(from.seen(), into.seen()).await?;

    assert_eq!(
        merged.birthday.map(|birthday| birthday.to_string()).as_deref(),
        Some("1985-12-10")
    );
    assert_eq!(merged.job_title.as_deref(), Some("Analyst"));
    let urls: Vec<_> = merged.urls.iter().map(|url| url.url.as_str()).collect();
    assert_eq!(urls, ["https://ada.example/", "https://example.org/ada"]);
    assert_eq!(count("contact_urls").await?, 2);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_details_go_into_vcard_and_jscontact(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let leap = added(WrittenContact {
        birthday: Some("--02-29".to_owned()),
        ..person("Leap", "Day")
    })
    .await?;

    let card = export(ada.clone(), ExportFormat::VCard, ExportedBy::User, Vec::new())
        .await?
        .content;
    for line in [
        "BDAY:19851210",
        "TITLE:Analyst",
        "URL;PREF=1:https://ada.example/",
        "URL;PREF=2:https://example.org/ada",
    ] {
        assert!(card.contains(&format!("\r\n{line}\r\n")), "missing {line} in\n{card}");
    }
    let card = export(leap.clone(), ExportFormat::VCard, ExportedBy::User, Vec::new())
        .await?
        .content;
    assert!(card.contains("\r\nBDAY:--0229\r\n"), "{card}");

    let json = export(ada, ExportFormat::JsContact, ExportedBy::User, Vec::new())
        .await?
        .content;
    let card: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        card["anniversaries"],
        json!({ "birthday": { "kind": "birth", "date": { "@type": "PartialDate", "year": 1985, "month": 12, "day": 10 } } })
    );
    assert_eq!(
        card["titles"],
        json!({ "title": { "kind": "title", "name": "Analyst" } })
    );
    assert_eq!(
        card["links"],
        json!({
            "link1": { "uri": "https://ada.example/", "pref": 1 },
            "link2": { "uri": "https://example.org/ada", "pref": 2 },
        })
    );
    let json = export(leap, ExportFormat::JsContact, ExportedBy::User, Vec::new())
        .await?
        .content;
    let card: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        card["anniversaries"]["birthday"]["date"],
        json!({ "@type": "PartialDate", "month": 2, "day": 29 })
    );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_database_keeps_a_birthday_to_its_form(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let set = |birthday: Option<&'static str>| async move {
        db::table("contacts")
            .filter(col("id").eq(ada.id))
            .update(values! { birthday: birthday })
            .await
    };

    for kept in [
        Some("1985-04-12"),
        Some("--04-12"),
        Some("--02-29"),
        Some("0001-12-31"),
        None,
    ] {
        set(kept).await.unwrap_or_else(|error| panic!("{kept:?}: {error}"));
    }
    for refused in [
        "1985-02-30",
        "1985-04-31",
        "--13-01",
        "--00-10",
        "--04-00",
        "1985-4-12",
        "85-04-12",
        "1985/04/12",
        "abcd-04-12",
        "0000-01-01",
        "１985-04-12",
        "1985-04-１2",
        "--04-12 ",
        "19850412",
        "",
    ] {
        let error = set(Some(refused)).await.unwrap_err();
        assert!(
            error.to_string().contains("contacts_birthday_check"),
            "{refused:?}: {error}"
        );
    }
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_database_gives_an_organization_no_personal_details(_app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;

    for details in [values! { birthday: "1985-04-12" }, values! { job_title: "Analyst" }] {
        let error = db::table("contacts")
            .filter(col("id").eq(engines.id))
            .update(details)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("contacts_personal_details_check"), "{error}");
    }
    let kind: String = db::table("contacts")
        .filter(col("id").eq(engines.id))
        .value("kind")
        .await?
        .unwrap();
    assert_eq!(kind, "org");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_stored_web_address_that_isnt_one_doesnt_load(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    db::table("contact_urls")
        .insert(values! { contact_id: ada.id, url: "javascript:alert(1)", position: 0 })
        .await?;

    let unreadable = find(ada.id).await.unwrap_err();
    assert_eq!(unreadable.status(), StatusCode::INTERNAL_SERVER_ERROR, "{unreadable}");
    let error = db::table("contact_urls")
        .insert(values! { contact_id: ada.id, url: "https://ada.example/", position: -1 })
        .await
        .unwrap_err();
    assert!(error.to_string().contains("contact_urls_position_check"), "{error}");
    Ok(())
}
