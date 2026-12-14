use laravel::model::{BelongsTo, Relation, create, model};
use laravel::testing::prelude::*;
use laravel_rust_contacts::{Contact, ContactId, ContactKind, WrittenContact, search};

use crate::common::{self, added, email, organization, person, phone};

async fn found(text: &str) -> laravel::Result<Vec<String>> {
    let page = search(text).paginate(50).await?;
    Ok(page
        .into_items()
        .into_iter()
        .map(|contact: Contact| contact.display_name.into_string())
        .collect())
}

async fn address_book() -> laravel::Result<()> {
    added(WrittenContact {
        emails: vec![email("j.mueller@example.com")],
        phones: vec![phone("040 123456")],
        ..person("Jürgen", "Müller")
    })
    .await?;
    added(WrittenContact {
        phones: vec![phone("+44 20 7946 0958")],
        ..person("Ada", "Lovelace")
    })
    .await?;
    added(person("Grete", "Straße")).await?;
    added(organization("Müller & Söhne GmbH")).await?;
    added(person("Анна", "Иванова")).await?;
    added(person("100%", "Sure_Thing")).await?;
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn case_and_accents_dont_count(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    assert_eq!(found("muller").await?, ["Jürgen Müller", "Müller & Söhne GmbH"]);
    assert_eq!(found("MÜLLER").await?, ["Jürgen Müller", "Müller & Söhne GmbH"]);
    assert_eq!(found("strasse").await?, ["Grete Straße"]);
    assert_eq!(found("STRAẞE").await?, ["Grete Straße"]);
    assert_eq!(found("иван").await?, ["Анна Иванова"]);
    assert_eq!(found("mueller").await?, ["Jürgen Müller", "Müller & Söhne GmbH"]);
    assert_eq!(found("juergen MUELLER").await?, ["Jürgen Müller"]);
    assert_eq!(found("soehne").await?, ["Müller & Söhne GmbH"]);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn every_word_has_to_be_found(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    assert_eq!(found("müller jürgen").await?, ["Jürgen Müller"]);
    assert_eq!(found("müller söhne").await?, ["Müller & Söhne GmbH"]);
    assert_eq!(found("müller lovelace").await?, Vec::<String>::new());
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn email_addresses_are_searched(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    assert_eq!(found("j.mueller@").await?, ["Jürgen Müller"]);
    assert_eq!(found("EXAMPLE.com").await?, ["Jürgen Müller"]);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_number_is_found_however_it_is_written(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    for written in [
        "040",
        "040-123456",
        "+4940123",
        "004940",
        "123456",
        "4940",
        "+44 20",
        "7946",
    ] {
        let expected: &[&str] = match written {
            "+44 20" | "7946" => &["Ada Lovelace"],
            _ => &["Jürgen Müller"],
        };
        assert_eq!(found(written).await?, expected, "{written}");
    }
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn pattern_characters_are_searched_as_text(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    assert_eq!(found("100%").await?, ["100% Sure_Thing"]);
    assert_eq!(found("sure_thing").await?, ["100% Sure_Thing"]);
    assert_eq!(found("%").await?.len(), 6);
    assert_eq!(found("_").await?.len(), 6);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_empty_search_finds_everyone_in_name_order(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    assert_eq!(
        found("  ").await?,
        [
            "Ada Lovelace",
            "Jürgen Müller",
            "Müller & Söhne GmbH",
            "Grete Straße",
            "100% Sure_Thing",
            "Анна Иванова",
        ]
    );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_search_keeps_to_one_kind(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    let organizations = search("müller").kind(ContactKind::Organization).paginate(50).await?;

    assert_eq!(organizations.items().len(), 1);
    assert_eq!(organizations.items()[0].display_name, "Müller & Söhne GmbH");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn pages_follow_each_other_without_gaps_among_equal_names(_app: Application) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for _ in 0..5 {
        ids.push(added(person("Sam", "Smith")).await?.id);
    }

    let first = search("smith").page(1).paginate(2).await?;
    let second = search("smith").page(2).paginate(2).await?;
    let third = search("smith").page(3).paginate(2).await?;

    let paged: Vec<_> = [first.items(), second.items(), third.items()]
        .into_iter()
        .flatten()
        .map(|contact| contact.id)
        .collect();
    assert_eq!(paged, ids);
    assert_eq!(first.total(), 5);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn only_the_first_ten_words_count(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    assert_eq!(found("jurgen muller j u r g e n m l zzzz").await?, ["Jürgen Müller"]);
    assert_eq!(found("jurgen muller j u r g e n zzzz l").await?, Vec::<String>::new());
    let many: Vec<_> = (0..40_000).map(|index| format!("w{index}")).collect();
    assert_eq!(
        found(&format!("muller {}", many.join(" "))).await?,
        Vec::<String>::new()
    );
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_long_word_is_searched_by_its_first_hundred_characters(_app: Application) -> laravel::Result<()> {
    added(person("Ada", &"a".repeat(110))).await?;

    assert_eq!(found(&"a".repeat(200)).await?.len(), 1);
    assert_eq!(found(&format!("{}b", "a".repeat(100))).await?.len(), 1);
    assert_eq!(found(&format!("{}b", "a".repeat(99))).await?.len(), 0);
    Ok(())
}

/// The texts the search folds and escapes, and a word nobody has.
const SEARCHED: [&str; 14] = [
    "muller",
    "MÜLLER",
    "mueller",
    "STRAẞE",
    "иван",
    "juergen MUELLER",
    "j.mueller@",
    "040-123456",
    "+44 20",
    "100%",
    "sure_thing",
    "%",
    "_",
    "müller lovelace",
];

fn names(contacts: Vec<Contact>) -> Vec<String> {
    let mut names: Vec<String> = contacts
        .into_iter()
        .map(|contact| contact.display_name.into_string())
        .collect();
    names.sort();
    names
}

#[laravel::test(app = common::create_app)]
async fn a_search_as_a_condition_finds_what_the_search_finds(_app: Application) -> laravel::Result<()> {
    address_book().await?;

    for text in SEARCHED.into_iter().chain(["  "]) {
        let mut expected = found(text).await?;
        expected.sort();
        let condition = search(text).condition().await?;

        assert_eq!(
            names(Contact::query().filter(condition).get().await?),
            expected,
            "{text}"
        );
    }
    let narrowed = search("müller").kind(ContactKind::Person).condition().await?;
    assert_eq!(names(Contact::query().filter(narrowed).get().await?), ["Jürgen Müller"]);
    Ok(())
}

/// An application's own rows that point at a contact, as the table `customers` of the tests.
#[model]
struct Customer {
    id: i64,
    contact_id: ContactId,
    #[belongs_to]
    contact: BelongsTo<Contact>,
}

#[laravel::test(app = common::create_app)]
async fn an_applications_rows_are_found_by_their_contacts(_app: Application) -> laravel::Result<()> {
    address_book().await?;
    for contact in Contact::query().get().await? {
        create!(Customer { contact_id: contact.id }).await?;
    }

    for text in SEARCHED {
        let mut expected = found(text).await?;
        expected.sort();
        let customers = Customer::query()
            .with(Customer::contact)
            .filter(Customer::contact.exists_where(search(text).condition().await?))
            .get()
            .await?;
        let mut by_contact: Vec<String> = customers
            .into_iter()
            .map(|customer| customer.contact.display_name.to_string())
            .collect();
        by_contact.sort();

        assert_eq!(by_contact, expected, "{text}");
    }
    Ok(())
}
