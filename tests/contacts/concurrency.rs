//! Two changes at the same time, through the MCP tools, which laravel-rust-mcp-access runs each in a transaction of its
//! own, and through the routes: of two changes made on one version, one is done and the other told the contact changed
//! or is gone; nothing fails, and neither writes what it read before the other's change. The accounts read their rights
//! from the database, as an application with roles does. Only a database of its own shows it, so the tests are ignored
//! in the suite and run on a database of their own on PostgreSQL, MySQL, MariaDB and SQLite, by CI and by
//! `scripts/concurrency.sh`. They empty the database `DATABASE_URL` names instead of working on a copy, and so run only
//! when `CONTACTS_CONCURRENCY` names it, too.

use std::time::{Duration, Instant};

use serde_json::Value;

use laravel::db::{self, DatabaseError, Driver, col, values};
use laravel::task;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    CONTACT_CHANGED, Contact, ContactId, EMAIL_ADDRESS_BLOCKED_ALREADY, EMAIL_ADDRESS_NOT_BLOCKED, Seen, Stale,
    WrittenAffiliation, affiliate, merge, unaffiliate,
};

use crate::common::mcp::{
    NOT_FOUND, PATIENT, call, mcp_on_the_database, mcp_with_one_connection, mcp_with_two_connections,
    mcp_with_two_connections_waiting_briefly, token,
};
use crate::common::{User, added, organization, person, reads_their_organizations, recording};

const ROUNDS: usize = 40;

