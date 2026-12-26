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
    AddressKind, Contact, ContactAbility, ContactId, ContactKind, ContactLink, ContactsServiceProvider, ContactsUser,
    DeletingContact, DeletionRefused, EmailKind, ExportSection, MergeRefused, MergingContacts, PhoneKind,
    WrittenAddress, WrittenContact, WrittenEmail, WrittenPhone,
};

laravel::db::migrations!(fn migrations = "tests/migrations");

pub fn configure() -> ApplicationBuilder {
    on_the_database().refresh_database()
}

/// The application of [`configure`] on the database as it is, without a transaction around each test: for two
/// changes at the same time, which only meet on a database of their own.
pub fn on_the_database() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>().discover(env!("CARGO_CRATE_NAME"));
        })
        .with_providers(|providers| {
            providers.add(ContactsServiceProvider::new());
            // Only the page types, as an application generates them: the routes' functions are the application's to
            // write, under the prefix it mounts the routes at.
            #[cfg(feature = "ui")]
            providers.add(
                laravel_rust_wayfinder::WayfinderServiceProvider::new()
                    .except([env!("CARGO_CRATE_NAME"), "laravel_rust_contacts"]),
            );
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/login", login);
                route.prefix("/crm").group(laravel_rust_contacts::routes::<User>);
            });
        })
        .with_middleware(|middleware, _| {
            #[cfg(feature = "ui")]
            middleware.web(|web| {
                web.append(laravel::inertia::middleware(Pages));
            });
            #[cfg(not(feature = "ui"))]
            let _ = middleware;
        })
        .with_envs([("SESSION_DRIVER", "memory")])
}

/// The page around the address book's pages, as small as Inertia lets it be.
#[cfg(feature = "ui")]
pub struct Pages;

#[cfg(feature = "ui")]
impl laravel::inertia::Middleware for Pages {
    fn root_view(&self, page: &laravel::inertia::RootPage<'_>) -> laravel::Result<laravel::view::Html> {
        Ok(laravel::view::Html::raw(format!(
            "<html><head>{}</head><body>{}</body></html>",
            page.head(),
            page.body()
        )))
    }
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
    refusing_events(configure()).create()
}

/// `builder` with listeners that refuse every deletion and every merge.
pub fn refusing_events(builder: ApplicationBuilder) -> ApplicationBuilder {
    builder.with_events(|events, _| {
        events.listen(async |_: Event<DeletingContact>| -> laravel::Result<()> {
            Err(DeletionRefused::because("The contact is a customer.").into())
        });
        events.listen(async |_: Event<MergingContacts>| -> laravel::Result<()> {
            Err(MergeRefused::because("Both contacts are customers.").into())
        });
    })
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
        use ContactAbility::{Block, Create, Delete, Export, Merge, Update, View};
        Self::may_do(&[View, Create, Update, Delete, Merge, Export, Block]).await
    }

    /// An account that may do everything, whose rights are read from the database each time they are asked, as an
    /// application with roles reads them.
    pub async fn careful_admin() -> laravel::Result<Self> {
        create!(User {
            name: CAREFUL,
            password: "secret",
            abilities: "View,Create,Update,Delete,Merge,Export,Block"
        })
        .await
    }
}

/// The name of the account of [`User::careful_admin`].
const CAREFUL: &str = "Careful";

