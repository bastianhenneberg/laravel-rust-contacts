//! Addresses no mail goes to any more: the mail server found them undeliverable, or their owner complained or objected.
//!
//! A block belongs to the mailbox, not to a contact: it stays when a contact is changed, merged or deleted, and holds
//! for every contact that lists the address. The list keeps a hash of each address rather than the address, so it
//! answers whether an address is blocked without naming any; a block that outlives its contact is found again only by
//! someone who knows the address. It is kept after a deletion on the ground of legitimate interest: without it, an
//! address whose owner objected would be written to again (GDPR Art. 17(3) and Art. 21).

use std::collections::{HashMap, HashSet};

use laravel::Enum;
use laravel::db::{self, col, values};
use laravel::lang;
use laravel::model::Relation;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::events::{EmailBlocked, EmailUnblocked};
use crate::messages::{EMAIL_ADDRESS_BLOCKED_ALREADY, EMAIL_ADDRESS_NOT_BLOCKED, EMAIL_ADDRESS_NOT_LISTED};
use crate::writing::{ATTEMPTS, lock_on_sqlite};
use crate::{Contact, ContactEmail, ContactId, EmailAddress};

/// How many addresses one query looks up or blocks, well below the bind parameters a database takes in one
/// statement.
const AT_ONCE: usize = 1000;

/// Why no mail goes to an address any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsBlockReason"))]
#[non_exhaustive]
pub enum BlockReason {
    /// The receiving server refused the mail for good (a hard bounce, RFC 3463 status 5.x.x).
    Bounce,
    /// The recipient marked mail as spam, or objected to receiving it.
    Complaint,
    /// Sending failed again and again.
    SendingFailure,
    /// Anything else.
    Other,
}

/// An address of a contact no mail goes to, why, and since when.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[non_exhaustive]
pub struct EmailBlock {
    /// The address.
    pub address: EmailAddress,
    /// Why it is blocked.
    pub reason: BlockReason,
    /// Since when.
    pub since: Timestamp,
}

impl EmailBlock {
    /// The block's key in the list: the SHA-256 of the address's [canonical form](EmailAddress::canonical), in hex.
    /// An audit log names the block by it, without the address.
    #[must_use]
    pub fn address_hash(&self) -> String {
        hash_of(&self.address)
    }
}

/// Blocks mail to `address`, one of the addresses of the contact `contact`, for `reason`, from now on.
///
/// Someone decided it by hand, such as when the owner objected on the phone. The application hears of it through
/// [`EmailBlocked`], in the same transaction.
///
/// The block is written first, at once, so that of two contacts that list the address and are blocked at the same
/// time, one blocks it and the other is told it is blocked already. The contact is locked next: the address is checked
/// against its list as it is, not as a change at the same time leaves it.
///
/// # Errors
///
/// - `404` when the contact is not there.
/// - A validation error (`422`) under `address` when the contact doesn't list the address, in any case, or when it is
///   blocked already.
/// - The error a listener of [`EmailBlocked`] answers with, which undoes the block.
/// - The database's error.
pub async fn block_email_of(
    contact: ContactId,
    address: &EmailAddress,
    reason: BlockReason,
) -> laravel::Result<EmailBlock> {
    db::transaction_with_attempts(ATTEMPTS, async |_| {
        lock_on_sqlite(contact).await?;
        let since = laravel::now().timestamp();
        let blocked = db::table("contact_email_blocks")
            .insert_or_ignore(values! {
                address_hash: hash_of(address),
                reason: reason,
                blocked_at: since,
                created_at: since,
                updated_at: since,
            })
            .await?;
        let address = listed(contact, address).await?;
        if blocked == 0 {
            return Err(InvalidInput::new()
                .with("address", lang::get!(EMAIL_ADDRESS_BLOCKED_ALREADY))
                .into());
        }
        let block = EmailBlock { address, reason, since };
        EmailBlocked {
            contact,
            block: block.clone(),
        }
        .dispatch()
        .await?;
        Ok(block)
    })
    .await
}

