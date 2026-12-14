//! `/contacts`: the list and search, adding a contact, a contact, changing it and deleting it.

use std::collections::HashMap;

use laravel::http::{Created, NoContent};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use super::{PER_PAGE, SeenVersion, unless_stale, version_and_contact};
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

/// The kind asked for, or `422` under `kind` for a value that is no kind, so that a typo doesn't list everyone.
pub(crate) fn kind_asked(kind: Option<&str>) -> laravel::Result<Option<ContactKind>> {
    let Some(kind) = kind else {
        return Ok(None);
    };
    match kind.parse() {
        Ok(kind) => Ok(Some(kind)),
        Err(error) => Err(InvalidInput::new().with("kind", ParseError::message(error)).into()),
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
pub(crate) struct Added {
    contact: Contact,
    possible_duplicates: Vec<PossibleDuplicate>,
}

impl From<crate::Created> for Added {
    fn from(created: crate::Created) -> Self {
        Self {
            contact: created.contact,
            possible_duplicates: created.possible_duplicates,
        }
    }
}

/// `GET /contacts`: the contacts found by `q`, of the `kind` asked for, [`PER_PAGE`] to a page (`page`), in the order of
/// their names, each with its links.
pub(crate) async fn index<U: ContactsUser>(
    user: Authenticated<U>,
    Query(asked): Query<ContactSearch>,
) -> laravel::Result<Json<Paginator<Linked>>> {
    let mut searched = crate::search(&asked.q);
    if let Some(kind) = kind_asked(asked.kind.as_deref())? {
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

    Ok(Created(Added::from(created)).into_response())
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
        let (version, written) = version_and_contact(request.parse(), request.parse()).await?;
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

pub(crate) fn linked(contact: Contact, links: &mut HashMap<ContactId, Vec<ContactLink>>) -> Linked {
    Linked {
        links: links.remove(&contact.id).unwrap_or_default(),
        contact,
    }
}
