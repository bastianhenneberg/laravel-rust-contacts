//! A small application with the address book, and contacts as the tests write them.

use std::sync::{Arc, Mutex};

use laravel::db::{self, Driver};
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use laravel_rust_contacts::{
    AddressKind, Contact, ContactKind, ContactsServiceProvider, EmailKind, PhoneKind, WrittenAddress, WrittenContact,
    WrittenEmail, WrittenPhone, create,
};

laravel::db::migrations!(fn migrations = "tests/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_migrations(migrations())
        .with_providers(|providers| {
            providers.add(ContactsServiceProvider::new());
        })
        .refresh_database()
}

pub fn create_app() -> Application {
    configure().create()
}

/// A person with a given and a family name, and nothing else.
pub fn person(given: &str, family: &str) -> WrittenContact {
    WrittenContact {
        given_name: Some(given.to_owned()),
        family_name: Some(family.to_owned()),
        ..WrittenContact::new(ContactKind::Person)
    }
}

/// An organization of that name.
pub fn organization(name: &str) -> WrittenContact {
    WrittenContact {
        name: Some(name.to_owned()),
        ..WrittenContact::new(ContactKind::Organization)
    }
}

pub fn email(address: &str) -> WrittenEmail {
    WrittenEmail {
        address: address.to_owned(),
        kind: EmailKind::Work,
    }
}

pub fn phone(number: &str) -> WrittenPhone {
    WrittenPhone {
        number: number.to_owned(),
        kind: PhoneKind::Work,
    }
}

pub fn address(street: &str, locality: &str, country: &str) -> WrittenAddress {
    WrittenAddress {
        kind: AddressKind::Main,
        label: None,
        street: street.to_owned(),
        extended: None,
        postal_code: Some("20095".to_owned()),
        locality: locality.to_owned(),
        region: None,
        country: country.to_owned(),
    }
}

/// Ada Lovelace with two addresses, two numbers and an address in Hamburg.
pub fn ada() -> WrittenContact {
    WrittenContact {
        emails: vec![email("ada@example.com"), email("Ada.Lovelace@Example.org")],
        phones: vec![phone("040 123456"), phone("+44 20 7946 0958")],
        addresses: vec![address("Jungfernstieg 1", "Hamburg", "de")],
        note: Some("Met at the conference.".to_owned()),
        ..person("Ada", "Lovelace")
    }
}

/// Adds the contact, which must pass its checks.
pub async fn added(written: WrittenContact) -> laravel::Result<Contact> {
    Ok(create(written).await?.contact)
}

/// How many rows the table has.
pub async fn count(table: &str) -> laravel::Result<u64> {
    db::table(table).count().await
}

/// The statements run from now on, with the driver they ran on, in lowercase.
pub fn recording() -> Arc<Mutex<Vec<(Driver, String)>>> {
    let statements = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&statements);
    db::listen(move |query| {
        if let Ok(mut seen) = seen.lock() {
            seen.push((query.driver, query.sql.to_lowercase()));
        }
    });
    statements
}

/// The validation errors of a refused change, by field.
pub fn field_errors(error: &laravel::Error) -> Vec<(String, Vec<String>)> {
    let Some(invalid) = error.downcast_ref::<InvalidInput>() else {
        panic!("not a validation error: {error:?}");
    };
    assert_eq!(error.status(), StatusCode::UNPROCESSABLE_ENTITY);
    invalid
        .errors()
        .iter()
        .map(|(field, messages)| (field.clone(), messages.clone()))
        .collect()
}
