//! The package's page for the application's menu, as data: where it shows up is the application's decision.

use laravel::feature::{self, Feature};
use laravel::prelude::*;
pub use laravel_rust_support::MenuItem;

use crate::{ContactsUser, address_book};

/// The pages of the package for users of type `U`, in menu order: the list of contacts.
///
/// Show it to whom [`may`](ContactsUser::may) says [`View`](crate::ContactAbility::View): everyone else gets `403`
/// there. None while the address book is [switched off](address_book).
///
/// # Errors
///
/// When the switch can't be read, or [`routes`](crate::routes) aren't mounted.
pub async fn menu<U: ContactsUser>() -> laravel::Result<Vec<MenuItem>> {
    if !feature::active(address_book).await? {
        return Ok(Vec::new());
    }

    Ok(vec![MenuItem::new(
        "contacts.title",
        route!(crate::http::contacts::index::<U>)?,
        <address_book as Feature>::NAME,
    )])
}
