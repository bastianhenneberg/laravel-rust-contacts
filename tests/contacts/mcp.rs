//! The address book's tools for MCP clients: for the same people as the routes, with the same checks, in the same
//! order: the ability first, then the contact, then the arguments.

use std::sync::atomic::Ordering;

use laravel::db::{self, Driver, col, values};
use laravel::event;
use laravel::feature;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    CONTACT_CHANGED, ContactAbility, ContactExported, ContactId, EMAIL_ADDRESS_BLOCKED_ALREADY,
    EMAIL_ADDRESS_NOT_BLOCKED, EMAIL_ADDRESS_NOT_LISTED, EXPORT_FORMAT_UNKNOWN, ExportedBy, KIND_UNKNOWN,
    NAME_TURNED_AROUND, ORGANIZATION_NAME_REQUIRED, PER_PAGE, TEXT_CONTROL_CHARACTER, WrittenAffiliation, address_book,
    affiliate, find,
};
use serde_json::Value;

use crate::common::mcp::{
    DELETIONS_HEARD, FORBIDDEN, NOT_FOUND, call, call_as_agent, create_mcp, done, invalid, pausing_creation_mcp,
    reading_token, refused, refusing_mcp, refusing_once_deleted_mcp, rpc, token,
};
use crate::common::{self, User, ada, added, count, organization, person, reads_their_organizations, recording};

/// Every tool, with the ability it needs besides `View` and arguments that don't pass, for the organization
/// `organization` and the person `person`.
fn every_tool(organization: ContactId, person: ContactId) -> Vec<(&'static str, ContactAbility, Value)> {
    use ContactAbility::{Block, Create, Delete, Export, Merge, Update, View};
    vec![
        ("contacts_list", View, json!({ "kind": "nobody" })),
        ("contacts_show", View, json!({ "id": "x" })),
        ("contacts_create", Create, json!({ "kind": "org", "name": "" })),
        (
            "contacts_update",
            Update,
            json!({ "id": organization, "version": 1, "kind": "org", "name": "" }),
        ),
        (
            "contacts_delete",
            Delete,
            json!({ "id": organization, "version": "one" }),
        ),
        (
            "contacts_merge",
            Merge,
            json!({ "id": organization, "version": 1, "from": "x", "from_version": 1 }),
        ),
        (
            "contacts_export",
            Export,
            json!({ "id": organization, "format": "pdf" }),
        ),
        ("contacts_people", View, json!({ "id": organization, "page": 0 })),
        (
            "contacts_affiliate",
            Update,
            json!({ "id": organization, "person": person, "position": -1 }),
        ),
        (
            "contacts_unaffiliate",
            Update,
            json!({ "id": organization, "person": "x" }),
        ),
        (
            "contacts_block_email",
            Block,
            json!({ "id": organization, "address": "office@engines.example", "reason": "spite" }),
        ),
        (
            "contacts_unblock_email",
            Block,
            json!({ "id": organization, "address": "not an address" }),
        ),
    ]
}

