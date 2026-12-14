//! `/contacts/{contact}/export`: a contact with everything the address book holds about it, as a file.

use laravel::http::Download;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::{Contact, ContactsUser, ExportFormat, ExportedBy, ParseError, export};

/// What the export reads from the query string.
#[laravel::query]
pub(crate) struct Exporting {
    /// `vcard`, the default, or `jscontact`.
    pub(crate) format: Option<String>,
}

impl Exporting {
    /// The format asked for, or `422` under `format` for one that is neither.
    pub(crate) fn format(&self) -> laravel::Result<ExportFormat> {
        format_asked(self.format.as_deref())
    }
}

/// The format asked for, vCard without one, or `422` under `format` for one that is neither.
pub(crate) fn format_asked(format: Option<&str>) -> laravel::Result<ExportFormat> {
    match format.filter(|format| !format.is_empty()).map(str::parse) {
        None => Ok(ExportFormat::default()),
        Some(Ok(format)) => Ok(format),
        Some(Err(error)) => Err(InvalidInput::new().with("format", ParseError::message(error)).into()),
    }
}

/// `GET /contacts/{contact}/export`: the contact as a file in the `format` asked for, with what the application holds
/// about it for the user. The file is named by the contact's key alone, so no personal data is in a header, and no
/// cache keeps it.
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
        .with_header("cache-control", "no-store"))
}
