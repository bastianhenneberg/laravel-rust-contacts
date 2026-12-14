//! People at organizations: with a function, in an order, and only a person at an organization.

use laravel::event;
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    AFFILIATED_ORGANIZATION_REQUIRED, AFFILIATED_PERSON_REQUIRED, AffiliationChanged, Contact, ContactId,
    KIND_KEPT_WHILE_AFFILIATED, PEOPLE_LOADED, Seen, WrittenAffiliation, affiliate, delete, find, find_many, people_at,
    unaffiliate, update,
};

use crate::common::{self, added, count, field_errors, organization, person};

/// A place with the function `function`, at the end or where the person already is.
fn as_(function: &str) -> WrittenAffiliation {
    WrittenAffiliation {
        function: Some(function.to_owned()),
        ..WrittenAffiliation::default()
    }
}

/// The people of the organization, in their order.
async fn people_of(organization: ContactId) -> laravel::Result<Vec<ContactId>> {
    let organization = find(organization).await?.unwrap();
    Ok(organization.people.iter().map(|place| place.person_id).collect())
}

async fn people(names: &[&str]) -> laravel::Result<Vec<Contact>> {
    let mut people = Vec::new();
    for name in names {
        people.push(added(person(name, "Lovelace")).await?);
    }
    Ok(people)
}

