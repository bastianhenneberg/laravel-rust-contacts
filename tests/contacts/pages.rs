//! The pages of the `ui` feature: what each shows and to whom, how a browser changes contacts through them and hears
//! back in a toast, the menu, and `laravel contacts:ui`. Guests, accounts without the ability and contacts that
//! aren't there are the routes' tests, where the pages' routes are listed too.

use std::fs;
use std::path::{Path, PathBuf};

use laravel::db;
use laravel::feature;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    ContactAbility, KIND_UNKNOWN, PEOPLE_LOADED, WrittenAffiliation, WrittenContact, address_book, affiliate,
    assert_ui_current, find, menu,
};
use serde_json::Value;

use crate::common::{self, User, ada, added, count, email, organization, person};

/// The address of `path` in the tests' application, as the pages link to it.
fn url(path: &str) -> String {
    format!("http://localhost{path}")
}

/// A request as Inertia sends it from a page, with `body` as the form holds it.
fn from_page(request: TestRequest, user: &User, page: &str, body: Value) -> TestRequest {
    request
        .acting_as(user)
        .from(page)
        .json(body)
        .header("accept", "text/html, application/xhtml+xml")
        .header("x-inertia", "true")
}

/// The types the pages read their props from, as `wayfinder:generate` writes them into an application: checked in at
/// `resources/js/wayfinder`, so the pages are type-checked here. `CONTACTS_BLESS=1` writes them anew.
#[laravel::test(app = common::create_app)]
async fn the_types_of_the_pages_are_current(app: Application) -> laravel::Result<()> {
    let command = if std::env::var_os("CONTACTS_BLESS").is_some() {
        "wayfinder:generate"
    } else {
        "wayfinder:generate --check"
    };

    app.command(command).await.assert_successful();

    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_list_shows_what_its_table_needs_and_offers_a_new_contact_to_whom_may_add_one(
    app: Application,
) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    affiliate(lovelace.id, engines.id, WrittenAffiliation::default()).await?;
    let reader = User::may_do(&[ContactAbility::View]).await?;
    let writer = User::may_do(&[ContactAbility::View, ContactAbility::Create]).await?;

    app.get("/crm/contacts?search=lovelace")
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("vendor/contacts/Index")
        .has_count("contacts", 1)
        .first("contacts", |contact| {
            contact
                .equals("id", lovelace.id)
                .equals("kind", "individual")
                .equals("display_name", "Ada Lovelace")
                .equals("email", "ada@example.com")
                .equals("phone.display", "+49 40 123456")
                .has("phone.uri")
                .equals("phone.kind", "work")
                .equals("organizations", json!(["Analytical Engines Ltd"]))
                .equals("links", json!([]))
                .equals("href", url(&format!("/crm/contacts/{}", lovelace.id)))
        })
        .equals("pages.total", 1)
        .equals("pages.current", 1)
        .equals("query.search", "lovelace")
        .equals("query.kind", Value::Null)
        .equals("create", Value::Null);

    app.get("/crm/contacts?kind=org")
        .acting_as(&writer)
        .await
        .assert_inertia()
        .has_count("contacts", 1)
        .equals("contacts.0.display_name", "Analytical Engines Ltd")
        .equals("query.kind", "org")
        .equals("create", url("/crm/contacts/create"));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_kind_that_is_none_says_the_same_in_the_query_as_in_a_form(app: Application) -> laravel::Result<()> {
    let user = User::admin().await?;

    let asked = app
        .get("/crm/contacts?kind=nobody")
        .header("accept", "application/json")
        .acting_as(&user)
        .await;
    let written = app
        .post("/crm/contacts")
        .acting_as(&user)
        .json(json!({ "kind": "nobody", "name": "Engines" }))
        .await;

    asked.assert_unprocessable();
    written.assert_unprocessable();
    assert_eq!(asked.json()["errors"]["kind"], json!([KIND_UNKNOWN]));
    assert_eq!(written.json()["errors"]["kind"], json!([KIND_UNKNOWN]));
    assert_eq!(count("contacts").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_shows_with_the_names_of_its_organizations_and_what_the_reader_may_do(
    app: Application,
) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    affiliate(
        lovelace.id,
        engines.id,
        WrittenAffiliation {
            function: Some("Engineer".to_owned()),
            ..WrittenAffiliation::default()
        },
    )
    .await?;
    let twin = added(WrittenContact {
        emails: vec![email("ada@example.com")],
        ..person("A.", "Lovelace")
    })
    .await?;
    db::table("customers")
        .insert(db::values! { contact_id: lovelace.id })
        .await?;
    let reader = User::may_do(&[ContactAbility::View]).await?;
    let admin = User::admin().await?;

    app.get(format!("/crm/contacts/{}", lovelace.id))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("vendor/contacts/Show")
        .equals("contact.display_name", "Ada Lovelace")
        .equals("contact.given_name", "Ada")
        .equals("contact.emails.0.address", "ada@example.com")
        .equals("contact.addresses.0.country", "DE")
        .equals("contact.affiliations.0.display_name", "Analytical Engines Ltd")
        .equals("contact.affiliations.0.function", "Engineer")
        .equals(
            "contact.affiliations.0.href",
            url(&format!("/crm/contacts/{}", engines.id)),
        )
        .equals("contact.affiliation_count", 1)
        .satisfies("contact_links", |links: Vec<serde_json::Value>| {
            links.len() == 1
                && links[0]["label"]
                    .as_str()
                    .is_some_and(|label| label.starts_with("Customer "))
        })
        .equals("possible_duplicates.0.display_name", "A. Lovelace")
        .equals("possible_duplicates.0.shares", "ada@example.com")
        .equals("possible_duplicates.0.merge", Value::Null)
        .equals("edit", Value::Null)
        .equals("destroy", Value::Null)
        .equals("merge", Value::Null)
        .equals("export", Value::Null)
        .equals("index", url("/crm/contacts"));

    app.get(format!("/crm/contacts/{}", lovelace.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals(
            "possible_duplicates.0.merge",
            url(&format!("/crm/contacts/{}/merges/create?from={}", lovelace.id, twin.id)),
        )
        .equals("edit", url(&format!("/crm/contacts/{}/edit", lovelace.id)))
        .equals("destroy", url(&format!("/crm/contacts/{}", lovelace.id)))
        .equals("merge", url(&format!("/crm/contacts/{}/merges/create", lovelace.id)))
        .equals(
            "export.vcard",
            url(&format!("/crm/contacts/{}/export?format=vcard", lovelace.id)),
        )
        .equals(
            "export.jscontact",
            url(&format!("/crm/contacts/{}/export?format=jscontact", lovelace.id)),
        );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_organization_shows_its_first_people_by_name_and_how_many_it_has(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let lovelace = added(ada()).await?;
    affiliate(
        lovelace.id,
        engines.id,
        WrittenAffiliation {
            function: Some("Engineer".to_owned()),
            ..WrittenAffiliation::default()
        },
    )
    .await?;
    for index in 1..=PEOPLE_LOADED {
        let someone = added(person(&format!("Ada{index}"), "Babbage")).await?;
        affiliate(someone.id, engines.id, WrittenAffiliation::default()).await?;
    }
    let reader = User::may_do(&[ContactAbility::View]).await?;

    app.get(format!("/crm/contacts/{}", engines.id))
        .acting_as(&reader)
        .await
        .assert_inertia()
        .component("vendor/contacts/Show")
        .has_count("contact.affiliations", usize::try_from(PEOPLE_LOADED)?)
        .equals("contact.affiliations.0.id", lovelace.id)
        .equals("contact.affiliations.0.display_name", "Ada Lovelace")
        .equals("contact.affiliations.0.function", "Engineer")
        .equals(
            "contact.affiliations.0.href",
            url(&format!("/crm/contacts/{}", lovelace.id)),
        )
        .equals("contact.affiliation_count", PEOPLE_LOADED + 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_forms_bring_the_countries_and_the_contact_at_its_version(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let babbage = added(person("Charles", "Babbage")).await?;
    affiliate(lovelace.id, engines.id, WrittenAffiliation::default()).await?;
    let admin = User::admin().await?;

    app.get("/crm/contacts/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("vendor/contacts/Create")
        .contains("choices.countries", "DE")
        .equals("choices.default_country", "DE")
        .equals("action", url("/crm/contacts"))
        .equals("index", url("/crm/contacts"));

    app.get(format!("/crm/contacts/{}/edit", lovelace.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("vendor/contacts/Edit")
        .equals("contact.kind", "individual")
        .equals("contact.family_name", "Lovelace")
        .equals("contact.phones.0.display", "+49 40 123456")
        .equals("display_name", "Ada Lovelace")
        .equals("version", 1)
        .equals("kind_locked", true)
        .equals("action", url(&format!("/crm/contacts/{}", lovelace.id)))
        .equals("back", url(&format!("/crm/contacts/{}", lovelace.id)));

    app.get(format!("/crm/contacts/{}/edit", babbage.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("kind_locked", false);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_merge_page_finds_contacts_of_the_same_kind_and_shows_what_both_become(
    app: Application,
) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let twin = added(WrittenContact {
        emails: vec![email("a.lovelace@example.org")],
        ..person("A.", "Lovelace")
    })
    .await?;
    let engines = added(organization("Lovelace Engines")).await?;
    let admin = User::admin().await?;
    let page = format!("/crm/contacts/{}/merges/create", lovelace.id);

    app.get(format!("{page}?search=lovelace"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("vendor/contacts/Merge")
        .equals("contact.display_name", "Ada Lovelace")
        .equals("contact.version", 1)
        .has_count("candidates", 1)
        .equals("candidates.0.id", twin.id)
        .equals("candidates.0.choose", url(&format!("{page}?from={}", twin.id)))
        .equals("from", Value::Null)
        .equals("preview", Value::Null)
        .equals("action", url(&format!("/crm/contacts/{}/merges", lovelace.id)));

    app.get(format!("{page}?from={}", twin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("candidates", 0)
        .equals("from.display_name", "A. Lovelace")
        .equals("preview.display_name", "Ada Lovelace")
        .contains(
            "preview.emails",
            json!({ "address": "a.lovelace@example.org", "kind": "work" }),
        )
        .contains(
            "preview.emails",
            json!({ "address": "ada@example.com", "kind": "work" }),
        )
        .equals(
            "swap",
            url(&format!("/crm/contacts/{}/merges/create?from={}", twin.id, lovelace.id)),
        );

    // The chosen contact comes first, read with the page's two contacts, and the search finds only the others.
    let byron = added(person("Byron", "Lovelace")).await?;
    app.get(format!("{page}?search=lovelace&from={}", byron.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("candidates", 2)
        .equals("candidates.0.id", byron.id)
        .equals("candidates.1.id", twin.id)
        .equals("from.id", byron.id);

    // An organization can't go into a person, nor a contact into itself, and a key that is none chooses nothing.
    for from in [engines.id.to_string(), lovelace.id.to_string(), "x".to_owned()] {
        app.get(format!("{page}?from={from}"))
            .acting_as(&admin)
            .await
            .assert_inertia()
            .equals("from", Value::Null)
            .equals("preview", Value::Null);
    }
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_added_in_the_browser_leads_to_its_page_with_a_toast(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Create]).await?;

    from_page(
        app.post("/crm/contacts"),
        &user,
        "/crm/contacts/create",
        json!({ "kind": "org", "name": "" }),
    )
    .await
    .assert_redirect_back_with_errors(&["name"]);
    assert_eq!(count("contacts").await?, 0);

    let added = from_page(
        app.post("/crm/contacts"),
        &user,
        "/crm/contacts/create",
        json!({ "kind": "org", "name": "Analytical Engines Ltd" }),
    )
    .follow_redirects()
    .await;

    let id: i64 = db::table("contacts").value("id").await?.unwrap();
    added
        .assert_inertia()
        .component("vendor/contacts/Show")
        .url(&format!("/crm/contacts/{id}"))
        .flash(
            "toast",
            json!({ "type": "success", "message": "contacts.toasts.created" }),
        );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_in_the_browser_is_saved_or_meets_the_newer_version(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Update]).await?;
    let path = format!("/crm/contacts/{}", engines.id);
    let form = format!("{path}/edit");

    from_page(
        app.put(&path),
        &user,
        &form,
        json!({ "version": 1, "kind": "org", "name": "Engines" }),
    )
    .follow_redirects()
    .await
    .assert_inertia()
    .url(&path)
    .flash(
        "toast",
        json!({ "type": "success", "message": "contacts.toasts.saved" }),
    );
    assert_eq!(find(engines.id).await?.unwrap().display_name.to_string(), "Engines");

    // The form still holds version 1, which is gone.
    from_page(
        app.put(&path),
        &user,
        &form,
        json!({ "version": 1, "kind": "org", "name": "Babbage & Co" }),
    )
    .await
    .assert_redirect_back_with_errors(&["version"])
    .assert_invalid_messages(&[("version", "Someone else has changed this contact")]);
    let now = find(engines.id).await?.unwrap();
    assert_eq!((now.display_name.to_string().as_str(), now.version), ("Engines", 2));
    Ok(())
}

#[laravel::test(app = common::refusing)]
async fn a_contact_the_application_keeps_stays_with_its_reason_in_a_toast(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Delete]).await?;
    let path = format!("/crm/contacts/{}", engines.id);

    from_page(app.delete(&path), &user, &path, json!({ "version": 1 }))
        .follow_redirects()
        .await
        .assert_inertia()
        .url(&path)
        .flash(
            "toast",
            json!({
                "type": "error",
                "message": "contacts.toasts.refused",
                "replace": { "reason": "The contact is a customer." },
            }),
        );
    assert!(find(engines.id).await?.is_some());
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_deleted_in_the_browser_leads_to_the_list_with_a_toast(app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Delete]).await?;
    let path = format!("/crm/contacts/{}", engines.id);

    from_page(app.delete(&path), &user, &path, json!({ "version": 2 }))
        .await
        .assert_redirect_back_with_errors(&["version"]);
    assert!(find(engines.id).await?.is_some());

    from_page(app.delete(&path), &user, &path, json!({ "version": 1 }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("vendor/contacts/Index")
        .flash(
            "toast",
            json!({ "type": "success", "message": "contacts.toasts.deleted" }),
        );
    assert_eq!(count("contacts").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn contacts_merged_in_the_browser_lead_to_the_one_that_stays(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let twin = added(person("A.", "Lovelace")).await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Merge]).await?;
    let page = format!("/crm/contacts/{}/merges/create?from={}", lovelace.id, twin.id);
    let merges = format!("/crm/contacts/{}/merges", lovelace.id);

    from_page(
        app.post(&merges),
        &user,
        &page,
        json!({ "version": 1, "from": twin.id, "from_version": 2 }),
    )
    .await
    .assert_redirect_back_with_errors(&["version"]);
    assert!(find(twin.id).await?.is_some_and(|twin| twin.id != lovelace.id));

    from_page(
        app.post(&merges),
        &user,
        &page,
        json!({ "version": 1, "from": twin.id, "from_version": 1 }),
    )
    .follow_redirects()
    .await
    .assert_inertia()
    .url(&format!("/crm/contacts/{}", lovelace.id))
    .flash(
        "toast",
        json!({ "type": "success", "message": "contacts.toasts.merged" }),
    );
    assert_eq!(count("contacts").await?, 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_menu_has_the_address_book_while_it_is_switched_on(_app: Application) -> laravel::Result<()> {
    let items = menu::<User>().await?;

    assert_eq!(items.len(), 1);
    assert_eq!(
        serde_json::to_value(&items[0])?,
        json!({ "label": "contacts.title", "href": "http://localhost/crm/contacts", "flag": "contacts" })
    );

    feature::deactivate(address_book).await?;
    assert_eq!(menu::<User>().await?, []);
    Ok(())
}

/// The shadcn/ui components the pages use, as an application that has them keeps them.
const SHADCN: [&str; 8] = [
    "alert", "badge", "button", "dialog", "field", "input", "select", "textarea",
];

fn base_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// An application in a folder of its own, emptied at the start of each run.
fn in_folder(name: &str) -> Application {
    let _ = fs::remove_dir_all(base_path(name));
    common::configure()
        .with_envs([("APP_BASE_PATH", base_path(name).to_string_lossy().into_owned())])
        .create()
}

fn with_shadcn() -> Application {
    in_folder("contacts-ui")
}

fn without_select() -> Application {
    in_folder("contacts-ui-without-select")
}

fn shadcn_components(js: &Path, names: &[&str]) -> std::io::Result<()> {
    fs::create_dir_all(js.join("components/ui"))?;
    for name in names {
        fs::write(js.join(format!("components/ui/{name}.tsx")), "export {};")?;
    }
    Ok(())
}

#[laravel::test(app = with_shadcn)]
async fn the_command_writes_the_pages_into_the_application(app: Application) -> laravel::Result<()> {
    let js = base_path("contacts-ui").join("resources/js");
    shadcn_components(&js, &SHADCN)?;
    fs::write(js.join("app.tsx"), "// the application's own")?;

    app.command("contacts:ui").await.assert_successful();

    assert_eq!(fs::read_to_string(js.join("app.tsx"))?, "// the application's own");
    let page = fs::read_to_string(js.join("pages/vendor/contacts/Index.tsx"))?;
    assert!(page.starts_with("// Generated by laravel-rust-contacts "), "{page}");
    assert_ui_current(&js);

    fs::write(js.join("vendor/contacts/i18n.ts"), "// changed by hand")?;
    let outdated = std::panic::catch_unwind(|| assert_ui_current(&js)).unwrap_err();
    let message = outdated.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("vendor/contacts/i18n.ts"), "{message}");
    assert!(message.ends_with("Run `laravel contacts:ui`."), "{message}");
    Ok(())
}

#[laravel::test(app = without_select)]
async fn the_command_names_the_missing_shadcn_components_and_writes_nothing(app: Application) -> laravel::Result<()> {
    let js = base_path("contacts-ui-without-select").join("resources/js");
    let mut present = SHADCN.to_vec();
    present.retain(|name| *name != "select");
    shadcn_components(&js, &present)?;

    app.command("contacts:ui")
        .await
        .assert_failed()
        .assert_error_output_contains("`npx shadcn@latest add select`");

    assert!(!js.join("pages/vendor/contacts").exists());
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_address_blocked_in_the_browser_leads_back_with_a_toast(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Block]).await?;
    let page = format!("/crm/contacts/{}", lovelace.id);
    let blocks = format!("{page}/email-blocks");

    from_page(
        app.post(&blocks),
        &user,
        &page,
        json!({ "address": "bob@example.com", "reason": "bounce" }),
    )
    .await
    .assert_redirect_back_with_errors(&["address"]);
    from_page(
        app.post(&blocks),
        &user,
        &page,
        json!({ "address": "ada@example.com", "reason": "bounce" }),
    )
    .follow_redirects()
    .await
    .assert_inertia()
    .component("vendor/contacts/Show")
    .url(&page)
    .flash(
        "toast",
        json!({ "type": "success", "message": "contacts.toasts.blocked" }),
    )
    .equals("email_blocks.0.reason", json!("bounce"))
    .equals("email_blocks_action", url(&blocks));
    assert_eq!(count("contact_email_blocks").await?, 1);

    from_page(
        app.delete(&blocks),
        &user,
        &page,
        json!({ "address": "ada@example.com" }),
    )
    .follow_redirects()
    .await
    .assert_inertia()
    .url(&page)
    .flash(
        "toast",
        json!({ "type": "success", "message": "contacts.toasts.unblocked" }),
    );
    assert_eq!(count("contact_email_blocks").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn only_who_may_block_is_offered_to_block(app: Application) -> laravel::Result<()> {
    let lovelace = added(ada()).await?;
    let reader = User::may_do(&[ContactAbility::View]).await?;

    app.get(format!("/crm/contacts/{}", lovelace.id))
        .acting_as(&reader)
        .header("x-inertia", "true")
        .await
        .assert_inertia()
        .equals("email_blocks_action", Value::Null);
    Ok(())
}