/// What came of the calls of one case.
#[derive(Default, Debug)]
struct Tally {
    done: usize,
    stale: usize,
    gone: usize,
    /// The errors under `address` of a block or an unblock by hand that was refused.
    refused: Vec<String>,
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
        } else if let Some(message) = errors["address"][0].as_str() {
            self.refused.push(message.to_owned());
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

/// Places the person `person` at the organization `organization`, before the changes of a round.
async fn placed(app: &Application, person: i64, organization: i64) -> laravel::Result<()> {
    let account = token(&User::careful_admin().await?).await?;
    let placing = json!({ "id": organization, "person": person });
    let result = call(app, &account, "contacts_affiliate", placing).await;
    assert_eq!(result["isError"], json!(false), "{result}");
    Ok(())
}

fn placed_first(organization: i64, person: i64) -> (&'static str, Value) {
    (
        "contacts_affiliate",
        json!({ "id": organization, "person": person, "position": 0 }),
    )
}

/// The positions of the people at the organization `organization`, in their order.
async fn positions_at(organization: i64) -> laravel::Result<Vec<i32>> {
    db::table("contact_affiliations")
        .filter(col("organization_id").eq(organization))
        .order_by("position")
        .pluck("position")
        .await
}

/// Changes of two contacts that share a place at an organization, or that each merge into the other. A place is guarded
/// by its organization's lock, which a merge or a deletion of a person takes with the person's: otherwise each change
/// waits for the other's place only after it has read, and MariaDB fails it, or MySQL ends one in a deadlock.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn changes_across_contacts_at_the_same_time_wait_for_each_other(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let mut merged_while_organization_deleted = Tally::default();
    let mut merged_while_someone_placed_first = Tally::default();
    let mut deleted_while_someone_placed_first = Tally::default();
    let mut merged_while_organizations_merged = Tally::default();
    let mut merged_both_ways = Tally::default();
    let mut wrong_places = Vec::new();
    for round in 0..ROUNDS {
        let lab = added(organization(&format!("Lab {round}"))).await?.id.get();
        let (from, into) = (someone("Ada", round).await?, someone("Augusta", round).await?);
        placed(&app, from, lab).await?;
        let deleted = json!({ "id": lab, "version": 1 });
        let changes = (("contacts_merge", merging(from, into)), ("contacts_delete", deleted));
        both(&app, changes.0, changes.1, &mut merged_while_organization_deleted).await?;

        let works = added(organization(&format!("Works {round}"))).await?.id.get();
        let (from, into) = (someone("Grace", round).await?, someone("Brewster", round).await?);
        let newcomer = someone("Alan", round).await?;
        placed(&app, from, works).await?;
        let merged = ("contacts_merge", merging(from, into));
        both(
            &app,
            merged,
            placed_first(works, newcomer),
            &mut merged_while_someone_placed_first,
        )
        .await?;
        let positions = positions_at(works).await?;
        if positions != [0, 1] {
            wrong_places.push(format!("merged, round {round}: positions {positions:?}"));
        }

        let office = added(organization(&format!("Office {round}"))).await?.id.get();
        let (leaving, newcomer) = (someone("Hedy", round).await?, someone("Mary", round).await?);
        placed(&app, leaving, office).await?;
        let deleted = ("contacts_delete", json!({ "id": leaving, "version": 1 }));
        both(
            &app,
            deleted,
            placed_first(office, newcomer),
            &mut deleted_while_someone_placed_first,
        )
        .await?;
        let positions = positions_at(office).await?;
        if positions != [0] {
            wrong_places.push(format!("deleted, round {round}: positions {positions:?}"));
        }

        let old_firm = added(organization(&format!("Old Firm {round}"))).await?.id.get();
        let new_firm = added(organization(&format!("New Firm {round}"))).await?.id.get();
        let (from, into) = (someone("Emmy", round).await?, someone("Noether", round).await?);
        placed(&app, from, old_firm).await?;
        let changes = (merging(old_firm, new_firm), merging(from, into));
        let (firms, people) = (("contacts_merge", changes.0), ("contacts_merge", changes.1));
        both(&app, firms, people, &mut merged_while_organizations_merged).await?;
        let places: Vec<i64> = db::table("contact_affiliations")
            .filter(col("person_id").eq(into))
            .pluck("organization_id")
            .await?;
        if places != [new_firm] {
            wrong_places.push(format!("organizations merged, round {round}: at {places:?}"));
        }

        let (one, other) = (someone("Lise", round).await?, someone("Meitner", round).await?);
        let ways = (
            ("contacts_merge", merging(one, other)),
            ("contacts_merge", merging(other, one)),
        );
        both(&app, ways.0, ways.1, &mut merged_both_ways).await?;
    }

    for (case, tally) in [
        (
            "a person merged while their organization is deleted",
            &merged_while_organization_deleted,
        ),
        (
            "a person merged while someone is placed first",
            &merged_while_someone_placed_first,
        ),
        (
            "a person deleted while someone is placed first",
            &deleted_while_someone_placed_first,
        ),
        (
            "a person merged while their organizations are merged",
            &merged_while_organizations_merged,
        ),
    ] {
        assert!(tally.failed.is_empty(), "{case}: {tally:?}");
        assert_eq!(tally.done, 2 * ROUNDS, "{case}: {tally:?}");
    }
    let crossed = &merged_both_ways;
    assert!(crossed.failed.is_empty(), "merged both ways: {crossed:?}");
    assert_eq!(crossed.done, ROUNDS, "merged both ways: {crossed:?}");
    assert_eq!(crossed.stale + crossed.gone, ROUNDS, "merged both ways: {crossed:?}");
    assert!(wrong_places.is_empty(), "{wrong_places:?}");
    Ok(())
}

