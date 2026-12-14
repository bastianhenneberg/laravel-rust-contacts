//! What a change keeps in step besides the fields it writes, and the limits of what may be written.

use laravel::testing::prelude::*;
use laravel_rust_contacts::{WrittenContact, create, search, update};

use crate::common::{self, added, count, email, field_errors, person};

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

    update(ada.id, ada.version, person("Ada", "Byron")).await?;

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
