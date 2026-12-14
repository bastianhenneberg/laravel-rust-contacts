//! The package's one switch: whether the address book's routes answer and its tools are there.

use laravel::feature::{RequireFeature, flag};

/// The switch for the address book's routes and tools, stored application-wide under `contacts`, on unless switched
/// off.
///
/// Off, every route of [`routes`](crate::routes) answers `404`, as a path that doesn't exist, and the MCP tools are
/// gone. The contacts stay as they are, and the package's functions, such as [`find`](crate::find) or
/// [`create`](crate::create), work either way: the application's own pages that point at contacts keep working.
/// Switch it with `contacts:enable` and `contacts:disable`, or in code:
///
/// ```no_run
/// use laravel::feature;
///
/// # async fn example() -> laravel::Result<()> {
/// feature::deactivate(laravel_rust_contacts::address_book).await?;
/// # Ok(())
/// # }
/// ```
#[flag(name = "contacts")]
pub fn address_book() -> bool {
    true
}

/// Lets the package's routes answer while [`address_book`] is on, and `404` otherwise.
pub(crate) fn while_switched_on() -> RequireFeature<address_book> {
    RequireFeature::new(address_book).otherwise(async || laravel::abort(404))
}
