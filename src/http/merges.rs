//! `/contacts/{contact}/merges`: merging another contact into this one.

use laravel::prelude::*;

use super::unless_stale;
use crate::{Contact, ContactId, ContactsUser, Seen, merge};

/// The contact to merge into the one the path names, each at the version it was read.
#[laravel::input]
pub(crate) struct Merging {
    /// The version of the contact that stays, the one the path names.
    #[validate(required)]
    pub(crate) version: i64,
    /// The key of the contact that goes into it.
    #[validate(required)]
    pub(crate) from: i64,
    /// The version of the contact that goes.
    #[validate(required)]
    pub(crate) from_version: i64,
}

/// `POST /contacts/{contact}/merges`: merges the contact `from` into the one the path names; the merged contact, `409`
/// with the contact as it is now when either changed since it was read, or `409` with the application's reason when
/// it keeps them apart.
pub(crate) async fn store<U: ContactsUser>(
    user: Authenticated<U>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Response> {
    let merged = async {
        let merging: Merging = request.parse()?;
        let from = Seen::new(ContactId::new(merging.from), merging.from_version);
        let merged = merge(from, Seen::new(contact.id, merging.version)).await?;
        Ok(Json(merged).into_response())
    };

    unless_stale(&*user, merged.await)
}
