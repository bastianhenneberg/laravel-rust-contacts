//! How many queries reading takes, and in which order writing runs them.

use laravel::db::{self, Driver, values};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    ContactAbility, ContactId, PER_PAGE, WrittenAffiliation, WrittenContact, affiliate, delete, find_many, merge,
    search, unaffiliate, update,
};
use serde_json::Value;

use crate::common::{self, User, ada, added, email, organization, person, phone, reads_their_organizations, recording};

#[laravel::test(app = common::create_app)]
async fn many_contacts_take_one_query_per_table(_app: Application) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for index in 0..20 {
        let written = WrittenContact {
            emails: vec![email(&format!("person{index}@example.com"))],
            ..ada()
        };
        ids.push(added(written).await?.id);
    }
    let statements = recording();

    let found = find_many(&ids).await?;

    assert_eq!(found.len(), 20);
    assert_eq!(statements.lock().unwrap().len(), 7);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_page_of_a_search_takes_a_count_and_one_query_per_table(_app: Application) -> laravel::Result<()> {
    for index in 0..30 {
        added(person("Sam", &format!("Smith {index}"))).await?;
    }
    let statements = recording();

    let page = search("smith").paginate(10).await?;

    assert_eq!(page.items().len(), 10);
    let statements = statements.lock().unwrap();
    assert_eq!(statements.len(), 8, "{statements:#?}");
    let listing = statements.iter().find(|(_, sql)| sql.contains("limit")).unwrap();
    assert!(listing.1.contains("order by"), "{}", listing.1);
    let order = &listing.1[listing.1.find("order by").unwrap()..];
    assert!(order.contains("sort_key") && order.contains("id"), "{order}");
    Ok(())
}

/// The statements of one change, from the transaction's beginning to its end, checked for the order the package
/// keeps: the first statements lock the rows of the `locks` contacts the change touches, one after the other, before
/// anything else is read or written, their lists included. SQLite, which has no row locks and ignores `for update`,
/// takes the database's lock with a write that changes nothing first, and may take it again before another. The
/// organizations a merge or a deletion locks with a person are read outside the transaction and left out here.
fn assert_locked_before_anything_else(statements: &[(Driver, String)], locks: usize) {
    let statements: Vec<&(Driver, String)> = statements
        .iter()
        .filter(|(_, sql)| !reads_their_organizations(sql))
        .collect();
    let begin = statements
        .iter()
        .position(|(_, sql)| {
            sql.starts_with("begin") || sql.starts_with("start transaction") || sql.starts_with("savepoint")
        })
        .unwrap_or_else(|| panic!("no transaction: {statements:#?}"));
    let reads_contacts = |sql: &str| sql.contains("\"contacts\"") || sql.contains("`contacts`");
    let mut next = begin + 1;
    for lock in 0..locks {
        let (driver, sql) = statements[next];
        if *driver == Driver::Sqlite && (lock == 0 || sql.starts_with("update")) {
            assert!(sql.starts_with("update") && reads_contacts(sql), "{sql}");
            next += 1;
        }
        let (driver, sql) = statements[next];
        assert!(sql.starts_with("select") && reads_contacts(sql), "{sql}");
        assert!(*driver == Driver::Sqlite || sql.contains("for update"), "{sql}");
        next += 1;
    }
    // The locked contact's lists, read after the last lock.
    while statements[next].1.starts_with("select") && !reads_contacts(&statements[next].1) {
        next += 1;
    }
    let commit = statements
        .iter()
        .rposition(|(_, sql)| sql.starts_with("commit") || sql.starts_with("release savepoint"))
        .unwrap_or_else(|| panic!("no commit: {statements:#?}"));
    let writes = statements[next..commit]
        .iter()
        .filter(|(_, sql)| sql.starts_with("update") || sql.starts_with("delete") || sql.starts_with("insert"));
    assert!(writes.count() > 0, "{statements:#?}");
}

/// How often a merge or a deletion reads at which organizations people have a place, outside its transaction: before
/// the locks and once more after them, to find one new in between. SQLite's one lock needs neither.
fn organizations_read_on(driver: Driver) -> usize {
    if driver == Driver::Sqlite { 0 } else { 2 }
}

fn assert_organizations_read_outside(statements: &[(Driver, String)]) {
    let reads = statements
        .iter()
        .filter(|(_, sql)| reads_their_organizations(sql))
        .count();
    assert_eq!(reads, organizations_read_on(statements[0].0), "{statements:#?}");
}

