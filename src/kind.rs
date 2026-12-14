use std::fmt;
use std::str::FromStr;

use laravel::Enum;
use serde::{Deserialize, Serialize};

use crate::ParseError;

/// Whether a contact is a person or an organization, such as a company, an association or an authority.
///
/// It is stored and written as vCard's `KIND` (RFC 6350, section 6.1.4): `individual` for a person, `org` for an
/// organization.
///
/// ```
/// use laravel_rust_contacts::ContactKind;
///
/// let kind: ContactKind = "org".parse()?;
///
/// assert_eq!(kind, ContactKind::Organization);
/// assert_eq!(ContactKind::Person.as_str(), "individual");
/// # Ok::<(), laravel_rust_contacts::ParseError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsKind"))]
#[non_exhaustive]
pub enum ContactKind {
    /// A person, with a given and a family name.
    #[serde(rename = "individual")]
    Person,
    /// An organization, with one name.
    #[serde(rename = "org")]
    Organization,
}

impl ContactKind {
    /// The kind as vCard writes it: `individual` or `org`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Person => "individual",
            Self::Organization => "org",
        }
    }
}

impl FromStr for ContactKind {
    type Err = ParseError;

    /// Reads the kind as it is stored: `individual` or `org`.
    fn from_str(text: &str) -> Result<Self, ParseError> {
        match text {
            "individual" => Ok(Self::Person),
            "org" => Ok(Self::Organization),
            _ => Err(ParseError::Kind),
        }
    }
}

impl fmt::Display for ContactKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_vcard_values() {
        assert_eq!("individual".parse(), Ok(ContactKind::Person));
        assert_eq!("org".parse(), Ok(ContactKind::Organization));
    }

    #[test]
    fn refuses_other_kinds() {
        for text in [
            "",
            "person",
            "organization",
            "group",
            "location",
            " org",
            "ORG",
            "Individual",
        ] {
            assert_eq!(text.parse::<ContactKind>(), Err(ParseError::Kind), "{text:?}");
        }
    }

    #[test]
    fn writes_vcard_values() {
        assert_eq!(ContactKind::Person.to_string(), "individual");
        assert_eq!(ContactKind::Organization.to_string(), "org");
    }

    #[test]
    fn serde_uses_the_same_values() {
        for kind in [ContactKind::Person, ContactKind::Organization] {
            let json = format!("\"{kind}\"");
            assert_eq!(serde_json::to_string(&kind).unwrap(), json);
            assert_eq!(serde_json::from_str::<ContactKind>(&json).unwrap(), kind);
        }
        serde_json::from_str::<ContactKind>("\"person\"").unwrap_err();
    }
}