/// Changes across contacts whose people have lower keys than their organizations: the organizations are locked first
/// all the same, as a place that moves to another organization makes MySQL and MariaDB lock its person, too.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn changes_across_contacts_of_people_added_first_wait_for_each_other(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let mut merged_while_organizations_merged = Tally::default();
    let mut merged_while_someone_placed_first = Tally::default();
    let mut placed_while_merged = Tally::default();
    for round in 0..ROUNDS {
        let (from, into) = (someone("Chien-Shiung", round).await?, someone("Wu", round).await?);
        let (newcomer, latecomer) = (someone("Rosalind", round).await?, someone("Franklin", round).await?);
        let old_firm = added(organization(&format!("Later Firm {round}"))).await?.id.get();
        let new_firm = added(organization(&format!("Later New Firm {round}"))).await?.id.get();
        placed(&app, from, old_firm).await?;
        let changes = (merging(old_firm, new_firm), merging(from, into));
        let (firms, people) = (("contacts_merge", changes.0), ("contacts_merge", changes.1));
        both(&app, firms, people, &mut merged_while_organizations_merged).await?;
        let merged_again = json!({ "id": newcomer, "version": 1, "from": into, "from_version": 2 });
        let merged = ("contacts_merge", merged_again);
        both(
            &app,
            merged,
            placed_first(new_firm, latecomer),
            &mut merged_while_someone_placed_first,
        )
        .await?;

        let placed_again = someone("Dorothy", round).await?;
        let merged_firm = added(organization(&format!("Merged Firm {round}"))).await?.id.get();
        let joined_firm = added(organization(&format!("Joined Firm {round}"))).await?.id.get();
        placed(&app, placed_again, merged_firm).await?;
        let firms = ("contacts_merge", merging(merged_firm, joined_firm));
        both(
            &app,
            firms,
            placed_first(merged_firm, placed_again),
            &mut placed_while_merged,
        )
        .await?;
    }

    for (case, tally) in [
        (
            "a person merged while their organizations are merged",
            &merged_while_organizations_merged,
        ),
        (
            "a person merged while someone is placed first",
            &merged_while_someone_placed_first,
        ),
    ] {
        assert!(tally.failed.is_empty(), "{case}: {tally:?}");
        assert_eq!(tally.done, 2 * ROUNDS, "{case}: {tally:?}");
    }
    let placed = &placed_while_merged;
    let case = "a person placed at an organization while it is merged";
    assert!(placed.failed.is_empty(), "{case}: {placed:?}");
    assert_eq!(placed.done + placed.gone, 2 * ROUNDS, "{case}: {placed:?}");
    Ok(())
}

/// Changes of contacts that share nothing, each with a place at an organization of its own: their places stand next to
/// each other in the indexes of `contact_affiliations`, and a change reads, locks and writes only its own, by their keys.
/// A locked read by person or organization would lock the next place in that index, too, which MariaDB refuses when
/// the other change wrote it after the transaction began to read.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn changes_of_neighbors_at_the_same_time_leave_each_other_alone(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let mut people_merged = Tally::default();
    let mut organizations_merged = Tally::default();
    let mut people_placed_first = Tally::default();
    let mut people_deleted = Tally::default();
    let mut organizations_deleted = Tally::default();
    for round in 0..ROUNDS {
        let (lab, works) = (
            added(organization(&format!("Lab {round}"))).await?.id.get(),
            added(organization(&format!("Works {round}"))).await?.id.get(),
        );
        let (old_lab, old_works) = (
            added(organization(&format!("Old Lab {round}"))).await?.id.get(),
            added(organization(&format!("Old Works {round}"))).await?.id.get(),
        );
        let (ada, augusta) = (someone("Ada", round).await?, someone("Augusta", round).await?);
        let (grace, brewster) = (someone("Grace", round).await?, someone("Brewster", round).await?);
        let (hedy, mary) = (someone("Hedy", round).await?, someone("Mary", round).await?);
        for (person, organization) in [(ada, lab), (grace, works), (hedy, old_lab), (mary, old_works)] {
            placed(&app, person, organization).await?;
        }

        let (one, other) = (merging(ada, augusta), merging(grace, brewster));
        both(
            &app,
            ("contacts_merge", one),
            ("contacts_merge", other),
            &mut people_merged,
        )
        .await?;
        let (newcomer, other_newcomer) = (someone("Alan", round).await?, someone("Lise", round).await?);
        let (one, other) = (placed_first(lab, newcomer), placed_first(works, other_newcomer));
        both(&app, one, other, &mut people_placed_first).await?;
        let (one, other) = (merging(old_lab, lab), merging(old_works, works));
        both(
            &app,
            ("contacts_merge", one),
            ("contacts_merge", other),
            &mut organizations_merged,
        )
        .await?;
        let deleting = |id: i64| ("contacts_delete", json!({ "id": id, "version": 1 }));
        both(&app, deleting(hedy), deleting(mary), &mut people_deleted).await?;
        let deleting = |id: i64| ("contacts_delete", json!({ "id": id, "version": 2 }));
        both(&app, deleting(lab), deleting(works), &mut organizations_deleted).await?;
    }

    for (case, tally) in [
        ("two people merged", &people_merged),
        ("two people placed first", &people_placed_first),
        ("two organizations merged", &organizations_merged),
        ("two people deleted", &people_deleted),
        ("two organizations deleted", &organizations_deleted),
    ] {
        assert!(tally.failed.is_empty(), "{case}: {tally:?}");
        assert_eq!(tally.done, 2 * ROUNDS, "{case}: {tally:?}");
    }
    Ok(())
}

