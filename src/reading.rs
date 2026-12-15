//! Reading contacts: by key, many at once, by email address, and by a search. A key of a contact merged into another
//! leads to that one.

use std::collections::HashMap;

use laravel::db::{self, Builder, Condition, col};
use laravel::model::Relation;
use laravel::pagination::Paginator;

use crate::folding::words;
use crate::phone::searched_numbers;
use crate::settings::Settings;
use crate::{
    Affiliation, Contact, ContactAddress, ContactEmail, ContactId, ContactKind, ContactPhone, ContactUrl, EmailAddress,
};

/// How many of an organization's people a contact read comes with; [`people_at`] reads them all, a page at a time.
pub const PEOPLE_LOADED: u64 = 50;

/// A query for contacts that loads each one's email addresses, phone numbers, postal addresses, places at
/// organizations and first people, each list in its order, and counts the people: one query per list, however many
/// contacts it reads.
pub(crate) fn with_lists() -> Builder<Contact> {
    Contact::query()
        .with((
            Contact::emails.query(|emails| emails.order_by(ContactEmail::position)),
            Contact::phones.query(|phones| phones.order_by(ContactPhone::position)),
            Contact::urls.query(|urls| urls.order_by(ContactUrl::position)),
            Contact::addresses.query(|addresses| addresses.order_by(ContactAddress::position)),
            Contact::organizations.query(|places| places.order_by(Affiliation::id)),
            Contact::people.query(|people| in_their_order(people).limit(PEOPLE_LOADED)),
        ))
        .with_count(Contact::people)
}

/// An organization's people in its order, the first the one to turn to, and in the order they were placed among the
/// same places.
fn in_their_order(people: Builder<Affiliation>) -> Builder<Affiliation> {
    people.order_by(Affiliation::position).order_by(Affiliation::id)
}

/// The contact `id`, which must be there.
pub(crate) async fn loaded(id: ContactId) -> laravel::Result<Contact> {
    with_lists().find_or_fail(id).await
}

/// The contact `id`, or nothing when there is none. The key of a contact merged into another finds that one.
///
/// # Errors
///
/// The database's error.
pub async fn find(id: ContactId) -> laravel::Result<Option<Contact>> {
    if let Some(contact) = with_lists().find(id).await? {
        return Ok(Some(contact));
    }
    match merged_into(id).await? {
        Some(into) => with_lists().find(into).await,
        None => Ok(None),
    }
}

/// The contacts among `ids`, by their keys; a key without a contact isn't in the map. The key of a contact merged into
/// another finds that one, which the map then holds under both keys.
///
/// For a list of an application that points at contacts: read in seven queries for each thousand keys, however many
/// contacts they hold, and one query and seven more for each thousand keys of merged contacts.
///
/// # Errors
///
/// The database's error.
pub async fn find_many(ids: &[ContactId]) -> laravel::Result<HashMap<ContactId, Contact>> {
    let mut found = read_many(ids).await?;
    let missing: Vec<ContactId> = ids.iter().copied().filter(|id| !found.contains_key(id)).collect();
    let mut trail = Vec::new();
    for chunk in missing.chunks(KEYS_PER_QUERY) {
        let rows: Vec<(ContactId, ContactId)> = db::table("contact_merges")
            .select(["from_id", "into_id"])
            .filter(col("from_id").is_in(chunk))
            .get()
            .await?;
        trail.extend(rows);
    }
    let intos: Vec<ContactId> = trail.iter().map(|(_, into)| *into).collect();
    let merged = read_many(&intos).await?;
    for (from, into) in trail {
        if let Some(contact) = merged.get(&into) {
            found.insert(from, contact.clone());
        }
    }
    found.extend(merged);
    Ok(found)
}

/// The key of the contact `id` is now: its own, or, when it was merged into another, that one's; nothing when there is
/// no such contact.
///
/// # Errors
///
/// The database's error.
pub async fn resolve(id: ContactId) -> laravel::Result<Option<ContactId>> {
    if Contact::query().filter(Contact::id.eq(id)).exists().await? {
        return Ok(Some(id));
    }
    merged_into(id).await
}

