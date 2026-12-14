use std::fmt;
use std::str::FromStr;

use icu_properties::CodePointMapData;
use icu_properties::props::GeneralCategory;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ParseError;

/// An email address that the framework's `email` rule accepts, with its domain in one form.
///
/// The local part before the `@` stays as it was entered: RFC 5321 leaves its case to the receiving server, and
/// RFC 6531 allows letters beyond ASCII in it. The domain is checked and mapped as UTS #46 and IDNA 2008 define, so
/// `Taylor@Bücher.DE` and `Taylor@xn--bcher-kva.de` are the same address, written as `Taylor@bücher.de`.
///
/// ```
/// use laravel_rust_contacts::EmailAddress;
///
/// let address = EmailAddress::parse("Taylor@Bücher.DE")?;
///
/// assert_eq!(address.as_str(), "Taylor@bücher.de");
/// assert_eq!(address.as_ascii(), "Taylor@xn--bcher-kva.de");
/// assert_eq!(address.to_lowercase(), "taylor@bücher.de");
/// # Ok::<(), laravel_rust_contacts::ParseError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EmailAddress {
    address: String,
    ascii: String,
}

impl EmailAddress {
    /// Reads an email address, around which spaces are ignored.
    ///
    /// # Errors
    ///
    /// [`ParseError::EmailAddress`] when the framework's `email` rule would refuse the text: no `@`, a local part
    /// that RFC 5322 doesn't allow or longer than 64 bytes, a domain that IDNA doesn't allow, a domain ending in a dot, or an address longer
    /// than 254 characters with its domain in ASCII. Beyond the rule, an address with a character that can't be
    /// seen or that turns the text around, such as a zero-width space or a right-to-left override, is refused too:
    /// it would show as another address.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let text = text.trim();
        if text.chars().any(is_invisible) {
            return Err(ParseError::EmailAddress);
        }
        let (local, domain) = text.rsplit_once('@').ok_or(ParseError::EmailAddress)?;
        if !is_local_part(local) {
            return Err(ParseError::EmailAddress);
        }
        let ascii_domain = idna::domain_to_ascii_strict(domain)
            .ok()
            .ok_or(ParseError::EmailAddress)?;
        if ascii_domain.ends_with('.') || local.len() + 1 + ascii_domain.len() > 254 {
            return Err(ParseError::EmailAddress);
        }
        let (unicode_domain, _) = idna::domain_to_unicode(&ascii_domain);

        Ok(Self {
            address: format!("{local}@{unicode_domain}"),
            ascii: format!("{local}@{ascii_domain}"),
        })
    }

    /// The address with its domain in Unicode, as people read it: `Taylor@bücher.de`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.address
    }

    /// The address with its domain in ASCII, as mail servers and MIME headers take it: `Taylor@xn--bcher-kva.de`.
    #[must_use]
    pub fn as_ascii(&self) -> &str {
        &self.ascii
    }

    /// The address in lowercase: how two addresses are compared and found, since nearly every server treats
    /// `Taylor@` and `taylor@` as the same mailbox.
    #[must_use]
    pub fn to_lowercase(&self) -> String {
        self.address.to_lowercase()
    }
}

/// Whether a character can't be seen or changes how the text around it is shown: a control character (Unicode's
/// general category Cc), a format character such as a zero-width space, a byte order mark or a bidi override (Cf),
/// or a line or paragraph separator (Zl, Zp).
fn is_invisible(character: char) -> bool {
    matches!(
        CodePointMapData::<GeneralCategory>::new().get(character),
        GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator
    )
}

/// RFC 5322's local part, as the framework's `email` rule checks it: at most 64 bytes, and letters beyond ASCII
/// count as ordinary letters (RFC 6531).
fn is_local_part(local: &str) -> bool {
    let quoted = local.starts_with('"') && local.ends_with('"');
    if local.len() > 64 || (!quoted && local.chars().any(|c| c.is_whitespace() || matches!(c, '(' | ')'))) {
        return false;
    }
    let ascii: String = local.chars().map(|c| if c.is_ascii() { c } else { 'a' }).collect();
    email_address::EmailAddress::is_valid_local_part(&ascii)
}

impl FromStr for EmailAddress {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        Self::parse(text)
    }
}

impl fmt::Display for EmailAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.address)
    }
}

impl Serialize for EmailAddress {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.address)
    }
}

impl<'de> Deserialize<'de> for EmailAddress {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> EmailAddress {
        EmailAddress::parse(text).unwrap()
    }

    #[test]
    fn keeps_an_ascii_address_as_it_is() {
        let address = parse("taylor.otwell+news@laravel.com");
        assert_eq!(address.as_str(), "taylor.otwell+news@laravel.com");
        assert_eq!(address.as_ascii(), "taylor.otwell+news@laravel.com");
    }

