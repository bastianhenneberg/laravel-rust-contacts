//! Text about a person, which debug output doesn't show.

use std::fmt;
use std::ops::Deref;

use serde::{Serialize, Serializer};

/// Text about a person or an organization as it was written: a name, a note, a line of a postal address.
///
/// It reads as a `str` and shows in full through `Display` and in JSON. Its debug output shows only its first
/// character, `PersonalText("A…")`: it is personal data, and debug output, of an event for one, ends up in logs.
///
/// ```
/// # use laravel_rust_contacts::PersonalText;
/// let name = PersonalText::from("Ada");
/// assert_eq!(name, "Ada");
/// assert_eq!(name.to_string(), "Ada");
/// assert_eq!(format!("{name:?}"), "PersonalText(\"A…\")");
/// ```
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "ContactsText"))]
pub struct PersonalText(String);

impl PersonalText {
    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text, as a `String` of its own.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl Deref for PersonalText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for PersonalText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<String> for PersonalText {
    fn from(text: String) -> Self {
        Self(text)
    }
}

impl From<&str> for PersonalText {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}

impl From<PersonalText> for String {
    fn from(text: PersonalText) -> Self {
        text.0
    }
}

impl PartialEq<str> for PersonalText {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for PersonalText {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl fmt::Debug for PersonalText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.chars().next() {
            Some(first) => write!(f, "PersonalText(\"{first}…\")"),
            None => f.write_str("PersonalText(\"\")"),
        }
    }
}

impl fmt::Display for PersonalText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for PersonalText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_shows_only_the_first_character() {
        assert_eq!(format!("{:?}", PersonalText::from("Ünal")), "PersonalText(\"Ü…\")");
        assert_eq!(format!("{:?}", PersonalText::default()), "PersonalText(\"\")");
        assert_eq!(
            format!("{:?}", Some(PersonalText::from("Ada"))),
            "Some(PersonalText(\"A…\"))"
        );
    }

    #[test]
    fn json_holds_the_whole_text() {
        assert_eq!(serde_json::to_string(&PersonalText::from("Ada")).unwrap(), "\"Ada\"");
    }
}
