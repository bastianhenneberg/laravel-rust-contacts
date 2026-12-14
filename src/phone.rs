use std::fmt;

use phonenumber::metadata::DATABASE;
use phonenumber::{Mode, country};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{CountryCode, ParseError};

/// More characters than any phone number written by hand, as libphonenumber's own limit.
const LONGEST_INPUT: usize = 250;

/// A phone number in use, in E.164 form for comparing and finding it, and in international form for showing it.
///
/// It is read the way people write numbers: with spaces, dashes, brackets and a trunk prefix such as Germany's `0`,
/// also in the form `+49 (0) 40 …`. A number without its country code belongs to the default country. Whether the
/// number exists in its numbering plan, and how it is grouped, comes from the metadata of Google's libphonenumber.
///
/// ```
/// use laravel_rust_contacts::{CountryCode, PhoneNumber};
///
/// let germany = CountryCode::parse("DE")?;
/// let number = PhoneNumber::parse("040 1234 5678", germany)?;
///
/// assert_eq!(number.e164(), "+494012345678");
/// assert_eq!(number.display(), "+49 40 12345678");
/// assert_eq!(number, PhoneNumber::parse("+49 (0) 40 1234-5678", germany)?);
/// # Ok::<(), laravel_rust_contacts::ParseError>(())
/// ```
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhoneNumber {
    e164: String,
    extension: Option<String>,
    display: String,
    uri: String,
}

