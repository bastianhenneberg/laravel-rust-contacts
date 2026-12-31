use laravel::db::{self, col, values};
use laravel::event::{self, Event};
use laravel::testing::prelude::*;
use laravel_rust_contacts::{
    AddressKind, CONTACT_CHANGED, ContactCreated, ContactDeleted, ContactId, ContactKind, ContactUpdated,
    ContactsServiceProvider, CountryCode, DeletingContact, DeletionRefused, EMAIL_ADDRESS_INVALID,
    EMAIL_ADDRESS_LISTED_TWICE, EmailKind, ORGANIZATION_NAME_REQUIRED, ORGANIZATION_WITHOUT_PERSON_NAMES,
    PERSON_NAME_REQUIRED, PERSON_WITHOUT_ORGANIZATION_NAME, PHONE_NUMBER_INVALID, PHONE_NUMBER_LISTED_TWICE, PhoneKind,
    PossibleDuplicate, Seen, Shared, Stale, WrittenContact, create, delete, find, update,
};

use crate::common::{self, ada, added, address, count, email, field_errors, organization, person, phone};

#[laravel::test(app = common::create_app)]
async fn a_person_is_stored_with_its_lists_in_the_order_written(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;

    assert_eq!(contact.kind, ContactKind::Person);
    assert_eq!(contact.given_name.as_deref(), Some("Ada"));
    assert_eq!(contact.family_name.as_deref(), Some("Lovelace"));
    assert_eq!(contact.name, None);
    assert_eq!(contact.display_name, "Ada Lovelace");
    assert_eq!(contact.note.as_deref(), Some("Met at the conference."));
    assert_eq!(contact.version, 1);
    assert_eq!(contact.uid.get_version_num(), 7);
    let emails: Vec<_> = contact.emails.iter().map(|email| email.address.as_str()).collect();
    assert_eq!(emails, ["ada@example.com", "Ada.Lovelace@example.org"]);
    let positions: Vec<_> = contact.emails.iter().map(|email| email.position).collect();
    assert_eq!(positions, [0, 1]);
    let phones: Vec<_> = contact.phones.iter().map(|phone| phone.number.e164()).collect();
    assert_eq!(phones, ["+4940123456", "+442079460958"]);
    assert_eq!(contact.addresses.len(), 1);
    assert_eq!(contact.addresses[0].country.as_str(), "DE");
    assert_eq!(contact.addresses[0].kind, AddressKind::Main);

    assert_eq!(find(contact.id).await?, Some(contact));
    assert_eq!(count("contacts").await?, 1);
    assert_eq!(count("contact_emails").await?, 2);
    assert_eq!(count("contact_phones").await?, 2);
    assert_eq!(count("contact_addresses").await?, 1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn an_organization_is_shown_by_its_name(_app: Application) -> laravel::Result<()> {
    let contact = added(organization("  Analytical Engines Ltd  ")).await?;

    assert_eq!(contact.kind, ContactKind::Organization);
    assert_eq!(contact.name.as_deref(), Some("Analytical Engines Ltd"));
    assert_eq!(contact.display_name, "Analytical Engines Ltd");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_person_without_a_name_is_shown_by_the_first_email_address(_app: Application) -> laravel::Result<()> {
    let contact = added(WrittenContact {
        given_name: Some("   ".to_owned()),
        emails: vec![email("info@Bücher.DE"), email("second@example.com")],
        ..WrittenContact::new(ContactKind::Person)
    })
    .await?;

    assert_eq!(contact.given_name, None);
    assert_eq!(contact.display_name, "info@bücher.de");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn values_that_dont_read_are_answered_under_their_fields(_app: Application) -> laravel::Result<()> {
    let error = create(WrittenContact {
        emails: vec![email("ada@example.com"), email("ada@"), email("ADA@Example.com")],
        phones: vec![phone("040 123456"), phone("12"), phone("+49 (0) 40 123-456")],
        addresses: vec![address("Jungfernstieg 1", "Hamburg", "Deutschland")],
        ..person("Ada", "Lovelace")
    })
    .await
    .unwrap_err();

    assert_eq!(
        field_errors(&error),
        [
            ("emails.1.address".to_owned(), vec![EMAIL_ADDRESS_INVALID.to_owned()]),
            (
                "emails.2.address".to_owned(),
                vec![EMAIL_ADDRESS_LISTED_TWICE.to_owned()]
            ),
            ("phones.1.number".to_owned(), vec![PHONE_NUMBER_INVALID.to_owned()]),
            ("phones.2.number".to_owned(), vec![PHONE_NUMBER_LISTED_TWICE.to_owned()]),
            (
                "addresses.0.country".to_owned(),
                vec![laravel_rust_contacts::COUNTRY_CODE_UNKNOWN.to_owned()]
            ),
        ]
    );
    assert_eq!(count("contacts").await?, 0);
    assert_eq!(count("contact_emails").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_kind_has_its_own_names(_app: Application) -> laravel::Result<()> {
    let cases = [
        (
            WrittenContact::new(ContactKind::Organization),
            ("name", ORGANIZATION_NAME_REQUIRED),
        ),
        (
            WrittenContact {
                given_name: Some("Ada".to_owned()),
                ..organization("Analytical Engines Ltd")
            },
            ("given_name", ORGANIZATION_WITHOUT_PERSON_NAMES),
        ),
        (
            WrittenContact {
                family_name: Some("Lovelace".to_owned()),
                ..organization("Analytical Engines Ltd")
            },
            ("given_name", ORGANIZATION_WITHOUT_PERSON_NAMES),
        ),
        (
            WrittenContact {
                name: Some("Analytical Engines Ltd".to_owned()),
                ..person("Ada", "Lovelace")
            },
            ("name", PERSON_WITHOUT_ORGANIZATION_NAME),
        ),
        (
            WrittenContact::new(ContactKind::Person),
            ("given_name", PERSON_NAME_REQUIRED),
        ),
    ];
    for (written, (field, message)) in cases {
        let error = create(written).await.unwrap_err();
        assert_eq!(field_errors(&error), [(field.to_owned(), vec![message.to_owned()])]);
    }
    assert_eq!(count("contacts").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_fields_keep_their_lengths(_app: Application) -> laravel::Result<()> {
    let error = create(person(&"a".repeat(121), "Lovelace")).await.unwrap_err();
    let errors = field_errors(&error);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].0, "given_name");

    let longest = added(person(&"ä".repeat(120), &"ß".repeat(120))).await?;
    assert_eq!(longest.display_name.chars().count(), 241);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn adding_tells_the_application(_app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let contact = added(ada()).await?;

    events.assert_dispatched_where::<ContactCreated>(|event| event.contact == contact);
    events.assert_dispatched_times::<ContactCreated>(1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn contacts_with_the_same_address_or_number_are_named_as_possible_duplicates(
    _app: Application,
) -> laravel::Result<()> {
    let grace = added(WrittenContact {
        emails: vec![email("ADA@example.com")],
        phones: vec![phone("+49 40 123-456")],
        ..person("Grace", "Hopper")
    })
    .await?;
    added(WrittenContact {
        emails: vec![email("charles@example.com")],
        ..person("Charles", "Babbage")
    })
    .await?;

    let created = create(ada()).await?;

    let found: Vec<_> = created
        .possible_duplicates
        .iter()
        .map(|duplicate: &PossibleDuplicate| (duplicate.id, duplicate.display_name.as_str(), duplicate.shares.clone()))
        .collect();
    assert_eq!(
        found,
        [
            (
                grace.id,
                "Grace Hopper",
                Shared::EmailAddress(grace.emails[0].address.clone())
            ),
            (
                grace.id,
                "Grace Hopper",
                Shared::PhoneNumber(grace.phones[0].number.clone())
            ),
        ]
    );
    let alone = create(WrittenContact {
        emails: vec![email("someone@example.net")],
        ..person("Some", "One")
    })
    .await?;
    assert_eq!(alone.possible_duplicates, []);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_makes_the_contact_what_was_written(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;

    let changed = update(
        contact.seen(),
        WrittenContact {
            emails: vec![email("Ada.Lovelace@example.org"), email("new@example.com")],
            phones: vec![],
            note: Some(String::new()),
            ..person("Augusta Ada", "King")
        },
    )
    .await?;

    assert_eq!(changed.id, contact.id);
    assert_eq!(changed.uid, contact.uid);
    assert_eq!(changed.version, 2);
    assert_eq!(changed.display_name, "Augusta Ada King");
    assert_eq!(changed.note, None);
    let emails: Vec<_> = changed.emails.iter().map(|email| email.address.as_str()).collect();
    assert_eq!(emails, ["Ada.Lovelace@example.org", "new@example.com"]);
    assert_eq!(changed.phones.len(), 0);
    assert_eq!(changed.addresses.len(), 0);
    assert_eq!(find(contact.id).await?, Some(changed));
    assert_eq!(count("contact_emails").await?, 2);
    assert_eq!(count("contact_phones").await?, 0);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_leaves_every_other_contact_as_it_was(_app: Application) -> laravel::Result<()> {
    let ada = added(ada()).await?;
    let grace = added(WrittenContact {
        emails: vec![email("grace@example.com")],
        phones: vec![phone("+1 650 253 0000")],
        addresses: vec![address("Main Street 1", "Arlington", "US")],
        ..person("Grace", "Hopper")
    })
    .await?;

    update(ada.seen(), person("Ada", "Lovelace")).await?;
    delete(Seen::new(ada.id, ada.version + 1)).await?;

    assert_eq!(find(grace.id).await?, Some(grace));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_made_on_an_old_version_is_refused_with_the_contact_as_it_is(
    _app: Application,
) -> laravel::Result<()> {
    let contact = added(ada()).await?;
    let current = update(contact.seen(), ada()).await?;

    let error = update(contact.seen(), person("Someone", "Else")).await.unwrap_err();

    assert_eq!(error.status(), StatusCode::CONFLICT);
    assert_eq!(error.to_string(), CONTACT_CHANGED);
    let stale = error.downcast_ref::<Stale>().unwrap();
    assert_eq!(*stale.current, current);
    assert_eq!(find(contact.id).await?, Some(current));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_contact_that_isnt_there_is_not_found_before_its_input_is_read(_app: Application) -> laravel::Result<()> {
    let nothing_written = WrittenContact::new(ContactKind::Organization);

    let error = update(Seen::new(ContactId::new(404), 1), nothing_written)
        .await
        .unwrap_err();

    assert_eq!(error.status(), StatusCode::NOT_FOUND);
    let error = delete(Seen::new(ContactId::new(404), 1)).await.unwrap_err();
    assert_eq!(error.status(), StatusCode::NOT_FOUND);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_that_doesnt_pass_changes_nothing(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;

    let error = update(
        contact.seen(),
        WrittenContact {
            emails: vec![email("not an address")],
            ..person("Ada", "King")
        },
    )
    .await
    .unwrap_err();

    assert_eq!(
        field_errors(&error),
        [("emails.0.address".to_owned(), vec![EMAIL_ADDRESS_INVALID.to_owned()])]
    );
    assert_eq!(find(contact.id).await?, Some(contact));
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_tells_the_application_what_it_was_and_is(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;
    let events = event::fake();

    let changed = update(contact.seen(), person("Ada", "King")).await?;

    events.assert_dispatched_where::<ContactUpdated>(|event| event.before == contact && event.after == changed);
    events.assert_dispatched_times::<ContactUpdated>(1);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn deleting_takes_the_contact_with_its_lists(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;
    let events = event::fake();

    delete(contact.seen()).await?;

    assert_eq!(find(contact.id).await?, None);
    for table in ["contacts", "contact_emails", "contact_phones", "contact_addresses"] {
        assert_eq!(count(table).await?, 0, "{table}");
    }
    events.assert_dispatched_where::<ContactDeleted>(|event| event.contact == contact);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn deleting_an_old_version_is_refused(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;
    let current = update(contact.seen(), ada()).await?;

    let error = delete(contact.seen()).await.unwrap_err();

    assert_eq!(error.status(), StatusCode::CONFLICT);
    assert_eq!(find(contact.id).await?, Some(current));
    Ok(())
}

/// An application whose customers point at contacts: it refuses to delete a contact that is a customer, before the
/// database would.
fn keeping_customers() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.listen(async |deleting: Event<DeletingContact>| -> laravel::Result<()> {
                let id = deleting.contact.id;
                if db::table("customers").filter(col("contact_id").eq(id)).exists().await? {
                    return Err(DeletionRefused::because("The contact is a customer.").into());
                }
                Ok(())
            });
        })
        .create()
}

#[laravel::test(app = keeping_customers)]
async fn the_application_refuses_a_deletion_before_anything_is_deleted(_app: Application) -> laravel::Result<()> {
    let customer = added(ada()).await?;
    let other = added(person("Grace", "Hopper")).await?;
    db::table("customers")
        .insert(values! { contact_id: customer.id })
        .await?;
    let events = event::fake().only::<ContactDeleted>();

    let error = delete(customer.seen()).await.unwrap_err();

    assert_eq!(error.status(), StatusCode::CONFLICT);
    assert_eq!(error.to_string(), "The contact is a customer.");
    assert!(error.downcast_ref::<DeletionRefused>().is_some());
    assert_eq!(find(customer.id).await?, Some(customer));
    assert_eq!(count("contact_emails").await?, 2);
    events.assert_nothing_dispatched();

    delete(other.seen()).await?;
    assert_eq!(find(other.id).await?, None);
    events.assert_dispatched_times::<ContactDeleted>(1);
    Ok(())
}

/// An application whose audit log fails to write the entry of a change or a deletion.
fn failing_audit() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.listen_at_dispatch(async |_: Event<ContactUpdated>| audit_log_full());
            events.listen_at_dispatch(async |_: Event<ContactDeleted>| audit_log_full());
        })
        .create()
}

fn audit_log_full() -> laravel::Result<()> {
    Err(laravel::Error::new(500, std::io::Error::other("the audit log is full")))
}

#[laravel::test(app = failing_audit)]
async fn a_listener_in_the_transaction_that_fails_undoes_the_change(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;

    let error = update(contact.seen(), person("Grace", "Hopper")).await.unwrap_err();

    assert_eq!(error.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(find(contact.id).await?, Some(contact));
    assert_eq!(count("contact_emails").await?, 2);
    assert_eq!(count("contact_phones").await?, 2);
    Ok(())
}

#[laravel::test(app = failing_audit)]
async fn a_listener_in_the_transaction_that_fails_undoes_the_deletion(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;

    let error = delete(contact.seen()).await.unwrap_err();

    assert_eq!(error.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(find(contact.id).await?, Some(contact));
    assert_eq!(count("contact_emails").await?, 2);
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn the_kinds_of_each_entry_are_kept(_app: Application) -> laravel::Result<()> {
    let mut written = ada();
    written.emails[1].kind = EmailKind::Home;
    written.phones[1].kind = PhoneKind::Mobile;
    written.addresses[0].kind = AddressKind::Billing;

    let contact = added(written).await?;

    assert_eq!(contact.emails[1].kind, EmailKind::Home);
    assert_eq!(contact.phones[1].kind, PhoneKind::Mobile);
    assert_eq!(contact.addresses[0].kind, AddressKind::Billing);
    Ok(())
}

/// An application in Austria.
fn in_austria() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(ContactsServiceProvider::new().default_country(CountryCode::parse("AT").unwrap()));
        })
        .refresh_database()
        .create()
}

#[laravel::test(app = in_austria)]
async fn a_number_without_country_code_belongs_to_the_country_the_application_chose(
    _app: Application,
) -> laravel::Result<()> {
    let contact = added(WrittenContact {
        phones: vec![phone("01 234567")],
        ..person("Ada", "Lovelace")
    })
    .await?;

    assert_eq!(contact.phones[0].number.e164(), "+431234567");
    Ok(())
}

#[laravel::test(app = common::create_app)]
async fn a_change_writes_the_entries_anew(_app: Application) -> laravel::Result<()> {
    let contact = added(ada()).await?;

    let changed = update(contact.seen(), ada()).await?;

    assert_eq!(changed.emails[0].address, contact.emails[0].address);
    assert_ne!(changed.emails[0].id, contact.emails[0].id);
    Ok(())
}
