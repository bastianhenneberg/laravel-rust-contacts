//! Two calls of the MCP tools at the same time, through laravel-rust-mcp-access's endpoint, which runs each change in
//! a transaction of its own: of two changes made on one version, one is done and the other told the contact changed or
//! is gone; nothing fails. Only a database of its own shows it, so the test is ignored in the suite and run by
//! `scripts/concurrency.sh` on PostgreSQL, MySQL, MariaDB and SQLite. It empties the database `DATABASE_URL` names
//! instead of working on a copy, and so refuses to run without `CONTACTS_CONCURRENCY`, which only the script sets.

use serde_json::Value;

use laravel::db::{self, Driver};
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

/// Calls `first` and `second` at the same time, each with a token of its own, so that no limit of calls per token
/// answers.
///
/// On SQLite, with accounts whose rights the application reads from the database: a tool takes SQLite's lock before
/// they are asked, or the read makes the change fail when the other comes first. On MariaDB the same read makes a
/// change that has to wait for the other fail, until laravel-rust-mcp-access runs the call again.
async fn both(
    app: &Application,
    first: (&str, Value),
    second: (&str, Value),
    tally: &mut Tally,
) -> laravel::Result<()> {
    let sqlite = db::default_connection()?.driver() == Driver::Sqlite;
    let account = async || {
        if sqlite {
            User::careful_admin().await
        } else {
            User::admin().await
        }
    };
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
#[ignore = "needs a database of its own: scripts/concurrency.sh"]
async fn two_changes_at_the_same_time_wait_for_each_other(app: Application) -> laravel::Result<()> {
    assert!(
        std::env::var_os("CONTACTS_CONCURRENCY").is_some(),
        "runs only from scripts/concurrency.sh: it empties the database of DATABASE_URL"
    );
    app.command("migrate:fresh --force").await.assert_successful();
    let mut same = Tally::default();
    let mut two = Tally::default();
    let mut neighbors = Tally::default();
    let mut same_merge = Tally::default();
    let mut chained = Tally::default();
    let mut same_delete = Tally::default();
    let mut places = Tally::default();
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
    }

    for (case, tally) in [
        ("same contact", &same),
        ("two contacts", &two),
        ("neighbor merges", &neighbors),
        ("same merge", &same_merge),
        ("chained merges", &chained),
        ("same delete", &same_delete),
        ("two people at one organization", &places),
    ] {
        assert!(tally.failed.is_empty(), "{case}: {tally:?}");
        assert_eq!(tally.done + tally.stale + tally.gone, 2 * ROUNDS, "{case}: {tally:?}");
    }
    assert_eq!((same.done, same.stale), (ROUNDS, ROUNDS), "{same:?}");
    assert_eq!(two.done, 2 * ROUNDS, "{two:?}");
    assert_eq!(neighbors.done, 2 * ROUNDS, "{neighbors:?}");
    assert_eq!(places.done, 2 * ROUNDS, "{places:?}");
    Ok(())
}
