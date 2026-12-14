//! A small application with the address book under `/crm`, accounts that may do some of it, and contacts as the tests
//! write them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use laravel::auth::{Authenticatable, RememberToken};
use laravel::db::{self, Driver, col};
use laravel::event::Event;
use laravel::foundation::ApplicationBuilder;
use laravel::hash::PasswordHash;
use laravel::model::{self, create, model};
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use laravel_rust_contacts::{
    AddressKind, Contact, ContactAbility, ContactId, ContactKind, ContactLink, ContactsMessage,
    ContactsServiceProvider, ContactsUser, DeletingContact, DeletionRefused, EmailKind, MergeRefused, MergingContacts,
    PhoneKind, WrittenAddress, WrittenContact, WrittenEmail, WrittenPhone,
};

laravel::db::migrations!(fn migrations = "tests/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>().discover(env!("CARGO_CRATE_NAME"));
        })
        .with_providers(|providers| {
            providers.add(ContactsServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/login", login);
                route.prefix("/crm").group(laravel_rust_contacts::routes::<User>);
            });
        })
        .with_envs([("SESSION_DRIVER", "memory")])
        .refresh_database()
}

#[laravel::auth::page(login)]
async fn login() -> &'static str {
    "Log in"
}

pub fn create_app() -> Application {
    configure().create()
}

/// The application keeping every contact and every two contacts apart, as one whose customers they are.
pub fn refusing() -> Application {
    configure()
        .with_events(|events, _| {
            events.listen(async |_: Event<DeletingContact>| -> laravel::Result<()> {
                Err(DeletionRefused::because("The contact is a customer.").into())
            });
            events.listen(async |_: Event<MergingContacts>| -> laravel::Result<()> {
                Err(MergeRefused::because("Both contacts are customers.").into())
            });
        })
        .create()
}

/// An account of the application, which may do in the address book what its `abilities` name, such as `View,Update`.
#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    #[auth(username)]
    pub name: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub abilities: String,
}

impl User {
    /// An account that may do `abilities`.
    pub async fn may_do(abilities: &[ContactAbility]) -> laravel::Result<Self> {
        let abilities: Vec<String> = abilities.iter().map(|ability| format!("{ability:?}")).collect();
        create!(User {
            name: "Grace",
            password: "secret",
            abilities: abilities.join(",")
        })
        .await
    }

    /// An account that may do everything.
    pub async fn admin() -> laravel::Result<Self> {
        use ContactAbility::{Create, Delete, Merge, Update, View};
        Self::may_do(&[View, Create, Update, Delete, Merge]).await
    }
}

impl ContactsUser for User {
    fn may(&self, ability: ContactAbility) -> impl Future<Output = laravel::Result<bool>> + Send {
        let granted = self
            .abilities
            .split(',')
            .any(|granted| granted == format!("{ability:?}"));
        std::future::ready(Ok(granted))
    }

    /// A customer's link for each contact that is one.
    async fn links(&self, contacts: &[ContactId]) -> laravel::Result<HashMap<ContactId, Vec<ContactLink>>> {
        let customers: Vec<(i64, ContactId)> = db::table("customers")
            .select(["id", "contact_id"])
            .filter(col("contact_id").is_in(contacts))
            .get()
            .await?;
        Ok(customers
            .into_iter()
            .map(|(id, contact)| {
                let link = ContactLink::new(format!("Customer {id}"), format!("/customers/{id}"));
                (contact, vec![link])
            })
            .collect())
    }

    fn translate(&self, message: ContactsMessage) -> String {
        format!("[{}] {}", message.name, message.english)
    }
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
    Ok(laravel_rust_contacts::create(written).await?.contact)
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
