use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ParseError;

/// A country as ISO 3166-1 alpha-2 names it, such as `DE`: one of the 249 codes the standard assigns.
///
/// It is read in any case and written in capitals. The country's name is left to whoever shows it, in the reader's
/// language, such as a browser with `Intl.DisplayNames`.
///
/// ```
/// use laravel_rust_contacts::CountryCode;
///
/// let germany = CountryCode::parse("de")?;
///
/// assert_eq!(germany.as_str(), "DE");
/// assert!(CountryCode::parse("XX").is_err());
/// # Ok::<(), laravel_rust_contacts::ParseError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CountryCode(&'static str);

impl CountryCode {
    /// Germany, the default country of a phone number without its country code until an application chooses another.
    pub(crate) const GERMANY: Self = Self("DE");

    /// Reads a code of ISO 3166-1 alpha-2 in any case, around which spaces are ignored.
    ///
    /// # Errors
    ///
    /// [`ParseError::CountryCode`] for anything but an assigned code, such as `XX`, the user-assigned `XK` or the
    /// alpha-3 code `DEU`.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let code = text.trim().to_ascii_uppercase();
        let Ok(at) = ASSIGNED.binary_search(&code.as_str()) else {
            return Err(ParseError::CountryCode);
        };
        Ok(Self(ASSIGNED[at]))
    }

    /// The code in capitals, such as `DE`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl FromStr for CountryCode {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        Self::parse(text)
    }
}

impl fmt::Display for CountryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Serialize for CountryCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for CountryCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// The codes ISO 3166-1 assigns, sorted, as the ISO 3166 Maintenance Agency publishes them (via Debian's iso-codes
/// 4.20.1).
pub(crate) const ASSIGNED: &[&str] = &[
    "AD", "AE", "AF", "AG", "AI", "AL", "AM", "AO", "AQ", "AR", "AS", "AT", "AU", "AW", "AX", "AZ", "BA", "BB", "BD",
    "BE", "BF", "BG", "BH", "BI", "BJ", "BL", "BM", "BN", "BO", "BQ", "BR", "BS", "BT", "BV", "BW", "BY", "BZ", "CA",
    "CC", "CD", "CF", "CG", "CH", "CI", "CK", "CL", "CM", "CN", "CO", "CR", "CU", "CV", "CW", "CX", "CY", "CZ", "DE",
    "DJ", "DK", "DM", "DO", "DZ", "EC", "EE", "EG", "EH", "ER", "ES", "ET", "FI", "FJ", "FK", "FM", "FO", "FR", "GA",
    "GB", "GD", "GE", "GF", "GG", "GH", "GI", "GL", "GM", "GN", "GP", "GQ", "GR", "GS", "GT", "GU", "GW", "GY", "HK",
    "HM", "HN", "HR", "HT", "HU", "ID", "IE", "IL", "IM", "IN", "IO", "IQ", "IR", "IS", "IT", "JE", "JM", "JO", "JP",
    "KE", "KG", "KH", "KI", "KM", "KN", "KP", "KR", "KW", "KY", "KZ", "LA", "LB", "LC", "LI", "LK", "LR", "LS", "LT",
    "LU", "LV", "LY", "MA", "MC", "MD", "ME", "MF", "MG", "MH", "MK", "ML", "MM", "MN", "MO", "MP", "MQ", "MR", "MS",
    "MT", "MU", "MV", "MW", "MX", "MY", "MZ", "NA", "NC", "NE", "NF", "NG", "NI", "NL", "NO", "NP", "NR", "NU", "NZ",
    "OM", "PA", "PE", "PF", "PG", "PH", "PK", "PL", "PM", "PN", "PR", "PS", "PT", "PW", "PY", "QA", "RE", "RO", "RS",
    "RU", "RW", "SA", "SB", "SC", "SD", "SE", "SG", "SH", "SI", "SJ", "SK", "SL", "SM", "SN", "SO", "SR", "SS", "ST",
    "SV", "SX", "SY", "SZ", "TC", "TD", "TF", "TG", "TH", "TJ", "TK", "TL", "TM", "TN", "TO", "TR", "TT", "TV", "TW",
    "TZ", "UA", "UG", "UM", "US", "UY", "UZ", "VA", "VC", "VE", "VG", "VI", "VN", "VU", "WF", "WS", "YE", "YT", "ZA",
    "ZM", "ZW",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sorted_and_complete() {
        assert!(ASSIGNED.is_sorted());
        assert_eq!(ASSIGNED.len(), 249);
        assert!(
            ASSIGNED
                .iter()
                .all(|code| code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()))
        );
    }

    #[test]
    fn reads_codes_in_any_case() {
        for text in ["DE", "de", "De", " dE "] {
            assert_eq!(CountryCode::parse(text).map(CountryCode::as_str), Ok("DE"), "{text:?}");
        }
        assert_eq!(CountryCode::parse("ax").map(CountryCode::as_str), Ok("AX"));
        assert_eq!(CountryCode::parse("ZW").map(CountryCode::as_str), Ok("ZW"));
    }

    #[test]
    fn refuses_what_iso_doesnt_assign() {
        for text in [
            "",
            "D",
            "DEU",
            "XX",
            "XK",
            "UK",
            "EU",
            "AA",
            "ZZ",
            "D3",
            "ÄE",
            "Deutschland",
            "D E",
        ] {
            assert_eq!(CountryCode::parse(text), Err(ParseError::CountryCode), "{text:?}");
        }
    }

    #[test]
    fn serde_writes_and_checks_the_code() {
        let germany = CountryCode::parse("de").unwrap();
        assert_eq!(serde_json::to_string(&germany).unwrap(), "\"DE\"");
        assert_eq!(serde_json::from_str::<CountryCode>("\"at\"").unwrap().as_str(), "AT");
        let error = serde_json::from_str::<CountryCode>("\"XX\"").unwrap_err();
        assert!(error.to_string().starts_with(ParseError::CountryCode.message()));
    }
}
