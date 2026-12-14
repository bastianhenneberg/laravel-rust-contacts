//! What the application chose when it added the address book.

use crate::CountryCode;

/// The service the package's parts share.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Settings {
    /// The country a phone number without its country code belongs to.
    pub(crate) default_country: CountryCode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_country: CountryCode::GERMANY,
        }
    }
}