/// The names of the tools a token sees.
async fn listed(app: &Application, token: &str) -> Vec<String> {
    let response = rpc(app, token, "tools/list", json!({})).await;
    response.assert_ok();
    response.json()["result"]["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect()
}

#[laravel::test(app = create_mcp)]
async fn a_client_without_a_token_is_turned_away(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;

    for (tool, _, arguments) in every_tool(engines.id, lovelace.id) {
        rpc(&app, "", "tools/call", json!({ "name": tool, "arguments": arguments }))
            .await
            .assert_unauthorized();
    }
    assert_eq!(count("contacts").await?, 2);

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn someone_who_may_not_is_refused_before_their_arguments_are_read(app: Application) -> laravel::Result<()> {
    use ContactAbility::{Block, Create, Delete, Export, Merge, Update, View};
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    let nobody = token(&User::may_do(&[]).await?).await?;
    let viewer = token(&User::may_do(&[View]).await?).await?;
    let without_view = token(&User::may_do(&[Create, Update, Delete, Merge, Export, Block]).await?).await?;
    let robot = token(&User::robot().await?).await?;

    for (tool, ability, arguments) in every_tool(engines.id, lovelace.id) {
        let mut refused_to = vec![&nobody, &without_view, &robot];
        if ability != View {
            refused_to.push(&viewer);
        }
        for holder in refused_to {
            assert_eq!(
                refused(&app, holder, tool, arguments.clone()).await,
                FORBIDDEN,
                "{tool}"
            );
        }
    }
    // Arguments that would pass, or meet a changed contact, tell no more either: nothing of a contact without View.
    for (tool, arguments) in [
        ("contacts_list", json!({ "search": "lovelace" })),
        ("contacts_show", json!({ "id": lovelace.id })),
        (
            "contacts_update",
            json!({ "id": lovelace.id, "version": 9, "kind": "individual", "family_name": "Byron" }),
        ),
        ("contacts_delete", json!({ "id": lovelace.id, "version": 9 })),
        (
            "contacts_merge",
            json!({ "id": engines.id, "version": 1, "from": lovelace.id, "from_version": 9 }),
        ),
        ("contacts_people", json!({ "id": engines.id })),
        ("contacts_affiliate", json!({ "id": engines.id, "person": lovelace.id })),
        ("contacts_export", json!({ "id": lovelace.id })),
        (
            "contacts_block_email",
            json!({ "id": lovelace.id, "address": "ada@example.com", "reason": "bounce" }),
        ),
        (
            "contacts_unblock_email",
            json!({ "id": lovelace.id, "address": "ada@example.com" }),
        ),
    ] {
        assert_eq!(refused(&app, &without_view, tool, arguments).await, FORBIDDEN, "{tool}");
    }
    assert_eq!(count("contacts").await?, 2);
    assert_eq!(find(lovelace.id).await?.map(|contact| contact.version), Some(1));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn an_agent_acts_only_as_far_as_its_person_and_its_access_may(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    let nobody = User::may_do(&[]).await?.id.to_string();
    let creator = User::may_do(&[ContactAbility::View, ContactAbility::Create])
        .await?
        .id
        .to_string();

    for (tool, _, arguments) in every_tool(engines.id, lovelace.id) {
        let answer = call_as_agent(&app, &nobody, tool, arguments).await;
        assert_eq!(
            answer["result"]["content"][0]["text"],
            json!(FORBIDDEN),
            "{tool}: {answer}"
        );
    }
    let reading = call_as_agent(
        &app,
        &format!("{creator};read"),
        "contacts_create",
        json!({ "kind": "org", "name": "Difference Engines" }),
    )
    .await;
    assert_eq!(
        reading["error"]["message"],
        json!("Unknown tool: contacts_create"),
        "{reading}"
    );
    assert_eq!(count("contacts").await?, 2);

    let created = call_as_agent(
        &app,
        &creator,
        "contacts_create",
        json!({ "kind": "org", "name": "Difference Engines" }),
    )
    .await;
    assert_eq!(created["result"]["isError"], json!(false), "{created}");
    let id = ContactId::new(
        created["result"]["structuredContent"]["contact"]["id"]
            .as_i64()
            .unwrap_or_default(),
    );
    assert_eq!(
        find(id).await?.map(|contact| contact.display_name.as_str().to_owned()),
        Some("Difference Engines".to_owned())
    );
    assert_eq!(count("contacts").await?, 3);

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_missing_contact_is_not_found_before_the_other_arguments_are_read(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let admin = token(&User::admin().await?).await?;
    let missing = ContactId::new(999_999);

    for (tool, _, arguments) in every_tool(missing, lovelace.id) {
        if matches!(tool, "contacts_list" | "contacts_show" | "contacts_create") {
            continue;
        }
        assert_eq!(refused(&app, &admin, tool, arguments).await, NOT_FOUND, "{tool}");
    }
    let shown = refused(&app, &admin, "contacts_show", json!({ "id": missing })).await;
    assert_eq!(shown, NOT_FOUND);
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let no_person = json!({ "id": engines.id, "person": missing, "position": -1 });
    assert_eq!(refused(&app, &admin, "contacts_affiliate", no_person).await, NOT_FOUND);
    let no_from = json!({ "id": lovelace.id, "version": "one", "from": missing, "from_version": 1 });
    assert_eq!(refused(&app, &admin, "contacts_merge", no_from).await, NOT_FOUND);
    let no_contact = json!({ "id": missing, "version": "one", "kind": "individual" });
    assert_eq!(refused(&app, &admin, "contacts_update", no_contact).await, NOT_FOUND);

    // Arguments that pass meet the missing contact in the change itself.
    for (tool, arguments) in [
        (
            "contacts_update",
            json!({ "id": missing, "version": 1, "kind": "org", "name": "Engines" }),
        ),
        ("contacts_delete", json!({ "id": missing, "version": 1 })),
        (
            "contacts_merge",
            json!({ "id": missing, "version": 1, "from": lovelace.id, "from_version": 1 }),
        ),
        (
            "contacts_merge",
            json!({ "id": lovelace.id, "version": 1, "from": missing, "from_version": 1 }),
        ),
        ("contacts_affiliate", json!({ "id": missing, "person": lovelace.id })),
        ("contacts_affiliate", json!({ "id": engines.id, "person": missing })),
        ("contacts_unaffiliate", json!({ "id": missing, "person": lovelace.id })),
        ("contacts_unaffiliate", json!({ "id": engines.id, "person": missing })),
        (
            "contacts_block_email",
            json!({ "id": missing, "address": "ada@example.com", "reason": "bounce" }),
        ),
        (
            "contacts_unblock_email",
            json!({ "id": missing, "address": "ada@example.com" }),
        ),
    ] {
        assert_eq!(refused(&app, &admin, tool, arguments).await, NOT_FOUND, "{tool}");
    }
    assert_eq!(count("contacts").await?, 2);
    assert_eq!(find(lovelace.id).await?.map(|contact| contact.version), Some(1));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn arguments_that_dont_pass_are_named_by_their_field(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    let admin = token(&User::admin().await?).await?;

    for (tool, field, message) in [
        ("contacts_list", "kind", Some(KIND_UNKNOWN)),
        ("contacts_show", "id", None),
        ("contacts_create", "name", Some(ORGANIZATION_NAME_REQUIRED)),
        ("contacts_update", "name", Some(ORGANIZATION_NAME_REQUIRED)),
        ("contacts_delete", "version", None),
        ("contacts_merge", "from", None),
        ("contacts_export", "format", Some(EXPORT_FORMAT_UNKNOWN)),
        ("contacts_people", "page", None),
        ("contacts_affiliate", "position", None),
        ("contacts_unaffiliate", "person", None),
        ("contacts_block_email", "reason", None),
        ("contacts_unblock_email", "address", None),
    ] {
        let arguments = every_tool(engines.id, lovelace.id)
            .into_iter()
            .find_map(|(name, _, arguments)| (name == tool).then_some(arguments))
            .unwrap_or_default();
        let errors = invalid(&app, &admin, tool, arguments).await;
        assert!(errors[field][0].is_string(), "{tool}: {errors}");
        if let Some(message) = message {
            assert_eq!(errors[field][0], json!(message), "{tool}");
        }
    }
    for (tool, arguments) in [
        ("contacts_create", json!({ "kind": "robot", "name": "Engines" })),
        (
            "contacts_update",
            json!({ "id": engines.id, "version": 1, "kind": "robot", "name": "Engines" }),
        ),
    ] {
        let errors = invalid(&app, &admin, tool, arguments).await;
        assert_eq!(errors["kind"], json!([KIND_UNKNOWN]), "{tool}");
    }
    let controlled = json!({ "kind": "individual", "given_name": "A\u{0}da", "family_name": "\u{202E}ecalevoL" });
    let errors = invalid(&app, &admin, "contacts_create", controlled).await;
    assert_eq!(
        (errors["given_name"].clone(), errors["family_name"].clone()),
        (json!([TEXT_CONTROL_CHARACTER]), json!([NAME_TURNED_AROUND]))
    );
    let without_id = invalid(&app, &admin, "contacts_update", json!({ "version": 1 })).await;
    assert!(without_id["id"][0].is_string(), "{without_id}");
    let without_version = invalid(
        &app,
        &admin,
        "contacts_update",
        json!({ "id": engines.id, "kind": "org", "name": "" }),
    )
    .await;
    assert!(
        without_version["version"][0].is_string() && without_version["name"][0].is_string(),
        "{without_version}"
    );
    assert_eq!(count("contacts").await?, 2);
    assert_eq!(find(engines.id).await?.map(|contact| contact.version), Some(1));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_viewer_lists_shows_and_pages_contacts(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    affiliate(lovelace.id, engines.id, WrittenAffiliation::at(0)).await?;
    db::table("customers")
        .insert(values! { contact_id: lovelace.id })
        .await?;
    let viewer = token(&User::may_do(&[ContactAbility::View]).await?).await?;

    let listed = done(&app, &viewer, "contacts_list", json!({ "search": "lovelace" })).await;
    assert_eq!(listed["total"], json!(1));
    assert_eq!(listed["current_page"], json!(1));
    assert_eq!(listed["last_page"], json!(1));
    assert_eq!(listed["data"][0]["id"], json!(lovelace.id));
    assert_eq!(listed["data"][0]["email"], json!("ada@example.com"));
    assert_eq!(listed["data"][0]["organizations"], json!(["Analytical Engines Ltd"]));
    assert_eq!(
        listed["data"][0].get("version"),
        None,
        "the list holds what a list shows"
    );
    assert_eq!(
        listed["data"][0]["links"][0]["href"]
            .as_str()
            .map(|href| href.starts_with("/customers/")),
        Some(true)
    );
    let organizations = done(&app, &viewer, "contacts_list", json!({ "kind": "org" })).await;
    assert_eq!(organizations["data"][0]["id"], json!(engines.id));
    assert_eq!(organizations["total"], json!(1));
    let beyond = done(&app, &viewer, "contacts_list", json!({ "page": 2 })).await;
    assert_eq!(
        (beyond["data"].clone(), beyond["current_page"].clone()),
        (json!([]), json!(2))
    );

    let shown = done(&app, &viewer, "contacts_show", json!({ "id": lovelace.id })).await;
    assert_eq!(shown["display_name"], json!("Ada Lovelace"));
    assert_eq!(shown["version"], json!(1));
    assert_eq!(shown["emails"][0]["address"], json!("ada@example.com"));
    assert_eq!(shown["links"].as_array().map(Vec::len), Some(1));

    let people = done(&app, &viewer, "contacts_people", json!({ "id": engines.id })).await;
    assert_eq!(people["total"], json!(1));
    assert_eq!(people["data"][0]["person_id"], json!(lovelace.id));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_merged_key_shows_the_contact_it_went_into_and_changes_nothing(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;
    laravel_rust_contacts::merge(king.seen(), lovelace.seen()).await?;
    let admin = token(&User::admin().await?).await?;

    let shown = done(&app, &admin, "contacts_show", json!({ "id": king.id })).await;
    assert_eq!(shown["id"], json!(lovelace.id));
    let update = json!({ "id": king.id, "version": 1, "kind": "individual", "family_name": "Byron" });
    assert_eq!(refused(&app, &admin, "contacts_update", update).await, NOT_FOUND);
    let delete = json!({ "id": king.id, "version": 1 });
    assert_eq!(refused(&app, &admin, "contacts_delete", delete).await, NOT_FOUND);
    assert_eq!(find(lovelace.id).await?.map(|contact| contact.version), Some(2));
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let babbage = added(organization("Babbage & Co")).await?;
    affiliate(lovelace.id, engines.id, WrittenAffiliation::at(0)).await?;
    laravel_rust_contacts::merge(babbage.seen(), engines.seen()).await?;
    let people = json!({ "id": babbage.id });
    assert_eq!(refused(&app, &admin, "contacts_people", people).await, NOT_FOUND);

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_contact_is_added_with_its_possible_duplicates(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let creator = token(&User::may_do(&[ContactAbility::View, ContactAbility::Create]).await?).await?;

    let created = done(
        &app,
        &creator,
        "contacts_create",
        json!({
            "kind": "individual",
            "given_name": "Augusta",
            "family_name": "King",
            "emails": [{ "address": "ADA@example.com", "kind": "home" }],
            "phones": [{ "number": "040 123456", "kind": "mobile" }],
            "addresses": [{
                "kind": "billing",
                "street": "St James's Square 12",
                "locality": "London",
                "country": "gb",
            }],
            "note": "Countess of Lovelace",
        }),
    )
    .await;

    let id = ContactId::new(created["contact"]["id"].as_i64().unwrap_or_default());
    assert_eq!(created["possible_duplicates"][0]["id"], json!(lovelace.id));
    let stored = find(id).await?.expect("the contact was added");
    assert_eq!(stored.display_name.as_str(), "Augusta King");
    assert_eq!(stored.emails.len(), 1);
    assert_eq!(stored.phones[0].number.e164(), "+4940123456");
    assert_eq!(stored.addresses[0].country.as_str(), "GB");
    assert_eq!(count("contacts").await?, 2);

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_contact_is_changed_on_its_version(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let editor = token(&User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?).await?;
    let change = |version: i64| {
        json!({
            "id": lovelace.id,
            "version": version,
            "kind": "individual",
            "given_name": "Ada",
            "family_name": "Byron",
        })
    };

    let changed = done(&app, &editor, "contacts_update", change(1)).await;
    assert_eq!(changed["display_name"], json!("Ada Byron"));
    assert_eq!(changed["version"], json!(2));
    let stored = find(lovelace.id).await?.expect("the contact is there");
    assert_eq!(
        stored
            .family_name
            .as_ref()
            .map(laravel_rust_contacts::PersonalText::as_str),
        Some("Byron")
    );
    assert!(
        stored.emails.is_empty() && stored.phones.is_empty() && stored.addresses.is_empty() && stored.note.is_none()
    );

    let stale = invalid(&app, &editor, "contacts_update", change(1)).await;
    assert_eq!(stale, json!({ "version": [CONTACT_CHANGED] }));
    assert_eq!(find(lovelace.id).await?.map(|contact| contact.version), Some(2));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_contact_is_deleted_on_its_version(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let holder = token(&User::may_do(&[ContactAbility::View, ContactAbility::Delete]).await?).await?;

    let stale = invalid(
        &app,
        &holder,
        "contacts_delete",
        json!({ "id": lovelace.id, "version": 7 }),
    )
    .await;
    assert_eq!(stale, json!({ "version": [CONTACT_CHANGED] }));
    assert_eq!(count("contacts").await?, 1);

    let deleted = done(
        &app,
        &holder,
        "contacts_delete",
        json!({ "id": lovelace.id, "version": 1 }),
    )
    .await;
    assert_eq!(deleted, json!({ "deleted": lovelace.id }));
    assert_eq!(count("contacts").await?, 0);
    assert_eq!(count("contact_emails").await?, 0);

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn two_contacts_are_merged_on_their_versions(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;
    let holder = token(&User::may_do(&[ContactAbility::View, ContactAbility::Merge]).await?).await?;
    let merging = |from_version: i64, version: i64| {
        json!({
            "id": lovelace.id,
            "version": version,
            "from": king.id,
            "from_version": from_version,
        })
    };

    let stale_from = invalid(&app, &holder, "contacts_merge", merging(5, 1)).await;
    assert_eq!(stale_from, json!({ "from_version": [CONTACT_CHANGED] }));
    let stale_into = invalid(&app, &holder, "contacts_merge", merging(1, 5)).await;
    assert_eq!(stale_into, json!({ "version": [CONTACT_CHANGED] }));
    let missing_from = json!({ "id": lovelace.id, "version": 1, "from": 999_999, "from_version": 1 });
    assert_eq!(refused(&app, &holder, "contacts_merge", missing_from).await, NOT_FOUND);
    assert_eq!(count("contacts").await?, 2);

    let into = done(&app, &holder, "contacts_merge", merging(1, 1)).await;
    assert_eq!(into["id"], json!(lovelace.id));
    assert_eq!(into["version"], json!(2));
    assert_eq!(count("contacts").await?, 1);
    assert_eq!(find(king.id).await?.map(|contact| contact.id), Some(lovelace.id));

    Ok(())
}

#[laravel::test(app = refusing_mcp)]
async fn the_applications_refusal_comes_with_its_reason(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;
    let admin = token(&User::admin().await?).await?;

    let deletion = invalid(
        &app,
        &admin,
        "contacts_delete",
        json!({ "id": lovelace.id, "version": 1 }),
    )
    .await;
    assert_eq!(deletion, json!({ "id": ["The contact is a customer."] }));
    let merge = json!({ "id": lovelace.id, "version": 1, "from": king.id, "from_version": 1 });
    assert_eq!(
        invalid(&app, &admin, "contacts_merge", merge).await,
        json!({ "from": ["Both contacts are customers."] })
    );
    assert_eq!(count("contacts").await?, 2);
    assert_eq!(find(lovelace.id).await?.map(|contact| contact.version), Some(1));

    Ok(())
}

// A call runs in one transaction with its entry in the log, and mcp-access may run it again: what it tells the
// application waits for the commit, and a rollback leaves nothing heard and nothing deleted.
#[laravel::test(app = refusing_once_deleted_mcp)]
async fn a_deletion_rolled_back_after_its_event_is_heard_by_nobody(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let admin = token(&User::admin().await?).await?;

    let refused = invalid(
        &app,
        &admin,
        "contacts_delete",
        json!({ "id": lovelace.id, "version": 1 }),
    )
    .await;

    assert_eq!(refused, json!({ "id": ["The contact is a customer."] }));
    assert_eq!(DELETIONS_HEARD.load(Ordering::SeqCst), 0);
    assert_eq!(find(lovelace.id).await?.map(|contact| contact.version), Some(1));
    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_person_is_placed_at_an_organization_and_removed(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    let editor = token(&User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?).await?;
    let placing = json!({ "id": engines.id, "person": lovelace.id, "function": "Programmer" });

    let placed = done(&app, &editor, "contacts_affiliate", placing).await;
    assert_eq!(placed["person_id"], json!(lovelace.id));
    assert_eq!(placed["organization_id"], json!(engines.id));
    assert_eq!(placed["function"], json!("Programmer"));
    assert_eq!(count("contact_affiliations").await?, 1);
    let backwards = json!({ "id": lovelace.id, "person": engines.id });
    assert!(invalid(&app, &editor, "contacts_affiliate", backwards).await["person"][0].is_string());

    let removing = json!({ "id": engines.id, "person": lovelace.id });
    let removed = done(&app, &editor, "contacts_unaffiliate", removing.clone()).await;
    assert_eq!(removed["removed"]["person"], json!(lovelace.id));
    assert_eq!(count("contact_affiliations").await?, 0);
    assert_eq!(
        refused(&app, &editor, "contacts_unaffiliate", removing).await,
        NOT_FOUND
    );
    let rows: u64 = db::table("contacts").filter(col("version").eq(1)).count().await?;
    assert_eq!(rows, 2);

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn an_address_is_blocked_and_unblocked_for_someone_who_may(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let blocker = token(&User::may_do(&[ContactAbility::View, ContactAbility::Block]).await?).await?;
    let updater = token(&User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?).await?;
    let blocking = json!({ "id": lovelace.id, "address": "ADA@example.com", "reason": "complaint" });

    assert_eq!(
        refused(&app, &updater, "contacts_block_email", blocking.clone()).await,
        FORBIDDEN
    );
    let block = done(&app, &blocker, "contacts_block_email", blocking.clone()).await;
    assert_eq!(
        (block["address"].clone(), block["reason"].clone()),
        (json!("ada@example.com"), json!("complaint"))
    );
    let rows: Vec<String> = db::table("contact_email_blocks").pluck("reason").await?;
    assert_eq!(rows, ["complaint"]);
    let again = invalid(&app, &blocker, "contacts_block_email", blocking).await;
    assert_eq!(again["address"], json!([EMAIL_ADDRESS_BLOCKED_ALREADY]));
    let other = json!({ "id": lovelace.id, "address": "bob@example.com", "reason": "bounce" });
    let unlisted = invalid(&app, &blocker, "contacts_block_email", other).await;
    assert_eq!(unlisted["address"], json!([EMAIL_ADDRESS_NOT_LISTED]));

    let unblocking = json!({ "id": lovelace.id, "address": "ada@example.com" });
    let lifted = done(&app, &blocker, "contacts_unblock_email", unblocking.clone()).await;
    assert_eq!(lifted["unblocked"]["reason"], json!("complaint"));
    assert_eq!(count("contact_email_blocks").await?, 0);
    let again = invalid(&app, &blocker, "contacts_unblock_email", unblocking).await;
    assert_eq!(again["address"], json!([EMAIL_ADDRESS_NOT_BLOCKED]));
    assert_eq!(find(lovelace.id).await?.map(|contact| contact.version), Some(1));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn the_tools_are_listed_with_what_they_do(app: Application) -> laravel::Result<()> {
    let admin = token(&User::admin().await?).await?;

    let response = rpc(&app, &admin, "tools/list", json!({})).await;
    response.assert_ok();
    let tools = response.json()["result"]["tools"].clone();
    let tools = tools.as_array().cloned().unwrap_or_default();
    assert_eq!(tools.len(), 12);
    let list = tools
        .iter()
        .find(|tool| tool["name"] == json!("contacts_list"))
        .cloned()
        .unwrap_or_default();
    let german: serde_json::Map<String, Value> = serde_json::from_str(include_str!("../../lang/de.json"))?;
    for tool in &tools {
        let description = tool["description"].as_str().unwrap_or_default();
        let english = description.replace(&format!("{PER_PAGE} to a page"), ":per_page to a page");
        assert!(german.contains_key(&english), "{}", tool["name"]);
    }
    assert!(
        list["description"]
            .as_str()
            .is_some_and(|text| text.starts_with(&format!("Lists contacts, {PER_PAGE} to a page")))
    );
    assert_eq!(list["annotations"]["readOnlyHint"], json!(true));
    let merge = tools
        .iter()
        .find(|tool| tool["name"] == json!("contacts_merge"))
        .cloned()
        .unwrap_or_default();
    assert_eq!(merge["annotations"]["destructiveHint"], json!(true));
    assert_eq!(
        merge["inputSchema"]["required"],
        json!(["id", "version", "from", "from_version"])
    );

    let reading = reading_token(&User::admin().await?).await?;
    assert_eq!(
        listed(&app, &reading).await,
        ["contacts_list", "contacts_show", "contacts_export", "contacts_people"]
    );

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn switched_off_the_tools_are_gone(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let admin = token(&User::admin().await?).await?;

    feature::deactivate(address_book).await?;
    assert_eq!(listed(&app, &admin).await, Vec::<String>::new());
    let answer = rpc(
        &app,
        &admin,
        "tools/call",
        json!({ "name": "contacts_show", "arguments": { "id": lovelace.id } }),
    )
    .await;
    assert_eq!(answer.json()["error"]["message"], json!("Unknown tool: contacts_show"));

    feature::activate(address_book).await?;
    assert_eq!(listed(&app, &admin).await.len(), 12);
    let shown = call(&app, &admin, "contacts_show", json!({ "id": lovelace.id })).await;
    assert_eq!(shown["isError"], json!(false));

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn someone_who_may_not_learns_nothing_of_a_missing_contact(app: Application) -> laravel::Result<()> {
    use ContactAbility::{Block, Create, Delete, Export, Merge, Update, View};
    let lovelace = added(ada()).await?;
    let nobody = token(&User::may_do(&[]).await?).await?;
    let viewer = token(&User::may_do(&[View]).await?).await?;
    let without_view = token(&User::may_do(&[Create, Update, Delete, Merge, Export, Block]).await?).await?;
    let missing = ContactId::new(999_999);

    for (tool, ability, arguments) in every_tool(missing, lovelace.id) {
        let mut refused_to = vec![&nobody, &without_view];
        if ability != View {
            refused_to.push(&viewer);
        }
        for holder in refused_to {
            assert_eq!(
                refused(&app, holder, tool, arguments.clone()).await,
                FORBIDDEN,
                "{tool}"
            );
        }
    }

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_page_far_past_the_end_is_empty(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    affiliate(lovelace.id, engines.id, WrittenAffiliation::at(0)).await?;
    let viewer = token(&User::may_do(&[ContactAbility::View]).await?).await?;

    let listed = done(&app, &viewer, "contacts_list", json!({ "page": u64::MAX })).await;
    assert_eq!(listed["data"], json!([]));
    let people = done(&app, &viewer, "contacts_people", json!({ "id": engines.id, "page": 2 })).await;
    assert_eq!(
        (people["data"].clone(), people["current_page"].clone()),
        (json!([]), json!(2))
    );

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn every_tool_says_what_it_does_to_the_contacts(app: Application) -> laravel::Result<()> {
    let admin = token(&User::admin().await?).await?;
    let response = rpc(&app, &admin, "tools/list", json!({})).await;
    let tools = response.json()["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for tool in &tools {
        let name = tool["name"].as_str().unwrap_or_default();
        let reads = matches!(
            name,
            "contacts_list" | "contacts_show" | "contacts_export" | "contacts_people"
        );
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(reads), "{name}");
        if !reads {
            let creates = name == "contacts_create";
            assert_eq!(tool["annotations"]["destructiveHint"], json!(!creates), "{name}");
            assert_eq!(tool["annotations"]["idempotentHint"], json!(!creates), "{name}");
        }
    }

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_holder_who_is_no_person_reads_what_the_tools_do_in_english(app: Application) -> laravel::Result<()> {
    let robot = token(&User::robot().await?).await?;

    let response = rpc(&app, &robot, "tools/list", json!({})).await;
    response.assert_ok();
    let tools = response.json()["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(tools.len(), 12);
    let list = tools
        .iter()
        .find(|tool| tool["name"] == json!("contacts_list"))
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        list["description"]
            .as_str()
            .map(|text| text.starts_with("Lists contacts, 25 to a page")),
        Some(true),
        "{list}"
    );

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn the_list_takes_as_many_queries_for_a_full_page_as_for_one_contact(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    affiliate(lovelace.id, engines.id, WrittenAffiliation::at(0)).await?;
    let viewer = token(&User::may_do(&[ContactAbility::View]).await?).await?;
    let queries = async || {
        let statements = crate::common::recording();
        done(&app, &viewer, "contacts_list", json!({})).await;
        statements.lock().unwrap().len()
    };
    queries().await;
    let one = queries().await;
    for index in 1..=u32::try_from(PER_PAGE).unwrap() {
        let someone = added(ada()).await?;
        affiliate(someone.id, engines.id, WrittenAffiliation::at(index)).await?;
    }
    assert_eq!(queries().await, one, "{one}");
    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn a_contact_is_exported_for_someone_who_may(app: Application) -> laravel::Result<()> {
    use ContactAbility::{Export, View};
    let lovelace = added(ada()).await?;
    let exporter = token(&User::may_do(&[View, Export]).await?).await?;
    let events = event::fake().only::<ContactExported>();

    let vcard = done(&app, &exporter, "contacts_export", json!({ "id": lovelace.id })).await;
    assert_eq!(vcard["format"], json!("vcard"));
    assert_eq!(vcard["file_name"], json!(format!("contact-{}.vcf", lovelace.id)));
    let content = vcard["content"].as_str().unwrap_or_default();
    assert!(content.starts_with("BEGIN:VCARD\r\nVERSION:4.0\r\n"), "{content}");
    assert!(content.contains(&format!("UID:urn:uuid:{}", lovelace.uid)), "{content}");

    let card = done(
        &app,
        &exporter,
        "contacts_export",
        json!({ "id": lovelace.id, "format": "jscontact" }),
    )
    .await;
    let parsed: Value = serde_json::from_str(card["content"].as_str().unwrap_or_default())?;
    assert_eq!(parsed["uid"], json!(format!("urn:uuid:{}", lovelace.uid)));
    events.assert_dispatched_where::<ContactExported>(|event| {
        event.contact.id == lovelace.id && event.by == ExportedBy::User
    });
    events.assert_dispatched_times::<ContactExported>(2);

    Ok(())
}

#[laravel::test(app = create_mcp)]
async fn an_export_over_mcp_carries_what_the_application_holds(app: Application) -> laravel::Result<()> {
    use ContactAbility::{Export, View};
    let lovelace = added(ada()).await?;
    laravel::db::table("customers")
        .insert(laravel::db::values! { contact_id: lovelace.id })
        .await?;
    let exporter = token(&User::may_do(&[View, Export]).await?).await?;

    let card = done(
        &app,
        &exporter,
        "contacts_export",
        json!({ "id": lovelace.id, "format": "jscontact" }),
    )
    .await;
    let parsed: Value = serde_json::from_str(card["content"].as_str().unwrap_or_default())?;
    let note = parsed["notes"]["section-1"]["note"].as_str().unwrap_or_default();
    assert!(note.starts_with("Customer "), "{parsed}");
    assert!(note.ends_with("\nPayment within 14 days; by transfer"), "{parsed}");
    Ok(())
}

/// In the transaction the MCP server opens around a change, the contacts it names are locked before anything else is
/// read, the application's answer to who may do it included: `locks` of them, each with `for update`. SQLite, which has
/// no row locks and ignores `for update`, takes the database's lock with a write that changes nothing first. The
/// organizations a merge or a deletion locks with a person are read outside the transaction and left out here.
fn assert_locked_first(statements: &[(Driver, String)], locks: usize) {
    let begin = statements
        .iter()
        .position(|(_, sql)| {
            sql.starts_with("begin") || sql.starts_with("start transaction") || sql.starts_with("savepoint")
        })
        .unwrap_or_else(|| panic!("no transaction: {statements:#?}"));
    let asked = statements
        .iter()
        .position(|(_, sql)| sql.starts_with("select \"abilities\"") || sql.starts_with("select `abilities`"))
        .unwrap_or_else(|| panic!("the rights weren't asked: {statements:#?}"));
    let is_contacts = |sql: &str| sql.contains("from \"contacts\"") || sql.contains("from `contacts`");
    let mut taken = 0;
    for (driver, sql) in &statements[begin + 1..asked] {
        let (driver, sql) = (*driver, sql.as_str());
        if reads_their_organizations(sql) {
            continue;
        }
        if driver == Driver::Sqlite && taken == 0 && sql.starts_with("update") {
            assert!(sql.starts_with("update `contacts`"), "{statements:#?}");
            continue;
        }
        assert!(sql.starts_with("select") && is_contacts(sql), "{statements:#?}");
        assert!(driver == Driver::Sqlite || sql.ends_with("for update"), "{sql}");
        taken += 1;
    }
    assert_eq!(taken, locks, "{statements:#?}");
}

#[laravel::test(app = create_mcp)]
async fn a_change_locks_the_contacts_it_names_before_it_asks_who_may_do_it(app: Application) -> laravel::Result<()> {
    let token = token(&User::careful_admin().await?).await?;
    let engines = added(organization("Engines")).await?.id.get();
    let ada = added(common::ada()).await?.id.get();
    let twin = added(person("Ada", "Twice")).await?.id.get();
    let renamed = json!({ "id": ada, "version": 1, "kind": "individual", "given_name": "Ada", "family_name": "King" });
    let merged = json!({ "id": ada, "version": 2, "from": twin, "from_version": 1 });

    for (tool, arguments, locks) in [
        ("contacts_create", json!({ "kind": "org", "name": "Analytical" }), 0),
        (
            "contacts_block_email",
            json!({ "id": ada, "address": "ada@example.com", "reason": "bounce" }),
            1,
        ),
        (
            "contacts_unblock_email",
            json!({ "id": ada, "address": "ada@example.com" }),
            1,
        ),
        ("contacts_update", renamed, 1),
        ("contacts_affiliate", json!({ "id": engines, "person": ada }), 2),
        ("contacts_unaffiliate", json!({ "id": engines, "person": ada }), 2),
        ("contacts_merge", merged, 2),
        ("contacts_delete", json!({ "id": ada, "version": 3 }), 1),
    ] {
        let statements = recording();
        done(&app, &token, tool, arguments).await;
        assert_locked_first(&statements.lock().unwrap(), locks);
    }
    Ok(())
}

#[laravel::test(app = pausing_creation_mcp)]
async fn a_tool_turned_away_with_a_reason_tells_it_and_is_logged_as_denied(app: Application) -> laravel::Result<()> {
    let admin = token(&User::admin().await?).await?;

    let said = refused(
        &app,
        &admin,
        "contacts_create",
        json!({ "kind": "org", "name": "Initech" }),
    )
    .await;

    assert_eq!(said, "New contacts are paused.");
    assert_eq!(count("contacts").await?, 0);
    let outcome: Option<String> = db::table("mcp_actions")
        .filter(col("tool").eq("contacts_create"))
        .value("outcome")
        .await?;
    assert_eq!(outcome.as_deref(), Some("denied"));
    Ok(())
}