/// A transaction that holds a shared lock on the organization `organization`: a merge that locks it waits until it
/// ends, and a place may still be moved there.
async fn holding(organization: i64) -> laravel::Result<db::Transaction<'static>> {
    let mut holding = db::begin().await?;
    let organization = db::table("contacts").filter(col("id").eq(organization)).shared_lock();
    holding.scope(async |_| organization.count().await).await?;
    Ok(holding)
}

/// Merges a person into another while the person's place moves from one organization to the next `moves` times, each
/// time while the merge waits for the organization the place was at, as when organizations are merged one into the
/// next. Answers what the merge answered, the person merged into and the organization the place moved to last.
async fn merged_while_the_place_moves(
    app: &Application,
    moves: usize,
) -> laravel::Result<(laravel::Result<Contact>, i64, i64)> {
    let mut firms = Vec::new();
    for index in 0..=moves {
        firms.push(added(organization(&format!("Firm {moves}.{index}"))).await?.id.get());
    }
    let (from, into) = (someone("Ada", moves).await?, someone("Augusta", moves).await?);
    placed(app, from, firms[0]).await?;
    let mut holders = Vec::new();
    for &firm in &firms[..moves] {
        holders.push(holding(firm).await?);
    }

    let (from_seen, into_seen) = (Seen::new(ContactId::new(from), 1), Seen::new(ContactId::new(into), 1));
    let merging = task::spawn(merge(from_seen, into_seen));
    for (holder, &next) in holders.into_iter().zip(&firms[1..]) {
        task::sleep(Duration::from_millis(500)).await;
        db::table("contact_affiliations")
            .filter(col("person_id").eq(from))
            .update(values! { organization_id: next })
            .await?;
        holder.commit().await?;
    }
    let merged = merging.await.expect("the merge runs to its end");
    Ok((merged, into, firms[moves]))
}

/// A person's place moves to another organization while a merge of the person waits for the organization it was at:
/// the merge reads the organizations again after its locks, and locks the new one, too.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn a_merge_locks_the_organization_a_place_moved_to_while_it_waited(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    if db::default_connection()?.driver() == Driver::Sqlite {
        // SQLite's one lock holds the whole database: nothing moves while a merge waits.
        return Ok(());
    }
    let statements = recording();

    let (merged, into, moved_to) = merged_while_the_place_moves(&app, 1).await?;

    let organizations_read = statements
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, sql)| reads_their_organizations(sql))
        .count();
    assert_eq!(
        organizations_read, 3,
        "before the locks, after them, and after the new one"
    );
    assert_eq!(merged?.id.get(), into);
    let places: Vec<i64> = db::table("contact_affiliations")
        .filter(col("person_id").eq(into))
        .pluck("organization_id")
        .await?;
    assert_eq!(places, [moved_to]);
    Ok(())
}