impl PhoneNumber {
    /// Reads a phone number. A number without its country code belongs to `default_country`.
    ///
    /// # Errors
    ///
    /// - [`ParseError::PhoneNumber`] for text that isn't a phone number, and for a number that its numbering plan
    ///   doesn't have, such as one too short or too long.
    /// - [`ParseError::PhoneNumberWithoutCountry`] for a number without its country code when `default_country` has
    ///   no numbering plan of its own, such as Antarctica (`AQ`).
    pub fn parse(text: &str, default_country: CountryCode) -> Result<Self, ParseError> {
        let text = &readable(text)?;
        let mut numbers = Vec::new();
        let mut first_error = None;
        for reading in readings(text, default_country) {
            let number = match reading {
                Reading::National => numbering_plan(default_country)
                    .and_then(|plan| Self::from_parsed(phonenumber::parse(Some(plan), text))),
                Reading::International(international) => Self::from_parsed(phonenumber::parse(None, international)),
            };
            match number {
                Ok(number) if !numbers.contains(&number) => numbers.push(number),
                Ok(_) => {}
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        match numbers.len() {
            1 => Ok(numbers.remove(0)),
            0 => Err(first_error.unwrap_or(ParseError::PhoneNumber)),
            _ => Err(ParseError::PhoneNumberAmbiguous),
        }
    }

    /// Reads a number written with its country code, as `+49 40 123456` or as the `tel:` URI of RFC 3966 that
    /// serde writes, `tel:+4940123456;ext=12`, grouped or not.
    ///
    /// # Errors
    ///
    /// - [`ParseError::PhoneNumberWithoutCountry`] for a number that doesn't start with `+` or `tel:+`.
    /// - [`ParseError::PhoneNumber`] for text that isn't a phone number in use, as with [`PhoneNumber::parse`].
    pub fn parse_international(text: &str) -> Result<Self, ParseError> {
        let text = &readable(text)?;
        if !(text.starts_with('+') || text.starts_with("tel:+")) {
            return Err(ParseError::PhoneNumberWithoutCountry);
        }
        Self::from_parsed(phonenumber::parse(None, text))
    }

    fn from_parsed(parsed: Result<phonenumber::PhoneNumber, phonenumber::ParseError>) -> Result<Self, ParseError> {
        let Ok(number) = parsed else {
            return Err(ParseError::PhoneNumber);
        };
        let e164 = number.format().mode(Mode::E164).to_string();
        let Some(in_use) = in_use(&e164) else {
            return Err(ParseError::PhoneNumber);
        };
        let international = in_use.format().mode(Mode::International).to_string();
        // phonenumber 0.3.10 makes an empty extension of an `x`, `ext.` or `#` without digits after it.
        let extension = number
            .extension()
            .map(ToString::to_string)
            .filter(|extension| !extension.is_empty());

        Ok(Self {
            display: match &extension {
                Some(extension) => format!("{international} ext. {extension}"),
                None => international,
            },
            uri: match &extension {
                Some(extension) => format!("tel:{e164};ext={extension}"),
                None => format!("tel:{e164}"),
            },
            extension,
            e164,
        })
    }

    /// The number in E.164 form, `+` and digits only, such as `+494012345678`: how two numbers are compared and
    /// found. An extension isn't part of it.
    #[must_use]
    pub fn e164(&self) -> &str {
        &self.e164
    }

    /// The extension dialed after the number, such as `12` in `+1 650-253-0000 ext. 12`, when it was written as one.
    ///
    /// A German number with a direct-dial extension, `040 123456-12`, has none: there, `12` is part of the number.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        self.extension.as_deref()
    }

    /// The number in international form, grouped as its country does, with its extension: `+49 40 12345678`,
    /// `+1 650-253-0000 ext. 12`.
    #[must_use]
    pub fn display(&self) -> &str {
        &self.display
    }

    /// The number as a `tel:` URI of RFC 3966, in E.164 form and with its extension: `tel:+4940123456`,
    /// `tel:+16502530000;ext=12`. Without separators it stays the same when the metadata groups a number otherwise.
    #[must_use]
    pub fn uri(&self) -> &str {
        &self.uri
    }
}

/// The digits a stored number may hold of a word of a search, when the word looks like a part of a phone number:
/// digits, a leading `+`, and the `-` and `.` people group numbers with. A stored number is searched as its digits in
/// E.164 form, so the word is searched without `+`, `00` and its separators, and a word starting with the default
/// country's trunk prefix, such as Germany's `0` in `040`, also with the country code in its place, `4940`.
pub(crate) fn searched_numbers(word: &str, default_country: CountryCode) -> Vec<String> {
    let rest = word.strip_prefix('+').unwrap_or(word);
    let is_number = rest.chars().any(|character| character.is_ascii_digit())
        && rest
            .chars()
            .all(|character| character.is_ascii_digit() || matches!(character, '-' | '.'));
    if !is_number {
        return Vec::new();
    }
    let digits: String = rest.chars().filter(char::is_ascii_digit).collect();
    if rest.len() < word.len() {
        return vec![digits];
    }
    if let Some(after) = digits.strip_prefix("00") {
        return vec![after.to_owned()];
    }
    let national = DATABASE.by_id(default_country.as_str()).and_then(|plan| {
        let trunk = plan.national_prefix()?;
        Some(format!("{}{}", plan.country_code(), digits.strip_prefix(trunk)?))
    });
    [Some(digits), national].into_iter().flatten().collect()
}

/// The numbering plan of the country a number without its country code belongs to.
fn numbering_plan(default_country: CountryCode) -> Result<country::Id, ParseError> {
    let Ok(plan) = default_country.as_str().parse() else {
        return Err(ParseError::PhoneNumberWithoutCountry);
    };
    Ok(plan)
}

/// The text without the spaces around it, unless it is longer than any phone number written by hand. An extension
/// written as RFC 3966 does, `;ext=12`, is written ` ext. 12`: phonenumber 0.3.10 reads the first only after a
/// grouped number, `tel:+1-650-253-0000;ext=12`, and the second after any.
fn readable(text: &str) -> Result<String, ParseError> {
    let text = text.trim();
    if text.chars().count() > LONGEST_INPUT {
        return Err(ParseError::PhoneNumber);
    }
    match text.split_once(";ext=") {
        Some((number, extension)) if extension.starts_with(|character: char| character.is_ascii_digit()) => {
            Ok(format!("{number} ext. {extension}"))
        }
        _ => Ok(text.to_owned()),
    }
}

/// One way to read a number: in the default country's numbering plan, or after a `+`.
enum Reading {
    National,
    International(String),
}

/// The ways a number can be read. One with a `+` is read after it; one after the default country's international
/// prefix, such as `0039 …` in Germany or `011 39 …` in the United States, as if a `+` stood there; any other in the
/// default country. A number after a `+` is read without the default country, because phonenumber 0.3.10 would drop
/// that country's trunk prefix from another country's number: `0039 06 …` from Germany would become `+39 6 …`. As
/// libphonenumber does, the number starts at its first digit or `+`, so `Tel. 0039 …` is one too.
///
/// A number starting with `00` is also read with `00` as `+`, the way much of the world dials. Where that is the
/// default country's prefix too, both readings are the same number; where it isn't, they may differ: Thailand's
/// `00[1-9]` takes a carrier's digit, and Indonesia's `00[89]` doesn't match `0064` at all.
fn readings(text: &str, default_country: CountryCode) -> Vec<Reading> {
    let number = text.trim_start_matches(|character: char| character != '+' && !character.is_ascii_digit());
    if number.starts_with('+') {
        return vec![Reading::International(number.to_owned())];
    }
    let digits: Vec<(usize, char)> = number
        .char_indices()
        .filter(|(_, character)| character.is_ascii_digit())
        .collect();
    let digits_only: String = digits.iter().map(|(_, digit)| digit).collect();
    let after_digits = |count: usize| {
        digits
            .get(count)
            .map(|(country_code_starts, _)| Reading::International(format!("+{}", &number[*country_code_starts..])))
    };
    let prefix = DATABASE
        .by_id(default_country.as_str())
        .and_then(|plan| plan.international_prefix())
        .and_then(|international_prefix| international_prefix.find(&digits_only))
        .filter(|found| found.start() == 0)
        .map(|found| found.end());
    let mut readings: Vec<Reading> = match prefix {
        Some(length) => after_digits(length).into_iter().collect(),
        None => vec![Reading::National],
    };
    if digits_only.starts_with("00") {
        readings.extend(after_digits(2));
    }
    readings
}

/// The number of an E.164 form, when it is a number in use that reads back as itself. Checking the form rather
/// than the parsed number catches phonenumber 0.3.10 dropping a trunk prefix the number can't do without: it then
/// hands out a form it refuses itself.
fn in_use(e164: &str) -> Option<phonenumber::PhoneNumber> {
    phonenumber::parse(None, e164)
        .ok()
        .filter(|number| phonenumber::is_valid(number) && number.format().mode(Mode::E164).to_string() == e164)
}

/// Shows only the first digits and the last two, `PhoneNumber("+49…78")`: a number is personal data, and debug
/// output ends up in logs.
impl fmt::Debug for PhoneNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let start = self.e164.get(..3).unwrap_or_default();
        let end = self.e164.get(self.e164.len().saturating_sub(2)..).unwrap_or_default();
        write!(f, "PhoneNumber(\"{start}…{end}\")")
    }
}

