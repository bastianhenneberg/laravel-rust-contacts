//! Two changes at the same time, through the MCP tools, which laravel-rust-mcp-access runs each in a transaction of its
//! own, and through the routes: of two changes made on one version, one is done and the other told the contact changed
//! or is gone; nothing fails, and neither writes what it read before the other's change. The accounts read their rights
//! from the database, as an application with roles does. Only a database of its own shows it, so the tests are ignored
//! in the suite and run on a database of their own on PostgreSQL, MySQL, MariaDB and SQLite, by CI and by
//! `scripts/concurrency.sh`. They empty the database `DATABASE_URL` names instead of working on a copy, and so run only
//! when `CONTACTS_CONCURRENCY` names it, too.

use serde_json::Value;

use laravel::db::{self, col};
use laravel::testing::prelude::*;

use crate::common::mcp::{NOT_FOUND, call, mcp_on_the_database, token};
use crate::common::{User, added, organization, person};

const ROUNDS: usize = 40;

/// What came of the calls of one case.
#[derive(Default, Debug)]
struct Tally {
    done: usize,
    stale: usize,
    gone: usize,
    failed: Vec<String>,
}

impl Tally {
    fn add(&mut self, result: &Value) {
        let errors = &result["structuredContent"]["errors"];
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        if result["isError"] == json!(false) {
            self.done += 1;
        } else if errors.get("version").is_some() || errors.get("from_version").is_some() {
            self.stale += 1;
        } else if text == NOT_FOUND {
            self.gone += 1;
        } else {
            self.failed.push(text.to_owned());
        }
    }
}

/// Stops a test that empties the database `DATABASE_URL` names unless `CONTACTS_CONCURRENCY` names the same one: a
/// database handed over for it, never one that only happens to be configured.
fn given_a_database_of_its_own() {
    let given = std::env::var("CONTACTS_CONCURRENCY").ok();
    assert!(
        given.is_some() && given == std::env::var("DATABASE_URL").ok(),
        "empties the database of DATABASE_URL: runs only when CONTACTS_CONCURRENCY names the same database, as \
         scripts/concurrency.sh and CI do"
    );
}

/// Calls `first` and `second` at the same time, each with a token of its own, so that no limit of calls per token
/// answers.
///
/// The rights are read from the database after the tool's lock: read before it, they would fix what the transaction
/// sees on MySQL and MariaDB, and open SQLite's read, before the change waits for the other.
async fn both(
    app: &Application,
    first: (&str, Value),
    second: (&str, Value),
    tally: &mut Tally,
) -> laravel::Result<()> {
    let account = User::careful_admin;
    let one = token(&account().await?).await?;
    let other = token(&account().await?).await?;
    let (one, other) = tokio::join!(call(app, &one, first.0, first.1), call(app, &other, second.0, second.1));
    tally.add(&one);
    tally.add(&other);
    Ok(())
}

fn renamed(id: i64, given_name: &str) -> Value {
    json!({ "id": id, "version": 1, "kind": "individual", "given_name": given_name, "family_name": "Changed" })
}

fn merging(from: i64, into: i64) -> Value {
    json!({ "id": into, "version": 1, "from": from, "from_version": 1 })
}

async fn someone(name: &str, round: usize) -> laravel::Result<i64> {
    Ok(added(person(&format!("{name} {round}"), "Twice")).await?.id.get())
}

#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn two_changes_at_the_same_time_wait_for_each_other(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let mut same = Tally::default();
    let mut two = Tally::default();
    let mut neighbors = Tally::default();
    let mut same_merge = Tally::default();
    let mut chained = Tally::default();
    let mut same_delete = Tally::default();
    let mut places = Tally::default();
    let mut merged_while_changed = Tally::default();
    let mut shared_places = Vec::new();
    for round in 0..ROUNDS {
        let ada = someone("Ada", round).await?;
        let (one, other) = (renamed(ada, "One"), renamed(ada, "Two"));
        both(&app, ("contacts_update", one), ("contacts_update", other), &mut same).await?;
        let deleted = json!({ "id": ada, "version": 2 });
        both(
            &app,
            ("contacts_delete", deleted.clone()),
            ("contacts_delete", deleted),
            &mut same_delete,
        )
        .await?;

        let (grace, alan) = (someone("Grace", round).await?, someone("Alan", round).await?);
        let (one, other) = (renamed(grace, "One"), renamed(alan, "Two"));
        both(&app, ("contacts_update", one), ("contacts_update", other), &mut two).await?;

        let (from, into) = (someone("Emmy", round).await?, someone("Sophie", round).await?);
        let (other_from, other_into) = (someone("Hedy", round).await?, someone("Mary", round).await?);
        let (one, other) = (merging(from, into), merging(other_from, other_into));
        both(&app, ("contacts_merge", one), ("contacts_merge", other), &mut neighbors).await?;

        let (from, into) = (someone("Rosalind", round).await?, someone("Lise", round).await?);
        let (one, other) = (merging(from, into), merging(from, into));
        both(
            &app,
            ("contacts_merge", one),
            ("contacts_merge", other),
            &mut same_merge,
        )
        .await?;

        let first = someone("Katherine", round).await?;
        let (second, third) = (someone("Dorothy", round).await?, someone("Margaret", round).await?);
        let (one, other) = (merging(first, second), merging(second, third));
        both(&app, ("contacts_merge", one), ("contacts_merge", other), &mut chained).await?;

        let engines = added(organization(&format!("Engines {round}"))).await?.id.get();
        let affiliating = |person: i64| ("contacts_affiliate", json!({ "id": engines, "person": person }));
        both(&app, affiliating(grace), affiliating(alan), &mut places).await?;
        let positions: Vec<i32> = db::table("contact_affiliations")
            .filter(col("organization_id").eq(engines))
            .order_by("position")
            .pluck("position")
            .await?;
        if positions != [0, 1] {
            shared_places.push((round, positions));
        }

        let (from, into) = (someone("Chien-Shiung", round).await?, someone("Barbara", round).await?);
        both(
            &app,
            ("contacts_update", renamed(into, "Changed")),
            ("contacts_merge", merging(from, into)),
            &mut merged_while_changed,
        )
        .await?;
    }

    for (case, tally) in [
        ("same contact", &same),
        ("two contacts", &two),
        ("neighbor merges", &neighbors),
        ("same merge", &same_merge),
        ("chained merges", &chained),
        ("same delete", &same_delete),
        ("two people at one organization", &places),
        ("merge while the contact changes", &merged_while_changed),
    ] {
        assert!(tally.failed.is_empty(), "{case}: {tally:?}");
        assert_eq!(tally.done + tally.stale + tally.gone, 2 * ROUNDS, "{case}: {tally:?}");
    }
    assert_eq!((same.done, same.stale), (ROUNDS, ROUNDS), "{same:?}");
    assert_eq!(two.done, 2 * ROUNDS, "{two:?}");
    assert_eq!(neighbors.done, 2 * ROUNDS, "{neighbors:?}");
    assert_eq!(places.done, 2 * ROUNDS, "{places:?}");
    assert!(shared_places.is_empty(), "two people at one place: {shared_places:?}");
    let pair = &merged_while_changed;
    assert_eq!((pair.done, pair.stale), (ROUNDS, ROUNDS), "{pair:?}");
    Ok(())
}

