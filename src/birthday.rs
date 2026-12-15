use std::fmt;
use std::str::FromStr;

use laravel::time::civil::Date;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ParseError;

/// A person's birthday as vCard's `BDAY` holds it (RFC 6350, section 6.2.5): a day of a month, and the year when it is
/// known.
///
/// It reads and writes the extended form of ISO 8601, `1985-04-12`, and without the year the form ISO 8601 and vCard
/// give a day of any year, `--04-12`; it also reads vCard's basic forms, `19850412` and `--0412`. A day that no
/// calendar has is refused: the 31st of April, or the 29th of February of a year that isn't a leap year. The 29th of
/// February without a year is a birthday.
///
/// ```
/// use laravel_rust_contacts::Birthday;
///
/// let birthday = Birthday::parse("1985-04-12")?;
/// assert_eq!((birthday.year(), birthday.month(), birthday.day()), (Some(1985), 4, 12));
/// assert_eq!(birthday, Birthday::parse("19850412")?);
///
/// let without_year = Birthday::parse("--02-29")?;
/// assert_eq!(without_year.year(), None);
/// assert_eq!(without_year.to_string(), "--02-29");
///
/// assert!(Birthday::parse("1985-02-29").is_err());
/// # Ok::<(), laravel_rust_contacts::ParseError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Birthday {
    year: Option<u16>,
    month: u8,
    day: u8,
}

impl Birthday {
    /// The earliest year of a birthday the address book takes: an earlier one is a slip, such as `0085` for 1985, not
    /// the birthday of a contact.
    pub const EARLIEST_YEAR: u16 = 1900;

    /// Reads a birthday, around which spaces are ignored.
    ///
    /// # Errors
    ///
    /// [`ParseError::Birthday`] for a text in none of the forms, a year of 0, or a day the month doesn't have.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let text = text.trim();
        let (year, rest) = match text.strip_prefix("--") {
            Some(rest) => (None, rest),
            None if text.len() == 10 => {
                let (year, rest) = text.split_at_checked(4).ok_or(ParseError::Birthday)?;
                (Some(year), rest.strip_prefix('-').ok_or(ParseError::Birthday)?)
            }
            None => {
                let (year, rest) = text.split_at_checked(4).ok_or(ParseError::Birthday)?;
                (Some(year), rest)
            }
        };
        let (month, day) = match rest.len() {
            5 => rest.split_once('-').ok_or(ParseError::Birthday)?,
            4 => rest.split_at_checked(2).ok_or(ParseError::Birthday)?,
            _ => return Err(ParseError::Birthday),
        };
        let year = year.map(digits).transpose()?;
        Self::new(year, digits(month)?, digits(day)?)
    }

    /// The birthday on `day` of `month` (1 to 12), in `year` when it is known.
    ///
    /// # Errors
    ///
    /// [`ParseError::Birthday`] for a year of 0 or above 9999, or a day the month doesn't have.
    pub fn new(year: Option<u16>, month: u8, day: u8) -> Result<Self, ParseError> {
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if year.is_none_or(is_leap_year) => 29,
            2 => 28,
            _ => return Err(ParseError::Birthday),
        };
        if !(1..=days).contains(&day) || year.is_some_and(|year| !(1..=9999).contains(&year)) {
            return Err(ParseError::Birthday);
        }
        Ok(Self { year, month, day })
    }

    /// The year, when it is known.
    #[must_use]
    pub const fn year(self) -> Option<u16> {
        self.year
    }

    /// The month, from 1 for January.
    #[must_use]
    pub const fn month(self) -> u8 {
        self.month
    }

    /// The day of the month, from 1.
    #[must_use]
    pub const fn day(self) -> u8 {
        self.day
    }

    /// Whether the birthday comes after `today`: a birthday without a year never does.
    #[must_use]
    pub fn is_after(self, today: Date) -> bool {
        self.year.is_some_and(|year| {
            (i32::from(year), i32::from(self.month), i32::from(self.day))
                > (
                    i32::from(today.year()),
                    i32::from(today.month()),
                    i32::from(today.day()),
                )
        })
    }

    /// The birthday in vCard's basic form, `19850412` or `--0412`, as RFC 6350's examples write it.
    pub(crate) fn basic(self) -> String {
        match self.year {
            Some(year) => format!("{year:04}{:02}{:02}", self.month, self.day),
            None => format!("--{:02}{:02}", self.month, self.day),
        }
    }
}

