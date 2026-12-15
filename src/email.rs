use std::fmt;
use std::str::FromStr;

use icu_properties::props::{DefaultIgnorableCodePoint, GeneralCategory, Script};
use icu_properties::{CodePointMapData, CodePointSetData};
use idna::uts46::{AsciiDenyList, Hyphens, Uts46};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use unicode_normalization::UnicodeNormalization;

use crate::ParseError;

/// An email address that the framework's `email` rule accepts, with its domain in one form.
///
/// The local part before the `@` stays as it was entered: RFC 5321 leaves its case to the receiving server, and
/// RFC 6531 allows letters beyond ASCII in it. The domain is checked and mapped as UTS #46 and IDNA 2008 define, so
/// `Taylor@Bücher.DE` and `Taylor@xn--bcher-kva.de` are the same address, written as `Taylor@bücher.de`.
///
/// A domain label is written in Unicode only when its letters keep to the scripts UTS #39 calls highly restrictive:
/// one script, or Latin with the scripts written together in Japanese, Chinese or Korean. Any other label stays in
/// its ASCII form, as browsers show it, so `pаypal.com` with a Cyrillic `а` is written `xn--pypal-4ve.com` and
/// can't pass for `paypal.com`. A label in one script that looks like an ASCII one, such as `раураӏ` in Cyrillic
/// alone, stays in ASCII too: its skeleton, the form UTS #39 gives every character that can be confused with
/// another, is ASCII. Under a top-level domain in its own script, as in `сосо.рф`, it is shown in Unicode, as
/// browsers show it.
///
/// ```
/// use laravel_rust_contacts::EmailAddress;
///
/// let address = EmailAddress::parse("Taylor@Bücher.DE")?;
///
/// assert_eq!(address.as_str(), "Taylor@bücher.de");
/// assert_eq!(address.as_ascii(), "Taylor@xn--bcher-kva.de");
/// assert_eq!(address.to_lowercase(), "taylor@bücher.de");
/// assert_eq!(address.canonical(), "taylor@xn--bcher-kva.de");
/// # Ok::<(), laravel_rust_contacts::ParseError>(())
/// ```
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    /// that RFC 5322 doesn't allow or longer than 64 bytes, a domain that IDNA doesn't allow (a final dot included),
    /// or an address longer than 254 characters with its domain in ASCII. Beyond the rule, an address with a
    /// character that can't be seen or that turns the text around, such as a zero-width space or a right-to-left
    /// override, is refused too: it would show as another address.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let text = text.trim();
        if text.chars().any(is_invisible) {
            return Err(ParseError::EmailAddress);
        }
        let (local, domain) = text.rsplit_once('@').ok_or(ParseError::EmailAddress)?;
        if !is_local_part(local) {
            return Err(ParseError::EmailAddress);
        }
        let Ok(ascii_domain) = idna::domain_to_ascii_strict(domain) else {
            return Err(ParseError::EmailAddress);
        };
        if local.len() + 1 + ascii_domain.len() > 254 {
            return Err(ParseError::EmailAddress);
        }
        let (shown_domain, _) = Uts46::new().to_user_interface(
            ascii_domain.as_bytes(),
            AsciiDenyList::STD3,
            Hyphens::Allow,
            |label, top_level_domain, _| {
                keeps_to_restrictive_scripts(label)
                    && (!looks_like_ascii(label) || shares_its_script_with(label, top_level_domain))
            },
        );

        Ok(Self {
            address: format!("{local}@{shown_domain}"),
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

    /// The one form of the address, however it was written: in lowercase, with its domain in ASCII and its letters
    /// composed (Unicode NFC, as RFC 6532 asks for), so a `ü` typed as one character and one pasted as `u` with a
    /// diaeresis are the same. What keeps a list of addresses, such as the blocked ones, keys them by this form.
    #[must_use]
    pub fn canonical(&self) -> String {
        self.ascii.to_lowercase().nfc().collect()
    }
}

/// The sets of scripts that UTS #39 (section 5.2, "Highly Restrictive") lets a label mix, besides Latin alone.
const MIXABLE_SCRIPTS: [&[Script]; 3] = [
    &[Script::Latin, Script::Han, Script::Hiragana, Script::Katakana],
    &[Script::Latin, Script::Han, Script::Bopomofo],
    &[Script::Latin, Script::Han, Script::Hangul],
];

/// Whether a domain label keeps to one script, or to one of the [`MIXABLE_SCRIPTS`]. Digits, hyphens and marks
/// (the scripts Common and Inherited) go with any script.
fn keeps_to_restrictive_scripts(label: &[char]) -> bool {
    let scripts = scripts(label);
    scripts.len() <= 1
        || MIXABLE_SCRIPTS
            .iter()
            .any(|mixable| scripts.iter().all(|script| mixable.contains(script)))
}

/// The scripts of a label's letters, sorted and each once. Digits, hyphens and marks (the scripts Common and
/// Inherited) have none of their own.
fn scripts(label: &[char]) -> Vec<Script> {
    let script_of = CodePointMapData::<Script>::new();
    let mut scripts: Vec<Script> = label
        .iter()
        .map(|&character| script_of.get(character))
        .filter(|script| *script != Script::Common && *script != Script::Inherited)
        .collect();
    scripts.sort_unstable();
    scripts.dedup();
    scripts
}

/// Whether a label is written in the one script, other than Latin, of its top-level domain, as `сосо` in
/// `сосо.рф`: there, looking like ASCII is no reason to hide it, as browsers don't either.
fn shares_its_script_with(label: &[char], top_level_domain: &[char]) -> bool {
    let scripts = scripts(label);
    scripts.len() == 1 && scripts[0] != Script::Latin && scripts == self::scripts(top_level_domain)
}

/// Whether a label beyond ASCII could be taken for an ASCII one: its skeleton (UTS #39, section 4) is ASCII.
fn looks_like_ascii(label: &[char]) -> bool {
    let label: String = label.iter().collect();
    unicode_security::skeleton(&label).all(|character| character.is_ascii())
}

/// U+2800, a Braille cell without dots: a symbol (So) that shows as a space.
const BLANK_BRAILLE_PATTERN: char = '\u{2800}';

/// Whether a character can't be seen or changes how the text around it is shown: a control character (Unicode's
/// general category Cc), a format character such as a zero-width space, a byte order mark or a bidi override (Cf),
/// a line or paragraph separator (Zl, Zp), a character Unicode lets a renderer leave out
/// (`Default_Ignorable_Code_Point`), such as a Hangul filler, a variation selector or the combining grapheme
/// joiner, or the blank Braille pattern.
fn is_invisible(character: char) -> bool {
    character == BLANK_BRAILLE_PATTERN
        || CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(character)
        || matches!(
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
    if local.len() > 64 || (!quoted && local.chars().any(char::is_whitespace)) {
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

/// Shows only the local part's first character and the domain, `EmailAddress("t…@laravel.com")`: an address is
/// personal data, and debug output ends up in logs.
impl fmt::Debug for EmailAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (local, domain) = self.address.rsplit_once('@').unwrap_or_default();
        let first = local.chars().next().unwrap_or_default();
        write!(f, "EmailAddress(\"{first}…@{domain}\")")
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
    fn a_label_mixing_scripts_stays_in_ascii() {
        for (text, shown) in [
            ("p\u{430}ypal@\u{430}pple.com", "p\u{430}ypal@xn--pple-43d.com"),
            ("a@xn--pple-43d.com", "a@xn--pple-43d.com"),
            ("a@p\u{430}ypal.com", "a@xn--pypal-4ve.com"),
            ("a@\u{3b1}lpha.com", "a@xn--lpha-zld.com"),
        ] {
            let address = parse(text);
            assert_eq!(address.as_str(), shown, "{text:?}");
            assert_eq!(address.to_string(), shown, "{text:?}");
            assert_eq!(
                serde_json::to_string(&address).unwrap(),
                format!("\"{shown}\""),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_label_that_looks_like_an_ascii_one_stays_in_ascii() {
        for text in [
            "a@раураӏ.com",
            "a@аррӏе.com",
            "a@xn--80ak6aa92e.com",
            "a@рау.com",
            "a@ехсе.com",
            "a@ı.com",
            "a@сосо.com",
        ] {
            let address = parse(text);
            assert!(address.as_str().is_ascii(), "{text:?} shows as {:?}", address.as_str());
            assert_eq!(address.as_str(), address.as_ascii(), "{text:?}");
        }
    }

    #[test]
    fn a_label_that_looks_like_ascii_stays_in_ascii_under_a_top_level_domain_of_another_script() {
        assert_eq!(parse("a@сосо.ελ").as_str(), "a@xn--n1aahb.ελ");
        assert_eq!(parse("a@ı.рф").as_str(), "a@xn--cfa.рф");
    }

    #[test]
    fn a_cyrillic_label_under_a_cyrillic_top_level_domain_is_shown_in_unicode_whatever_lies_between() {
        assert_eq!(parse("a@раураӏ.com.рф").as_str(), "a@раураӏ.com.рф");
    }

    #[test]
    fn a_label_in_one_script_or_a_mix_uts_39_allows_is_shown_in_unicode() {
        for text in [
            "info@сосо.рф",
            "info@рау.рф",
            "info@bücher.de",
            "info@пример.рф",
            "info@例え.テスト",
            "info@日本語ドメイン.jp",
            "info@한국어도메인.kr",
            "info@中文域名.cn",
            "info@bücher-2024.de",
            "info@bücher.пример.рф",
            "info@пр\u{301}имер.рф",
        ] {
            assert_eq!(parse(text).as_str(), text, "{text:?}");
        }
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
            "taylor\u{a0}otwell@laravel.com",
            "taylor\u{3000}otwell@laravel.com",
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
            "taylor\u{3164}@laravel.com",
            "taylor\u{115f}@laravel.com",
            "taylor\u{34f}@laravel.com",
            "taylor\u{fe0f}@laravel.com",
            "taylor\u{2800}@laravel.com",
            &long_local,
            &long_address,
        ] {
            assert_eq!(EmailAddress::parse(text), Err(ParseError::EmailAddress), "{text:?}");
        }
    }

    #[test]
    fn debug_output_keeps_the_local_part_out() {
        assert_eq!(
            format!("{:?}", parse("Taylor@Bücher.DE")),
            "EmailAddress(\"T…@bücher.de\")"
        );
        assert_eq!(
            format!("{:?}", parse("\"a@b\"@laravel.com")),
            "EmailAddress(\"\"…@laravel.com\")"
        );
    }

    #[test]
    fn an_address_of_254_characters_is_the_longest() {
        let text = format!("ta@{}.com", vec!["a".repeat(61); 4].join("."));
        assert_eq!(text.len(), 254);
        assert_eq!(parse(&text).as_str(), text);
        assert_eq!(
            EmailAddress::parse(&text.replacen("ta@", "tay@", 1)),
            Err(ParseError::EmailAddress)
        );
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
