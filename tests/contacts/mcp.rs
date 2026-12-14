//! The address book's tools for MCP clients: for the same people as the routes, with the same checks, in the same
//! order: the ability first, then the contact, then the arguments.

use laravel::db::{self, col, values};
use laravel::feature;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    CONTACT_CHANGED, ContactAbility, ContactId, KIND_UNKNOWN, MESSAGES, ORGANIZATION_NAME_REQUIRED, WrittenAffiliation,
    address_book, affiliate, find,
};
use serde_json::Value;

use crate::common::mcp::{
    FORBIDDEN, NOT_FOUND, call, create_mcp, done, invalid, reading_token, refused, refusing_mcp, rpc, token,
};
use crate::common::{User, ada, added, count, organization, person};

/// Every tool, with the ability it needs besides `View` and arguments that don't pass, for the organization
/// `organization` and the person `person`.
fn every_tool(organization: ContactId, person: ContactId) -> Vec<(&'static str, ContactAbility, Value)> {
    use ContactAbility::{Create, Delete, Merge, Update, View};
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
    use ContactAbility::{Create, Delete, Merge, Update, View};
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    let nobody = token(&User::may_do(&[]).await?).await?;
    let viewer = token(&User::may_do(&[View]).await?).await?;
    let without_view = token(&User::may_do(&[Create, Update, Delete, Merge]).await?).await?;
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
        ("contacts_list", json!({ "q": "lovelace" })),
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
    ] {
        assert_eq!(refused(&app, &without_view, tool, arguments).await, FORBIDDEN, "{tool}");
    }
    assert_eq!(count("contacts").await?, 2);
    assert_eq!(find(lovelace.id).await?.map(|contact| contact.version), Some(1));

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
        ("contacts_people", "page", None),
        ("contacts_affiliate", "position", None),
        ("contacts_unaffiliate", "person", None),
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

    let listed = done(&app, &viewer, "contacts_list", json!({ "q": "lovelace" })).await;
    assert_eq!(listed["total"], json!(1));
    assert_eq!(listed["current_page"], json!(1));
    assert_eq!(listed["last_page"], json!(1));
    assert_eq!(listed["data"][0]["id"], json!(lovelace.id));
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
async fn the_tools_are_listed_with_what_they_do(app: Application) -> laravel::Result<()> {
    let admin = token(&User::admin().await?).await?;

    let response = rpc(&app, &admin, "tools/list", json!({})).await;
    response.assert_ok();
    let tools = response.json()["result"]["tools"].clone();
    let tools = tools.as_array().cloned().unwrap_or_default();
    assert_eq!(tools.len(), 9);
    let list = tools
        .iter()
        .find(|tool| tool["name"] == json!("contacts_list"))
        .cloned()
        .unwrap_or_default();
    for tool in &tools {
        let name = format!("{}_tool", tool["name"].as_str().unwrap_or_default());
        let english = MESSAGES
            .iter()
            .find_map(|(listed, english)| (*listed == name).then_some(*english))
            .unwrap_or_default();
        assert_eq!(tool["description"], json!(format!("[{name}] {english}")), "{name}");
    }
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
        ["contacts_list", "contacts_show", "contacts_people"]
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
    assert_eq!(listed(&app, &admin).await.len(), 9);
    let shown = call(&app, &admin, "contacts_show", json!({ "id": lovelace.id })).await;
    assert_eq!(shown["isError"], json!(false));

    Ok(())
}
