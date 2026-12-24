//! The package's messages and the German translation it brings: each message is there, under its English text.

use std::collections::BTreeSet;

use laravel_rust_contacts::{EXPORT_TOO_LARGE, PEOPLE_EXPORTED, ParseError};
use serde_json::{Map, Value};

/// The English texts of the package's messages, as `src/messages.rs` writes them.
fn messages() -> Vec<String> {
    include_str!("../src/messages.rs")
        .split("pub const ")
        .skip(1)
        .map(|message| {
            let text = message.split_once('"').expect("a message is a string").1;
            let text = &text[..text.find("\";").expect("a message ends")];
            let text = text.split("\\\n").map(str::trim_start).collect::<String>();
            text.replace("\\\\", "\\").replace("\\\"", "\"")
        })
        .collect()
}

fn german() -> Map<String, Value> {
    serde_json::from_str(include_str!("../lang/de.json")).expect("valid JSON")
}

/// A new message without a translation fails here, and so does the translation of one that is gone.
#[test]
fn every_message_is_translated_into_german() {
    let messages = messages();
    let german = german();

    assert_eq!(messages.len(), 44);
    assert_eq!(
        german.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        messages.iter().map(String::as_str).collect::<BTreeSet<_>>()
    );
    assert!(
        german
            .values()
            .all(|text| text.as_str().is_some_and(|text| !text.is_empty()))
    );
}

/// Two messages with the same English text would share one translation.
#[test]
fn every_message_is_one_of_its_own() {
    let messages = messages();

    assert_eq!(messages.iter().collect::<BTreeSet<_>>().len(), messages.len());
}

#[test]
fn every_error_of_a_value_is_one_of_the_messages() {
    let german = german();

    for error in [
        ParseError::Kind,
        ParseError::EmailAddress,
        ParseError::PhoneNumber,
        ParseError::PhoneNumberWithoutCountry,
        ParseError::PhoneNumberAmbiguous,
        ParseError::CountryCode,
        ParseError::ExportFormat,
        ParseError::Birthday,
        ParseError::WebAddress,
    ] {
        assert!(german.contains_key(error.message()), "{error:?}");
        assert_eq!(error.to_string(), error.message());
    }
}

/// The limit the message names is the one the export holds to, in both languages.
#[test]
fn the_export_names_its_limit() {
    let german = german();

    assert!(EXPORT_TOO_LARGE.contains("10,000") && PEOPLE_EXPORTED == 10_000);
    assert!(
        german[EXPORT_TOO_LARGE]
            .as_str()
            .is_some_and(|text| text.contains("10.000"))
    );
}
