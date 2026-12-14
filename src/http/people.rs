//! `/contacts/{contact}/people`: an organization's people, placing a person there and removing them.

use laravel::http::NoContent;
use laravel::pagination::Paginator;
use laravel::prelude::*;

use super::PER_PAGE;
use crate::{Affiliation, Contact, WrittenAffiliation, affiliate, people_at, unaffiliate};

/// `GET /contacts/{contact}/people`: the organization's people in its order, [`PER_PAGE`] to a page (`page`). A person
/// has none.
pub(crate) async fn index(contact: Contact) -> laravel::Result<Json<Paginator<Affiliation>>> {
    let people = people_at(contact.id).paginate(PER_PAGE).await?;

    Ok(Json(people))
}

/// `PUT /contacts/{contact}/people/{person}`: places the person at the organization as the body says, or changes their
/// place there; the place.
pub(crate) async fn update(contact: Contact, request: Request) -> laravel::Result<Json<Affiliation>> {
    let person: Contact = request.model("person").await?;
    let written: WrittenAffiliation = request.parse()?;

    Ok(Json(affiliate(person.id, contact.id, written).await?))
}

/// `DELETE /contacts/{contact}/people/{person}`: removes the person from the organization; `204`, or `404` when they
/// weren't there.
pub(crate) async fn destroy(contact: Contact, request: Request) -> laravel::Result<NoContent> {
    let person: Contact = request.model("person").await?;
    unaffiliate(person.id, contact.id).await?;

    Ok(NoContent)
}
