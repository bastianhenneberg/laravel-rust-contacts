//! Reading contacts: by key, many at once, by email address, and by a search.

use std::collections::HashMap;

use laravel::db::{self, Builder, Condition, col};
use laravel::model::Relation;
use laravel::pagination::Paginator;

use crate::folding::words;
use crate::phone::searched_numbers;
use crate::settings::Settings;
use crate::{Contact, ContactAddress, ContactEmail, ContactId, ContactKind, ContactPhone, EmailAddress};

/// A query for contacts that loads each one's email addresses, phone numbers and postal addresses, each list in the
/// order the contact prefers: one query per list, however many contacts it reads.
pub(crate) fn with_channels() -> Builder<Contact> {
    Contact::query().with((
        Contact::emails.query(|emails| emails.order_by(ContactEmail::position)),
        Contact::phones.query(|phones| phones.order_by(ContactPhone::position)),
        Contact::addresses.query(|addresses| addresses.order_by(ContactAddress::position)),
    ))
}

/// The contact `id`, which must be there.
pub(crate) async fn loaded(id: ContactId) -> laravel::Result<Contact> {
    with_channels().find_or_fail(id).await
}

/// The contact `id`, or nothing when there is none.
///
/// # Errors
///
/// The database's error.
pub async fn find(id: ContactId) -> laravel::Result<Option<Contact>> {
    with_channels().find(id).await
}

/// The contacts among `ids`, by their keys; a key without a contact isn't in the map.
///
/// For a list of an application that points at contacts: read in four queries for each thousand keys, however many
/// contacts they hold.
///
/// # Errors
///
/// The database's error.
pub async fn find_many(ids: &[ContactId]) -> laravel::Result<HashMap<ContactId, Contact>> {
    let mut found = HashMap::new();
    for chunk in ids.chunks(KEYS_PER_QUERY) {
        let contacts: Vec<Contact> = with_channels().filter(Contact::id.is_in(chunk)).get().await?;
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
    in_name_order(with_channels().filter(Contact::id.is_in(with_the_address)))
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
    }
}

/// A search for contacts, from [`search`].
#[derive(Clone, Debug)]
#[must_use]
pub struct Search {
    words: Vec<String>,
    kind: Option<ContactKind>,
    page: Option<u64>,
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

    /// One page of the contacts found, `per_page` of them, with how many there are in all.
    ///
    /// # Errors
    ///
    /// The database's error.
    pub async fn paginate(&self, per_page: u64) -> laravel::Result<Paginator<Contact>> {
        let settings = laravel::resolve::<Settings>().await?;
        let mut query = with_channels().when_some(self.kind, |query, kind| query.filter(Contact::kind.eq(kind)));
        for word in &self.words {
            let mut found = contains(word);
            for number in searched_numbers(word, settings.default_country)
                .iter()
                .filter(|number| *number != word)
            {
                found |= contains(number);
            }
            query = query.filter(found);
        }
        in_name_order(query).paginate(per_page).page(self.page).await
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