    #[test]
    fn lowercases_the_domain_but_not_the_local_part() {
        let address = parse("Taylor.Otwell@Laravel.COM");
        assert_eq!(address.as_str(), "Taylor.Otwell@laravel.com");
        assert_eq!(address.to_lowercase(), "taylor.otwell@laravel.com");
        assert_ne!(address, parse("taylor.otwell@laravel.com"));
    }

    #[test]
    fn an_international_domain_has_one_form() {
        let unicode = parse("info@Bücher.de");
        let punycode = parse("info@XN--BCHER-KVA.de");
        assert_eq!(unicode, punycode);
        assert_eq!(unicode.as_str(), "info@bücher.de");
        assert_eq!(unicode.as_ascii(), "info@xn--bcher-kva.de");
    }

    #[test]
    fn maps_the_domain_as_uts_46_does() {
        assert_eq!(parse("info@straße.de").as_str(), "info@straße.de");
        assert_eq!(parse("info@straße.de").as_ascii(), "info@xn--strae-oqa.de");
        assert_eq!(parse("info@ＥＸＡＭＰＬＥ.com").as_str(), "info@example.com");
    }

    #[test]
    fn keeps_letters_beyond_ascii_in_the_local_part() {
        let address = parse("Jürgen@müller.de");
        assert_eq!(address.as_str(), "Jürgen@müller.de");
        assert_eq!(address.as_ascii(), "Jürgen@xn--mller-kva.de");
        assert_eq!(address.to_lowercase(), "jürgen@müller.de");
    }

    #[test]
    fn ignores_spaces_around_the_address() {
        assert_eq!(parse("  taylor@laravel.com \t").as_str(), "taylor@laravel.com");
    }

    #[test]
    fn takes_a_quoted_local_part() {
        assert_eq!(
            parse("\"taylor otwell\"@laravel.com").as_str(),
            "\"taylor otwell\"@laravel.com"
        );
    }

    #[test]
    fn refuses_what_isnt_an_address() {
        let long_local = format!("{}@laravel.com", "a".repeat(65));
        let long_address = format!("taylor@{}.com", vec!["a".repeat(61); 4].join("."));
        for text in [
            "",
            "taylor",
            "taylor@",
            "@laravel.com",
            "taylor otwell@laravel.com",
            "taylor(at)@laravel.com",
            "taylor..otwell@laravel.com",
            ".taylor@laravel.com",
            "taylor@laravel.com.",
            "taylor@-laravel.com",
            "taylor@lara_vel.com",
            "taylor@laravel com",
            "taylor@laravel.com\nBcc: x@y.z",
            "taylor\u{0}@laravel.com",
            "\"taylor\totwell\"@laravel.com",
            "taylor\u{202e}moc.live@laravel.com",
            "\u{200b}taylor@laravel.com",
            "\u{feff}taylor@laravel.com",
            "\"taylor\u{2028}otwell\"@laravel.com",
            "\"taylor\u{2029}otwell\"@laravel.com",
            "taylor\u{200d}@laravel.com",
            "taylor\u{2066}@laravel.com",
            "taylor\u{ad}@laravel.com",
            &long_local,
            &long_address,
        ] {
            assert_eq!(EmailAddress::parse(text), Err(ParseError::EmailAddress), "{text:?}");
        }
    }

    #[test]
    fn a_local_part_counts_bytes_not_letters() {
        let local = "ü".repeat(32);
        assert_eq!(
            parse(&format!("{local}@laravel.com")).as_str(),
            format!("{local}@laravel.com")
        );
        let local = "ü".repeat(33);
        assert_eq!(
            EmailAddress::parse(&format!("{local}@laravel.com")),
            Err(ParseError::EmailAddress)
        );
    }

    #[test]
    fn the_longest_local_part_is_64_bytes() {
        let local = "a".repeat(64);
        assert_eq!(
            parse(&format!("{local}@laravel.com")).as_str(),
            format!("{local}@laravel.com")
        );
    }

    #[test]
    fn serde_writes_the_address_and_checks_it() {
        let address = parse("Taylor@Bücher.de");
        assert_eq!(serde_json::to_string(&address).unwrap(), "\"Taylor@bücher.de\"");
        assert_eq!(
            serde_json::from_str::<EmailAddress>("\"Taylor@xn--bcher-kva.de\"").unwrap(),
            address
        );
        let error = serde_json::from_str::<EmailAddress>("\"taylor@\"").unwrap_err();
        assert!(error.to_string().starts_with(ParseError::EmailAddress.message()));
    }
}
