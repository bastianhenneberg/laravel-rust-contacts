//! What a change keeps in step besides the fields it writes, and the limits of what may be written.

use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    ContactKind, NAME_TURNED_AROUND, TEXT_CONTROL_CHARACTER, WrittenAddress, WrittenAffiliation, WrittenContact,
    affiliate, create, search, update,
};

use crate::common::{self, User, added, count, email, field_errors, person};

async fn found(text: &str) -> laravel::Result<Vec<String>> {
    let page = search(text).paginate(50).await?;
    Ok(page
        .into_items()
        .into_iter()
        .map(|contact| contact.display_name.into_string())
        .collect())
}

#[laravel::test(app = common::create_app)]
async fn a_changed_contact_is_found_and_sorted_by_what_it_is_now(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    added(person("Grace", "Hopper")).await?;

    update(ada.seen(), person("Ada", "Byron")).await?;

    assert_eq!(found("lovelace").await?, Vec::<String>::new());
    assert_eq!(found("byron").await?, ["Ada Byron"]);
    assert_eq!(found("").await?, ["Ada Byron", "Grace Hopper"]);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_has_at_most_twenty_entries_of_a_kind(_app: Application) -> laravel::Result<()> {
    let emails = (0..21).map(|index| email(&format!("ada{index}@example.com"))).collect();

    let error = create(WrittenContact {
        emails,
        ..person("Ada", "Lovelace")
    })
    .await
    .unwrap_err();

    let fields: Vec<_> = field_errors(&error).into_iter().map(|(field, _)| field).collect();
    assert_eq!(fields, ["emails"]);
    assert_eq!(count("contacts").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_note_keeps_its_length(_app: Application) -> laravel::Result<()> {
    let error = create(WrittenContact {
        note: Some("a".repeat(10_001)),
        ..person("Ada", "Lovelace")
    })
    .await
    .unwrap_err();

    let fields: Vec<_> = field_errors(&error).into_iter().map(|(field, _)| field).collect();
    assert_eq!(fields, ["note"]);
    added(WrittenContact {
        note: Some("a".repeat(10_000)),
        ..person("Ada", "Lovelace")
    })
    .await?;
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_text_with_a_control_character_is_refused_on_every_database(_app: Application) -> laravel::Result<()> {
    // PostgreSQL can't store NUL in text: without a check of its own the database refuses it with a 500.
    for (field, written) in [
        (
            "note",
            WrittenContact {
                note: Some("a\u{0}b".to_owned()),
                ..person("Ada", "Lovelace")
            },
        ),
        ("given_name", person("Ada\u{0}", "Lovelace")),
        ("family_name", person("Ada", "Love\u{1b}[31mlace")),
    ] {
        let error = create(written).await.unwrap_err();
        assert_eq!(error.status(), StatusCode::UNPROCESSABLE_ENTITY, "{field}: {error:?}");
        let fields: Vec<_> = field_errors(&error).into_iter().map(|(field, _)| field).collect();
        assert_eq!(fields, [field]);
    }
    assert_eq!(count("contacts").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn every_text_refuses_control_characters_and_a_name_what_turns_it_around(
    _app: Application,
) -> laravel::Result<()> {
    for (field, message, written) in with_a_control_character() {
        let error = create(written).await.unwrap_err();
        assert_eq!(
            field_errors(&error),
            [(field.to_owned(), vec![message.to_owned()])],
            "{field}"
        );
    }
    assert_eq!(count("contacts").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_note_keeps_its_line_breaks_and_every_way_refuses_the_rest(app: Application) -> laravel::Result<()> {
    // A note and an address's extra line keep their line breaks and tabs; a right-to-left name is a name.
    let kept = added(WrittenContact {
        note: Some("first\r\nsecond\tthird\nfourth".to_owned()),
        addresses: vec![WrittenAddress {
            extended: Some("c/o Ärztekammer\nEtage 3".to_owned()),
            ..common::address("Hauptstraße 1", "Hamburg", "DE")
        }],
        ..person("آدا", "لاولیس")
    })
    .await?;
    assert_eq!(kept.note.as_deref(), Some("first\r\nsecond\tthird\nfourth"));

    // A place's function, a change and the route answer the same.
    let engines = added(engines()).await?;
    let place = WrittenAffiliation {
        function: Some("Lead\u{0}".to_owned()),
        ..WrittenAffiliation::at(0)
    };
    let error = affiliate(kept.id, engines.id, place).await.unwrap_err();
    assert_eq!(
        field_errors(&error),
        [("function".to_owned(), vec![TEXT_CONTROL_CHARACTER.to_owned()])]
    );
    let error = update(kept.seen(), person("Ada\u{0}", "Lovelace")).await.unwrap_err();
    assert_eq!(error.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let response = app
        .post("/crm/contacts")
        .header("accept", "application/json")
        .acting_as(&User::admin().await?)
        .json(json!({ "kind": "individual", "given_name": "A\u{0}da", "family_name": "\u{202E}ecalevoL" }))
        .await;
    response.assert_unprocessable();
    assert_eq!(
        response.json()["errors"]["given_name"],
        json!([TEXT_CONTROL_CHARACTER]),
        "{}",
        response.text()
    );
    assert_eq!(response.json()["errors"]["family_name"], json!([NAME_TURNED_AROUND]));
    assert_eq!(count("contacts").await?, 2);
    Ok(())
}

/// For each text field, a contact whose text it refuses, with the field's path and the message.
fn with_a_control_character() -> [(&'static str, &'static str, WrittenContact); 13] {
    let organization = engines;
    let with_address = |change: fn(&mut WrittenAddress)| {
        let mut address = common::address("Hauptstraße 1", "Hamburg", "DE");
        change(&mut address);
        WrittenContact {
            addresses: vec![address],
            ..person("Ada", "Lovelace")
        }
    };
    [
        ("given_name", TEXT_CONTROL_CHARACTER, person("Ada\n", "Lovelace")),
        ("family_name", TEXT_CONTROL_CHARACTER, person("Ada", "Love\tlace")),
        (
            "name",
            TEXT_CONTROL_CHARACTER,
            WrittenContact {
                name: Some("Engines\u{7f}".to_owned()),
                ..organization()
            },
        ),
        ("given_name", NAME_TURNED_AROUND, person("\u{202E}adA", "Lovelace")),
        (
            "family_name",
            NAME_TURNED_AROUND,
            person("Ada", "Love\u{2066}lace\u{2069}"),
        ),
        (
            "name",
            NAME_TURNED_AROUND,
            WrittenContact {
                name: Some("Engines\u{202B}".to_owned()),
                ..organization()
            },
        ),
        (
            "note",
            TEXT_CONTROL_CHARACTER,
            WrittenContact {
                note: Some("line\u{b}feed".to_owned()),
                ..person("Ada", "Lovelace")
            },
        ),
        (
            "addresses.0.label",
            TEXT_CONTROL_CHARACTER,
            with_address(|address| address.label = Some("North\r\n".to_owned())),
        ),
        (
            "addresses.0.street",
            TEXT_CONTROL_CHARACTER,
            with_address(|address| address.street = "Haupt\u{0}straße 1".to_owned()),
        ),
        (
            "addresses.0.extended",
            TEXT_CONTROL_CHARACTER,
            with_address(|address| address.extended = Some("c/o \u{1b}[31m".to_owned())),
        ),
        (
            "addresses.0.postal_code",
            TEXT_CONTROL_CHARACTER,
            with_address(|address| address.postal_code = Some("200\n95".to_owned())),
        ),
        (
            "addresses.0.locality",
            TEXT_CONTROL_CHARACTER,
            with_address(|address| address.locality = "Ham\u{85}burg".to_owned()),
        ),
        (
            "addresses.0.region",
            TEXT_CONTROL_CHARACTER,
            with_address(|address| address.region = Some("\u{0}".to_owned())),
        ),
    ]
}

fn engines() -> WrittenContact {
    WrittenContact {
        name: Some("Engines".to_owned()),
        ..WrittenContact::new(ContactKind::Organization)
    }
}
