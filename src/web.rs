use std::fmt;
use std::str::FromStr;

use icu_properties::CodePointSetData;
use icu_properties::props::DefaultIgnorableCodePoint;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use url::Url;

use crate::ParseError;

/// The longest a web address is, in its ASCII form: the column's length, and what browsers and servers take.
const LONGEST: usize = 2048;

/// The address of a contact's website or of a page about it, as vCard's `URL` holds it (RFC 6350, section 6.7.8): an
/// `http` or `https` URL, in one form.
///
/// Only addresses a browser opens as a page are taken: `javascript:`, `data:` or `file:` would run or read something
/// when someone clicks the link, and an address with a user name or a password in it, such as
/// `https://user:secret@example.com`, would carry access data or pass for another host. An address without its scheme,
/// as people write it, is taken as `https`. The host is written in ASCII, an international domain as its punycode, as
/// WHATWG's URL standard parses it: `https://Bücher.de` and `https://xn--bcher-kva.de/` are one address.
///
/// ```
/// use laravel_rust_contacts::WebAddress;
///
/// let address = WebAddress::parse("Bücher.de/über-uns")?;
/// assert_eq!(address.as_str(), "https://xn--bcher-kva.de/%C3%BCber-uns");
/// assert_eq!(address, WebAddress::parse("https://xn--bcher-kva.de/%C3%BCber-uns")?);
///
/// assert!(WebAddress::parse("javascript:alert(1)").is_err());
/// assert!(WebAddress::parse("https://user:secret@example.com").is_err());
/// # Ok::<(), laravel_rust_contacts::ParseError>(())
/// ```
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WebAddress(String);

impl WebAddress {
    /// Reads a web address, around which spaces are ignored.
    ///
    /// # Errors
    ///
    /// [`ParseError::WebAddress`] for a text that isn't an `http` or `https` URL with a host, one with a user name or a
    /// password, a space, a control or an invisible character in it, or one longer than 2048 characters. An invisible
    /// character in a host would vanish on the way to its punycode, and the address would show what it doesn't lead to.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let text = text.trim();
        let invisible = CodePointSetData::new::<DefaultIgnorableCodePoint>();
        if text.is_empty()
            || text
                .chars()
                .any(|character| character.is_whitespace() || character.is_control() || invisible.contains(character))
        {
            return Err(ParseError::WebAddress);
        }
        let url = match Url::parse(text) {
            Ok(url) if text.contains("://") => url,
            Ok(_) | Err(url::ParseError::RelativeUrlWithoutBase) if !text.contains("://") => {
                Url::parse(&format!("https://{text}"))
                    .ok()
                    .ok_or(ParseError::WebAddress)?
            }
            _ => return Err(ParseError::WebAddress),
        };
        let is_page = matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(|host| !host.is_empty());
        if !is_page || !url.username().is_empty() || url.password().is_some() || url.as_str().len() > LONGEST {
            return Err(ParseError::WebAddress);
        }
        Ok(Self(url.into()))
    }

    /// The address, such as `https://example.com/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for WebAddress {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        Self::parse(text)
    }
}

impl fmt::Display for WebAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Shows only the scheme and the host, `WebAddress("https://example.com/…")`: a path may name a person.
impl fmt::Debug for WebAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let origin = self.0.split('/').take(3).collect::<Vec<_>>().join("/");
        write!(f, "WebAddress(\"{origin}/…\")")
    }
}

impl Serialize for WebAddress {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for WebAddress {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<String, ParseError> {
        WebAddress::parse(text).map(|address| address.as_str().to_owned())
    }

    #[test]
    fn writes_an_address_in_one_form() {
        assert_eq!(parse("https://Example.COM"), Ok("https://example.com/".to_owned()));
        assert_eq!(
            parse(" http://example.com/a?b=c#d "),
            Ok("http://example.com/a?b=c#d".to_owned())
        );
        assert_eq!(parse("https://bücher.de"), parse("https://xn--bcher-kva.de"));
        assert_eq!(parse("https://bücher.de"), Ok("https://xn--bcher-kva.de/".to_owned()));
    }

    #[test]
    fn an_address_without_its_scheme_is_https() {
        assert_eq!(parse("example.com"), Ok("https://example.com/".to_owned()));
        assert_eq!(
            parse("www.example.com/team"),
            Ok("https://www.example.com/team".to_owned())
        );
        assert_eq!(parse("example.com:8080"), Ok("https://example.com:8080/".to_owned()));
    }

    #[test]
    fn only_a_page_a_browser_opens_is_taken() {
        for text in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            " javascript:alert(document.cookie)",
            "java\u{0}script:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox(1)",
            "file:///etc/passwd",
            "ftp://example.com",
            "mailto:ada@example.com",
            "https://",
            "",
        ] {
            assert_eq!(parse(text), Err(ParseError::WebAddress), "{text:?}");
        }
    }

    #[test]
    fn an_address_carries_no_user_name_or_password() {
        for text in [
            "https://user:secret@example.com",
            "https://user@example.com",
            "https://:secret@example.com",
        ] {
            assert_eq!(parse(text), Err(ParseError::WebAddress), "{text:?}");
        }
    }

    #[test]
    fn an_address_has_no_blank_and_no_control_character() {
        for text in [
            "https://exa mple.com",
            "https://example.com/a b",
            "https://example.com/\u{7}",
            "https://example.com/a\u{2028}b",
            "https://exa\u{200B}mple.com/",
            "https://example.com/\u{AD}",
        ] {
            assert_eq!(parse(text), Err(ParseError::WebAddress), "{text:?}");
        }
    }

    #[test]
    fn an_address_is_at_most_2048_characters() {
        let path = "a".repeat(LONGEST - "https://example.com/".len());
        parse(&format!("https://example.com/{path}")).unwrap();
        assert_eq!(
            parse(&format!("https://example.com/{path}a")),
            Err(ParseError::WebAddress)
        );
    }

    #[test]
    fn debug_output_shows_only_the_host() {
        let address = WebAddress::parse("https://example.com/people/ada-lovelace").unwrap();
        assert_eq!(format!("{address:?}"), "WebAddress(\"https://example.com/…\")");
    }
}
