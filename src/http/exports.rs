//! `/contacts/{contact}/export`: a contact with everything the address book holds about it, as a file.

use laravel::http::Download;
use laravel::prelude::*;

use crate::{Contact, ContactsUser, ExportFormat, ExportedBy, export};

/// What the export reads from the query string.
#[laravel::query]
pub(crate) struct Exporting {
    /// `vcard`, the default, or `jscontact`.
    pub(crate) format: Option<String>,
}

impl Exporting {
    /// The format asked for, or `422` under `format` for one that is neither.
    pub(crate) fn format(&self) -> laravel::Result<ExportFormat> {
        ExportFormat::asked(self.format.as_deref())
    }
}

/// `GET /contacts/{contact}/export`: the contact as a file in the `format` asked for, with what the application holds
/// about it for the user. The file is named by the contact's key alone, so no personal data is in a header, no cache
/// keeps it, and no browser reads it as anything but its type, even where the application leaves out the security
/// headers.
pub(crate) async fn show<U: ContactsUser>(
    user: Authenticated<U>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Download> {
    let format = request.query::<Exporting>().await?.format()?;
    let sections = user.export_sections(contact.id).await?;
    let exported = export(contact, format, ExportedBy::User, sections).await?;

    Ok(Download::new(exported.file_name, exported.content)
        .content_type(format.media_type())
        .with_header("cache-control", "no-store")
        .with_header("x-content-type-options", "nosniff"))
}
