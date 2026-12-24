//! `/contacts/{contact}/email-blocks`: blocking mail to an address of a contact by hand, and lifting the block.
//!
//! The address comes in the body, not in the path: a path ends up in every access log.

use laravel::http::{Created, NoContent};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::{BlockReason, Contact, ContactsUser, EmailAddress, block_email_of, unblock_email_of};

/// An address of the contact to block, and why.
#[laravel::input]
pub(crate) struct Blocking {
    /// The address, as the contact lists it, in any case.
    #[validate(required)]
    pub(crate) address: String,
    /// Why no mail goes to it any more.
    pub(crate) reason: BlockReason,
}

/// An address of the contact whose block to lift.
#[laravel::input]
pub(crate) struct Unblocking {
    /// The address, as the contact lists it, in any case.
    #[validate(required)]
    pub(crate) address: String,
}

/// `POST /contacts/{contact}/email-blocks`: blocks mail to the address for the reason the body names; `201` with the
/// block, or in the browser the contact's page with a toast.
#[cfg_attr(
    not(feature = "ui"),
    expect(
        clippy::extra_unused_type_parameters,
        reason = "the same route with and without the pages, which lead to the contact's page of `U`"
    )
)]
pub(crate) async fn store<U: ContactsUser>(contact: Contact, request: Request) -> laravel::Result<Response> {
    let Blocking { address, reason } = request.parse()?;
    let block = block_email_of(contact.id, &address_of(&address)?, reason).await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        super::Toast::Blocked.flash()?;
        return Ok(redirect!(super::contacts::show::<U>, contact.id).into_response());
    }

    Ok(Created(block).into_response())
}

/// `DELETE /contacts/{contact}/email-blocks`: lifts the block of the address the body names; `204`, or in the browser
/// the contact's page with a toast.
#[cfg_attr(
    not(feature = "ui"),
    expect(
        clippy::extra_unused_type_parameters,
        reason = "the same route with and without the pages, which lead to the contact's page of `U`"
    )
)]
pub(crate) async fn destroy<U: ContactsUser>(contact: Contact, request: Request) -> laravel::Result<Response> {
    let Unblocking { address } = request.parse()?;
    unblock_email_of(contact.id, &address_of(&address)?).await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        super::Toast::Unblocked.flash()?;
        return Ok(redirect!(super::contacts::show::<U>, contact.id).into_response());
    }

    Ok(NoContent.into_response())
}

/// The address written, or `422` under `address` with what is wrong with it.
pub(crate) fn address_of(written: &str) -> laravel::Result<EmailAddress> {
    EmailAddress::parse(written)
        .map_err(|error| InvalidInput::new().with("address", lang::get!(error.message())).into())
}
