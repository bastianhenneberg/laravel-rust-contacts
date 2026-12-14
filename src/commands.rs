//! Console commands, so the address book can be looked after without any page: the switch, deleting a contact,
//! merging two and exporting one. They act as the operator, through the same functions as the routes: the
//! application's listeners hear of each change, and may refuse it.

use laravel::console::{Console, command};
use laravel::feature;
use laravel::validation::InvalidInput;

use crate::{Contact, ContactId, ExportFormat, ExportedBy, address_book, delete, export, merge};

/// Switch the address book's routes on.
#[command("contacts:enable")]
pub async fn enable(console: &mut Console) -> laravel::Result<()> {
    feature::activate(address_book).await?;
    console.success("The address book's routes are on.");

    Ok(())
}

/// Switch the address book's routes off: they answer as paths that don't exist. The contacts stay.
#[command("contacts:disable")]
pub async fn disable(console: &mut Console) -> laravel::Result<()> {
    feature::deactivate(address_book).await?;
    console.success("The address book's routes are off; the contacts stay.");

    Ok(())
}

/// Delete a contact with its email addresses, phone numbers, postal addresses and places at organizations.
#[command("contacts:delete")]
pub async fn delete_contact(
    /// The key of the contact.
    id: i64,
    /// Delete without asking.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(contact) = Contact::query().find(ContactId::new(id)).await? else {
        console.error(format!("There is no contact {id}."));
        return Ok(1);
    };
    console.info(format!("Contact {id}: {}", contact.display_name));
    if !force && !console.confirm("Delete this contact?").default(false).await? {
        console.info("Nothing was deleted.");
        return Ok(1);
    }

    match delete(contact.seen()).await {
        Ok(()) => {
            console.success(format!("Deleted contact {id}."));
            Ok(0)
        }
        Err(error) => refused(console, error),
    }
}

/// Merge one contact into another: the other stays, with what it lacks filled in from the one that goes.
#[command("contacts:merge")]
pub async fn merge_contacts(
    /// The key of the contact that goes.
    from: i64,
    /// The key of the contact that stays.
    into: i64,
    /// Merge without asking.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(goes) = Contact::query().find(ContactId::new(from)).await? else {
        console.error(format!("There is no contact {from}."));
        return Ok(1);
    };
    let Some(stays) = Contact::query().find(ContactId::new(into)).await? else {
        console.error(format!("There is no contact {into}."));
        return Ok(1);
    };
    console.info(format!("Goes: contact {from}, {}", goes.display_name));
    console.info(format!("Stays: contact {into}, {}", stays.display_name));
    if !force && !console.confirm("Merge these contacts?").default(false).await? {
        console.info("Nothing was merged.");
        return Ok(1);
    }

    match merge(goes.seen(), stays.seen()).await {
        Ok(_) => {
            console.success(format!("Merged contact {from} into {into}."));
            Ok(0)
        }
        Err(error) => refused(console, error),
    }
}

/// Export a contact with everything the address book holds about it, as vCard or JSContact, to standard output: for
/// a request for access, or to take it elsewhere. What the application holds beyond the address book, it exports for
/// a user; the operator's export holds the address book's part.
#[command("contacts:export")]
pub async fn export_contact(
    /// The key of the contact.
    id: i64,
    /// `vcard` or `jscontact`.
    #[arg(long, default_value = "vcard")]
    format: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(contact) = Contact::query().find(ContactId::new(id)).await? else {
        console.error(format!("There is no contact {id}."));
        return Ok(1);
    };
    let format = match ExportFormat::asked(Some(&format)) {
        Ok(format) => format,
        Err(error) => return refused(console, error),
    };

    let exported = export(contact, format, ExportedBy::Console, Vec::new()).await?;
    // The vCard's lines end in CRLF: the line the console ends with `\n` keeps the last one's `\r`.
    console.line(exported.content.strip_suffix('\n').unwrap_or(&exported.content));
    Ok(0)
}

/// Says why a change was refused, and fails the command; an error that isn't a refusal, such as the database's, is
/// passed on.
fn refused(console: &mut Console, error: laravel::Error) -> laravel::Result<u8> {
    if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        for message in invalid.errors().values().flatten() {
            console.error(message);
        }
        return Ok(1);
    }
    if error.status().is_client_error() {
        console.error(error.to_string());
        return Ok(1);
    }
    Err(error)
}