/// A place that keeps moving to another organization while a merge waits: after three rounds of locks, the merge is
/// answered that the contact changed, to be made again. Only on PostgreSQL: MySQL and MariaDB lock a place's person
/// when it moves, which the merge holds from its first round on, so there a place moves at most once in between.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn a_merge_whose_place_keeps_moving_is_answered_stale(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    if db::default_connection()?.driver() != Driver::Postgres {
        return Ok(());
    }

    let (merged, _, _) = merged_while_the_place_moves(&app, 3).await?;

    let error = merged.expect_err("the place moved three times");
    assert_eq!(error.status().as_u16(), 409);
    assert!(error.downcast_ref::<Stale>().is_some(), "{error:?}");
    assert_eq!(error.to_string(), CONTACT_CHANGED);
    Ok(())
}

/// A merge that finds a person's place moved, once it holds the people, to an organization that someone being placed
/// there holds: it doesn't wait for the organization, which waits for the person the merge holds, and is answered
/// that the contact changed, while the placing goes on.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn a_merge_leaves_an_organization_held_after_its_people_to_its_holder(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    if db::default_connection()?.driver() == Driver::Sqlite {
        // SQLite's one lock holds the whole database: nothing moves while a merge waits.
        return Ok(());
    }
    let merging = async |from: i64, into: i64| {
        Box::pin(merge(
            Seen::new(ContactId::new(from), 1),
            Seen::new(ContactId::new(into), 1),
        ))
        .await
    };

    let (merged, placing_locked_the_person) = merged_past_a_placing(&app, merging).await?;

    let error = merged.expect_err("the organization stayed held");
    assert_eq!(error.status().as_u16(), 409);
    assert!(error.downcast_ref::<Stale>().is_some(), "{error:?}");
    assert_eq!(placing_locked_the_person?, 1);
    Ok(())
}

/// The same through the MCP tool, which locks before it checks the rights: its client is told the contact changed, as
/// for a change made on an old version, instead of that something went wrong.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn a_merge_tool_leaves_an_organization_held_after_its_people_to_its_holder(
    app: Application,
) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    if db::default_connection()?.driver() == Driver::Sqlite {
        // SQLite's one lock holds the whole database: nothing moves while a merge waits.
        return Ok(());
    }
    let careful = token(&User::careful_admin().await?).await?;
    let merging_by_tool =
        async |from: i64, into: i64| call(&app, &careful, "contacts_merge", merging(from, into)).await;

    let (merged, placing_locked_the_person) = merged_past_a_placing(&app, merging_by_tool).await?;

    assert_eq!(merged["isError"], json!(true), "{merged}");
    assert_eq!(
        merged["structuredContent"]["errors"],
        json!({ "version": [CONTACT_CHANGED] })
    );
    assert_eq!(placing_locked_the_person?, 1);
    Ok(())
}

/// Merges a person into another with `merge`, while the person's place moves from an organization another change
/// holds to one that someone being placed there holds, who waits for the person next. Answers what the merge
/// answered, within ten seconds, and how many of the person the placing locked once the merge was done.
async fn merged_past_a_placing<T>(
    app: &Application,
    merge: impl AsyncFnOnce(i64, i64) -> T,
) -> laravel::Result<(T, laravel::Result<u64>)> {
    let first_firm = added(organization("First Firm")).await?.id.get();
    let next_firm = added(organization("Next Firm")).await?.id.get();
    let (from, into) = (someone("Ada", 0).await?, someone("Augusta", 0).await?);
    placed(app, from, first_firm).await?;
    let holder = holding(first_firm).await?;
    let moving = async {
        task::sleep(Duration::from_millis(500)).await;
        db::table("contact_affiliations")
            .filter(col("person_id").eq(from))
            .update(values! { organization_id: next_firm })
            .await?;
        let mut placing = db::begin().await?;
        let next = db::table("contacts").filter(col("id").eq(next_firm)).lock_for_update();
        placing.scope(async |_| next.count().await).await?;
        holder.commit().await?;
        Ok::<_, laravel::Error>(placing)
    };

    let (merged, placing) = tokio::join!(task::timeout(Duration::from_secs(10), merge(from, into)), moving);
    let mut placing = placing?;
    let person = db::table("contacts").filter(col("id").eq(from)).lock_for_update();
    let placing_locked_the_person = placing.scope(async |_| person.count().await).await;
    placing.commit().await?;
    Ok((merged?, placing_locked_the_person))
}

