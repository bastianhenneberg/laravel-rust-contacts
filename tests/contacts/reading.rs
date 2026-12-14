use laravel::testing::prelude::*;
use laravel_rust_contacts::{ContactId, EmailAddress, WrittenContact, find, find_many, with_email};

use crate::common::{self, ada, added, email, person};

#[laravel::test(app = common::create_app)]
async fn a_contact_that_isnt_there_is_nothing(_app: Application) -> laravel::Result<()> {
    assert_eq!(find(ContactId::new(404)).await?, None);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn many_contacts_are_read_by_their_keys(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let grace = added(person("Grace", "Hopper")).await?;
    added(person("Charles", "Babbage")).await?;

    let found = find_many(&[grace.id, ada.id, ContactId::new(404)]).await?;

    assert_eq!(found.len(), 2);
    assert_eq!(found.get(&ada.id), Some(&ada));
    assert_eq!(found.get(&grace.id), Some(&grace));
    assert_eq!(find_many(&[]).await?.len(), 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn more_keys_than_a_query_may_bind_are_read_in_pieces(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let mut ids: Vec<_> = (1_000_000..1_070_000).map(ContactId::new).collect();
    ids.push(ada.id);

    let found = find_many(&ids).await?;

    assert_eq!(found.len(), 1);
    assert_eq!(found.get(&ada.id), Some(&ada));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn contacts_are_found_by_an_email_address_in_any_case(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let ada_again = added(WrittenContact {
        emails: vec![email("ADA@EXAMPLE.COM")],
        ..person("Ada", "Byron")
    })
    .await?;
    added(WrittenContact {
        emails: vec![email("grace@example.com")],
        ..person("Grace", "Hopper")
    })
    .await?;

    let found = with_email(&EmailAddress::parse("Ada@Example.com").unwrap()).await?;

    let names: Vec<_> = found.iter().map(|contact| contact.id).collect();
    assert_eq!(names, [ada_again.id, ada.id]);
    assert_eq!(found[1], ada);
    assert_eq!(
        with_email(&EmailAddress::parse("nobody@example.com").unwrap()).await?,
        []
    );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn debug_output_shows_nothing_personal(_app: Application) -> laravel::Result<()> {
    let written = ada();
    let contact = added(written.clone()).await?;

    for shown in [format!("{written:?}"), format!("{contact:?}")] {
        for personal in [
            "Ada",
            "Lovelace",
            "Met at the conference",
            "ada@example.com",
            "4940123456",
            "Jungfernstieg",
            "Hamburg",
            "20095",
        ] {
            assert!(!shown.contains(personal), "{personal} in {shown}");
        }
    }
    Ok(())
}