/// Lifts the block of `address`, one of the addresses of the contact `contact`, and answers the block as it was.
///
/// Mail goes to the address again, for every contact that lists it. The application hears of it through
/// [`EmailUnblocked`], in the same transaction.
///
/// The block is locked first, so that of two contacts that list the address and are unblocked at the same time, one
/// lifts it and the other is told it isn't blocked.
///
/// # Errors
///
/// - `404` when the contact is not there.
/// - A validation error (`422`) under `address` when the contact doesn't list the address, in any case, or when it
///   isn't blocked.
/// - The error a listener of [`EmailUnblocked`] answers with, which keeps the block.
/// - The database's error.
pub async fn unblock_email_of(contact: ContactId, address: &EmailAddress) -> laravel::Result<EmailBlock> {
    db::transaction_with_attempts(ATTEMPTS, async |_| {
        lock_on_sqlite(contact).await?;
        let blocks = db::table("contact_email_blocks").filter(col("address_hash").eq(hash_of(address)));
        let blocked: Option<(BlockReason, Timestamp)> = blocks
            .clone()
            .select(["reason", "blocked_at"])
            .lock_for_update()
            .first()
            .await?;
        let address = listed(contact, address).await?;
        let Some((reason, since)) = blocked else {
            return Err(InvalidInput::new()
                .with("address", lang::get!(EMAIL_ADDRESS_NOT_BLOCKED))
                .into());
        };
        blocks.delete().await?;
        let block = EmailBlock { address, reason, since };
        EmailUnblocked {
            contact,
            block: block.clone(),
        }
        .dispatch()
        .await?;
        Ok(block)
    })
    .await
}

/// `address` as the contact `contact` lists it, with the contact locked until the transaction ends.
async fn listed(contact: ContactId, address: &EmailAddress) -> laravel::Result<EmailAddress> {
    let contact = Contact::query()
        .with(Contact::emails.query(|emails| emails.order_by(ContactEmail::position)))
        .lock_for_update()
        .find_or_fail(contact)
        .await?;
    let canonical = address.canonical();
    contact
        .emails
        .iter()
        .find(|email| email.address.canonical() == canonical)
        .map(|email| email.address.clone())
        .ok_or_else(|| {
            InvalidInput::new()
                .with("address", lang::get!(EMAIL_ADDRESS_NOT_LISTED))
                .into()
        })
}

/// Blocks mail to `address` for `reason`, since `since`. An address that is blocked already stays as it is: its
/// block began with the first reason.
///
/// ```ignore
/// use laravel_rust_contacts::{BlockReason, EmailAddress, block_email};
///
/// block_email(&EmailAddress::parse("ada@example.com")?, BlockReason::Bounce, laravel::now()).await?;
/// ```
///
/// # Errors
///
/// The database's error.
pub async fn block_email(address: &EmailAddress, reason: BlockReason, since: Timestamp) -> laravel::Result<()> {
    block_emails(&[(address.clone(), reason, since)]).await
}

/// Blocks mail to each address for its reason, since its day, such as those of an import.
///
/// One query for each thousand addresses. An address that is blocked already, or comes twice, keeps its first reason
/// and day.
///
/// # Errors
///
/// The database's error.
pub async fn block_emails(blocks: &[(EmailAddress, BlockReason, Timestamp)]) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let mut seen = HashSet::new();
    let rows: Vec<_> = blocks
        .iter()
        .map(|(address, reason, since)| (hash_of(address), reason, since))
        .filter(|(hash, _, _)| seen.insert(hash.clone()))
        .map(|(hash, reason, since)| {
            values! {
                address_hash: hash,
                reason: *reason,
                blocked_at: *since,
                created_at: now,
                updated_at: now,
            }
        })
        .collect();
    for chunk in rows.chunks(AT_ONCE) {
        db::table("contact_email_blocks")
            .upsert(
                chunk.to_vec(),
                ["address_hash"],
                values! { address_hash: col("contact_email_blocks.address_hash") },
            )
            .await?;
    }

    Ok(())
}

/// Whether mail to `address` is blocked, whichever way it is written: `Ada@Bücher.de` and `ada@xn--bcher-kva.de` are
/// one address.
///
/// # Errors
///
/// The database's error.
pub async fn is_blocked(address: &EmailAddress) -> laravel::Result<bool> {
    db::table("contact_email_blocks")
        .filter(col("address_hash").eq(hash_of(address)))
        .exists()
        .await
}