/// The contact the contact `id` was merged into, which merging that one again kept up to date.
async fn merged_into(id: ContactId) -> laravel::Result<Option<ContactId>> {
    db::table("contact_merges")
        .filter(col("from_id").eq(id))
        .value("into_id")
        .await
}

/// The contacts among `ids`, without following merges.
async fn read_many(ids: &[ContactId]) -> laravel::Result<HashMap<ContactId, Contact>> {
    let mut found = HashMap::new();
    for chunk in ids.chunks(KEYS_PER_QUERY) {
        let contacts: Vec<Contact> = with_lists().filter(Contact::id.is_in(chunk)).get().await?;
        found.extend(contacts.into_iter().map(|contact| (contact.id, contact)));
    }
    Ok(found)
}

/// The contacts with the email address `address`, in any case: who writes from it. In the order of their names.
///
/// # Errors
///
/// The database's error.
pub async fn with_email(address: &EmailAddress) -> laravel::Result<Vec<Contact>> {
    let with_the_address = db::table("contact_emails")
        .select(["contact_id"])
        .filter(col("address_lower").eq(address.to_lowercase()));
    in_name_order(with_lists().filter(Contact::id.is_in(with_the_address)))
        .get()
        .await
}

/// How many keys one query of [`find_many`] binds: every database limits a statement's parameters, SQLite to
/// 32,766 and PostgreSQL to 65,535.
const KEYS_PER_QUERY: usize = 1_000;

/// How many words of a search's text count: each is a condition of its own, so a text of thousands of words would
/// keep the database busy for seconds.
const SEARCHED_WORDS: usize = 10;

/// How many characters of a word of a search count; a longer one is searched by its beginning.
const SEARCHED_WORD_LENGTH: usize = 100;

/// A search for contacts by a text of words, such as `müller 040`: a contact is found when each word is part of its
/// names, of one of its email addresses or of one of its phone numbers.
///
/// Case and accents don't count, `ß` is `ss`, so `muller` and `mueller` find `Müller`. A word of digits finds a phone
/// number however it was written, also with the default country's trunk prefix: `040 123456` finds `+49 40 123456`.
/// Only the first ten words of the text count, each with its first hundred characters. The contacts come in the order
/// of their folded names, family name first, and among equal names in the order they were
/// added, so that no page repeats or skips one.
///
/// ```no_run
/// use laravel_rust_contacts::{ContactKind, search};
///
/// # async fn people() -> laravel::Result<()> {
/// let page = search("müller 040").kind(ContactKind::Person).paginate(25).await?;
/// # Ok(())
/// # }
/// ```
pub fn search(text: &str) -> Search {
    Search {
        words: words(text, SEARCHED_WORDS, SEARCHED_WORD_LENGTH),
        kind: None,
        page: None,
        except: Vec::new(),
    }
}

/// A search for contacts, from [`search`].
#[derive(Clone, Debug)]
#[must_use]
pub struct Search {
    words: Vec<String>,
    kind: Option<ContactKind>,
    page: Option<u64>,
    except: Vec<ContactId>,
}

