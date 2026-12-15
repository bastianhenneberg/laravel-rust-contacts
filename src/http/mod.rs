//! The address book's routes, answered as JSON: the contacts, a merge, and an organization's people.
//!
//! Each route first asks the application whether the user may do what it does ([`ContactsUser::may`]), then finds the
//! contact its path names, and only then reads its input: someone who may not learns nothing from the answer to
//! input they send.

pub(crate) mod contacts;
pub(crate) mod email_blocks;
pub(crate) mod exports;
pub(crate) mod merges;
pub(crate) mod people;

use std::marker::PhantomData;

use laravel::http::{Middleware, Next};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::messages::CONTACT_CHANGED;
use crate::settings::Settings;
use crate::{Contact, ContactAbility, ContactsMessage, ContactsUser, Stale, WrittenContact};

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
    #[validate(required)]
    pub(crate) version: i64,
}

/// The version a change was made on and the contact it writes, as read from the same input, or `422` with the
/// messages of both at once: a change without its version also hears what is wrong with the contact.
pub(crate) async fn version_and_contact(
    version: laravel::Result<SeenVersion>,
    written: laravel::Result<WrittenContact>,
) -> laravel::Result<(i64, WrittenContact)> {
    match (version, written) {
        (Ok(SeenVersion { version }), Ok(written)) => Ok((version, written)),
        (Ok(_), Err(wrong_contact)) => Err(wrong_contact),
        (Err(no_version), Err(wrong_contact)) => Err(together(no_version, Some(&wrong_contact))),
        (Err(no_version), Ok(written)) => {
            let default_country = laravel::resolve::<Settings>().await?.default_country;
            let wrong_contact = written.checked(default_country).await.err();
            Err(together(no_version, wrong_contact.as_ref()))
        }
    }
}

/// The messages of `first` and of `second` as one `422`, when both are input that doesn't pass; otherwise `first`.
fn together(first: laravel::Error, second: Option<&laravel::Error>) -> laravel::Error {
    let (Some(first_input), Some(second_input)) = (
        first.downcast_ref::<InvalidInput>(),
        second.and_then(|second| second.downcast_ref::<InvalidInput>()),
    ) else {
        return first;
    };
    let mut both = InvalidInput::new();
    for (field, messages) in first_input.errors().iter().chain(second_input.errors()) {
        for message in messages {
            both.add(field.clone(), message.clone());
        }
    }
    both.into()
}

/// What the pages say after a change, by the key of its wording in `toasts.ts`.
#[cfg(feature = "ui")]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Toast {
    Created,
    Saved,
    Deleted,
    Merged,
    Blocked,
    Unblocked,
}

/// A toast as the pages get it under `flash.toast`, as the application's other toasts.
#[cfg(feature = "ui")]
#[derive(Serialize)]
struct Flashed {
    r#type: &'static str,
    message: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    replace: Option<Refusal>,
}

/// The application's reason for keeping a contact, filled into the toast's text.
#[cfg(feature = "ui")]
#[derive(Serialize)]
struct Refusal {
    reason: String,
}

#[cfg(feature = "ui")]
impl Toast {
    /// Shows the toast on the page the browser goes to next.
    pub(crate) fn flash(self) -> laravel::Result<()> {
        let message = match self {
            Self::Created => "contacts.toasts.created",
            Self::Saved => "contacts.toasts.saved",
            Self::Deleted => "contacts.toasts.deleted",
            Self::Merged => "contacts.toasts.merged",
            Self::Blocked => "contacts.toasts.blocked",
            Self::Unblocked => "contacts.toasts.unblocked",
        };
        laravel::inertia::flash(
            "toast",
            Flashed {
                r#type: "success",
                message,
                replace: None,
            },
        )
    }
}

/// `answer` for a browser: a change made on an old version comes back to the form as an error under `version`, in
/// `user`'s language, and a change the application refused as an error toast with its reason; the browser stays on
/// the page it came from.
#[cfg(feature = "ui")]
pub(crate) fn in_the_browser<U: ContactsUser>(
    user: &U,
    answer: laravel::Result<Response>,
) -> laravel::Result<Response> {
    use crate::{DeletionRefused, MergeRefused};

    let Err(error) = answer else {
        return answer;
    };
    if error.downcast_ref::<Stale>().is_some() {
        let mut errors = InvalidInput::new();
        errors.add("version", user.translate(ContactsMessage::of(CONTACT_CHANGED)));
        return Err(errors.into());
    }
    let reason = if let Some(refused) = error.downcast_ref::<DeletionRefused>() {
        refused.reason.clone()
    } else if let Some(refused) = error.downcast_ref::<MergeRefused>() {
        refused.reason.clone()
    } else {
        return Err(error);
    };
    laravel::inertia::flash(
        "toast",
        Flashed {
            r#type: "error",
            message: "contacts.toasts.refused",
            replace: Some(Refusal { reason }),
        },
    )?;
    Ok(Redirect::back().into_response())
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
