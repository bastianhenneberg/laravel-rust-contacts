//! The console commands: the switch, and deleting and merging contacts, asked first or with `--force`.

use laravel::event;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{ContactDeleted, ContactExported, ContactsMerged, EXPORT_FORMAT_UNKNOWN, ExportedBy, find};

use crate::common::{self, User, ada, added, count, organization, person};

#[laravel::test(app = common::create_app)]
async fn the_routes_are_switched_off_and_on(app: Application) -> laravel::Result<()> {
    let user = User::admin().await?;
    let list = async || {
        app.get("/crm/contacts")
            .header("accept", "application/json")
            .acting_as(&user)
            .await
            .status()
    };

    app.command("contacts:disable")
        .await
        .assert_successful()
        .assert_error_output_contains("The address book's routes are off; the contacts stay.");
    assert_eq!(list().await, StatusCode::NOT_FOUND);

    app.command("contacts:enable")
        .await
        .assert_successful()
        .assert_error_output_contains("The address book's routes are on.");
    assert_eq!(list().await, StatusCode::OK);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_is_deleted_once_confirmed(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let events = event::fake().only::<ContactDeleted>();

    app.command(&format!("contacts:delete {}", lovelace.id))
        .expects_confirmation("Delete this contact?", false)
        .await
        .assert_failed()
        .assert_error_output_contains("Ada Lovelace")
        .assert_error_output_contains("Nothing was deleted.");
    assert_eq!(count("contacts").await?, 1);
    // Without anyone to ask, nothing is deleted either.
    app.command(&format!("contacts:delete {} --no-interaction", lovelace.id))
        .await
        .assert_failed();
    assert_eq!(count("contacts").await?, 1);

    app.command(&format!("contacts:delete {}", lovelace.id))
        .expects_confirmation("Delete this contact?", true)
        .await
        .assert_successful()
        .assert_error_output_contains(&format!("Deleted contact {}.", lovelace.id));

    assert_eq!(count("contacts").await?, 0);
    events.assert_dispatched::<ContactDeleted>();
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_is_deleted_with_force(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;

    app.command(&format!("contacts:delete {} --force", lovelace.id))
        .await
        .assert_successful();
    assert_eq!(count("contacts").await?, 0);
    app.command("contacts:delete 999999 --force")
        .await
        .assert_failed()
        .assert_error_output_contains("There is no contact 999999.");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_is_merged_once_confirmed(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;
    let events = event::fake().only::<ContactsMerged>();

    app.command(&format!("contacts:merge {} {}", king.id, lovelace.id))
        .expects_confirmation("Merge these contacts?", false)
        .await
        .assert_failed()
        .assert_error_output_contains("Goes: contact")
        .assert_error_output_contains("Ada King")
        .assert_error_output_contains("Stays: contact")
        .assert_error_output_contains("Ada Lovelace");
    assert_eq!(count("contacts").await?, 2);
    // Without anyone to ask, nothing is merged either.
    app.command(&format!("contacts:merge {} {} --no-interaction", king.id, lovelace.id))
        .await
        .assert_failed();
    assert_eq!(count("contacts").await?, 2);

    app.command(&format!("contacts:merge {} {} --force", king.id, lovelace.id))
        .await
        .assert_successful()
        .assert_error_output_contains(&format!("Merged contact {} into {}.", king.id, lovelace.id));

    assert_eq!(count("contacts").await?, 1);
    assert_eq!(find(king.id).await?.map(|found| found.id), Some(lovelace.id));
    events.assert_dispatched::<ContactsMerged>();
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_merge_the_package_refuses_says_why(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;

    app.command(&format!("contacts:merge {} {} --force", engines.id, lovelace.id))
        .await
        .assert_failed()
        .assert_error_output_contains("Only two people or two organizations can be merged.");
    app.command(&format!("contacts:merge {} 999999 --force", lovelace.id))
        .await
        .assert_failed()
        .assert_error_output_contains("There is no contact 999999.");

    assert_eq!(count("contacts").await?, 2);
    Ok(())
}

#[laravel::test(app = common::refusing)]
async fn the_application_refuses_on_the_console_too(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;

    app.command(&format!("contacts:delete {} --force", lovelace.id))
        .await
        .assert_failed()
        .assert_error_output_contains("The contact is a customer.");
    app.command(&format!("contacts:merge {} {} --force", king.id, lovelace.id))
        .await
        .assert_failed()
        .assert_error_output_contains("Both contacts are customers.");

    assert_eq!(count("contacts").await?, 2);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_operator_exports_a_contact_to_standard_output(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let events = event::fake().only::<ContactExported>();

    app.command(&format!("contacts:export {}", lovelace.id))
        .await
        .assert_successful()
        .assert_output_contains("BEGIN:VCARD")
        .assert_output_contains(&format!("UID:urn:uuid:{}", lovelace.uid))
        .assert_output_contains("END:VCARD");
    let output = app.command(&format!("contacts:export {}", lovelace.id)).await;
    let card = output.output();
    assert!(card.ends_with("END:VCARD\r\n"), "{card:?}");
    assert!(!card.replace("\r\n", "").contains(['\r', '\n']), "{card:?}");
    app.command(&format!("contacts:export {} --format jscontact", lovelace.id))
        .await
        .assert_successful()
        .assert_output_contains("\"@type\": \"Card\"");
    events.assert_dispatched_where::<ContactExported>(|event| {
        event.contact.id == lovelace.id && event.by == ExportedBy::Console
    });
    events.assert_dispatched_times::<ContactExported>(3);

    // A missing contact first, then a format that is none: neither leaves anything.
    app.command("contacts:export 999999 --format pdf")
        .await
        .assert_failed()
        .assert_error_output_contains("There is no contact 999999.")
        .assert_output_missing("VCARD");
    app.command(&format!("contacts:export {} --format pdf", lovelace.id))
        .await
        .assert_failed()
        .assert_error_output_contains(EXPORT_FORMAT_UNKNOWN)
        .assert_output_missing("Lovelace");
    events.assert_dispatched_times::<ContactExported>(3);
    Ok(())
}
