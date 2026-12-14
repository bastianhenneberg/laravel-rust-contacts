//! Merging two contacts into one: nothing is lost, the old key leads on, and the application moves along or says no.

use laravel::db::{self, col, values};
use laravel::event::{self, Event};
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    AddressKind, CONTACT_CHANGED, Contact, ContactId, ContactKind, ContactsMerged, MERGED_WITH_ANOTHER_KIND,
    MERGED_WITH_ITSELF, MergeRefused, MergingContacts, Seen, Stale, WrittenAffiliation, WrittenContact, affiliate,
    find, find_many, merge, resolve, update,
};

use crate::common::{self, ada, added, address, count, email, field_errors, organization, person, phone};

/// The contact as it is stored now.
async fn stored(id: ContactId) -> laravel::Result<Contact> {
    Ok(find(id).await?.unwrap())
}

#[laravel::test(app = common::create_app)]
async fn the_contact_that_stays_gets_what_it_lacks(_app: Application) -> laravel::Result<()> {
    let into = added(WrittenContact {
        family_name: None,
        emails: vec![email("ada@example.com")],
        phones: vec![phone("040 123456")],
        addresses: vec![address("Jungfernstieg 1", "Hamburg", "DE")],
        note: Some("Met at the conference.".to_owned()),
        ..person("Ada", "")
    })
    .await?;
    let mut billing = address("Rathausmarkt 1", "Hamburg", "DE");
    billing.kind = AddressKind::Billing;
    let from = added(WrittenContact {
        emails: vec![email("ADA@example.com"), email("countess@example.org")],
        phones: vec![phone("+49 40 123-456"), phone("+44 20 7946 0958")],
        addresses: vec![address("  jungfernstieg 1 ", "HAMBURG", "de"), billing],
        note: Some("Writes about engines.".to_owned()),
        ..person("Augusta", "Lovelace")
    })
    .await?;

    let merged = merge(from.seen(), into.seen()).await?;

    assert_eq!(merged.id, into.id);
    assert_eq!(merged.uid, into.uid);
    assert_eq!(merged.version, into.version + 1);
    assert_eq!(merged.given_name.as_deref(), Some("Ada"));
    assert_eq!(merged.family_name.as_deref(), Some("Lovelace"));
    assert_eq!(merged.display_name, "Ada Lovelace");
    assert_eq!(
        merged.note.as_deref(),
        Some("Met at the conference.\n\n---\n\nWrites about engines.")
    );
    let emails: Vec<_> = merged.emails.iter().map(|email| email.address.as_str()).collect();
    assert_eq!(emails, ["ada@example.com", "countess@example.org"]);
    let phones: Vec<_> = merged.phones.iter().map(|phone| phone.number.e164()).collect();
    assert_eq!(phones, ["+4940123456", "+442079460958"]);
    let streets: Vec<_> = merged.addresses.iter().map(|address| address.street.as_str()).collect();
    assert_eq!(streets, ["Jungfernstieg 1", "Rathausmarkt 1"]);
    let positions: Vec<_> = merged.emails.iter().map(|email| email.position).collect();
    assert_eq!(positions, [0, 1]);

    assert_eq!(stored(into.id).await?, merged);
    assert_eq!(count("contacts").await?, 1);
    assert_eq!(count("contact_emails").await?, 2);
    assert_eq!(count("contact_phones").await?, 2);
    assert_eq!(count("contact_addresses").await?, 2);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_same_note_is_kept_once_and_a_lone_note_is_kept(_app: Application) -> laravel::Result<()> {
    let noted = |note: Option<&str>, given: &str| WrittenContact {
        note: note.map(str::to_owned),
        ..person(given, "Lovelace")
    };
    let into = added(noted(Some("Met at the conference."), "Ada")).await?;
    let from = added(noted(Some("Met at the conference."), "Ada")).await?;
    let merged = merge(from.seen(), into.seen()).await?;
    assert_eq!(merged.note.as_deref(), Some("Met at the conference."));

    let into = added(noted(None, "Grace")).await?;
    let from = added(noted(Some("Invented the compiler."), "Grace")).await?;
    let merged = merge(from.seen(), into.seen()).await?;
    assert_eq!(merged.note.as_deref(), Some("Invented the compiler."));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_people_of_an_organization_move_after_those_that_stay(_app: Application) -> laravel::Result<()> {
    let into = added(organization("Analytical Engines Ltd")).await?;
    let from = added(organization("Analytical Engines")).await?;
    let ada = added(person("Ada", "Lovelace")).await?;
    let byron = added(person("Byron", "Lovelace")).await?;
    let charles = added(person("Charles", "Babbage")).await?;
    affiliate(charles.id, from.id, WrittenAffiliation::default()).await?;
    affiliate(ada.id, into.id, WrittenAffiliation::default()).await?;
    affiliate(
        ada.id,
        from.id,
        WrittenAffiliation {
            function: Some("Purchasing".to_owned()),
            ..WrittenAffiliation::default()
        },
    )
    .await?;
    affiliate(byron.id, from.id, WrittenAffiliation::default()).await?;

    let merged = merge(from.seen(), into.seen()).await?;

    let people: Vec<_> = merged.people.iter().map(|place| place.person_id).collect();
    assert_eq!(people, [ada.id, charles.id, byron.id]);
    assert_eq!(merged.people[0].function.as_deref(), Some("Purchasing"));
    assert_eq!(merged.name.as_deref(), Some("Analytical Engines Ltd"));
    assert_eq!(count("contact_affiliations").await?, 3);
    let ada_places = stored(ada.id).await?.organizations;
    assert_eq!(ada_places.len(), 1);
    assert_eq!(ada_places[0].organization_id, into.id);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_places_of_a_person_move_and_one_at_the_same_organization_stays(_app: Application) -> laravel::Result<()> {
    let into = added(person("Ada", "Lovelace")).await?;
    let from = added(person("Ada", "Lovelace")).await?;
    let byron = added(person("Byron", "Lovelace")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let looms = added(organization("Jacquard Looms")).await?;
    affiliate(byron.id, engines.id, WrittenAffiliation::default()).await?;
    affiliate(into.id, engines.id, WrittenAffiliation::default()).await?;
    affiliate(
        from.id,
        engines.id,
        WrittenAffiliation {
            function: Some("Purchasing".to_owned()),
            ..WrittenAffiliation::at(0)
        },
    )
    .await?;
    affiliate(from.id, looms.id, WrittenAffiliation::default()).await?;

    let merged = merge(from.seen(), into.seen()).await?;

    let organizations: Vec<_> = merged.organizations.iter().map(|place| place.organization_id).collect();
    assert_eq!(organizations, [engines.id, looms.id]);
    let engines_people: Vec<_> = stored(engines.id)
        .await?
        .people
        .iter()
        .map(|place| place.person_id)
        .collect();
    assert_eq!(engines_people, [byron.id, into.id]);
    assert_eq!(merged.organizations[0].function.as_deref(), Some("Purchasing"));
    assert_eq!(stored(looms.id).await?.people[0].person_id, into.id);
    assert_eq!(count("contact_affiliations").await?, 3);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn only_two_contacts_of_one_kind_are_merged(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;

    for (from, into, message) in [
        (ada.seen(), ada.seen(), MERGED_WITH_ITSELF),
        (engines.seen(), ada.seen(), MERGED_WITH_ANOTHER_KIND),
        (ada.seen(), engines.seen(), MERGED_WITH_ANOTHER_KIND),
    ] {
        let error = merge(from, into).await.unwrap_err();
        assert_eq!(field_errors(&error), [("from".to_owned(), vec![message.to_owned()])]);
    }
    assert_eq!(stored(ada.id).await?, ada);
    assert_eq!(stored(engines.id).await?, engines);
    assert_eq!(count("contact_merges").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_merge_on_an_old_version_of_either_changes_nothing(_app: Application) -> laravel::Result<()> {
    for from_changed in [true, false] {
        let into = added(ada()).await?;
        let from = added(person("Ada", "King")).await?;
        let changed = if from_changed { &from } else { &into };
        let current = update(changed.id, changed.version, person("Ada", "Byron")).await?;

        let error = merge(from.seen(), into.seen()).await.unwrap_err();

        assert_eq!(error.status(), StatusCode::CONFLICT);
        assert_eq!(error.to_string(), CONTACT_CHANGED);
        assert_eq!(*error.downcast_ref::<Stale>().unwrap().current, current);
        assert_eq!(stored(changed.id).await?, current);
        let unchanged = if from_changed { &into } else { &from };
        assert_eq!(stored(unchanged.id).await?, *unchanged);
    }
    assert_eq!(count("contacts").await?, 4);
    assert_eq!(count("contact_merges").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_that_isnt_there_isnt_merged(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let nobody = Seen::new(ContactId::new(404), 1);

    for (from, into) in [(nobody, ada.seen()), (ada.seen(), nobody)] {
        let error = merge(from, into).await.unwrap_err();
        assert_eq!(error.status(), StatusCode::NOT_FOUND);
    }
    assert_eq!(stored(ada.id).await?, ada);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_key_of_a_merged_contact_leads_to_the_one_that_stays(_app: Application) -> laravel::Result<()> {
    let first = added(person("Ada", "Lovelace")).await?;
    let second = added(person("Ada", "King")).await?;
    let third = added(person("Augusta Ada", "King")).await?;
    let grace = added(person("Grace", "Hopper")).await?;

    let second_now = merge(first.seen(), second.seen()).await?;
    assert_eq!(resolve(first.id).await?, Some(second.id));
    assert_eq!(find(first.id).await?, Some(second_now.clone()));

    let third_now = merge(second_now.seen(), third.seen()).await?;

    for old in [first.id, second.id, third.id] {
        assert_eq!(resolve(old).await?, Some(third.id));
        assert_eq!(find(old).await?, Some(third_now.clone()));
    }
    assert_eq!(resolve(grace.id).await?, Some(grace.id));
    assert_eq!(resolve(ContactId::new(404)).await?, None);
    assert_eq!(find(ContactId::new(404)).await?, None);
    let found = find_many(&[first.id, grace.id, ContactId::new(404), third.id]).await?;
    assert_eq!(found.len(), 3);
    assert_eq!(found[&first.id], third_now);
    assert_eq!(found[&third.id], third_now);
    assert_eq!(found[&grace.id].id, grace.id);
    let found = find_many(&[first.id]).await?;
    assert_eq!(
        found.keys().copied().collect::<std::collections::BTreeSet<_>>(),
        [first.id, third.id].into()
    );

    let trail: Vec<(ContactId, ContactId)> = db::table("contact_merges")
        .select(["from_id", "into_id"])
        .order_by("from_id")
        .get()
        .await?;
    assert_eq!(trail, [(first.id, third.id), (second.id, third.id)]);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_merge_tells_the_application_what_went_and_what_stays(_app: Application) -> laravel::Result<()> {
    let into = added(ada()).await?;
    let from = added(person("Ada", "King")).await?;
    let events = event::fake();

    let merged = merge(from.seen(), into.seen()).await?;

    events.assert_dispatched_where::<MergingContacts>(|event| event.from == from && event.into == into);
    events.assert_dispatched_where::<ContactsMerged>(|event| event.from == from && event.into == merged);
    events.assert_dispatched_times::<ContactsMerged>(1);
    Ok(())
}

/// An application whose customers point at contacts: a merge moves a customer to the contact that stays, and is
/// refused when both are customers.
fn keeping_customers() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.listen(async |merging: Event<MergingContacts>| -> laravel::Result<()> {
                let customers = |id: ContactId| db::table("customers").filter(col("contact_id").eq(id));
                if customers(merging.from.id).exists().await? && customers(merging.into.id).exists().await? {
                    return Err(MergeRefused::because("Both contacts are customers.").into());
                }
                customers(merging.from.id)
                    .update(values! { contact_id: merging.into.id })
                    .await?;
                Ok(())
            });
        })
        .create()
}

#[laravel::test(app = keeping_customers)]
async fn the_application_points_its_rows_at_the_contact_that_stays(_app: Application) -> laravel::Result<()> {
    let into = added(ada()).await?;
    let from = added(person("Ada", "King")).await?;
    db::table("customers").insert(values! { contact_id: from.id }).await?;

    merge(from.seen(), into.seen()).await?;

    let customers: Vec<ContactId> = db::table("customers").pluck("contact_id").await?;
    assert_eq!(customers, [into.id]);
    Ok(())
}

#[laravel::test(app = keeping_customers)]
async fn the_application_refuses_a_merge_before_anything_is_written(_app: Application) -> laravel::Result<()> {
    let into = added(ada()).await?;
    let from = added(WrittenContact {
        emails: vec![email("countess@example.org")],
        ..person("Ada", "King")
    })
    .await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    affiliate(from.id, engines.id, WrittenAffiliation::default()).await?;
    db::table("customers")
        .insert(vec![values! { contact_id: from.id }, values! { contact_id: into.id }])
        .await?;
    let from = stored(from.id).await?;
    let events = event::fake().only::<ContactsMerged>();

    let error = merge(from.seen(), into.seen()).await.unwrap_err();

    assert_eq!(error.status(), StatusCode::CONFLICT);
    assert_eq!(error.to_string(), "Both contacts are customers.");
    assert!(error.downcast_ref::<MergeRefused>().is_some());
    assert_eq!(stored(into.id).await?, into);
    assert_eq!(stored(from.id).await?, from);
    assert_eq!(count("contact_emails").await?, 3);
    assert_eq!(count("contact_affiliations").await?, 1);
    assert_eq!(count("contact_merges").await?, 0);
    events.assert_nothing_dispatched();
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_place_that_stays_keeps_its_own_function(_app: Application) -> laravel::Result<()> {
    let into = added(person("Ada", "Lovelace")).await?;
    let from = added(person("Ada", "King")).await?;
    let engines = added(organization("Analytical Engines Ltd")).await?;
    let in_role = |function: &str| WrittenAffiliation {
        function: Some(function.to_owned()),
        ..WrittenAffiliation::default()
    };
    affiliate(into.id, engines.id, in_role("Purchasing")).await?;
    affiliate(from.id, engines.id, in_role("Accounting")).await?;

    let merged = merge(from.seen(), into.seen()).await?;

    assert_eq!(merged.organizations.len(), 1);
    assert_eq!(merged.organizations[0].function.as_deref(), Some("Purchasing"));
    Ok(())
}

/// An application that merges the two organizations while the people are merged, after the people's places were read:
/// what a merge of the organizations does at the same time, in one transaction, so every database sees it.
fn merging_organizations_meanwhile() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.listen(async |merging: Event<MergingContacts>| -> laravel::Result<()> {
                if merging.from.kind != ContactKind::Person {
                    return Ok(());
                }
                let organizations: Vec<ContactId> = db::table("contacts")
                    .filter(col("kind").eq("org"))
                    .order_by("id")
                    .pluck("id")
                    .await?;
                let (Some(from), Some(into)) = (find(organizations[0]).await?, find(organizations[1]).await?) else {
                    return Ok(());
                };
                merge(from.seen(), into.seen()).await?;
                Ok(())
            });
        })
        .create()
}

#[laravel::test(app = merging_organizations_meanwhile)]
async fn people_and_their_organizations_merged_at_once_end_at_one_place(_app: Application) -> laravel::Result<()> {
    let from_organization = added(organization("Analytical Engines")).await?;
    let into_organization = added(organization("Analytical Engines Ltd")).await?;
    let from = added(person("Ada", "King")).await?;
    let into = added(person("Ada", "Lovelace")).await?;
    affiliate(from.id, from_organization.id, WrittenAffiliation::default()).await?;
    affiliate(into.id, into_organization.id, WrittenAffiliation::default()).await?;

    let merged = merge(from.seen(), into.seen()).await?;

    let places: Vec<_> = merged.organizations.iter().map(|place| place.organization_id).collect();
    assert_eq!(places, [into_organization.id]);
    assert_eq!(count("contact_affiliations").await?, 1);
    Ok(())
}