/// Placing someone and removing them lock the organization before the person, even when the person has the lower key:
/// while they wait for a person another change holds, they already hold the organization.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn a_place_locks_the_organization_before_the_person(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    if db::default_connection()?.driver() == Driver::Sqlite {
        // SQLite's one lock holds the whole database.
        return Ok(());
    }
    let ada = ContactId::new(someone("Ada", 0).await?);
    let engines = ContactId::new(added(organization("Analytical Engines")).await?.id.get());

    let placing = Box::pin(affiliate(ada, engines, WrittenAffiliation::default()));
    assert!(
        holds_the_organization_while_it_waits(ada, engines, placing).await?,
        "placing"
    );
    let removing = Box::pin(unaffiliate(ada, engines));
    assert!(
        holds_the_organization_while_it_waits(ada, engines, removing).await?,
        "removing"
    );
    Ok(())
}

/// Whether `change` holds the organization `organization` while it waits for the person `person`, which another change
/// holds for half a second before it lets the person go and `change` runs to its end.
async fn holds_the_organization_while_it_waits<T: Send + 'static>(
    person: ContactId,
    organization: ContactId,
    change: impl Future<Output = laravel::Result<T>> + Send + 'static,
) -> laravel::Result<bool> {
    let mut holder = db::begin().await?;
    let the_person = db::table("contacts")
        .filter(col("id").eq(person.get()))
        .lock_for_update();
    holder.scope(async |_| the_person.count().await).await?;
    let changing = task::spawn(change);
    task::sleep(Duration::from_millis(500)).await;
    let free = db::table("contacts")
        .filter(col("id").eq(organization.get()))
        .skip_locked()
        .count()
        .await?;
    holder.commit().await?;
    task::timeout(Duration::from_secs(10), changing)
        .await?
        .expect("the change runs to its end")?;
    Ok(free == 0)
}

/// The same changes across contacts through the routes, which repeat a transaction the database ends for another, and
/// so must not lean on that.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn changes_across_contacts_on_the_routes_at_the_same_time_wait_for_each_other(
    app: Application,
) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let (one, other) = (User::careful_admin().await?, User::careful_admin().await?);
    let mut merged_while_someone_placed_first = Tally::default();
    let mut merged_while_organizations_merged = Tally::default();
    let mut merged_both_ways = Tally::default();
    for round in 0..ROUNDS {
        let works = added(organization(&format!("Works {round}"))).await?.id.get();
        let (from, into) = (someone("Grace", round).await?, someone("Brewster", round).await?);
        let newcomer = someone("Alan", round).await?;
        placed(&app, from, works).await?;
        let (merges, placing) = (
            format!("/crm/contacts/{into}/merges"),
            format!("/crm/contacts/{works}/people/{newcomer}"),
        );
        let (first, second) = tokio::join!(
            sent(&app, &one, "POST", &merges, merging(from, into)),
            sent(&app, &other, "PUT", &placing, json!({ "position": 0 }))
        );
        merged_while_someone_placed_first.add_answer(first);
        merged_while_someone_placed_first.add_answer(second);

        let old_firm = added(organization(&format!("Old Firm {round}"))).await?.id.get();
        let new_firm = added(organization(&format!("New Firm {round}"))).await?.id.get();
        let (from, into) = (someone("Emmy", round).await?, someone("Noether", round).await?);
        placed(&app, from, old_firm).await?;
        let (firms, people) = (
            format!("/crm/contacts/{new_firm}/merges"),
            format!("/crm/contacts/{into}/merges"),
        );
        let (first, second) = tokio::join!(
            sent(&app, &one, "POST", &firms, merging(old_firm, new_firm)),
            sent(&app, &other, "POST", &people, merging(from, into))
        );
        merged_while_organizations_merged.add_answer(first);
        merged_while_organizations_merged.add_answer(second);

        let (lise, lise_again) = (someone("Lise", round).await?, someone("Meitner", round).await?);
        let (to_lise, to_lise_again) = (
            format!("/crm/contacts/{lise}/merges"),
            format!("/crm/contacts/{lise_again}/merges"),
        );
        let (first, second) = tokio::join!(
            sent(&app, &one, "POST", &to_lise_again, merging(lise, lise_again)),
            sent(&app, &other, "POST", &to_lise, merging(lise_again, lise))
        );
        merged_both_ways.add_answer(first);
        merged_both_ways.add_answer(second);
    }

    for (case, tally) in [
        (
            "a person merged while someone is placed first",
            &merged_while_someone_placed_first,
        ),
        (
            "a person merged while their organizations are merged",
            &merged_while_organizations_merged,
        ),
    ] {
        assert!(tally.failed.is_empty(), "{case}: {tally:?}");
        assert_eq!(tally.done, 2 * ROUNDS, "{case}: {tally:?}");
    }
    let crossed = &merged_both_ways;
    assert!(crossed.failed.is_empty(), "merged both ways: {crossed:?}");
    assert_eq!(crossed.done, ROUNDS, "merged both ways: {crossed:?}");
    Ok(())
}

