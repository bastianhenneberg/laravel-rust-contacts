//! What the database itself refuses, for a row written past the package's functions.

use laravel::db::{self, Values, values};
use laravel::testing::prelude::*;

use crate::common::{self, ada, added};

fn contact(kind: &str, given_name: Option<&str>, name: Option<&str>) -> Values {
    values! {
        uid: laravel::str::uuid7(),
        kind: kind,
        given_name: given_name,
        name: name,
        display_name: "Shown",
        sort_key: "shown",
        search_text: "shown",
        created_at: laravel::now(),
        updated_at: laravel::now(),
    }
}

#[laravel::test(app = common::create_app)]
async fn a_contact_row_keeps_to_its_kind(_app: Application) -> laravel::Result<()> {
    db::table("contacts")
        .insert(contact("individual", Some("Ada"), None))
        .await?;
    db::table("contacts")
        .insert(contact("org", None, Some("Analytical Engines Ltd")))
        .await?;

    for row in [
        contact("robot", Some("Ada"), None),
        contact("individual", Some("Ada"), Some("Analytical Engines Ltd")),
        contact("org", None, None),
        contact("org", Some("Ada"), Some("Analytical Engines Ltd")),
    ] {
        let refused = db::table("contacts").insert(row).await.unwrap_err();
        assert!(refused.to_string().contains("contacts_kind_check"), "{refused}");
    }
    assert_eq!(db::table("contacts").count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_entry_row_keeps_to_its_kinds_and_positions(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let email = |address: &str, kind: &str, position: i16| {
        values! {
            contact_id: ada.id,
            address: address,
            address_lower: address,
            kind: kind,
            position: position,
        }
    };
    db::table("contact_emails")
        .insert(email("third@example.com", "other", 2))
        .await?;

    for (row, constraint) in [
        (email("fourth@example.com", "fax", 3), Some("contact_emails_kind_check")),
        (
            email("fourth@example.com", "work", -1),
            Some("contact_emails_position_check"),
        ),
        (email("fourth@example.com", "work", 0), None),
        (email("ada@example.com", "work", 3), None),
    ] {
        let refused = db::table("contact_emails").insert(row).await.unwrap_err();
        if let Some(constraint) = constraint {
            assert!(refused.to_string().contains(constraint), "{refused}");
        }
    }
    assert_eq!(db::table("contact_emails").count().await?, 3);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_columns_rows_are_found_by_have_indexes(_app: Application) -> laravel::Result<()> {
    let connection = db::default_connection()?;
    for (table, columns) in [
        ("contact_affiliations", &["person_id", "organization_id"][..]),
        ("contact_affiliations", &["organization_id", "position"][..]),
        ("contact_merges", &["into_id"][..]),
    ] {
        let indexed = connection.schema().has_index(table, columns.to_vec()).await?;
        assert!(indexed, "{table} {columns:?}");
    }
    Ok(())
}
