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
/// it keeps them apart. The browser goes to the merged contact's page, or stays with the conflict under `version` or
/// the reason in a toast.
pub(crate) async fn store<U: ContactsUser>(
    user: Authenticated<U>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Response> {
    let merged = async {
        let merging: Merging = request.parse()?;
        let from = Seen::new(ContactId::new(merging.from), merging.from_version);
        let merged = merge(from, Seen::new(contact.id, merging.version)).await?;

        #[cfg(feature = "ui")]
        if !request.wants_json() {
            super::Toast::Merged.flash()?;
            return Ok(redirect!(super::contacts::show::<U>, merged.id).into_response());
        }

        Ok(Json(merged).into_response())
    };
    let answer = merged.await;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return super::in_the_browser(&*user, answer);
    }

    unless_stale(&*user, answer)
}

/// What the merge page reads from the query string.
#[cfg(feature = "ui")]
#[laravel::query]
pub(crate) struct Choosing {
    /// The words to find the other contact by.
    #[default]
    search: String,
    /// The key of the contact chosen to go into this one.
    from: Option<i64>,
}

/// `GET /contacts/{contact}/merges/create`: finding the contact to merge into this one by `search`, and with `from`
/// both side by side and what they become.
#[cfg(feature = "ui")]
pub(crate) async fn create<U: ContactsUser>(
    user: Authenticated<U>,
    Params(id): Params<ContactId>,
    Query(choosing): Query<Choosing>,
) -> laravel::Result<Response> {
    let chosen = choosing.from.map(ContactId::new).filter(|from| *from != id);
    let ids: Vec<ContactId> = std::iter::once(id).chain(chosen).collect();
    let mut found = crate::find_many(&ids).await?;
    // Only the chosen key follows a merge: the page of a contact merged away is gone with it.
    let contact = found
        .remove(&id)
        .filter(|contact| contact.id == id)
        .ok_or_else(|| laravel::abort(404))?;
    let from = chosen
        .and_then(|from| found.remove(&from))
        .filter(|from| from.id != id && from.kind == contact.kind);

    Ok(page::merge(&*user, contact, from, choosing.search)
        .await?
        .into_response())
}

/// The merge page.
#[cfg(feature = "ui")]
mod page {
    use laravel::inertia::Page;
    use laravel::prelude::*;
    use serde::Serialize;

    use super::{create, store};
    use crate::http::contacts::{self, show};
    use crate::merging::merged;
    use crate::shown::{Fields, Listed, Preview, listed_beside};
    use crate::{Contact, ContactId, ContactsUser, PersonalText};

    /// How many contacts the search on the merge page finds: enough to choose from, few enough to read.
    const CANDIDATES: u64 = 10;

    /// One of the two contacts of a merge.
    #[derive(Debug, Serialize, ts_rs::TS)]
    #[ts(rename = "ContactsMergeSide")]
    struct Side {
        #[ts(type = "number")]
        id: ContactId,
        display_name: PersonalText,
        version: i64,
        #[serde(flatten)]
        fields: Fields,
        href: String,
    }

    impl Side {
        fn of<U: ContactsUser>(contact: &Contact) -> laravel::Result<Self> {
            Ok(Self {
                id: contact.id,
                display_name: contact.display_name.clone(),
                version: contact.version,
                fields: Fields::of(contact),
                href: route!(show::<U>, contact.id)?,
            })
        }
    }

    /// A contact found to merge, with the merge page that chooses it.
    #[derive(Debug, Serialize, ts_rs::TS)]
    #[ts(rename = "ContactsCandidate")]
    struct Candidate {
        #[serde(flatten)]
        contact: Listed,
        choose: String,
    }

    /// Two contacts side by side, and what they become when one goes into the other.
    #[derive(laravel_rust_wayfinder::Page)]
    #[page("vendor/contacts/Merge")]
    struct MergePage {
        /// The contact that stays.
        contact: Side,
        /// What the search was for.
        search: String,
        /// The contact chosen, then the other contacts of the same kind the search found.
        candidates: Vec<Candidate>,
        /// The contact chosen to go into it.
        from: Option<Side>,
        /// What both become.
        preview: Option<Preview>,
        /// The same merge the other way round: the chosen contact stays.
        swap: Option<String>,
        /// Where the merge goes.
        action: String,
        /// The page of the contact that stays.
        back: String,
    }

    pub(super) async fn merge<U: ContactsUser>(
        user: &U,
        contact: Contact,
        from: Option<Contact>,
        search: String,
    ) -> laravel::Result<Page> {
        let id = contact.id;
        let page_of = |stays: ContactId, goes: ContactId| -> laravel::Result<String> {
            Ok(format!("{}?from={goes}", route!(create::<U>, stays)?))
        };

        let candidates = if search.trim().is_empty() {
            Vec::new()
        } else {
            let chosen = from.as_ref();
            let others = crate::search(&search)
                .kind(contact.kind)
                .except(std::iter::once(id).chain(chosen.map(|from| from.id)));
            let (found, chosen) =
                listed_beside(user, &others, CANDIDATES - u64::from(chosen.is_some()), chosen).await?;
            chosen
                .into_iter()
                .chain(found.into_items())
                .map(|found| {
                    Ok(Candidate {
                        choose: page_of(id, found.id)?,
                        contact: found,
                    })
                })
                .collect::<laravel::Result<_>>()?
        };

        let page = MergePage {
            preview: from.as_ref().map(|from| Preview::of(&merged(from, &contact))),
            swap: from.as_ref().map(|from| page_of(from.id, id)).transpose()?,
            from: from.as_ref().map(Side::of::<U>).transpose()?,
            contact: Side::of::<U>(&contact)?,
            search,
            candidates,
            action: route!(store::<U>, id)?,
            back: route!(contacts::show::<U>, id)?,
        };
        Ok(page.render())
    }
}