/// A merge or a deletion of a person reads the organizations of the person's places on a connection outside its
/// transaction. With a pool of one connection, which the transaction holds, it doesn't wait for another, and locks the
/// contacts it names alone.
#[laravel::test(app = mcp_with_one_connection)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn a_change_with_one_connection_does_not_wait_for_another(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let lab = added(organization("Lab")).await?.id.get();
    let (from, into, leaving) = (
        someone("Ada", 0).await?,
        someone("Augusta", 0).await?,
        someone("Hedy", 0).await?,
    );
    placed(&app, from, lab).await?;
    placed(&app, leaving, lab).await?;
    let account = token(&User::careful_admin().await?).await?;
    let started = Instant::now();

    let merged = call(&app, &account, "contacts_merge", merging(from, into)).await;
    let deleted = call(
        &app,
        &account,
        "contacts_delete",
        json!({ "id": leaving, "version": 1 }),
    )
    .await;

    assert_eq!(merged["isError"], json!(false), "{merged}");
    assert_eq!(deleted["isError"], json!(false), "{deleted}");
    // Waiting for a second connection, each of its four reads would take the limit of one second.
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    let places: Vec<i64> = db::table("contact_affiliations")
        .filter(col("organization_id").eq(lab))
        .pluck("person_id")
        .await?;
    assert_eq!(places, [into]);
    Ok(())
}

/// When every connection of the pool is in a transaction, a merge waits for one outside it only for a moment, then
/// locks the contacts it names alone, instead of waiting as long as the pool lets a query wait.
#[laravel::test(app = mcp_with_two_connections)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn changes_holding_every_connection_go_on_after_a_moment(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let mut merges = Tally::default();
    let mut slowest = Duration::ZERO;
    for round in 0..3 {
        let (lab, works) = (
            added(organization(&format!("Lab {round}"))).await?.id.get(),
            added(organization(&format!("Works {round}"))).await?.id.get(),
        );
        let (ada, augusta) = (someone("Ada", round).await?, someone("Augusta", round).await?);
        let (grace, brewster) = (someone("Grace", round).await?, someone("Brewster", round).await?);
        placed(&app, ada, lab).await?;
        placed(&app, grace, works).await?;
        let (one, other) = (merging(ada, augusta), merging(grace, brewster));
        let started = Instant::now();
        both(&app, ("contacts_merge", one), ("contacts_merge", other), &mut merges).await?;
        slowest = slowest.max(started.elapsed());
    }

    assert!(merges.failed.is_empty(), "{merges:?}");
    assert_eq!(merges.done, 6, "{merges:?}");
    // The pool lets a query wait 30 seconds for a connection.
    assert!(slowest < Duration::from_secs(15), "{slowest:?}");
    Ok(())
}

