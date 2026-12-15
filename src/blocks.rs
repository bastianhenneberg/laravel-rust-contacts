//! Addresses no mail goes to any more: the mail server found them undeliverable, or their owner complained or objected.
//!
//! A block belongs to the mailbox, not to a contact: it stays when a contact is changed, merged or deleted, and holds
//! for every contact that lists the address. The list keeps a hash of each address rather than the address, so it
//! answers whether an address is blocked without naming any; a block that outlives its contact is found again only by
//! someone who knows the address. It is kept after a deletion on the ground of legitimate interest: without it, an
//! address whose owner objected would be written to again (GDPR Art. 17(3) and Art. 21).

use std::collections::HashMap;

use laravel::Enum;
use laravel::db::{self, col, values};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Contact, EmailAddress};

/// How many addresses one query looks up, well below the bind parameters a database takes in one statement.
const LOOKED_UP_AT_ONCE: usize = 1000;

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
    let now = laravel::now().timestamp();
    db::table("contact_email_blocks")
        .upsert(
            values! {
                address_hash: hash_of(address),
                reason: reason,
                blocked_at: since,
                created_at: now,
                updated_at: now,
            },
            ["address_hash"],
            values! { address_hash: col("contact_email_blocks.address_hash") },
        )
        .await?;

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
    for chunk in hashes.chunks(LOOKED_UP_AT_ONCE) {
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

/// The key of `address` in the list: the SHA-256 of the address in lowercase with its domain in ASCII, in hex.
fn hash_of(address: &EmailAddress) -> String {
    hex::encode(Sha256::digest(address.as_ascii().to_lowercase()))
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
    fn the_hash_is_sha256_of_the_address_in_lowercase_ascii() {
        let hash = EmailAddress::parse("Ada@Example.com").map(|address| hash_of(&address));

        // printf 'ada@example.com' | sha256sum
        assert_eq!(
            hash.as_deref(),
            Ok("b5fc85e55755f9e0d030a10ab4429b6b2944855f9a0d60077fe832becbc41d72")
        );
    }
}