#[laravel::test(app = common::create_app)]
async fn a_person_is_placed_at_an_organization_with_a_function(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let events = event::fake();

    let place = affiliate(ada.id, engines.id, as_("  Purchasing  ")).await?;

    assert_eq!(place.person_id, ada.id);
    assert_eq!(place.organization_id, engines.id);
    assert_eq!(place.function.as_deref(), Some("Purchasing"));
    assert_eq!(place.position, 0);
    let ada_now = find(ada.id).await?.unwrap();
    assert_eq!(ada_now.organizations.len(), 1);
    assert_eq!(ada_now.organizations[0], place);
    assert_eq!(ada_now.people.len(), 0);
    let engines_now = find(engines.id).await?.unwrap();
    assert_eq!(engines_now.people.len(), 1);
    assert_eq!(engines_now.people[0], place);
    assert_eq!((ada_now.version, engines_now.version), (ada.version, engines.version));
    events.assert_dispatched_where::<AffiliationChanged>(|event| {
        event.person == ada.id
            && event.organization == engines.id
            && event.before.is_none()
            && event.after.as_ref() == Some(&place)
    });
    assert_eq!(count("contact_affiliations").await?, 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_people_of_an_organization_keep_their_order(_app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let [ada, byron, charles, dora] =
        <[Contact; 4]>::try_from(people(&["Ada", "Byron", "Charles", "Dora"]).await?).unwrap();

    affiliate(ada.id, engines.id, WrittenAffiliation::default()).await?;
    affiliate(byron.id, engines.id, WrittenAffiliation::default()).await?;
    affiliate(charles.id, engines.id, WrittenAffiliation::at(0)).await?;
    assert_eq!(people_of(engines.id).await?, [charles.id, ada.id, byron.id]);

    affiliate(dora.id, engines.id, WrittenAffiliation::at(2)).await?;
    assert_eq!(people_of(engines.id).await?, [charles.id, ada.id, dora.id, byron.id]);

    affiliate(charles.id, engines.id, WrittenAffiliation::at(99)).await?;
    assert_eq!(people_of(engines.id).await?, [ada.id, dora.id, byron.id, charles.id]);

    affiliate(dora.id, engines.id, as_("Purchasing")).await?;
    unaffiliate(ada.id, engines.id).await?;
    assert_eq!(people_of(engines.id).await?, [dora.id, byron.id, charles.id]);

    affiliate(charles.id, engines.id, WrittenAffiliation::at(1)).await?;
    assert_eq!(people_of(engines.id).await?, [dora.id, charles.id, byron.id]);
    let places = find(engines.id).await?.unwrap().people;
    assert_eq!(places[0].function.as_deref(), Some("Purchasing"));
    assert_eq!(places[1].function, None);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_of_a_place_tells_what_it_was_and_is(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let before = affiliate(ada.id, engines.id, as_("Purchasing")).await?;
    let events = event::fake();

    let after = affiliate(ada.id, engines.id, WrittenAffiliation::default()).await?;

    assert_eq!(after.id, before.id);
    assert_eq!(after.function, None);
    events.assert_dispatched_where::<AffiliationChanged>(|event| {
        event.before.as_ref() == Some(&before) && event.after.as_ref() == Some(&after)
    });
    unaffiliate(ada.id, engines.id).await?;
    events.assert_dispatched_where::<AffiliationChanged>(|event| {
        event.before.as_ref() == Some(&after) && event.after.is_none()
    });
    assert_eq!(count("contact_affiliations").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn only_a_person_is_placed_and_only_at_an_organization(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let byron = added(person("Byron", "Lovelace")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let looms = added(organization("Jacquard Looms")).await?;

    let error = affiliate(engines.id, ada.id, WrittenAffiliation::default())
        .await
        .unwrap_err();
    assert_eq!(
        field_errors(&error),
        [
            ("person".to_owned(), vec![AFFILIATED_PERSON_REQUIRED.to_owned()]),
            (
                "organization".to_owned(),
                vec![AFFILIATED_ORGANIZATION_REQUIRED.to_owned()]
            ),
        ]
    );
    let error = affiliate(ada.id, byron.id, WrittenAffiliation::default())
        .await
        .unwrap_err();
    assert_eq!(
        field_errors(&error),
        [(
            "organization".to_owned(),
            vec![AFFILIATED_ORGANIZATION_REQUIRED.to_owned()]
        )]
    );
    let error = affiliate(looms.id, engines.id, WrittenAffiliation::default())
        .await
        .unwrap_err();
    assert_eq!(
        field_errors(&error),
        [("person".to_owned(), vec![AFFILIATED_PERSON_REQUIRED.to_owned()])]
    );
    let error = affiliate(ada.id, ada.id, WrittenAffiliation::default())
        .await
        .unwrap_err();
    assert_eq!(error.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let error = affiliate(ada.id, engines.id, as_(&"a".repeat(121))).await.unwrap_err();
    assert_eq!(field_errors(&error)[0].0, "function");

    assert_eq!(count("contact_affiliations").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_place_needs_both_contacts_and_a_removal_the_place(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let nobody = ContactId::new(404);

    for error in [
        affiliate(nobody, engines.id, WrittenAffiliation::default())
            .await
            .unwrap_err(),
        affiliate(ada.id, nobody, WrittenAffiliation::default())
            .await
            .unwrap_err(),
        unaffiliate(ada.id, engines.id).await.unwrap_err(),
        unaffiliate(nobody, engines.id).await.unwrap_err(),
    ] {
        assert_eq!(error.status(), StatusCode::NOT_FOUND);
    }
    assert_eq!(count("contact_affiliations").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_with_places_keeps_its_kind(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    affiliate(ada.id, engines.id, WrittenAffiliation::default()).await?;

    for (contact, written) in [
        (&ada, organization("Lovelace Ltd")),
        (&engines, person("Analytical", "Engines")),
    ] {
        let error = update(contact.seen(), written).await.unwrap_err();
        assert_eq!(
            field_errors(&error),
            [("kind".to_owned(), vec![KIND_KEPT_WHILE_AFFILIATED.to_owned()])]
        );
        assert_eq!(find(contact.id).await?.unwrap().kind, contact.kind);
    }

    update(ada.seen(), person("Ada", "King")).await?;
    unaffiliate(ada.id, engines.id).await?;
    let company = update(Seen::new(ada.id, ada.version + 1), organization("Lovelace Ltd")).await?;
    assert_eq!(company.display_name, "Lovelace Ltd");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn deleting_either_side_takes_its_places_along(_app: Application) -> laravel::Result<()> {
    let [ada, byron] = <[Contact; 2]>::try_from(people(&["Ada", "Byron"]).await?).unwrap();
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let looms = added(organization("Jacquard Looms")).await?;
    affiliate(ada.id, engines.id, WrittenAffiliation::default()).await?;
    affiliate(byron.id, engines.id, WrittenAffiliation::default()).await?;
    affiliate(ada.id, looms.id, WrittenAffiliation::default()).await?;

    delete(ada.seen()).await?;
    assert_eq!(people_of(engines.id).await?, [byron.id]);
    assert_eq!(people_of(looms.id).await?, []);

    delete(engines.seen()).await?;
    assert_eq!(find(byron.id).await?.unwrap().organizations.len(), 0);
    assert_eq!(count("contact_affiliations").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_person_moved_further_down_lands_at_the_place_asked_for(_app: Application) -> laravel::Result<()> {
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let [ada, byron, charles] = <[Contact; 3]>::try_from(people(&["Ada", "Byron", "Charles"]).await?).unwrap();
    for someone in [&ada, &byron, &charles] {
        affiliate(someone.id, engines.id, WrittenAffiliation::default()).await?;
    }

    affiliate(ada.id, engines.id, WrittenAffiliation::at(1)).await?;

    assert_eq!(people_of(engines.id).await?, [byron.id, ada.id, charles.id]);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_blank_function_is_no_function(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;

    let place = affiliate(ada.id, engines.id, as_("   ")).await?;

    assert_eq!(place.function, None);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn each_organization_comes_with_its_first_people_and_how_many_it_has(_app: Application) -> laravel::Result<()> {
    let mut organizations = Vec::new();
    for (name, family) in [
        ("Analytical Engines Ltd", "Lovelace"),
        ("Difference Engines Ltd", "Babbage"),
    ] {
        let organization = added(organization(name)).await?;
        let mut everyone = Vec::new();
        for index in 0..=PEOPLE_LOADED {
            let someone = added(person(&format!("Ada{index}"), family)).await?;
            affiliate(someone.id, organization.id, WrittenAffiliation::default()).await?;
            everyone.push(someone.id);
        }
        organizations.push((organization.id, everyone));
    }
    let keys: Vec<ContactId> = organizations.iter().map(|(organization, _)| *organization).collect();

    let read = find_many(&keys).await?;

    for (organization, everyone) in &organizations {
        let (first, last) = everyone.split_at(everyone.len() - 1);
        let people = &read[organization].people;
        assert_eq!(people.iter().map(|place| place.person_id).collect::<Vec<_>>(), first);
        assert_eq!(people.count(), PEOPLE_LOADED + 1);
        let last_page = people_at(*organization).page(2).paginate(PEOPLE_LOADED).await?;
        let on_it: Vec<ContactId> = last_page.items().iter().map(|place| place.person_id).collect();
        assert_eq!(on_it, last);
        assert_eq!(last_page.total(), PEOPLE_LOADED + 1);
    }
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_person_and_a_missing_key_have_no_people(_app: Application) -> laravel::Result<()> {
    let ada = added(person("Ada", "Lovelace")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    affiliate(ada.id, engines.id, WrittenAffiliation::default()).await?;

    for key in [ada.id, ContactId::new(999_999)] {
        let page = people_at(key).paginate(10).await?;
        assert_eq!(page.items(), []);
        assert_eq!(page.total(), 0);
    }
    Ok(())
}
