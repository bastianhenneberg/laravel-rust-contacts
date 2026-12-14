//! How many queries reading takes, and in which order writing runs them.

use laravel::db::Driver;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{WrittenContact, delete, find_many, search, update};

use crate::common::{self, ada, added, email, person, recording};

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
    assert_eq!(statements.lock().unwrap().len(), 4);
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
    assert_eq!(statements.len(), 5, "{statements:#?}");
    let listing = statements.iter().find(|(_, sql)| sql.contains("limit")).unwrap();
    assert!(listing.1.contains("order by"), "{}", listing.1);
    let order = &listing.1[listing.1.find("order by").unwrap()..];
    assert!(order.contains("sort_key") && order.contains("id"), "{order}");
    Ok(())
}

/// The statements of one change, from the transaction's beginning to its end, checked for the order the package
/// keeps: the first statement locks the contact's row, before anything is read or written. SQLite, which has no row
/// locks and ignores `for update`, takes the database's lock with a write that changes nothing.
fn assert_locked_before_anything_else(statements: &[(Driver, String)]) {
    let begin = statements
        .iter()
        .position(|(_, sql)| {
            sql.starts_with("begin") || sql.starts_with("start transaction") || sql.starts_with("savepoint")
        })
        .unwrap_or_else(|| panic!("no transaction: {statements:#?}"));
    let (driver, first) = &statements[begin + 1];
    let reads_contacts = |sql: &str| sql.contains("\"contacts\"") || sql.contains("`contacts`");
    if *driver == Driver::Sqlite {
        assert!(first.starts_with("update") && reads_contacts(first), "{first}");
        let (_, second) = &statements[begin + 2];
        assert!(second.starts_with("select") && reads_contacts(second), "{second}");
    } else {
        assert!(first.starts_with("select") && reads_contacts(first), "{first}");
        assert!(first.contains("for update"), "{first}");
    }
    let commit = statements
        .iter()
        .rposition(|(_, sql)| sql.starts_with("commit") || sql.starts_with("release savepoint"))
        .unwrap_or_else(|| panic!("no commit: {statements:#?}"));
    let writes = statements[begin + 2..commit]
        .iter()
        .filter(|(_, sql)| sql.starts_with("update") || sql.starts_with("delete") || sql.starts_with("insert"));
    assert!(writes.count() > 0, "{statements:#?}");
}

#[laravel::test(app = common::create_app)]
async fn a_change_locks_the_contact_before_it_reads_or_writes(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;
    let statements = recording();

    update(contact.id, contact.version, person("Ada", "King")).await?;

    assert_locked_before_anything_else(&statements.lock().unwrap());
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn deleting_locks_the_contact_before_it_reads_or_writes(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;
    let statements = recording();

    delete(contact.id, contact.version).await?;

    assert_locked_before_anything_else(&statements.lock().unwrap());
    Ok(())
}
