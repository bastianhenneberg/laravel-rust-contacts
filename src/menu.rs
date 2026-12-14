//! Where the package's pages are, for the application's menu and links: where they show up is its decision.

use laravel::feature::{self, Feature};
use laravel::prelude::*;
pub use laravel_rust_support::MenuItem;

use crate::{ContactId, ContactsUser, address_book};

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

/// Where the page of the contact `id` is, under the prefix the application mounted [`routes`](crate::routes) at: for a
/// link from a page of the application's own to the contact, such as from a customer.
///
/// # Errors
///
/// When [`routes`](crate::routes) aren't mounted.
pub fn contact_url<U: ContactsUser>(id: ContactId) -> laravel::Result<String> {
    route!(crate::http::contacts::show::<U>, id)
}