impl ContactsUser for User {
    async fn may(&self, ability: ContactAbility) -> laravel::Result<bool> {
        let abilities = if self.name == CAREFUL {
            db::table("users")
                .filter(col("id").eq(self.id))
                .value::<String>("abilities")
                .await?
                .unwrap_or_default()
        } else {
            self.abilities.clone()
        };
        Ok(abilities.split(',').any(|granted| granted == format!("{ability:?}")))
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

    /// The customer's number and terms, for a contact that is one.
    async fn export_sections(&self, contact: ContactId) -> laravel::Result<Vec<ExportSection>> {
        let customer: Option<i64> = db::table("customers")
            .filter(col("contact_id").eq(contact))
            .value("id")
            .await?;
        Ok(customer
            .map(|id| ExportSection::new(format!("Customer {id}"), ["Payment within 14 days; by transfer"]))
            .into_iter()
            .collect())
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

/// Whether `sql` reads at which organizations people have a place: a merge and a deletion read that on a connection
/// outside their transaction, before their locks and once more after them, except on SQLite.
pub fn reads_their_organizations(sql: &str) -> bool {
    sql.starts_with("select \"organization_id\" from \"contact_affiliations\"")
        || sql.starts_with("select `organization_id` from `contact_affiliations`")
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

/// The application with the address book's tools for MCP clients, in an area every token reaches, so that the tools
/// alone keep out whoever may not do what they do.
#[cfg(feature = "mcp")]
pub mod mcp {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use laravel::event::Event;
    use laravel::foundation::ApplicationBuilder;
    use laravel::model::create;
    use laravel::testing::TestResponse;
    use laravel::testing::prelude::*;
    use laravel_rust_api_tokens::{Abilities, Ability, ApiTokensServiceProvider, HasApiTokens, USER, text};
    use laravel_rust_contacts::mcp::ContactsHolder;
    use laravel_rust_contacts::{ContactCreated, ContactDeleted, DeletionRefused};
    use laravel_rust_mcp_access::{
        Access, Agent, Caller, McpAccessServiceProvider, McpArea, McpEntrance, McpHolder, NewToken, Notice, Reach,
        Tool, issue,
    };
    use serde_json::Value;

    use super::{User, configure};

    pub const FORBIDDEN: &str = "[mcp-access.forbidden] You may not do that.";
    pub const NOT_FOUND: &str = "[mcp-access.not_found] Not found.";

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Contacts;

    impl McpArea for Contacts {
        const ALL: &'static [Self] = &[Contacts];

        fn ability(self) -> Ability {
            const CONTACTS: Ability = Ability::new("contacts", text!("Contacts")).preselected();
            CONTACTS
        }
    }

    impl HasApiTokens for User {
        type Key = i64;

        async fn find_token_holder(kind: &str, id: i64) -> laravel::Result<Option<Self>> {
            if kind != USER {
                return Ok(None);
            }
            User::query().find(id).await
        }

        fn token_holder_id(&self) -> i64 {
            self.id
        }

        fn may_use_tokens(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(true))
        }

        fn may_grant(&self, _: &Ability) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(true))
        }
    }

    impl McpHolder for User {
        type Area = Contacts;

        fn holder_name(&self) -> String {
            self.name.clone()
        }

        fn may_use_mcp(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(true))
        }

        fn may_reach(&self, _: Contacts, _: Reach<'_>) -> impl Future<Output = laravel::Result<bool>> + Send {
            std::future::ready(Ok(true))
        }

        fn translate(&self, notice: Notice) -> String {
            format!("[{}] {}", notice.key(), notice.english())
        }
    }

    /// Robot stands for a holder who is no person, such as a service account.
    impl ContactsHolder for User {
        type User = User;

        fn contacts_user(&self) -> Option<&User> {
            (self.name != "Robot").then_some(self)
        }
    }

    impl User {
        /// A holder who is no person, though its account may do everything.
        pub async fn robot() -> laravel::Result<Self> {
            create!(User {
                name: "Robot",
                password: "secret",
                abilities: "View,Create,Update,Delete,Merge,Export,Block"
            })
            .await
        }
    }

    /// Agents of a server the application trusts, at `/agents/mcp`: the `x-agent` header names the id of the account
    /// they act for, `;read` after it a client that only reads.
    struct Agents;

    impl McpEntrance for Agents {
        type Holder = User;

        const NAME: &'static str = "agents";

