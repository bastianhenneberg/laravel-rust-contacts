//! The address book's routes, answered as JSON: the contacts, a merge, and an organization's people.
//!
//! Each route first asks the application whether the user may do what it does ([`ContactsUser::may`]), then finds the
//! contact its path names, and only then reads its input: someone who may not learns nothing from the answer to
//! input they send.

pub(crate) mod contacts;
pub(crate) mod merges;
pub(crate) mod people;

use std::marker::PhantomData;

use laravel::http::{Middleware, Next};
use laravel::prelude::*;
use serde::Serialize;

use crate::messages::CONTACT_CHANGED;
use crate::{Contact, ContactAbility, ContactsMessage, ContactsUser, Stale};

/// How many contacts, or people of an organization, a page of the routes holds.
pub const PER_PAGE: u64 = 25;

/// The largest body a route reads: a contact with every list full and every field at its longest is about half of it.
pub(crate) const BODY_LIMIT: usize = 256 * 1024;

/// Lets through only someone who may do `ability`, before a route reads its input: `403` for everyone else. Behind
/// the framework's `Authenticate`, which turns a guest away.
pub(crate) struct Allows<U> {
    ability: ContactAbility,
    user: PhantomData<fn() -> U>,
}

impl<U> Allows<U> {
    pub(crate) fn to(ability: ContactAbility) -> Self {
        Self {
            ability,
            user: PhantomData,
        }
    }
}

impl<U: ContactsUser> Middleware for Allows<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let user = request.user::<U>().await?.or_abort(401)?;
        laravel::abort_unless(user.may(self.ability).await?, 403)?;
        Ok(next.run(request).await)
    }
}

/// The version of the contact a change was made on, sent with it.
#[laravel::input]
pub(crate) struct SeenVersion {
    /// The contact's `version` as it was read.
    pub(crate) version: i64,
}

/// The answer to a change made on an old version: `409` with the contact as it is now.
#[derive(Serialize)]
struct Conflict<'a> {
    message: String,
    current: &'a Contact,
}

/// `answer`, or, when the change was refused as [`Stale`], `409` with the message in `user`'s language and the contact
/// as it is now, so the client can show what changed and make its change again.
pub(crate) fn unless_stale<U: ContactsUser>(user: &U, answer: laravel::Result<Response>) -> laravel::Result<Response> {
    let Err(error) = answer else {
        return answer;
    };
    let Some(stale) = error.downcast_ref::<Stale>() else {
        return Err(error);
    };
    let conflict = Conflict {
        message: user.translate(ContactsMessage::of(CONTACT_CHANGED)),
        current: &stale.current,
    };
    Ok((StatusCode::CONFLICT, Json(conflict)).into_response())
}
