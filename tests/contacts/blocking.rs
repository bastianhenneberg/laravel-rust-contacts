//! Addresses no mail goes to: blocked by their hash, for every contact that lists them, through every change.

use laravel::db::{self, col, values};
use laravel::event;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel_rust_contacts::{
    BlockReason, ContactAbility, EMAIL_ADDRESS_BLOCKED_ALREADY, EMAIL_ADDRESS_INVALID, EMAIL_ADDRESS_NOT_BLOCKED,
    EMAIL_ADDRESS_NOT_LISTED, EmailAddress, EmailBlocked, EmailUnblocked, Seen, WrittenContact, block_email,
    block_email_of, block_emails, blocks_among, blocks_of, deliverable_emails, is_blocked, merge, unblock_email_of,
};
use serde_json::{Value, json};

use crate::common::{self, User, ada, added, count, email, field_errors, person};

fn address(text: &str) -> EmailAddress {
    EmailAddress::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

/// The blocks of `contact` as address, reason and day, to compare.
async fn blocks(
    contact: &laravel_rust_contacts::Contact,
) -> laravel::Result<Vec<(EmailAddress, BlockReason, Timestamp)>> {
    Ok(blocks_of(contact)
        .await?
        .into_iter()
        .map(|block| (block.address, block.reason, block.since))
        .collect())
}

fn day(text: &str) -> Timestamp {
    format!("{text}T00:00:00Z")
        .parse()
        .unwrap_or_else(|error| panic!("{text}: {error}"))
}

#[laravel::test(app = common::create_app)]
async fn an_address_is_blocked_however_it_is_written(_app: Application) -> laravel::Result<()> {
    block_email(&address("Ada@Bücher.DE"), BlockReason::Bounce, day("2024-03-01")).await?;

    assert!(is_blocked(&address("ada@bücher.de")).await?);
    assert!(is_blocked(&address("ADA@xn--bcher-kva.de")).await?);
    assert!(!is_blocked(&address("ada@buecher.de")).await?);
    assert!(!is_blocked(&address("bob@bücher.de")).await?);

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_list_holds_a_hash_and_never_the_address(_app: Application) -> laravel::Result<()> {
    block_email(&address("Ada@Example.com"), BlockReason::Complaint, day("2024-03-01")).await?;

    let rows: Vec<(String, String)> = db::table("contact_email_blocks")
        .select(["address_hash", "reason"])
        .get()
        .await?;
    // printf 'ada@example.com' | sha256sum
    assert_eq!(
        rows,
        [(
            "b5fc85e55755f9e0d030a10ab4429b6b2944855f9a0d60077fe832becbc41d72".to_owned(),
            "complaint".to_owned()
        )]
    );

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_block_keeps_its_first_reason_and_day(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    block_email(&address("ada@example.com"), BlockReason::Bounce, day("2024-03-01")).await?;
    block_email(&address("ADA@example.com"), BlockReason::Complaint, day("2025-01-01")).await?;

    assert_eq!(count("contact_email_blocks").await?, 1);
    assert_eq!(
        blocks(&ada).await?,
        [(address("ada@example.com"), BlockReason::Bounce, day("2024-03-01"))]
    );

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn mail_goes_only_to_the_addresses_that_arent_blocked_in_their_order(_app: Application) -> laravel::Result<()> {
    let ada = added(WrittenContact {
        emails: vec![
            email("first@example.com"),
            email("second@example.com"),
            email("third@example.com"),
        ],
        ..person("Ada", "Lovelace")
    })
    .await?;
    block_email(
        &address("Second@Example.com"),
        BlockReason::SendingFailure,
        day("2024-03-01"),
    )
    .await?;

    assert_eq!(
        deliverable_emails(&ada).await?,
        [address("first@example.com"), address("third@example.com")]
    );
    assert_eq!(
        blocks(&ada).await?,
        [(
            address("second@example.com"),
            BlockReason::SendingFailure,
            day("2024-03-01")
        )]
    );
    let nobody = added(person("Charles", "Babbage")).await?;
    assert_eq!(deliverable_emails(&nobody).await?, []);

    Ok(())
}

// The block belongs to the mailbox: a change, a merge and a deletion of the contacts that list it leave it, and a
// contact that lists it later finds it.
#[laravel::test(app = common::create_app)]
async fn a_block_outlives_every_change_of_the_contacts(_app: Application) -> laravel::Result<()> {
    let blocked = address("ada@example.com");
    block_email(&blocked, BlockReason::Complaint, day("2024-03-01")).await?;
    let ada = added(ada()).await?;

    let without = laravel_rust_contacts::update(
        Seen::new(ada.id, ada.version),
        WrittenContact {
            emails: vec![email("Ada.Lovelace@Example.org")],
            ..person("Ada", "Lovelace")
        },
    )
    .await?;
    let again = laravel_rust_contacts::update(
        Seen::new(without.id, without.version),
        WrittenContact {
            emails: vec![email("ADA@example.com")],
            ..person("Ada", "Lovelace")
        },
    )
    .await?;
    assert_eq!(deliverable_emails(&again).await?, []);

    let twin = added(WrittenContact {
        emails: vec![email("twin@example.com")],
        ..person("Ada", "Lovelace")
    })
    .await?;
    let merged = merge(Seen::new(again.id, again.version), Seen::new(twin.id, twin.version)).await?;
    assert_eq!(deliverable_emails(&merged).await?, [address("twin@example.com")]);

    laravel_rust_contacts::delete(Seen::new(merged.id, merged.version)).await?;
    assert!(is_blocked(&blocked).await?);
    let later = added(WrittenContact {
        emails: vec![email("ada@example.com")],
        ..person("A.", "Lovelace")
    })
    .await?;
    assert_eq!(
        blocks(&later).await?,
        [(blocked, BlockReason::Complaint, day("2024-03-01"))]
    );

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_blocks_of_a_contact_take_one_query(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    block_email(&address("ada@example.com"), BlockReason::Bounce, day("2024-03-01")).await?;
    let queries = common::recording();

    blocks_of(&ada).await?;

    assert_eq!(queries.lock().map(|queries| queries.len()).ok(), Some(1));

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_blocks_among_many_addresses_come_in_their_order_a_query_a_thousand(
    _app: Application,
) -> laravel::Result<()> {
    let many: Vec<EmailAddress> = (0..1001).map(|n| address(&format!("n{n}@example.com"))).collect();
    block_email(&many[1000], BlockReason::Complaint, day("2024-03-02")).await?;
    block_email(&many[3], BlockReason::Bounce, day("2024-03-01")).await?;
    let queries = common::recording();

    let blocked = blocks_among(&many).await?;

    assert_eq!(queries.lock().map(|queries| queries.len()).ok(), Some(2));
    assert_eq!(
        blocked
            .into_iter()
            .map(|block| (block.address, block.reason, block.since))
            .collect::<Vec<_>>(),
        [
            (many[3].clone(), BlockReason::Bounce, day("2024-03-01")),
            (many[1000].clone(), BlockReason::Complaint, day("2024-03-02")),
        ]
    );
    assert_eq!(blocks_among(&[]).await?.len(), 0);

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn many_addresses_are_blocked_a_query_a_thousand_each_with_its_first_reason(
    _app: Application,
) -> laravel::Result<()> {
    block_email(&address("n3@example.com"), BlockReason::Bounce, day("2024-03-01")).await?;
    let mut many: Vec<(EmailAddress, BlockReason, Timestamp)> = (0..1001)
        .map(|n| {
            (
                address(&format!("n{n}@example.com")),
                BlockReason::Complaint,
                day("2024-03-02"),
            )
        })
        .collect();
    many.insert(500, (address("N7@Example.com"), BlockReason::Other, day("2024-03-03")));
    let queries = common::recording();

    block_emails(&many).await?;

    assert_eq!(queries.lock().map(|queries| queries.len()).ok(), Some(2));
    assert_eq!(count("contact_email_blocks").await?, 1001);
    let addresses: Vec<EmailAddress> = [3, 7, 1000].map(|n| address(&format!("n{n}@example.com"))).into();
    assert_eq!(
        blocks_among(&addresses)
            .await?
            .into_iter()
            .map(|block| (block.reason, block.since))
            .collect::<Vec<_>>(),
        [
            (BlockReason::Bounce, day("2024-03-01")),
            (BlockReason::Complaint, day("2024-03-02")),
            (BlockReason::Complaint, day("2024-03-02")),
        ]
    );
    let before = queries.lock().map(|queries| queries.len()).ok();
    block_emails(&[]).await?;
    assert_eq!(queries.lock().map(|queries| queries.len()).ok(), before);

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_read_as_json_names_its_blocked_addresses(app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    block_email(
        &address("Ada.Lovelace@example.org"),
        BlockReason::Bounce,
        day("2024-03-01"),
    )
    .await?;
    let reader = User::may_do(&[ContactAbility::View]).await?;

    let shown = app
        .get(format!("/crm/contacts/{}", ada.id))
        .header("accept", "application/json")
        .acting_as(&reader)
        .await;

    shown.assert_ok();
    assert_eq!(
        shown.json()["email_blocks"],
        json!([{ "address": "Ada.Lovelace@example.org", "reason": "bounce", "since": "2024-03-01T00:00:00Z" }])
    );

    Ok(())
}

#[cfg(feature = "mcp")]
#[laravel::test(app = common::mcp::create_mcp)]
async fn a_contact_shown_through_mcp_names_its_blocked_addresses(app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    block_email(&address("ada@example.com"), BlockReason::Complaint, day("2024-03-01")).await?;
    let viewer = common::mcp::token(&User::may_do(&[ContactAbility::View]).await?).await?;

    let shown = common::mcp::done(&app, &viewer, "contacts_show", json!({ "id": ada.id })).await;

    assert_eq!(
        shown["email_blocks"],
        json!([{ "address": "ada@example.com", "reason": "complaint", "since": "2024-03-01T00:00:00Z" }])
    );

    Ok(())
}

#[cfg(feature = "ui")]
#[laravel::test(app = common::create_app)]
async fn a_contacts_page_shows_its_blocked_addresses(app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    block_email(
        &address("ada@example.com"),
        BlockReason::SendingFailure,
        day("2024-03-01"),
    )
    .await?;
    let reader = User::may_do(&[ContactAbility::View]).await?;

    app.get(format!("/crm/contacts/{}", ada.id))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("vendor/contacts/Show")
        .equals("email_blocks.0.address", "ada@example.com")
        .equals("email_blocks.0.reason", "sending_failure")
        .equals("email_blocks.0.since", "2024-03-01T00:00:00Z")
        .satisfies("email_blocks", |blocks: Vec<serde_json::Value>| blocks.len() == 1);

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_database_keeps_the_list_to_its_reasons_and_one_row_an_address(_app: Application) -> laravel::Result<()> {
    let row = |hash: &str, reason: &str| {
        values! {
            address_hash: hash,
            reason: reason,
            blocked_at: laravel::now(),
            created_at: laravel::now(),
            updated_at: laravel::now(),
        }
    };
    db::table("contact_email_blocks").insert(row("a", "bounce")).await?;

    let refused = db::table("contact_email_blocks")
        .insert(row("b", "spam"))
        .await
        .map_err(|error| error.to_string());
    assert!(
        refused
            .as_ref()
            .is_err_and(|error| error.contains("contact_email_blocks_reason_check")),
        "{refused:?}"
    );
    let twice = db::table("contact_email_blocks")
        .insert(row("a", "other"))
        .await
        .unwrap_err();
    assert!(db::is_unique_violation(&twice), "{twice}");
    assert_eq!(
        db::table("contact_email_blocks")
            .filter(col("address_hash").eq("a"))
            .pluck::<String>("reason")
            .await?,
        ["bounce"]
    );

    Ok(())
}

/// `body` sent to the blocks of `contact` by `user`, as JSON.
async fn send(app: &Application, method: &str, contact: i64, user: &User, body: Value) -> TestResponse {
    let path = format!("/crm/contacts/{contact}/email-blocks");
    let request = if method == "POST" {
        app.post(&path)
    } else {
        app.delete(&path)
    };
    request
        .header("accept", "application/json")
        .acting_as(user)
        .json(body)
        .await
}

/// The reasons the list holds, by hash.
async fn rows() -> laravel::Result<Vec<(String, String)>> {
    db::table("contact_email_blocks")
        .select(["address_hash", "reason"])
        .order_by("address_hash")
        .get()
        .await
}

#[laravel::test(app = common::create_app)]
async fn an_address_of_a_contact_is_blocked_by_hand_and_unblocked_again(app: Application) -> laravel::Result<()> {
    let mut written = ada();
    written.emails.push(email("Ada@Bücher.de"));
    let ada = added(written).await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Block]).await?;

    let response = send(
        &app,
        "POST",
        ada.id.get(),
        &user,
        json!({ "address": "ADA@xn--bcher-kva.de", "reason": "bounce" }),
    )
    .await;

    response.assert_status(StatusCode::CREATED);
    let block = response.json();
    assert_eq!(block["address"], "Ada@bücher.de");
    assert_eq!(block["reason"], "bounce");
    assert_eq!(
        rows().await?.into_iter().map(|(_, reason)| reason).collect::<Vec<_>>(),
        ["bounce"]
    );
    assert!(is_blocked(&address("ada@bücher.de")).await?);
    assert_eq!(
        deliverable_emails(&ada).await?,
        [address("ada@example.com"), address("Ada.Lovelace@Example.org")]
    );

    send(
        &app,
        "DELETE",
        ada.id.get(),
        &user,
        json!({ "address": "ada@bücher.de" }),
    )
    .await
    .assert_status(StatusCode::NO_CONTENT);
    assert_eq!(count("contact_email_blocks").await?, 0);
    assert_eq!(deliverable_emails(&ada).await?.len(), 3);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_block_by_hand_that_doesnt_pass_changes_nothing(app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let other = added(WrittenContact {
        emails: vec![email("charles@example.com")],
        ..person("Charles", "Babbage")
    })
    .await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Block]).await?;
    block_email(
        &address("charles@example.com"),
        BlockReason::Complaint,
        day("2024-03-01"),
    )
    .await?;
    let id = ada.id.get();

    for (method, body, field, message) in [
        ("POST", json!({ "reason": "bounce" }), "address", None),
        (
            "POST",
            json!({ "address": "not an address", "reason": "bounce" }),
            "address",
            Some(EMAIL_ADDRESS_INVALID),
        ),
        (
            "POST",
            json!({ "address": "ada@example.com", "reason": "spite" }),
            "reason",
            None,
        ),
        ("POST", json!({ "address": "ada@example.com" }), "reason", None),
        (
            "POST",
            json!({ "address": "charles@example.com", "reason": "bounce" }),
            "address",
            Some(EMAIL_ADDRESS_NOT_LISTED),
        ),
        (
            "DELETE",
            json!({ "address": "ada@example.com" }),
            "address",
            Some(EMAIL_ADDRESS_NOT_BLOCKED),
        ),
        (
            "DELETE",
            json!({ "address": "charles@example.com" }),
            "address",
            Some(EMAIL_ADDRESS_NOT_LISTED),
        ),
        ("DELETE", json!({}), "address", None),
    ] {
        let response = send(&app, method, id, &user, body.clone()).await;
        response.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
        let errors = response.json()["errors"].clone();
        assert!(errors[field][0].is_string(), "{method} {body}: {errors}");
        if let Some(message) = message {
            assert_eq!(errors[field][0], json!(message), "{method} {body}");
        }
    }
    send(
        &app,
        "POST",
        id,
        &user,
        json!({ "address": "ada@example.com", "reason": "bounce" }),
    )
    .await
    .assert_status(StatusCode::CREATED);
    let again = send(
        &app,
        "POST",
        id,
        &user,
        json!({ "address": "ada@example.com", "reason": "complaint" }),
    )
    .await;
    again.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        again.json()["errors"]["address"][0],
        json!(EMAIL_ADDRESS_BLOCKED_ALREADY)
    );

    assert_eq!(
        blocks(&ada)
            .await?
            .into_iter()
            .map(|(address, reason, _)| (address, reason))
            .collect::<Vec<_>>(),
        [(address("ada@example.com"), BlockReason::Bounce)]
    );
    assert_eq!(blocks(&other).await?.len(), 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn blocking_by_hand_is_told_with_the_contact_and_the_block(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let events = event::fake().only::<EmailBlocked>().only::<EmailUnblocked>();

    let block = block_email_of(ada.id, &address("ADA@example.com"), BlockReason::Complaint).await?;
    unblock_email_of(ada.id, &address("ada@example.com")).await?;

    events.assert_dispatched_where::<EmailBlocked>(|event| {
        event.contact == ada.id && event.block == block && block.reason == BlockReason::Complaint
    });
    events.assert_dispatched_where::<EmailUnblocked>(|event| {
        event.contact == ada.id && event.block.address == block.address && event.block.reason == block.reason
    });
    events.assert_dispatched_times::<EmailBlocked>(1);
    events.assert_dispatched_times::<EmailUnblocked>(1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_refused_block_by_hand_is_not_told(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let events = event::fake().only::<EmailBlocked>().only::<EmailUnblocked>();

    let unlisted = block_email_of(ada.id, &address("bob@example.com"), BlockReason::Bounce)
        .await
        .unwrap_err();
    assert_eq!(
        field_errors(&unlisted),
        [("address".to_owned(), vec![EMAIL_ADDRESS_NOT_LISTED.to_owned()])]
    );
    let unblocked = unblock_email_of(ada.id, &address("ada@example.com")).await.unwrap_err();
    assert_eq!(
        field_errors(&unblocked),
        [("address".to_owned(), vec![EMAIL_ADDRESS_NOT_BLOCKED.to_owned()])]
    );

    events.assert_not_dispatched::<EmailBlocked>();
    events.assert_not_dispatched::<EmailUnblocked>();
    Ok(())
}

/// An application that refuses every block and every unblock by hand when it hears of it, in the transaction, as an
/// audit log that can't write its entry does.
fn refusing_blocks() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.listen_at_dispatch(async |_: event::Event<EmailBlocked>| -> laravel::Result<()> {
                Err(laravel::Error::msg("The block can't be noted."))
            });
            events.listen_at_dispatch(async |_: event::Event<EmailUnblocked>| -> laravel::Result<()> {
                Err(laravel::Error::msg("The unblock can't be noted."))
            });
        })
        .create()
}

#[laravel::test(app = refusing_blocks)]
async fn a_listener_that_fails_undoes_the_block_and_keeps_it(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let ada_address = address("ada@example.com");

    let blocking = block_email_of(ada.id, &ada_address, BlockReason::Complaint)
        .await
        .unwrap_err();
    assert_eq!(blocking.to_string(), "The block can't be noted.");
    assert!(!is_blocked(&ada_address).await?, "the block went with the transaction");

    let since: Timestamp = "2024-03-01T08:00:00Z".parse().unwrap_or_else(|error| panic!("{error}"));
    block_email(&ada_address, BlockReason::Bounce, since).await?;
    let unblocking = unblock_email_of(ada.id, &ada_address).await.unwrap_err();
    assert_eq!(unblocking.to_string(), "The unblock can't be noted.");
    assert_eq!(
        blocks(&ada).await?,
        [(ada_address, BlockReason::Bounce, since)],
        "the block stays as it was"
    );
    Ok(())
}
