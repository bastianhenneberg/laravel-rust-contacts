//! The address book's messages in the application's language, with the German it brings.

use laravel::testing::prelude::*;
use laravel_rust_contacts::PER_PAGE;
use serde_json::json;

use crate::common::mcp::{german_mcp, invalid, rpc, token};
use crate::common::{User, ada, added};

#[laravel::test(app = german_mcp)]
async fn a_german_application_answers_in_german(app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    let lovelace = added(ada()).await?;
    let path = format!("/crm/contacts/{}", lovelace.id);

    app.post("/crm/contacts")
        .header("accept", "application/json")
        .acting_as(&admin)
        .json(json!({ "kind": "org", "name": "" }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.name.0", "Gib den Namen des Unternehmens ein.");
    let change = |family: &str| json!({ "version": 1, "kind": "individual", "family_name": family });
    let put = |family: &str| {
        app.put(&path)
            .header("accept", "application/json")
            .acting_as(&admin)
            .json(change(family))
    };
    put("King").await.assert_ok();
    put("Byron").await.assert_status(StatusCode::CONFLICT).assert_json_path(
        "message",
        "Jemand anderes hat diesen Kontakt inzwischen geändert. Lade ihn neu, um die Änderung zu sehen.",
    );

    let token = token(&admin).await?;
    let tools = rpc(&app, &token, "tools/list", json!({})).await.json();
    let list = tools["result"]["tools"]
        .as_array()
        .and_then(|tools| tools.iter().find(|tool| tool["name"] == "contacts_list"));
    assert!(
        list.and_then(|tool| tool["description"].as_str())
            .is_some_and(|text| text.starts_with(&format!("Kontakte, {PER_PAGE} je Seite")))
    );
    assert_eq!(
        invalid(&app, &token, "contacts_create", json!({ "kind": "org", "name": "" })).await,
        json!({ "name": ["Gib den Namen des Unternehmens ein."] })
    );
    Ok(())
}