#[laravel::test(app = common::create_app)]
async fn a_change_locks_the_contact_before_it_reads_or_writes(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;
    let statements = recording();

    update(contact.seen(), person("Ada", "King")).await?;

    assert_locked_before_anything_else(&statements.lock().unwrap(), 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn deleting_locks_the_contact_before_it_reads_or_writes(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;
    let statements = recording();

    delete(contact.seen()).await?;

    let statements = statements.lock().unwrap();
    assert_locked_before_anything_else(&statements, 1);
    assert_organizations_read_outside(&statements);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_merge_locks_both_contacts_before_it_reads_or_writes(_app: Application) -> laravel::Result<()> {
    let into = added(ada()).await?;
    let from = added(person("Ada", "King")).await?;
    let statements = recording();

    merge(from.seen(), into.seen()).await?;

    let statements = statements.lock().unwrap();
    assert_locked_before_anything_else(&statements, 2);
    assert_organizations_read_outside(&statements);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_place_locks_both_contacts_before_it_reads_or_writes(_app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;
    let statements = recording();

    affiliate(ada.id, engines.id, WrittenAffiliation::default()).await?;

    assert_locked_before_anything_else(&statements.lock().unwrap(), 2);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_removal_from_an_organization_locks_both_contacts_before_it_reads_or_writes(
    _app: Application,
) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;
    affiliate(ada.id, engines.id, WrittenAffiliation::default()).await?;
    let statements = recording();

    unaffiliate(ada.id, engines.id).await?;

    assert_locked_before_anything_else(&statements.lock().unwrap(), 2);
    Ok(())
}

/// The statements of a merge of two contacts with two email addresses, two phone numbers and a postal address each,
/// without SQLite's write for its lock and the two reads of the organizations outside the transaction: begin, two
/// locks, both contacts with five lists and a count of people each, the contact, its three lists deleted and written
/// anew, its places read and locked, the trail added to and moved on, the other contact deleted, the contact read back
/// with its lists and count, commit.
const MERGE_STATEMENTS: usize = 36;

#[laravel::test(app = common::create_app)]
async fn a_merge_takes_a_fixed_number_of_statements(_app: Application) -> laravel::Result<()> {
    let into = added(ada()).await?;
    let from = added(ada()).await?;
    let statements = recording();

    merge(from.seen(), into.seen()).await?;

    let statements = statements.lock().unwrap();
    let sqlite = usize::from(statements[0].0 == Driver::Sqlite);
    let outside = organizations_read_on(statements[0].0);
    assert_eq!(statements.len(), MERGE_STATEMENTS + sqlite + outside, "{statements:#?}");
    Ok(())
}

/// The statements of a request of `user` to `path`, as JSON.
async fn statements_of(app: &Application, user: &User, path: &str) -> Vec<(Driver, String)> {
    let statements = recording();
    app.get(path)
        .header("accept", "application/json")
        .acting_as(user)
        .await
        .assert_ok();
    statements.lock().unwrap().clone()
}

/// `count` people of the organization `Engines`, each a customer with two email addresses, two phone numbers and an
/// address.
async fn customers_at_engines(count: u64) -> laravel::Result<ContactId> {
    // With an email address and a phone number, which the contact's page looks for in other contacts.
    let engines = added(WrittenContact {
        emails: vec![email("office@engines.example")],
        phones: vec![phone("+44 20 7946 0000")],
        ..organization("Engines")
    })
    .await?;
    for index in 0..count {
        let someone = added(WrittenContact {
            emails: vec![
                email(&format!("ada{index}@example.com")),
                email(&format!("ada{index}@example.org")),
            ],
            ..ada()
        })
        .await?;
        db::table("customers")
            .insert(values! { contact_id: someone.id })
            .await?;
        affiliate(someone.id, engines.id, WrittenAffiliation::default()).await?;
    }
    Ok(engines.id)
}

/// How many contacts there are, the page of them, the first email address and phone number of each, their
/// organizations and the names of those, and the application's links: as many for a full page as for a short one.
/// The tests' account is signed in without a query.
const LIST_STATEMENTS: usize = 7;

#[laravel::test(app = common::create_app)]
async fn the_list_takes_as_many_queries_for_a_full_page_as_for_one_contact(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View]).await?;
    Box::pin(customers_at_engines(1)).await?;
    let short = statements_of(&app, &user, "/crm/contacts").await;
    Box::pin(customers_at_engines(PER_PAGE)).await?;

    let full = statements_of(&app, &user, "/crm/contacts").await;

    assert_eq!(short.len(), LIST_STATEMENTS, "{short:#?}");
    assert_eq!(full.len(), LIST_STATEMENTS, "{full:#?}");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_and_an_organizations_people_take_a_fixed_number_of_queries(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View]).await?;
    let engines = Box::pin(customers_at_engines(PER_PAGE + 1)).await?;

    let shown = statements_of(&app, &user, &format!("/crm/contacts/{engines}")).await;
    let people = statements_of(&app, &user, &format!("/crm/contacts/{engines}/people")).await;

    // The contact, its five lists, how many people it has, the blocks of its addresses, and the application's links.
    assert_eq!(shown.len(), 9, "{shown:#?}");
    // The contact the path names, how many people it has, and the page of them.
    assert_eq!(people.len(), 3, "{people:#?}");
    Ok(())
}

#[cfg(feature = "ui")]
async fn page_statements_of(app: &Application, user: &User, path: &str) -> Vec<(Driver, String)> {
    let statements = recording();
    app.get(path)
        .header("x-inertia", "true")
        .acting_as(user)
        .await
        .assert_ok();
    statements.lock().unwrap().clone()
}

#[cfg(feature = "ui")]
#[laravel::test(app = common::create_app)]
async fn the_pages_take_a_fixed_number_of_queries(app: Application) -> laravel::Result<()> {
    let user = User::may_do(&[ContactAbility::View, ContactAbility::Update, ContactAbility::Merge]).await?;
    let engines = Box::pin(customers_at_engines(PER_PAGE + 1)).await?;
    let lovelace = added(ada()).await?;
    let twin = added(person("Ada", "Lovelace")).await?;

    let list = page_statements_of(&app, &user, "/crm/contacts").await;
    let shown = page_statements_of(&app, &user, &format!("/crm/contacts/{engines}")).await;
    let edited = page_statements_of(&app, &user, &format!("/crm/contacts/{}/edit", lovelace.id)).await;
    let finding = page_statements_of(
        &app,
        &user,
        &format!("/crm/contacts/{}/merges/create?search=lovelace", lovelace.id),
    )
    .await;
    let merging = page_statements_of(
        &app,
        &user,
        &format!(
            "/crm/contacts/{}/merges/create?search=lovelace&from={}",
            lovelace.id, twin.id
        ),
    )
    .await;

    assert_eq!(list.len(), LIST_STATEMENTS, "{list:#?}");
    // The contact, its five lists, how many people it has, the names of its people, the contacts that may be the same
    // one by its email address and by its phone number, the blocks of its addresses, and the application's links.
    assert_eq!(shown.len(), 12, "{shown:#?}");
    // The contact and its five lists, and how many people it has.
    assert_eq!(edited.len(), 7, "{edited:#?}");
    // The contact that stays as on the form, and the candidates as on the list.
    assert_eq!(finding.len(), 7 + LIST_STATEMENTS, "{finding:#?}");
    // Both contacts together in the queries of one; the candidates leave both out, the chosen one shown as read.
    assert_eq!(merging.len(), 7 + LIST_STATEMENTS, "{merging:#?}");
    for statements in [&finding, &merging] {
        let candidates = statements.iter().find(|(_, sql)| sql.contains("limit")).unwrap();
        assert!(candidates.1.contains("not in"), "{}", candidates.1);
    }
    Ok(())
}

/// The answer of a route to a JSON request of `user` with `body`.
async fn sent(app: &Application, user: &User, method: &str, path: &str, body: Value) -> TestResponse {
    let request = match method {
        "PUT" => app.put(path),
        "POST" => app.post(path),
        "DELETE" => app.delete(path),
        _ => unreachable!("{method}"),
    };
    request
        .header("accept", "application/json")
        .acting_as(user)
        .json(body)
        .await
}

#[laravel::test(app = common::create_app)]
async fn a_route_locks_the_contacts_before_it_reads_or_writes(app: Application) -> laravel::Result<()> {
    let user = User::careful_admin().await?;
    let engines = added(organization("Analytical Engines Ltd")).await?.id;
    let ada = added(ada()).await?.id;
    let twin = added(person("Ada", "Twice")).await?.id;
    let renamed = json!({ "version": 1, "kind": "individual", "given_name": "Ada", "family_name": "King" });
    let merging = json!({ "version": 2, "from": twin, "from_version": 1 });

    for (method, path, body, locks) in [
        ("PUT", format!("/crm/contacts/{ada}"), renamed, 1),
        ("PUT", format!("/crm/contacts/{engines}/people/{ada}"), json!({}), 2),
        ("DELETE", format!("/crm/contacts/{engines}/people/{ada}"), json!({}), 2),
        ("POST", format!("/crm/contacts/{ada}/merges"), merging, 2),
        ("DELETE", format!("/crm/contacts/{ada}"), json!({ "version": 3 }), 1),
    ] {
        let statements = recording();
        let response = sent(&app, &user, method, &path, body).await;
        assert!(response.status().is_success(), "{method} {path}: {}", response.text());
        assert_locked_before_anything_else(&statements.lock().unwrap(), locks);
    }
    Ok(())
}