impl fmt::Display for PhoneNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display)
    }
}

/// Writes the number as its `tel:` URI, which keeps the extension and reads back without a default country.
impl Serialize for PhoneNumber {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.uri)
    }
}

/// Reads a number with its country code, as [`PhoneNumber::parse_international`] does: JSON has no default
/// country to give a number without one.
impl<'de> Deserialize<'de> for PhoneNumber {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse_international(&text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_searched_number_is_looked_for_as_its_stored_digits() {
        let germany = CountryCode::GERMANY;
        assert_eq!(searched_numbers("040", germany), ["040", "4940"]);
        assert_eq!(searched_numbers("040-123.456", germany), ["040123456", "4940123456"]);
        assert_eq!(searched_numbers("+4940", germany), ["4940"]);
        assert_eq!(searched_numbers("004940", germany), ["4940"]);
        assert_eq!(searched_numbers("123", germany), ["123"]);
        assert_eq!(searched_numbers("12", germany), ["12"]);
        assert_eq!(searched_numbers("+", germany), Vec::<String>::new());
        assert_eq!(searched_numbers("a1", germany), Vec::<String>::new());
        assert_eq!(searched_numbers("muller", germany), Vec::<String>::new());
    }

    #[test]
    fn a_country_without_trunk_prefix_searches_the_digits_alone() {
        let italy = CountryCode::parse("IT").unwrap();
        assert_eq!(searched_numbers("06123", italy), ["06123"]);
    }

    fn country(code: &str) -> CountryCode {
        CountryCode::parse(code).unwrap()
    }

    fn parse(text: &str, default: &str) -> PhoneNumber {
        PhoneNumber::parse(text, country(default)).unwrap()
    }

    #[test]
    fn reads_a_national_number_in_the_default_country() {
        let number = parse("040 123456", "DE");
        assert_eq!(number.e164(), "+4940123456");
        assert_eq!(number.display(), "+49 40 123456");
        assert_eq!(number.extension(), None);
    }

    #[test]
    fn every_way_of_writing_a_number_finds_the_same_one() {
        let expected = parse("040 123456", "DE");
        for text in [
            "+49 40 123456",
            "+49 (0) 40 123456",
            "+49(0)40/123456",
            "0049 40 123456",
            "(040) 12 34 56",
            "040-123456",
            "040 / 123 456",
            "+4940123456",
            "\u{a0}+49 40 123456 ",
        ] {
            assert_eq!(
                PhoneNumber::parse(text, country("DE")),
                Ok(expected.clone()),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_number_with_its_country_code_ignores_the_default_country() {
        assert_eq!(parse("+49 40 123456", "US").e164(), "+4940123456");
        assert_eq!(parse("+1 650 253 0000", "DE").display(), "+1 650-253-0000");
    }

    #[test]
    fn the_default_country_decides_a_national_number() {
        assert_eq!(parse("01 42 68 53 00", "FR").e164(), "+33142685300");
        assert_eq!(parse("020 7946 0958", "GB").e164(), "+442079460958");
        assert_eq!(parse("01 234 5678", "AT").e164(), "+4312345678");
    }

    #[test]
    fn italy_keeps_its_leading_zero() {
        let number = parse("06 6982 1234", "IT");
        assert_eq!(number.e164(), "+390669821234");
        assert_eq!(number.display(), "+39 06 6982 1234");
        for default in ["DE", "US", "IT"] {
            assert_eq!(parse("+39 06 6982 1234", default), number, "{default}");
        }
    }

    #[test]
    fn the_default_countrys_trunk_prefix_stays_out_of_another_countrys_number() {
        assert_eq!(parse("+49 (0) 40 123456", "US").e164(), "+4940123456");
        assert_eq!(parse("+225 07 07 12 34 56", "DE").e164(), "+2250707123456");
        assert_eq!(parse("+33 (0)1 42 68 53 00", "GB").e164(), "+33142685300");
    }

    #[test]
    fn the_default_countrys_international_prefix_is_read_as_a_plus() {
        for (text, default, e164) in [
            ("0039 02 1234 5678", "DE", "+390212345678"),
            ("0039 06 6982 1234", "CH", "+390669821234"),
            ("00241 06 03 12 34", "DE", "+24106031234"),
            ("00225 01 23 45 6789", "DE", "+2250123456789"),
            ("00378 0549 886377", "AT", "+3780549886377"),
            ("011 39 02 1234 5678", "US", "+390212345678"),
            ("0011 39 02 1234 5678", "AU", "+390212345678"),
            ("(0049) 40 123456", "DE", "+4940123456"),
            ("0049 (0) 40 123456", "DE", "+4940123456"),
            ("00 39 06 6982 1234", "DE", "+390669821234"),
            ("(0039) 02 1234 5678", "DE", "+390212345678"),
            ("00-39-02-1234-5678", "DE", "+390212345678"),
            ("Tel. 0039 02 1234 5678", "DE", "+390212345678"),
            ("Tel. +39 06 6982 1234", "DE", "+390669821234"),
        ] {
            assert_eq!(parse(text, default).e164(), e164, "{text:?} from {default}");
        }
    }

    #[test]
    fn every_example_number_of_the_metadata_reads_back_however_it_is_dialed() {
        let mut checked = 0;
        for plan in DATABASE.iter() {
            let descriptors = plan.descriptors();
            for descriptor in [descriptors.fixed_line(), descriptors.mobile()].into_iter().flatten() {
                let Some(example) = descriptor.example() else { continue };
                let e164 = format!("+{}{example}", plan.country_code());
                let number = parse(&e164, "AQ");
                assert_eq!(
                    PhoneNumber::parse_international(number.uri()),
                    Ok(number.clone()),
                    "{e164}"
                );
                let with_extension = parse(&format!("{e164} ext. 12"), "AQ");
                for number in [&number, &with_extension] {
                    let json = serde_json::to_string(number).unwrap();
                    assert_eq!(&serde_json::from_str::<PhoneNumber>(&json).unwrap(), number, "{json}");
                }
                let international = number.display().to_owned();
                for (text, default) in [
                    (international.clone(), "AQ"),
                    (international.replacen('+', "00", 1), "DE"),
                    (international.replacen('+', "011 ", 1), "US"),
                ] {
                    assert_eq!(parse(&text, default).e164(), e164, "{text:?} from {default}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 1400, "{checked}");
    }

    #[test]
    fn a_number_dialed_with_00_where_the_prefix_takes_a_carriers_digit_is_refused_when_it_could_be_two() {
        for (text, default) in [
            ("00 420 212 345 678", "TH"),
            ("00 420 212 345 678", "SG"),
            ("00 420 212 345 678", "KH"),
            ("00 1 649-712-1234", "BO"),
            ("00 64 3 234 5678", "ID"),
            ("00 93 23 456 7890", "HK"),
        ] {
            assert_eq!(
                PhoneNumber::parse(text, country(default)),
                Err(ParseError::PhoneNumberAmbiguous),
                "{text:?} from {default}"
            );
        }
    }

    #[test]
    fn a_number_dialed_with_00_or_a_carriers_prefix_is_read_when_only_one_reading_is_a_number() {
        for (text, default, e164) in [
            ("001 49 30 1234567", "TH", "+49301234567"),
            ("008 64 3 234 5678", "ID", "+6432345678"),
            ("0014 39 02 1234 5678", "BR", "+390212345678"),
            ("00 49 30 1234567", "TH", "+49301234567"),
        ] {
            assert_eq!(parse(text, default).e164(), e164, "{text:?} from {default}");
        }
    }

    #[test]
    fn a_national_number_starting_with_zeros_isnt_an_international_prefix() {
        assert_eq!(parse("040 123456", "DE").e164(), "+4940123456");
        assert_eq!(parse("030 1200 4567", "DE").e164(), "+493012004567");
        assert_eq!(
            PhoneNumber::parse("000 123456", country("DE")),
            Err(ParseError::PhoneNumber)
        );
    }

    #[test]
    fn what_it_stores_reads_back_as_itself() {
        for (text, default) in [
            ("040 123456", "DE"),
            ("06 6982 1234", "IT"),
            ("+1 650 253 0000 x12", "DE"),
        ] {
            let number = parse(text, default);
            assert!(in_use(number.e164()).is_some(), "{text:?}");
            assert_eq!(
                PhoneNumber::parse(number.e164(), country("AQ")).map(|n| n.e164),
                Ok(number.e164.clone())
            );
        }
        assert!(in_use("+359008001887004").is_none());
        assert!(in_use("+39669821234").is_none());
        assert!(in_use("+4912").is_none());
    }

    #[test]
    fn a_number_whose_e164_form_doesnt_read_back_is_refused() {
        for (text, default) in [
            ("+3590-00080018870/04", "BG"),
            ("+8(]((1(000066]ANY2~2599*G", "DE"),
            ("+49 000 830 468 2065", "DE"),
        ] {
            assert_eq!(
                PhoneNumber::parse(text, country(default)),
                Err(ParseError::PhoneNumber),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_german_direct_dial_extension_is_part_of_the_number() {
        let number = parse("+49 (0) 40 123456-12", "DE");
        assert_eq!(number.e164(), "+494012345612");
        assert_eq!(number.extension(), None);
        assert_eq!(number, parse("040 12345612", "DE"));
    }

    #[test]
    fn an_extension_written_as_one_is_kept_apart() {
        for text in [
            "+1 650 253 0000 ext. 12",
            "+1 650 253 0000 x12",
            "+1 (650) 253-0000 extension 12",
        ] {
            let number = parse(text, "DE");
            assert_eq!(number.e164(), "+16502530000", "{text:?}");
            assert_eq!(number.extension(), Some("12"), "{text:?}");
            assert_eq!(number.display(), "+1 650-253-0000 ext. 12", "{text:?}");
        }
        assert_ne!(parse("+1 650 253 0000 x12", "DE"), parse("+1 650 253 0000", "DE"));
    }

    #[test]
    fn a_mobile_number() {
        let number = parse("0151 12345678", "DE");
        assert_eq!(number.e164(), "+4915112345678");
        assert_eq!(number.display(), "+49 1511 2345678");
    }

    #[test]
    fn refuses_what_isnt_a_number_in_use() {
        for text in [
            "",
            "   ",
            "12",
            "+49 12",
            "abc",
            "040",
            "+999 123456789",
            "+49 40 1234567890123456",
        ] {
            assert_eq!(
                PhoneNumber::parse(text, country("DE")),
                Err(ParseError::PhoneNumber),
                "{text:?}"
            );
        }
    }

    #[test]
    fn refuses_text_longer_than_any_number() {
        let text = format!("+49 40 123456{}", " ".repeat(LONGEST_INPUT));
        assert_eq!(
            PhoneNumber::parse(&text, country("DE")),
            Ok(parse("+49 40 123456", "DE"))
        );
        let text = format!("+49 40{}123456", " ".repeat(LONGEST_INPUT));
        assert_eq!(PhoneNumber::parse(&text, country("DE")), Err(ParseError::PhoneNumber));
    }

    #[test]
    fn a_country_without_a_numbering_plan_needs_the_country_code() {
        assert_eq!(
            PhoneNumber::parse("040 123456", country("AQ")),
            Err(ParseError::PhoneNumberWithoutCountry)
        );
        assert_eq!(parse("+49 40 123456", "AQ").e164(), "+4940123456");
        assert_eq!(
            PhoneNumber::parse("+49 12", country("AQ")),
            Err(ParseError::PhoneNumber)
        );
    }

    #[test]
    fn every_assigned_country_can_be_the_default() {
        for code in crate::country::ASSIGNED {
            let result = PhoneNumber::parse("+49 40 123456", country(code));
            assert_eq!(result.map(|number| number.e164), Ok("+4940123456".to_owned()), "{code}");
        }
    }

    #[test]
    fn inputs_that_once_made_the_parser_panic_are_refused() {
        for (text, default) in [
            ("  2 22#:", "AQ"),
            ("003-836-4618x3001", "CH"),
            ("0xd2dc00a30027c9d5", "DE"),
            ("+", "DE"),
            ("+0", "DE"),
            ("x", "DE"),
            ("ext. 12", "US"),
            ("٠١٢٣٤٥٦٧٨٩", "EG"),
            ("+49 40 123456;ext=", "DE"),
        ] {
            assert!(
                PhoneNumber::parse(text, country(default)).is_err(),
                "{text:?} from {default}"
            );
        }
    }

    #[test]
    fn debug_output_keeps_most_of_the_number_out() {
        assert_eq!(
            format!("{:?}", parse("040 1234 5678 ext. 9", "DE")),
            "PhoneNumber(\"+49…78\")"
        );
    }

    #[test]
    fn the_limits_the_readme_names_hold() {
        for text in ["\u{ff10}\u{ff14}\u{ff10} 123456", "\u{660}\u{664}\u{660} 123456"] {
            assert_eq!(
                PhoneNumber::parse(text, country("DE")),
                Err(ParseError::PhoneNumber),
                "{text:?}"
            );
        }
        for text in [
            "tel:+49-40-123456;ext=12",
            "tel:+4940123456;ext=12",
            "+4940123456;ext=12",
        ] {
            assert_eq!(parse(text, "DE").extension(), Some("12"), "{text:?}");
        }
        assert_eq!(parse("+4940123456 ext. 12", "DE").extension(), Some("12"));
    }

    #[test]
    fn an_extension_marker_without_digits_is_no_extension() {
        for (text, default) in [
            ("+49 40 123456 ext.", "DE"),
            ("+49 40 123456 x", "DE"),
            ("040 123456 x", "DE"),
            ("+49 40 123456 #", "DE"),
            ("+1 650 253 0000 ext", "US"),
        ] {
            let number = parse(text, default);
            assert_eq!(number.extension(), None, "{text:?}");
            assert_eq!(
                number,
                parse(text.trim_end_matches(['x', '#', '.', 'e', 't', ' ']), default),
                "{text:?}"
            );
            assert!(!number.display().contains("ext"), "{text:?}");
            let json = serde_json::to_string(&number).unwrap();
            assert_eq!(serde_json::from_str::<PhoneNumber>(&json).unwrap(), number, "{text:?}");
        }
    }

    #[test]
    fn serde_writes_the_tel_uri_and_reads_it_back() {
        for (text, default, json) in [
            ("040 123456", "DE", "\"tel:+4940123456\""),
            ("+1 650-253-0000 ext. 12", "US", "\"tel:+16502530000;ext=12\""),
            ("0039 06 6982 1234", "DE", "\"tel:+390669821234\""),
        ] {
            let number = parse(text, default);
            assert_eq!(serde_json::to_string(&number).unwrap(), json, "{text:?}");
            assert_eq!(serde_json::from_str::<PhoneNumber>(json).unwrap(), number, "{text:?}");
        }
    }

    #[test]
    fn serde_reads_only_a_number_with_its_country_code() {
        assert_eq!(
            serde_json::from_str::<PhoneNumber>("\"+49 40 123456\"").unwrap(),
            parse("040 123456", "DE")
        );
        for json in ["\"040 123456\"", "\"tel:040123456\"", "\"+49 40\"", "\"\"", "12"] {
            assert!(serde_json::from_str::<PhoneNumber>(json).is_err(), "{json}");
        }
        assert_eq!(
            PhoneNumber::parse_international("040 123456"),
            Err(ParseError::PhoneNumberWithoutCountry)
        );
        assert_eq!(
            PhoneNumber::parse_international(&"+4".repeat(126)),
            Err(ParseError::PhoneNumber)
        );
    }
}