impl Search {
    /// Only people, or only organizations.
    pub const fn kind(mut self, kind: ContactKind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// The page `page`, counted from 1, instead of the one the request's `page` parameter names.
    pub const fn page(mut self, page: u64) -> Self {
        self.page = Some(page);
        self
    }

    /// Without the contacts `ids`.
    #[cfg(feature = "ui")]
    pub(crate) fn except(mut self, ids: impl IntoIterator<Item = ContactId>) -> Self {
        self.except.extend(ids);
        self
    }

    /// One page of the contacts found, `per_page` of them, with how many there are in all.
    ///
    /// # Errors
    ///
    /// The database's error.
    pub async fn paginate(&self, per_page: u64) -> laravel::Result<Paginator<Contact>> {
        self.found(with_lists()).await?.paginate(per_page).page(self.page).await
    }

    /// One page of the contacts found as a list shows them: each with only its first email address and phone number
    /// and its places at organizations, in three queries beside the page's own two.
    pub(crate) async fn listed(&self, per_page: u64) -> laravel::Result<Paginator<Contact>> {
        let listed = Contact::query().with((
            Contact::emails.query(|emails| emails.filter(ContactEmail::position.eq(0))),
            Contact::phones.query(|phones| phones.filter(ContactPhone::position.eq(0))),
            Contact::organizations.query(|places| places.order_by(Affiliation::id)),
        ));
        self.found(listed).await?.paginate(per_page).page(self.page).await
    }

    /// The contacts found, as a condition on the table `contacts`: for a query of the application's own rows by the
    /// contact they point at, such as the customers whose contact each word is found in. Its order and its pages are
    /// the application's.
    ///
    /// ```ignore
    /// let customers = Customer::query()
    ///     .filter(Customer::contact.exists_where(search("müller").condition().await?))
    ///     .get()
    ///     .await?;
    /// ```
    ///
    /// # Errors
    ///
    /// When the package's settings can't be resolved, as when [`ContactsServiceProvider`](crate::ContactsServiceProvider)
    /// isn't registered.
    pub async fn condition(&self) -> laravel::Result<Condition> {
        let settings = laravel::resolve::<Settings>().await?;
        let mut conditions: Vec<Condition> = self.kind.map(|kind| Contact::kind.eq(kind)).into_iter().collect();
        if !self.except.is_empty() {
            conditions.push(Contact::id.is_not_in(self.except.as_slice()));
        }
        for word in &self.words {
            let mut found = contains(word);
            for number in searched_numbers(word, settings.default_country)
                .iter()
                .filter(|number| *number != word)
            {
                found |= contains(number);
            }
            conditions.push(found);
        }
        Ok(db::all(conditions))
    }

    /// `query` narrowed down to the contacts found, in the order of their names.
    async fn found(&self, query: Builder<Contact>) -> laravel::Result<Builder<Contact>> {
        Ok(in_name_order(query.filter(self.condition().await?)))
    }
}

/// The contacts whose search text holds `word`. Both are folded, so the comparison may tell case apart, and gives the
/// same answer on every database, whatever its collation.
fn contains(word: &str) -> Condition {
    col("search_text").like_case_sensitive(format!("%{word}%"))
}

/// The contacts in the order of their names, and of their keys among the same names: the order every list keeps,
/// from one page to the next.
fn in_name_order(query: Builder<Contact>) -> Builder<Contact> {
    query.order_by("sort_key").order_by(Contact::id)
}

/// The people of the organization `organization`, a page at a time, in its order: a contact read comes only with the
/// first [`PEOPLE_LOADED`].
///
/// For a person, who has no people, or a key without a contact, the page is empty.
///
/// ```no_run
/// use laravel_rust_contacts::{ContactId, people_at};
///
/// # async fn people() -> laravel::Result<()> {
/// let page = people_at(ContactId::new(42)).page(2).paginate(100).await?;
/// # Ok(())
/// # }
/// ```
pub const fn people_at(organization: ContactId) -> PeopleAt {
    PeopleAt {
        organization,
        page: None,
    }
}

/// The people of an organization, from [`people_at`].
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct PeopleAt {
    organization: ContactId,
    page: Option<u64>,
}

impl PeopleAt {
    /// The page `page`, counted from 1, instead of the one the request's `page` parameter names.
    pub const fn page(mut self, page: u64) -> Self {
        self.page = Some(page);
        self
    }

    /// One page of the organization's places, `per_page` of them, with how many there are in all.
    ///
    /// # Errors
    ///
    /// The database's error.
    pub async fn paginate(&self, per_page: u64) -> laravel::Result<Paginator<Affiliation>> {
        in_their_order(Affiliation::query().filter(Affiliation::organization_id.eq(self.organization)))
            .paginate(per_page)
            .page(self.page)
            .await
    }
}