/// Two to four ASCII digits as a number.
fn digits<T: FromStr>(text: &str) -> Result<T, ParseError> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ParseError::Birthday);
    }
    text.parse().ok().ok_or(ParseError::Birthday)
}

/// Whether `year` of the Gregorian calendar has a 29th of February.
const fn is_leap_year(year: u16) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

impl FromStr for Birthday {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        Self::parse(text)
    }
}

/// `1985-04-12`, or `--04-12` without the year.
impl fmt::Display for Birthday {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.year {
            Some(year) => write!(f, "{year:04}-{:02}-{:02}", self.month, self.day),
            None => write!(f, "--{:02}-{:02}", self.month, self.day),
        }
    }
}

/// Shows nothing of the day: a birthday is personal data, and debug output ends up in logs.
impl fmt::Debug for Birthday {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Birthday(…)")
    }
}

impl Serialize for Birthday {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Birthday {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Birthday, ParseError> {
        Birthday::parse(text)
    }

    #[test]
    fn reads_the_extended_and_the_basic_form_of_rfc_6350() {
        let birthday = Birthday::new(Some(1985), 4, 12);
        assert_eq!(parse("1985-04-12"), birthday);
        assert_eq!(parse("19850412"), birthday);
        assert_eq!(parse(" 1985-04-12 "), birthday);
        assert_eq!(parse("--04-12"), Birthday::new(None, 4, 12));
        assert_eq!(parse("--0412"), Birthday::new(None, 4, 12));
    }

    #[test]
    fn writes_the_extended_form_and_for_vcard_the_basic_one() {
        let birthday = parse("1985-04-12").unwrap();
        assert_eq!(birthday.to_string(), "1985-04-12");
        assert_eq!(birthday.basic(), "19850412");
        let without_year = parse("--04-01").unwrap();
        assert_eq!(without_year.to_string(), "--04-01");
        assert_eq!(without_year.basic(), "--0401");
        assert_eq!(Birthday::new(Some(7), 1, 2).unwrap().to_string(), "0007-01-02");
    }

    #[test]
    fn the_29th_of_february_needs_a_leap_year_or_none() {
        parse("2000-02-29").unwrap();
        parse("2024-02-29").unwrap();
        parse("--02-29").unwrap();
        assert_eq!(parse("1900-02-29"), Err(ParseError::Birthday));
        assert_eq!(parse("2023-02-29"), Err(ParseError::Birthday));
    }

    #[test]
    fn refuses_a_day_no_calendar_has_and_any_other_text() {
        for text in [
            "",
            "1985",
            "1985-04",
            "1985-4-12",
            "1985-13-01",
            "1985-00-10",
            "1985-04-31",
            "1985-04-00",
            "0000-01-01",
            "--13-01",
            "--04-1",
            "---04-12",
            "1985/04/12",
            "12.04.1985",
            "+1985-04-12",
            "1985-04-12T00:00",
            "--04-١٢",
            "１９８５-04-12",
        ] {
            assert_eq!(parse(text), Err(ParseError::Birthday), "{text:?}");
        }
    }

    #[test]
    fn a_day_of_a_known_year_comes_after_another() {
        let today = Date::constant(2026, 12, 15);
        assert!(Birthday::new(Some(2026), 12, 16).unwrap().is_after(today));
        assert!(!Birthday::new(Some(2026), 12, 15).unwrap().is_after(today));
        assert!(!Birthday::new(None, 12, 31).unwrap().is_after(today));
    }

    #[test]
    fn debug_output_shows_nothing_of_the_day() {
        assert_eq!(format!("{:?}", parse("1985-04-12").unwrap()), "Birthday(…)");
    }
}