/// The answer of a route to a change of `user`, as `tally` counts it: `409` for a change made on an old version, `404`
/// for a contact that is gone.
async fn sent(app: &Application, user: &User, method: &str, path: &str, body: Value) -> (u16, String) {
    let request = match method {
        "PUT" => app.put(path),
        "POST" => app.post(path),
        _ => unreachable!("{method}"),
    };
    let response = request
        .header("accept", "application/json")
        .acting_as(user)
        .json(body)
        .await;
    (response.status().as_u16(), response.text())
}

impl Tally {
    fn add_answer(&mut self, (status, body): (u16, String)) {
        match status {
            200 => self.done += 1,
            409 => self.stale += 1,
            404 => self.gone += 1,
            _ => self.failed.push(format!("{status} {body}")),
        }
    }
}

/// The routes ask for the rights before the change's transaction begins, so the same changes at the same time wait
/// for each other there, too.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn two_changes_on_the_routes_at_the_same_time_wait_for_each_other(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let (one, other) = (User::careful_admin().await?, User::careful_admin().await?);
    let mut same = Tally::default();
    let mut places = Tally::default();
    let mut merged_while_changed = Tally::default();
    let mut shared_places = Vec::new();
    for round in 0..ROUNDS {
        let ada = someone("Ada", round).await?;
        let path = format!("/crm/contacts/{ada}");
        let (first, second) = tokio::join!(
            sent(&app, &one, "PUT", &path, renamed(ada, "One")),
            sent(&app, &other, "PUT", &path, renamed(ada, "Two"))
        );
        same.add_answer(first);
        same.add_answer(second);

        let (grace, alan) = (someone("Grace", round).await?, someone("Alan", round).await?);
        let engines = added(organization(&format!("Engines {round}"))).await?.id.get();
        let (to_grace, to_alan) = (
            format!("/crm/contacts/{engines}/people/{grace}"),
            format!("/crm/contacts/{engines}/people/{alan}"),
        );
        let (first, second) = tokio::join!(
            sent(&app, &one, "PUT", &to_grace, json!({})),
            sent(&app, &other, "PUT", &to_alan, json!({}))
        );
        places.add_answer(first);
        places.add_answer(second);
        let positions: Vec<i32> = db::table("contact_affiliations")
            .filter(col("organization_id").eq(engines))
            .order_by("position")
            .pluck("position")
            .await?;
        if positions != [0, 1] {
            shared_places.push((round, positions));
        }

        let (from, into) = (someone("Chien-Shiung", round).await?, someone("Barbara", round).await?);
        let (changing, merges) = (format!("/crm/contacts/{into}"), format!("/crm/contacts/{into}/merges"));
        let (first, second) = tokio::join!(
            sent(&app, &one, "PUT", &changing, renamed(into, "Changed")),
            sent(&app, &other, "POST", &merges, merging(from, into))
        );
        merged_while_changed.add_answer(first);
        merged_while_changed.add_answer(second);
    }

    assert!(
        same.failed.is_empty() && places.failed.is_empty(),
        "{same:?} {places:?}"
    );
    assert_eq!((same.done, same.stale), (ROUNDS, ROUNDS), "{same:?}");
    assert_eq!(places.done, 2 * ROUNDS, "{places:?}");
    assert!(shared_places.is_empty(), "two people at one place: {shared_places:?}");
    let pair = &merged_while_changed;
    assert_eq!((pair.done, pair.stale), (ROUNDS, ROUNDS), "{pair:?}");
    Ok(())
}
