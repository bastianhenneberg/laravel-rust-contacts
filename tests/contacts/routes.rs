//! The routes under `/crm/contacts`: for guests, for accounts without the ability, with input that doesn't pass, and
//! as they change the database. The ability and the contact are checked before the input is read.

use laravel::db::{self, col, values};
use laravel::feature;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    CONTACT_CHANGED, ContactAbility, ContactId, KIND_UNKNOWN, ORGANIZATION_NAME_REQUIRED, PER_PAGE, WrittenAffiliation,
    address_book, affiliate, find,
};
use serde_json::Value;

use crate::common::{self, User, ada, added, count, organization, person};

/// The answer to a JSON request of `user` (a guest without one), with `body` when there is one.
async fn send(app: &Application, method: &str, path: &str, user: Option<&User>, body: Option<Value>) -> TestResponse {
    let request = match method {
        "GET" => app.get(path),
        "POST" => app.post(path),
        "PUT" => app.put(path),
        "DELETE" => app.delete(path),
        _ => unreachable!("{method}"),
    };
    let request = request.header("accept", "application/json");
    let request = match user {
        Some(user) => request.acting_as(user),
        None => request,
    };
    match body {
        Some(body) => request.json(body).await,
        None => request.await,
    }
}

/// A contact as the routes take it: an organization without a name, which doesn't pass.
fn nameless() -> Value {
    json!({ "kind": "org", "name": "" })
}

/// Every route, with the ability it needs and a body that doesn't pass, for the contacts `contact` (an organization)
/// and `person`.
fn every_route(contact: ContactId, person: ContactId) -> Vec<(&'static str, String, ContactAbility, Option<Value>)> {
    use ContactAbility::{Block, Create, Delete, Export, Merge, Update, View};
    #[cfg_attr(not(feature = "ui"), expect(unused_mut, reason = "the pages add their routes"))]
    let mut routes = vec![
        ("GET", "/crm/contacts?kind=nobody".to_owned(), View, None),
        ("POST", "/crm/contacts".to_owned(), Create, Some(nameless())),
        ("GET", format!("/crm/contacts/{contact}"), View, None),
        ("PUT", format!("/crm/contacts/{contact}"), Update, Some(nameless())),
        (
            "DELETE",
            format!("/crm/contacts/{contact}"),
            Delete,
            Some(json!({ "version": "one" })),
        ),
        (
            "POST",
            format!("/crm/contacts/{contact}/merges"),
            Merge,
            Some(json!({ "from": "x" })),
        ),
        (
            "GET",
            format!("/crm/contacts/{contact}/export?format=pdf"),
            Export,
            None,
        ),
        ("GET", format!("/crm/contacts/{contact}/people"), View, None),
        (
            "PUT",
            format!("/crm/contacts/{contact}/people/{person}"),
            Update,
            Some(json!({ "position": -1 })),
        ),
        (
            "DELETE",
            format!("/crm/contacts/{contact}/people/{person}"),
            Update,
            None,
        ),
        (
            "POST",
            format!("/crm/contacts/{contact}/email-blocks"),
            Block,
            Some(json!({ "address": "", "reason": "spite" })),
        ),
        (
            "DELETE",
            format!("/crm/contacts/{contact}/email-blocks"),
            Block,
            Some(json!({ "address": "" })),
        ),
    ];
    // The pages' forms.
    #[cfg(feature = "ui")]
    routes.extend([
        ("GET", "/crm/contacts/create".to_owned(), Create, None),
        ("GET", format!("/crm/contacts/{contact}/edit"), Update, None),
        ("GET", format!("/crm/contacts/{contact}/merges/create"), Merge, None),
    ]);
    routes
}

