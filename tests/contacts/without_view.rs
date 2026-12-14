//! What someone who may not `View` learns about contacts: nothing, on any route.

use laravel::testing::prelude::*;
use laravel_rust_contacts::{ContactAbility, find};
use serde_json::Value;

use crate::common::{self, User, ada, added, organization, person};

/// The text of the answer to a JSON request of `user`.
async fn answer(app: &Application, method: &str, path: &str, user: &User, body: Value) -> String {
    let request = match method {
        "POST" => app.post(path),
        "PUT" => app.put(path),
        "DELETE" => app.delete(path),
        _ => unreachable!("{method}"),
    };
    request
        .header("accept", "application/json")
        .acting_as(user)
        .json(body)
        .await
        .text()
}

#[laravel::test(app = common::create_app)]
async fn without_view_no_route_shows_a_contact(app: Application) -> laravel::Result<()> {
    use ContactAbility::{Create, Delete, Merge, Update};
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let user = User::may_do(&[Create, Update, Delete, Merge]).await?;
    let stale = json!({ "version": 99, "kind": "individual", "family_name": "Byron" });

    let answers = [
        answer(&app, "PUT", &format!("/crm/contacts/{}", lovelace.id), &user, stale).await,
        answer(
            &app,
            "DELETE",
            &format!("/crm/contacts/{}", lovelace.id),
            &user,
            json!({ "version": 99 }),
        )
        .await,
        answer(
            &app,
            "POST",
            &format!("/crm/contacts/{}/merges", king.id),
            &user,
            json!({ "version": 1, "from": lovelace.id, "from_version": 99 }),
        )
        .await,
        answer(
            &app,
            "POST",
            "/crm/contacts",
            &user,
            json!({ "kind": "individual", "emails": [{ "address": "ada@example.com", "kind": "work" }] }),
        )
        .await,
        answer(
            &app,
            "PUT",
            &format!("/crm/contacts/{}/people/{}", engines.id, lovelace.id),
            &user,
            json!({ "position": 0 }),
        )
        .await,
    ];

    for text in answers {
        assert!(!text.contains("Lovelace") && !text.contains("conference"), "{text}");
    }
    assert_eq!(find(lovelace.id).await?.unwrap().version, 1);
    Ok(())
}
