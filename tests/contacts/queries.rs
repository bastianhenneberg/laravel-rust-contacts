//! How many queries reading takes, and in which order writing runs them.

use laravel::db::Driver;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    WrittenAffiliation, WrittenContact, affiliate, delete, find_many, merge, search, unaffiliate, update,
};

use crate::common::{self, ada, added, email, organization, person, recording};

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
/// keeps: the first statements lock the rows of the `locks` contacts the change touches, before anything else is read
/// or written. SQLite, which has no row locks and ignores `for update`, takes the database's lock with a write that
/// changes nothing before each.
fn assert_locked_before_anything_else(statements: &[(Driver, String)], locks: usize) {
    let begin = statements
        .iter()
        .position(|(_, sql)| {
            sql.starts_with("begin") || sql.starts_with("start transaction") || sql.starts_with("savepoint")
        })
        .unwrap_or_else(|| panic!("no transaction: {statements:#?}"));
    let reads_contacts = |sql: &str| sql.contains("\"contacts\"") || sql.contains("`contacts`");
    let mut next = begin + 1;
    for _ in 0..locks {
        let (driver, sql) = &statements[next];
        if *driver == Driver::Sqlite {
            assert!(sql.starts_with("update") && reads_contacts(sql), "{sql}");
            next += 1;
            let (_, sql) = &statements[next];
            assert!(sql.starts_with("select") && reads_contacts(sql), "{sql}");
        } else {
            assert!(sql.starts_with("select") && reads_contacts(sql), "{sql}");
            assert!(sql.contains("for update"), "{sql}");
        }
        next += 1;
        while statements[next].1.starts_with("select") && !reads_contacts(&statements[next].1) {
            next += 1;
        }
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

    assert_locked_before_anything_else(&statements.lock().unwrap(), 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_merge_locks_both_contacts_before_it_reads_or_writes(_app: Application) -> laravel::Result<()> {
    let into = added(ada()).await?;
    let from = added(person("Ada", "King")).await?;
    let statements = recording();

    merge(from.seen(), into.seen()).await?;

    assert_locked_before_anything_else(&statements.lock().unwrap(), 2);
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
/// without SQLite's two writes for its locks: begin, two locks with five lists and a count of people each, the contact,
/// its three lists deleted and written anew, its places read and locked, the trail moved on and added to, the other
/// contact deleted, the contact read back with its lists and count, commit.
const MERGE_STATEMENTS: usize = 34;

#[laravel::test(app = common::create_app)]
async fn a_merge_takes_a_fixed_number_of_statements(_app: Application) -> laravel::Result<()> {
    let into = added(ada()).await?;
    let from = added(ada()).await?;
    let statements = recording();

    merge(from.seen(), into.seen()).await?;

    let statements = statements.lock().unwrap();
    let sqlite = usize::from(statements[0].0 == Driver::Sqlite) * 2;
    assert_eq!(statements.len(), MERGE_STATEMENTS + sqlite, "{statements:#?}");
    Ok(())
}