        fn tools() -> Vec<Arc<dyn Tool<User>>> {
            laravel_rust_contacts::mcp::tools::<User>(Contacts)
        }

        async fn caller(request: &Request) -> laravel::Result<Option<Caller<User>>> {
            let header = request.header("x-agent").unwrap_or_default();
            let (id, access) = match header.split_once(';') {
                Some((id, "read")) => (id, Access::Read),
                _ => (header, Access::ReadWrite),
            };
            let Ok(id) = id.parse::<i64>() else {
                return Ok(None);
            };
            let user = User::query().find(id).await?;
            Ok(user.map(|user| Caller::new(user, Agent::new("assistant"), access)))
        }
    }

    fn with_mcp(builder: ApplicationBuilder) -> Application {
        builder
            .with_providers(|providers| {
                providers.add(
                    ApiTokensServiceProvider::new::<User>()
                        .prefix("con")
                        .abilities(Abilities::new(laravel_rust_mcp_access::abilities::<Contacts>())),
                );
                providers.add(
                    McpAccessServiceProvider::new(laravel_rust_contacts::mcp::tools::<User>(Contacts))
                        .entrance::<Agents>(),
                );
            })
            .with_routing(|routing, _| {
                routing
                    .api(|route| {
                        laravel_rust_mcp_access::routes::<User>(route);
                        laravel_rust_mcp_access::entrance_routes::<Agents>(route, "/agents/mcp");
                    })
                    .api_prefix("");
            })
            .create()
    }

    pub fn create_mcp() -> Application {
        with_mcp(configure())
    }

    /// The application with its tools on the database as it is; see [`on_the_database`](super::on_the_database).
    pub fn mcp_on_the_database() -> Application {
        with_mcp(super::on_the_database())
    }

    /// [`mcp_on_the_database`] with a pool of one connection, which a change's transaction holds.
    pub fn mcp_with_one_connection() -> Application {
        with_mcp(super::on_the_database().with_envs([("DB_MAX_CONNECTIONS", "1")]))
    }

    /// [`mcp_on_the_database`] with a pool of two connections, which two changes at the same time each hold.
    pub fn mcp_with_two_connections() -> Application {
        with_mcp(super::on_the_database().with_envs([("DB_MAX_CONNECTIONS", "2")]))
    }

    /// The connection [`mcp_with_two_connections_waiting_briefly`] sets its database up on, with the pool's usual wait.
    pub const PATIENT: &str = "patient";

    /// [`mcp_with_two_connections`] whose pool lets a query wait for a connection half a second only, less than the
    /// second a change waits for one outside its transaction. The wait counts the opening of a connection, too, which
    /// under load can take longer, so the same database is also the connection [`PATIENT`], which waits as long as
    /// usual.
    pub fn mcp_with_two_connections_waiting_briefly() -> Application {
        use laravel::config::database::Database;
        with_mcp(
            super::on_the_database()
                .with_envs([("DB_MAX_CONNECTIONS", "2")])
                .with_config(|config, _| {
                    let database = config.section_mut::<Database>();
                    let patient = database.connections.get(&database.default).cloned();
                    for connection in database.connections.values_mut() {
                        *connection = connection.clone().acquire_timeout(500.milliseconds());
                    }
                    if let Some(patient) = patient {
                        database.add_connection(PATIENT, patient);
                    }
                }),
        )
    }

    /// The application with its tools, in German. It starts in `tests`, without a `lang` of its own: the German is the
    /// package's.
    pub fn german_mcp() -> Application {
        with_mcp(
            configure()
                .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/tests"))
                .with_envs([("APP_LOCALE", "de")]),
        )
    }

    /// The application with its tools and a listener in the transaction that turns every new contact away with a
    /// reason, as `409`.
    pub fn pausing_creation_mcp() -> Application {
        with_mcp(configure().with_events(|events, _| {
            events.listen_at_dispatch(async |_: Event<ContactCreated>| -> laravel::Result<()> {
                Err(laravel::abort_with(409, "New contacts are paused."))
            });
        }))
    }