/// The blocks of the addresses of `contact`, in the order the contact lists them. One query, however many addresses.
///
/// # Errors
///
/// The database's error.
pub async fn blocks_of(contact: &Contact) -> laravel::Result<Vec<EmailBlock>> {
    let addresses: Vec<EmailAddress> = contact.emails.iter().map(|email| email.address.clone()).collect();
    blocks_among(&addresses).await
}

/// The blocks among `addresses`, in their order: one query for each thousand addresses, such as those of an import.
///
/// # Errors
///
/// The database's error.
pub async fn blocks_among(addresses: &[EmailAddress]) -> laravel::Result<Vec<EmailBlock>> {
    let hashes: Vec<String> = addresses.iter().map(hash_of).collect();
    let mut blocked: HashMap<String, (BlockReason, Timestamp)> = HashMap::new();
    for chunk in hashes.chunks(AT_ONCE) {
        let rows: Vec<(String, BlockReason, Timestamp)> = db::table("contact_email_blocks")
            .select(["address_hash", "reason", "blocked_at"])
            .filter(col("address_hash").is_in(chunk))
            .get()
            .await?;
        blocked.extend(rows.into_iter().map(|(hash, reason, since)| (hash, (reason, since))));
    }

    Ok(addresses
        .iter()
        .zip(&hashes)
        .filter_map(|(address, hash)| {
            blocked.get(hash).map(|&(reason, since)| EmailBlock {
                address: address.clone(),
                reason,
                since,
            })
        })
        .collect())
}

/// The addresses of `contact` mail may go to, in the order the contact prefers them: every address that isn't
/// blocked. Whatever sends mail to a contact takes the addresses from here.
///
/// # Errors
///
/// The database's error.
pub async fn deliverable_emails(contact: &Contact) -> laravel::Result<Vec<EmailAddress>> {
    let blocked = blocks_of(contact).await?;

    Ok(contact
        .emails
        .iter()
        .map(|email| &email.address)
        .filter(|address| !blocked.iter().any(|block| &block.address == *address))
        .cloned()
        .collect())
}

/// The key of `address` in the list: the SHA-256 of its [canonical form](EmailAddress::canonical), in hex.
fn hash_of(address: &EmailAddress) -> String {
    hex::encode(Sha256::digest(address.canonical()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_address_written_two_ways_has_one_hash() {
        let unicode = EmailAddress::parse("Ada@Bücher.DE").map(|address| hash_of(&address));
        let ascii = EmailAddress::parse("ada@xn--bcher-kva.de").map(|address| hash_of(&address));

        assert_eq!(unicode, ascii);
        assert_eq!(unicode.map(|hash| hash.len()), Ok(64));
    }

    #[test]
    fn one_local_part_composed_or_decomposed_has_one_hash() {
        let composed = EmailAddress::parse("j\u{fc}rgen@example.com").map(|address| hash_of(&address));
        let decomposed = EmailAddress::parse("ju\u{308}rgen@example.com").map(|address| hash_of(&address));

        assert!(composed.is_ok(), "{composed:?}");
        assert_eq!(composed, decomposed);
    }

    #[test]
    fn the_hash_of_an_international_domain_is_taken_in_ascii() {
        let hash = EmailAddress::parse("Ada@Bücher.de").map(|address| hash_of(&address));

        // printf 'ada@xn--bcher-kva.de' | sha256sum
        assert_eq!(
            hash.as_deref(),
            Ok("3e3b9bc87b05b3ca231faa6b3d78d6bff71838d879ead98f54de42af135e87ca")
        );
    }

    #[test]
    fn the_hash_is_sha256_of_the_address_in_lowercase_ascii() {
        let hash = EmailAddress::parse("Ada@Example.com").map(|address| hash_of(&address));

        // printf 'ada@example.com' | sha256sum
        assert_eq!(
            hash.as_deref(),
            Ok("b5fc85e55755f9e0d030a10ab4429b6b2944855f9a0d60077fe832becbc41d72")
        );
    }
}