/// Opens both connections of the brief pool before a test leans on its brief wait, trying again while the pool gives up:
/// under load, opening a connection alone can take longer than the wait. Opened, they wait in the pool.
async fn with_both_connections_open() -> laravel::Result<()> {
    let mut attempts = 0;
    loop {
        match tokio::try_join!(db::begin(), db::begin()) {
            Ok((first, second)) => {
                first.rollback().await?;
                second.rollback().await?;
                return Ok(());
            }
            Err(error) if attempts < 50 && matches!(error.downcast_ref(), Some(DatabaseError::PoolTimedOut)) => {
                attempts += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

/// When the pool gives up on a connection before the change does, as when it lets a query wait less than a second, the
/// change takes that as no connection outside its transaction, too, and locks the contacts it names alone.
#[laravel::test(app = mcp_with_two_connections_waiting_briefly)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn a_change_goes_on_when_the_pool_gives_up_on_a_connection_first(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command(&format!("migrate:fresh --force --database {PATIENT}"))
        .await
        .assert_successful();
    if db::default_connection()?.driver() == Driver::Sqlite {
        // SQLite reads nothing outside the transaction.
        return Ok(());
    }
    with_both_connections_open().await?;
    let lab = added(organization("Lab")).await?.id.get();
    let (from, into) = (someone("Ada", 0).await?, someone("Augusta", 0).await?);
    placed(&app, from, lab).await?;
    let mut other = db::begin().await?;
    let anyone = db::table("contacts").filter(col("id").eq(into));
    other.scope(async |_| anyone.count().await).await?;

    let merged = Box::pin(merge(
        Seen::new(ContactId::new(from), 1),
        Seen::new(ContactId::new(into), 1),
    ))
    .await;
    other.commit().await?;

    assert_eq!(merged?.id.get(), into);
    Ok(())
}

/// A person listing `address`, to block it through.
async fn listing(name: &str, round: usize, address: &str) -> laravel::Result<i64> {
    let written = laravel_rust_contacts::WrittenContact {
        emails: vec![crate::common::email(address)],
        ..person(&format!("{name} {round}"), "Shares")
    };
    Ok(added(written).await?.id.get())
}

// A block belongs to the address, not to a contact: two contacts that list it, blocked or unblocked at the same time,
// block or unblock it once, and the other is told it is blocked already, or not blocked.
#[laravel::test(app = mcp_on_the_database)]
#[ignore = "needs a database of its own, named in CONTACTS_CONCURRENCY"]
async fn one_address_of_two_contacts_is_blocked_and_unblocked_once(app: Application) -> laravel::Result<()> {
    given_a_database_of_its_own();
    app.command("migrate:fresh --force").await.assert_successful();
    let (mut blocked, mut unblocked) = (Tally::default(), Tally::default());
    for round in 0..ROUNDS {
        let shared = format!("shared{round}@example.com");
        let (ada, grace) = (
            listing("Ada", round, &shared).await?,
            listing("Grace", round, &shared).await?,
        );
        let block = |id: i64| {
            (
                "contacts_block_email",
                json!({ "id": id, "address": shared, "reason": "complaint" }),
            )
        };
        let unblock = |id: i64| ("contacts_unblock_email", json!({ "id": id, "address": shared }));

        both(&app, block(ada), block(grace), &mut blocked).await?;
        assert_eq!(db::table("contact_email_blocks").count().await?, 1);
        both(&app, unblock(ada), unblock(grace), &mut unblocked).await?;
        assert_eq!(db::table("contact_email_blocks").count().await?, 0);
    }

    for (tally, refusal) in [
        (&blocked, EMAIL_ADDRESS_BLOCKED_ALREADY),
        (&unblocked, EMAIL_ADDRESS_NOT_BLOCKED),
    ] {
        assert!(
            tally.failed.is_empty() && tally.stale == 0 && tally.gone == 0,
            "{tally:?}"
        );
        assert_eq!(tally.done, ROUNDS, "{tally:?}");
        assert_eq!(tally.refused, vec![refusal; ROUNDS], "{tally:?}");
    }
    Ok(())
}