    /// The application with its tools, keeping every contact and every two contacts apart.
    pub fn refusing_mcp() -> Application {
        with_mcp(super::refusing_events(configure()))
    }

    /// How often a listener heard a deletion after its transaction committed, in the application of
    /// [`refusing_once_deleted_mcp`].
    pub static DELETIONS_HEARD: AtomicUsize = AtomicUsize::new(0);

    /// The application with its tools, a listener in the transaction that refuses every deletion once its contact is
    /// gone, after the package told of it, and one that counts the deletions it hears after the commit.
    pub fn refusing_once_deleted_mcp() -> Application {
        with_mcp(configure().with_events(|events, _| {
            events.listen_at_dispatch(async |_: Event<ContactDeleted>| -> laravel::Result<()> {
                Err(DeletionRefused::because("The contact is a customer.").into())
            });
            events.listen(async |_: Event<ContactDeleted>| -> laravel::Result<()> {
                DELETIONS_HEARD.fetch_add(1, Ordering::SeqCst);
                Ok(())
            });
        }))
    }

    /// A token of `user` that reads and writes.
    pub async fn token(user: &User) -> laravel::Result<String> {
        issued(user, Access::ReadWrite).await
    }

    /// A token of `user` that only reads.
    pub async fn reading_token(user: &User) -> laravel::Result<String> {
        issued(user, Access::Read).await
    }

    async fn issued(user: &User, access: Access) -> laravel::Result<String> {
        let new = NewToken {
            name: "Laptop".to_owned(),
            access,
            areas: vec![Contacts],
            expires_in_days: None,
        };
        Ok(issue(user, new).await?.plain_text_token.expose().to_owned())
    }

    /// A JSON-RPC request as an MCP client sends it.
    pub async fn rpc(app: &Application, token: &str, method: &str, params: Value) -> TestResponse {
        app.post("/mcp")
            .header("authorization", format!("Bearer {token}"))
            .header("mcp-protocol-version", "2025-11-25")
            .json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
            .await
    }

    /// The result of calling `tool` with `arguments`.
    pub async fn call(app: &Application, token: &str, tool: &str, arguments: Value) -> Value {
        let response = rpc(
            app,
            token,
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )
        .await;
        response.assert_ok();
        response.json()["result"].take()
    }

    /// The answer to an agent of `agent`, as [`Agents`] reads the header, calling `tool` with `arguments`.
    pub async fn call_as_agent(app: &Application, agent: &str, tool: &str, arguments: Value) -> Value {
        let response = app
            .post("/agents/mcp")
            .header("x-agent", agent)
            .header("mcp-protocol-version", "2025-11-25")
            .json(json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": tool, "arguments": arguments },
            }))
            .await;
        response.assert_ok();
        response.json()
    }

    /// The structured result of a call that did its work.
    pub async fn done(app: &Application, token: &str, tool: &str, arguments: Value) -> Value {
        let mut result = call(app, token, tool, arguments).await;
        assert_eq!(result["isError"], json!(false), "{tool}: {result}");
        result["structuredContent"].take()
    }

    /// The text of a call that was refused.
    pub async fn refused(app: &Application, token: &str, tool: &str, arguments: Value) -> String {
        let result = call(app, token, tool, arguments).await;
        assert_eq!(result["isError"], json!(true), "{tool}: {result}");
        result["content"][0]["text"].as_str().unwrap_or_default().to_owned()
    }

    /// The messages by field of a call whose arguments didn't pass.
    pub async fn invalid(app: &Application, token: &str, tool: &str, arguments: Value) -> Value {
        let mut result = call(app, token, tool, arguments).await;
        assert_eq!(result["isError"], json!(true), "{tool}: {result}");
        result["structuredContent"]["errors"].take()
    }
}