#[laravel::test(app = common::create_app)]
async fn a_guest_is_turned_away_everywhere(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;

    for (method, path, _, body) in every_route(engines.id, ada.id) {
        let response = send(&app, method, &path, None, body).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{method} {path}");
    }
    assert_eq!(count("contacts").await?, 2);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_guest_in_a_browser_is_sent_to_the_login_page(app: Application) -> laravel::Result<()> {
    app.get("/crm/contacts").await.assert_redirect_to("/login");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_ability_comes_before_the_contact_and_the_input(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;

    for (method, path, ability, body) in every_route(engines.id, ada.id) {
        let others: Vec<ContactAbility> = all_abilities().into_iter().filter(|other| *other != ability).collect();
        let user = User::may_do(&others).await?;

        let response = send(&app, method, &path, Some(&user), body.clone()).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{method} {path}");
        // Nor does a contact that isn't there tell more.
        let missing = path.replacen(&format!("/contacts/{}", engines.id), "/contacts/999999", 1);
        let response = send(&app, method, &missing, Some(&user), body).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{method} {missing}");
    }
    assert_eq!(count("contacts").await?, 2);
    assert_eq!(find(engines.id).await?.map(|engines| engines.version), Some(1));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn every_route_needs_view_and_tells_nothing_without_it(app: Application) -> laravel::Result<()> {
    use ContactAbility::{Block, Create, Delete, Export, Merge, Update};
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;
    let user = User::may_do(&[Create, Update, Delete, Merge, Export, Block]).await?;

    for (method, path, _, body) in every_route(engines.id, ada.id) {
        let response = send(&app, method, &path, Some(&user), body).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{method} {path}");
        let text = response.text();
        assert!(
            !text.contains("Lovelace") && !text.contains("Analytical"),
            "{method} {path}: {text}"
        );
    }
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_contact_comes_before_the_input(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;
    let admin = User::admin().await?;

    for (method, path, _, body) in every_route(engines.id, ada.id) {
        let missing = path.replacen(&format!("/contacts/{}", engines.id), "/contacts/999999", 1);
        if missing == path {
            continue;
        }
        let response = send(&app, method, &missing, Some(&admin), body.clone()).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {missing}");
        let missing_person = path.replacen(&format!("/people/{}", ada.id), "/people/999999", 1);
        if missing_person != path {
            let response = send(&app, method, &missing_person, Some(&admin), body).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {missing_person}");
        }
    }
    let response = send(&app, "GET", "/crm/contacts/not-a-key", Some(&admin), None).await;
    response.assert_not_found();
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn switched_off_the_routes_are_not_there(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;
    let admin = User::admin().await?;
    feature::deactivate(address_book).await?;

    for (method, path, _, body) in every_route(engines.id, ada.id) {
        let response = send(&app, method, &path, Some(&admin), body.clone()).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {path}");
        let response = send(&app, method, &path, None, body).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "a guest: {method} {path}");
    }
    // The functions work either way.
    assert!(find(engines.id).await?.is_some());
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_contacts_are_listed_and_searched_with_their_links(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View]).await?;
    let lovelace = added(ada()).await?;
    added(person("Charles", "Babbage")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    db::table("customers")
        .insert(values! { contact_id: lovelace.id })
        .await?;

    let everyone = send(&app, "GET", "/crm/contacts", Some(&user), None).await;
    everyone.assert_ok();
    let page = everyone.json();
    let names: Vec<&str> = page["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|contact| contact["display_name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Analytical Engines Ltd", "Charles Babbage", "Ada Lovelace"]);
    assert_eq!(page["total"], json!(3));
    assert_eq!(page["per_page"], json!(PER_PAGE));
    assert_eq!(page["data"][0]["links"], json!([]));
    let customer: i64 = db::table("customers").value("id").await?.unwrap();
    assert_eq!(
        page["data"][2]["links"],
        json!([{ "label": format!("Customer {customer}"), "href": format!("/customers/{customer}") }])
    );
    // Only what a list shows: the first email address and phone number, and the organizations by name.
    assert_eq!(page["data"][2]["email"], json!("ada@example.com"));
    assert_eq!(page["data"][2]["phone"]["display"], json!("+49 40 123456"));
    assert!(page["data"][2].get("emails").is_none());
    assert!(page["data"][2].get("version").is_none());

    let found = send(&app, "GET", "/crm/contacts?search=040%20123456", Some(&user), None).await;
    found.assert_ok();
    assert_eq!(found.json()["data"][0]["id"], json!(lovelace.id));
    assert_eq!(found.json()["total"], json!(1));

    let organizations = send(&app, "GET", "/crm/contacts?kind=org", Some(&user), None).await;
    assert_eq!(organizations.json()["data"][0]["id"], json!(engines.id));
    assert_eq!(organizations.json()["total"], json!(1));

    // A kind that is none, such as the word a form shows, lists no one rather than everyone.
    for kind in ["organization", "nobody"] {
        let refused = send(&app, "GET", &format!("/crm/contacts?kind={kind}"), Some(&user), None).await;
        refused.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(refused.json()["errors"]["kind"], json!([KIND_UNKNOWN]), "{kind}");
    }
    // An empty one, as a form sends it, is none asked for.
    let everyone = send(&app, "GET", "/crm/contacts?kind=", Some(&user), None).await;
    assert_eq!(everyone.json()["total"], json!(3));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_list_pages_in_a_fixed_order(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View]).await?;
    for _ in 0..=PER_PAGE {
        added(person("Sam", "Smith")).await?;
    }

    let first = send(&app, "GET", "/crm/contacts?search=smith", Some(&user), None)
        .await
        .json();
    let second = send(&app, "GET", "/crm/contacts?search=smith&page=2", Some(&user), None)
        .await
        .json();

    let ids = |page: &Value| -> Vec<i64> {
        page["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|contact| contact["id"].as_i64().unwrap())
            .collect()
    };
    let mut all = ids(&first);
    all.extend(ids(&second));
    assert_eq!(all.len(), usize::try_from(PER_PAGE + 1).unwrap());
    let mut sorted = all.clone();
    sorted.sort_unstable();
    assert_eq!(all, sorted, "among equal names, in the order they were added");
    assert!(first["next_page_url"].as_str().unwrap().contains("search=smith"));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_is_added_with_its_possible_duplicates(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Create]).await?;
    let first = added(ada()).await?;

    let response = send(
        &app,
        "POST",
        "/crm/contacts",
        Some(&user),
        Some(json!({
            "kind": "individual",
            "given_name": "Augusta Ada",
            "family_name": "King",
            "emails": [{ "address": "ADA@example.com", "kind": "home" }],
            "phones": [{ "number": "+44 20 7946 0958", "kind": "mobile" }],
            "addresses": [{
                "kind": "billing",
                "street": "St James's Square 12",
                "locality": "London",
                "country": "gb",
            }],
        })),
    )
    .await;

    response.assert_created();
    let body = response.json();
    let id = ContactId::new(body["contact"]["id"].as_i64().unwrap());
    assert_eq!(body["contact"]["display_name"], json!("Augusta Ada King"));
    assert_eq!(body["contact"]["phones"][0]["number"], json!("tel:+442079460958"));
    assert_eq!(body["contact"]["addresses"][0]["country"], json!("GB"));
    assert_eq!(
        body["possible_duplicates"],
        json!([
            { "id": first.id, "display_name": "Ada Lovelace", "shares": { "email_address": "ada@example.com" } },
            {
                "id": first.id,
                "display_name": "Ada Lovelace",
                "shares": { "phone_number": "tel:+442079460958" },
            },
        ])
    );
    let stored = find(id).await?.unwrap();
    assert_eq!(stored.family_name.as_deref(), Some("King"));
    assert_eq!(stored.emails[0].address.as_str(), "ADA@example.com");
    assert_eq!(count("contacts").await?, 2);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_that_doesnt_pass_is_not_added(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Create]).await?;

    let response = send(&app, "POST", "/crm/contacts", Some(&user), Some(nameless())).await;
    response.assert_unprocessable();
    assert_eq!(response.json()["errors"]["name"], json!([ORGANIZATION_NAME_REQUIRED]));
    let response = send(
        &app,
        "POST",
        "/crm/contacts",
        Some(&user),
        Some(json!({ "kind": "robot", "emails": "none" })),
    )
    .await;
    response.assert_unprocessable();
    let errors = response.json()["errors"].take();
    assert!(
        errors.get("kind").is_some() && errors.get("emails").is_some(),
        "{errors}"
    );

    assert_eq!(count("contacts").await?, 0);
    Ok(())
}

// Where an application links a contact to, such as from a record of its own: the page the routes show it on.
#[laravel::test(app = common::create_app)]
async fn a_contacts_address_is_where_it_is_shown(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View]).await?;
    let lovelace = added(ada()).await?;

    let url = laravel_rust_contacts::contact_url::<User>(lovelace.id)?;

    assert_eq!(url, format!("http://localhost/crm/contacts/{}", lovelace.id));
    let shown = send(&app, "GET", &url, Some(&user), None).await;
    shown.assert_ok();
    assert_eq!(shown.json()["id"], json!(lovelace.id));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_is_shown_with_its_links_also_by_a_merged_key(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View]).await?;
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;
    db::table("customers")
        .insert(values! { contact_id: lovelace.id })
        .await?;
    laravel_rust_contacts::merge(king.seen(), lovelace.seen()).await?;

    for id in [lovelace.id, king.id] {
        let response = send(&app, "GET", &format!("/crm/contacts/{id}"), Some(&user), None).await;
        response.assert_ok();
        let shown = response.json();
        assert_eq!(shown["id"], json!(lovelace.id));
        assert_eq!(shown["version"], json!(2));
        assert_eq!(shown["phones"][0]["number"], json!("tel:+4940123456"));
        assert_eq!(
            shown["links"][0]["href"]
                .as_str()
                .map(|href| href.starts_with("/customers/")),
            Some(true)
        );
    }
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn only_showing_a_contact_follows_a_merged_key(app: Application) -> laravel::Result<()> {
    let admin = User::admin().await?;
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;
    laravel_rust_contacts::merge(king.seen(), lovelace.seen()).await?;
    let shown = format!("/crm/contacts/{}", king.id);

    for (method, path, _, body) in every_route(king.id, lovelace.id) {
        if !path.starts_with(&shown) || (method == "GET" && path == shown) {
            continue;
        }
        let response = send(&app, method, &path, Some(&admin), body).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {path}");
    }
    assert_eq!(find(lovelace.id).await?.map(|lovelace| lovelace.version), Some(2));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_is_changed_on_the_version_it_was_read(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?;
    let lovelace = added(ada()).await?;

    let response = send(
        &app,
        "PUT",
        &format!("/crm/contacts/{}", lovelace.id),
        Some(&user),
        Some(json!({
            "version": 1,
            "kind": "individual",
            "given_name": "Ada",
            "family_name": "King",
            "emails": [{ "address": "countess@example.org", "kind": "work" }],
        })),
    )
    .await;

    response.assert_ok();
    assert_eq!(response.json()["display_name"], json!("Ada King"));
    assert_eq!(response.json()["version"], json!(2));
    let stored = find(lovelace.id).await?.unwrap();
    assert_eq!(stored.version, 2);
    assert_eq!(stored.family_name.as_deref(), Some("King"));
    assert_eq!(stored.note, None, "a field left out is empty");
    assert_eq!(stored.emails.len(), 1);
    assert!(stored.phones.is_empty() && stored.addresses.is_empty());
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_on_an_old_version_answers_with_the_contact_as_it_is(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?;
    let lovelace = added(ada()).await?;
    let path = format!("/crm/contacts/{}", lovelace.id);
    let change = |family: &str| json!({ "version": 1, "kind": "individual", "family_name": family });
    send(&app, "PUT", &path, Some(&user), Some(change("King")))
        .await
        .assert_ok();

    let response = send(&app, "PUT", &path, Some(&user), Some(change("Byron"))).await;

    response.assert_status(StatusCode::CONFLICT);
    let conflict = response.json();
    assert_eq!(
        conflict["message"],
        json!(format!("[contacts_contact_changed] {CONTACT_CHANGED}"))
    );
    assert_eq!(conflict["current"]["family_name"], json!("King"));
    assert_eq!(conflict["current"]["version"], json!(2));
    assert_eq!(find(lovelace.id).await?.unwrap().family_name.as_deref(), Some("King"));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_that_doesnt_pass_changes_nothing(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let path = format!("/crm/contacts/{}", engines.id);

    let response = send(
        &app,
        "PUT",
        &path,
        Some(&user),
        Some(json!({ "version": 1, "kind": "org", "name": " " })),
    )
    .await;
    response.assert_unprocessable();
    assert_eq!(response.json()["errors"]["name"], json!([ORGANIZATION_NAME_REQUIRED]));
    let without_version = send(
        &app,
        "PUT",
        &path,
        Some(&user),
        Some(json!({ "kind": "org", "name": "Engines" })),
    )
    .await;
    without_version.assert_unprocessable();
    assert!(without_version.json()["errors"].get("version").is_some());
    // Without its version, a change hears at once what else is wrong, with the contact's checks and its values.
    for (body, field) in [
        (json!({ "kind": "org", "name": " " }), "name"),
        (
            json!({ "kind": "org", "name": "Engines", "emails": [{ "address": "no", "kind": "work" }] }),
            "emails.0.address",
        ),
        (json!({ "kind": "org", "name": "Engines", "emails": "none" }), "emails"),
    ] {
        let both = send(&app, "PUT", &path, Some(&user), Some(body)).await;
        both.assert_unprocessable();
        let errors = &both.json()["errors"];
        assert!(
            errors.get("version").is_some() && errors.get(field).is_some(),
            "{field}: {errors}"
        );
    }

    assert_eq!(find(engines.id).await?.unwrap(), engines);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_is_deleted_on_the_version_it_was_read(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Delete]).await?;
    let lovelace = added(ada()).await?;
    let path = format!("/crm/contacts/{}", lovelace.id);

    let response = send(&app, "DELETE", &path, Some(&user), Some(json!({ "version": "one" }))).await;
    response.assert_unprocessable();
    send(&app, "DELETE", &path, Some(&user), Some(json!({ "version": 7 })))
        .await
        .assert_status(StatusCode::CONFLICT);
    assert_eq!(count("contacts").await?, 1);

    send(&app, "DELETE", &path, Some(&user), Some(json!({ "version": 1 })))
        .await
        .assert_no_content();

    assert_eq!(count("contacts").await?, 0);
    assert_eq!(count("contact_emails").await?, 0);
    Ok(())
}

#[laravel::test(app = common::refusing)]
async fn the_application_keeps_a_contact_with_its_reason(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Delete]).await?;
    let lovelace = added(ada()).await?;

    let response = send(
        &app,
        "DELETE",
        &format!("/crm/contacts/{}", lovelace.id),
        Some(&user),
        Some(json!({ "version": 1 })),
    )
    .await;

    response.assert_status(StatusCode::CONFLICT);
    assert_eq!(response.json()["message"], json!("The contact is a customer."));
    assert_eq!(count("contacts").await?, 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_is_merged_into_the_one_the_path_names(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Merge]).await?;
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;
    let path = format!("/crm/contacts/{}/merges", lovelace.id);
    let merging =
        |version: i64, from_version: i64| json!({ "version": version, "from": king.id, "from_version": from_version });

    send(&app, "POST", &path, Some(&user), Some(merging(1, 2)))
        .await
        .assert_status(StatusCode::CONFLICT);
    let response = send(&app, "POST", &path, Some(&user), Some(merging(2, 1))).await;
    response.assert_status(StatusCode::CONFLICT);
    assert_eq!(response.json()["current"]["id"], json!(lovelace.id));
    assert_eq!(count("contacts").await?, 2);

    let response = send(&app, "POST", &path, Some(&user), Some(merging(1, 1))).await;

    response.assert_ok();
    assert_eq!(response.json()["id"], json!(lovelace.id));
    assert_eq!(response.json()["version"], json!(2));
    assert_eq!(count("contacts").await?, 1);
    let trail: Vec<(ContactId, ContactId)> = db::table("contact_merges").select(["from_id", "into_id"]).get().await?;
    assert_eq!(trail, [(king.id, lovelace.id)]);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_merge_that_doesnt_pass_merges_nothing(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Merge]).await?;
    let lovelace = added(ada()).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let path = format!("/crm/contacts/{}/merges", lovelace.id);

    let response = send(&app, "POST", &path, Some(&user), Some(json!({ "version": 1 }))).await;
    response.assert_unprocessable();
    let errors = response.json()["errors"].take();
    assert!(
        errors.get("from").is_some() && errors.get("from_version").is_some(),
        "{errors}"
    );
    let response = send(
        &app,
        "POST",
        &path,
        Some(&user),
        Some(json!({ "version": 1, "from": engines.id, "from_version": 1 })),
    )
    .await;
    response.assert_unprocessable();
    assert!(response.json()["errors"].get("from").is_some());
    send(
        &app,
        "POST",
        &path,
        Some(&user),
        Some(json!({ "version": 1, "from": 999_999, "from_version": 1 })),
    )
    .await
    .assert_not_found();

    assert_eq!(count("contacts").await?, 2);
    assert_eq!(count("contact_merges").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn people_are_placed_listed_and_removed(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(person("Ada", "Lovelace")).await?;
    let babbage = added(person("Charles", "Babbage")).await?;
    affiliate(babbage.id, engines.id, WrittenAffiliation::default()).await?;
    let people = format!("/crm/contacts/{}/people", engines.id);

    let response = send(
        &app,
        "PUT",
        &format!("{people}/{}", lovelace.id),
        Some(&user),
        Some(json!({ "function": "Purchasing", "position": 0 })),
    )
    .await;
    response.assert_ok();
    assert_eq!(response.json()["function"], json!("Purchasing"));
    assert_eq!(response.json()["person_id"], json!(lovelace.id));

    let listed = send(&app, "GET", &people, Some(&user), None).await;
    listed.assert_ok();
    let order: Vec<i64> = listed.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|place| place["person_id"].as_i64().unwrap())
        .collect();
    assert_eq!(order, [lovelace.id.get(), babbage.id.get()]);
    assert_eq!(listed.json()["total"], json!(2));

    send(&app, "DELETE", &format!("{people}/{}", babbage.id), Some(&user), None)
        .await
        .assert_no_content();
    send(&app, "DELETE", &format!("{people}/{}", babbage.id), Some(&user), None)
        .await
        .assert_not_found();

    let places: Vec<ContactId> = db::table("contact_affiliations")
        .filter(col("organization_id").eq(engines.id))
        .pluck("person_id")
        .await?;
    assert_eq!(places, [lovelace.id]);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_organizations_people_come_a_page_at_a_time(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View]).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    for index in 0..=PER_PAGE {
        let someone = added(person("Sam", &format!("Smith {index}"))).await?;
        affiliate(someone.id, engines.id, WrittenAffiliation::default()).await?;
    }

    let page = app
        .get(format!("/crm/contacts/{}/people?page=2", engines.id))
        .header("accept", "application/json")
        .acting_as(&user)
        .await
        .json();

    assert_eq!(page["per_page"], json!(PER_PAGE));
    assert_eq!(page["total"], json!(PER_PAGE + 1));
    assert_eq!(page["data"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_place_that_doesnt_pass_is_not_made(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(person("Ada", "Lovelace")).await?;

    let response = send(
        &app,
        "PUT",
        &format!("/crm/contacts/{}/people/{}", engines.id, lovelace.id),
        Some(&user),
        Some(json!({ "function": "x".repeat(121) })),
    )
    .await;
    response.assert_unprocessable();
    assert!(response.json()["errors"].get("function").is_some());
    // The other way round: a person has no people, an organization is none.
    let response = send(
        &app,
        "PUT",
        &format!("/crm/contacts/{}/people/{}", lovelace.id, engines.id),
        Some(&user),
        Some(json!({})),
    )
    .await;
    response.assert_unprocessable();
    let errors = response.json()["errors"].take();
    assert!(
        errors.get("person").is_some() && errors.get("organization").is_some(),
        "{errors}"
    );

    assert_eq!(count("contact_affiliations").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_body_past_the_limit_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Create]).await?;
    let note = "x".repeat(300 * 1024);

    let response = send(
        &app,
        "POST",
        "/crm/contacts",
        Some(&user),
        Some(json!({ "kind": "org", "name": "Engines", "note": note })),
    )
    .await;

    response.assert_status(StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(count("contacts").await?, 0);
    Ok(())
}

#[laravel::test(app = common::refusing)]
async fn the_application_keeps_two_contacts_apart_with_its_reason(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Merge]).await?;
    let lovelace = added(ada()).await?;
    let king = added(person("Ada", "King")).await?;

    let response = send(
        &app,
        "POST",
        &format!("/crm/contacts/{}/merges", lovelace.id),
        Some(&user),
        Some(json!({ "version": 1, "from": king.id, "from_version": 1 })),
    )
    .await;

    response.assert_status(StatusCode::CONFLICT);
    assert_eq!(response.json()["message"], json!("Both contacts are customers."));
    assert_eq!(count("contacts").await?, 2);
    Ok(())
}

fn all_abilities() -> Vec<ContactAbility> {
    use ContactAbility::{Block, Create, Delete, Export, Merge, Update, View};
    vec![View, Create, Update, Delete, Merge, Export, Block]
}
