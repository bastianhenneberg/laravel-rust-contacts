//! `/contacts`: the list and search, adding a contact, a contact, changing it and deleting it.

use std::collections::HashMap;

use laravel::http::{Created, NoContent};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use super::{PER_PAGE, SeenVersion, unless_stale};
use crate::settings::Settings;
use crate::{
    Contact, ContactId, ContactKind, ContactLink, ContactsUser, ParseError, PossibleDuplicate, Seen, WrittenContact,
};

/// What the list and search read from the query string.
#[laravel::query]
pub(crate) struct ContactSearch {
    /// The words to search for, as [`search`](crate::search) reads them; none for every contact.
    #[default]
    q: String,
    /// Only people (`individual`) or only organizations (`org`); `422` for anything else but an empty value.
    kind: Option<String>,
}

impl ContactSearch {
    /// The kind asked for, or `422` under `kind` for a value that is no kind, so that a typo doesn't list everyone.
    fn kind(&self) -> laravel::Result<Option<ContactKind>> {
        let Some(kind) = &self.kind else {
            return Ok(None);
        };
        match kind.parse() {
            Ok(kind) => Ok(Some(kind)),
            Err(error) => Err(InvalidInput::new().with("kind", ParseError::message(error)).into()),
        }
    }
}

/// A contact with what the application shows beside it.
#[derive(Serialize)]
pub(crate) struct Linked {
    #[serde(flatten)]
    contact: Contact,
    links: Vec<ContactLink>,
}

/// A contact just added, and the contacts that may be the same one.
#[derive(Serialize)]
struct Added {
    contact: Contact,
    possible_duplicates: Vec<PossibleDuplicate>,
}

/// `GET /contacts`: the contacts found by `q`, of the `kind` asked for, [`PER_PAGE`] to a page (`page`), in the order of
/// their names, each with its links.
pub(crate) async fn index<U: ContactsUser>(
    user: Authenticated<U>,
    Query(asked): Query<ContactSearch>,
) -> laravel::Result<Json<Paginator<Linked>>> {
    let mut searched = crate::search(&asked.q);
    if let Some(kind) = asked.kind()? {
        searched = searched.kind(kind);
    }
    let found = searched.paginate(PER_PAGE).await?.with_query_string();
    let ids: Vec<ContactId> = found.items().iter().map(|contact| contact.id).collect();
    let mut links = user.links(&ids).await?;

    Ok(Json(found.map(|contact| linked(contact, &mut links))))
}

/// `POST /contacts`: adds the contact; `201` with it and the contacts that may be the same one.
pub(crate) async fn store(request: Request) -> laravel::Result<Response> {
    let written: WrittenContact = request.parse()?;
    let created = crate::create(written).await?;

    Ok(Created(Added {
        contact: created.contact,
        possible_duplicates: created.possible_duplicates,
    })
    .into_response())
}

/// `GET /contacts/{contact}`: the contact with its lists and links. The key of a contact merged into another shows
/// that one.
pub(crate) async fn show<U: ContactsUser>(
    user: Authenticated<U>,
    Params(id): Params<ContactId>,
) -> laravel::Result<Json<Linked>> {
    let contact = crate::find(id).await?.or_abort(404)?;
    let mut links = user.links(&[contact.id]).await?;

    Ok(Json(linked(contact, &mut links)))
}

/// `PUT /contacts/{contact}`: changes the contact into what the body holds, made on its `version`; `409` with the
/// contact as it is now when someone changed it since.
pub(crate) async fn update<U: ContactsUser>(
    user: Authenticated<U>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Response> {
    let changed = async {
        let (version, written) = version_and_contact(&request).await?;
        let contact = crate::update(Seen::new(contact.id, version), written).await?;
        Ok(Json(contact).into_response())
    };

    unless_stale(&*user, changed.await)
}

/// `DELETE /contacts/{contact}`: deletes the contact, made on its `version`; `204`, `409` with the contact as it is
/// now when someone changed it since, or `409` with the application's reason when it keeps the contact.
pub(crate) async fn destroy<U: ContactsUser>(
    user: Authenticated<U>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Response> {
    let deleted = async {
        let SeenVersion { version } = request.parse()?;
        crate::delete(Seen::new(contact.id, version)).await?;
        Ok(NoContent.into_response())
    };

    unless_stale(&*user, deleted.await)
}

/// The version a change was made on and the contact it writes, or `422` with the messages of both at once: a change
/// without its version also hears what is wrong with the contact.
async fn version_and_contact(request: &Request) -> laravel::Result<(i64, WrittenContact)> {
    match (request.parse::<SeenVersion>(), request.parse::<WrittenContact>()) {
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

fn linked(contact: Contact, links: &mut HashMap<ContactId, Vec<ContactLink>>) -> Linked {
    Linked {
        links: links.remove(&contact.id).unwrap_or_default(),
        contact,
    }
}
