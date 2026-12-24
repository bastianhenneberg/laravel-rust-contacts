//! Adding the address book to an application.

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::CountryCode;
use crate::settings::Settings;

laravel::db::migrations!(fn migrations = "database/migrations");

/// Adds the address book to an application: its tables, and what the application chose.
///
/// ```no_run
/// use laravel::Application;
/// use laravel_rust_contacts::{ContactsServiceProvider, CountryCode, ParseError};
///
/// # fn configure() -> Result<(), ParseError> {
/// let austria = CountryCode::parse("AT")?;
/// let app = Application::configure().with_providers(|providers| {
///     providers.add(ContactsServiceProvider::new().default_country(austria));
/// });
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Default)]
#[must_use]
pub struct ContactsServiceProvider {
    settings: Settings,
}

impl ContactsServiceProvider {
    /// The address book with phone numbers without their country code in Germany.
    pub fn new() -> Self {
        Self::default()
    }

    /// The country a phone number without its country code belongs to, `040 123456` in Germany being
    /// `+49 40 123456`, and the trunk prefix a search for a number may start with.
    pub const fn default_country(mut self, country: CountryCode) -> Self {
        self.settings.default_country = country;
        self
    }
}

impl ServiceProvider for ContactsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.instance(self.settings);
        app.migrations().add(migrations());
        app.translations(laravel::embed!("lang"));
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
