//! What a text someone writes may hold: no control characters, which a database may refuse (PostgreSQL can't store
//! NUL) and a terminal or another program may act on, and in a name no character that turns the text around or that
//! can't be seen.

use icu_properties::props::{DefaultIgnorableCodePoint, GeneralCategory};
use icu_properties::{CodePointMapData, CodePointSetData};
use laravel::validation::{Field, RuleError, ValidationRule};

use crate::messages::{NAME_INVISIBLE_CHARACTER, NAME_TURNED_AROUND, TEXT_CONTROL_CHARACTER};

/// The rule of a text field, by what the field holds.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Text {
    /// A name of a person or an organization, or a person's job title: one line, without characters that change the
    /// direction it reads in or that can't be seen.
    Name,
    /// One line, such as a street or a function.
    Line,
    /// Lines, such as a note: line breaks and tabs, but no other control character.
    Lines,
}

impl Text {
    fn refuses(self, character: char) -> bool {
        character.is_control() && !(matches!(self, Self::Lines) && matches!(character, '\n' | '\r' | '\t'))
    }

    fn check(self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(text) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };
        if text.chars().any(|character| self.refuses(character)) {
            return Err(field.reject(TEXT_CONTROL_CHARACTER));
        }
        if matches!(self, Self::Name) {
            if text.chars().any(turns_around) {
                return Err(field.reject(NAME_TURNED_AROUND));
            }
            if text.chars().any(is_invisible) || shows_nothing(text) {
                return Err(field.reject(NAME_INVISIBLE_CHARACTER));
            }
        }
        Ok(())
    }
}

impl ValidationRule for Text {
    fn validate(&self, field: &Field<'_>) -> impl Future<Output = Result<(), RuleError>> + Send {
        std::future::ready(self.check(field))
    }

    /// The framework takes a text of only spaces, line breaks, tabs, NUL or a vertical tab for blank and checks no
    /// further: such a text is checked all the same.
    fn implicit(&self) -> bool {
        true
    }
}

/// The bidi embeddings, overrides and isolates of Unicode (U+202A to U+202E, U+2066 to U+2069): in a name, they make
/// it show as another one, such as `Müller` that reads `rellüM`.
fn turns_around(character: char) -> bool {
    matches!(character, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// A character a name doesn't need and that can't be seen, so that `Ada` with a zero width space in it would look like
/// `Ada` and yet be another name: a format character such as U+200B, U+2060 or U+FEFF, a line or paragraph
/// separator, or a Hangul filler, a letter only by category that shows as a blank. The zero width joiner and
/// non-joiner (U+200D, U+200C) stay: Persian and Indic names and emoji need them, as Unicode's identifiers allow them
/// (UAX #31, section 2.3).
fn is_invisible(character: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(character);
    (category == GeneralCategory::Format && !is_joiner(character))
        || matches!(
            category,
            GeneralCategory::LineSeparator | GeneralCategory::ParagraphSeparator
        )
        || matches!(character, '\u{115F}' | '\u{1160}' | '\u{3164}' | '\u{FFA0}')
}

/// The zero width non-joiner and joiner.
fn is_joiner(character: char) -> bool {
    matches!(character, '\u{200C}' | '\u{200D}')
}

/// Whether a text that isn't empty is made only of blanks and of characters that show nothing on their own, such as
/// the joiners or a variation selector (Unicode's default ignorable code points, UAX #44): a name that can't be seen.
fn shows_nothing(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().all(|character| {
            character.is_whitespace() || CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(character)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_holds_no_control_character_and_lines_hold_breaks_and_tabs() {
        for character in ['\0', '\u{1b}', '\u{7f}', '\u{85}', '\n', '\r', '\t'] {
            assert!(Text::Line.refuses(character), "{character:?}");
            assert!(Text::Name.refuses(character), "{character:?}");
        }
        for character in ['\n', '\r', '\t'] {
            assert!(!Text::Lines.refuses(character), "{character:?}");
        }
        for character in ['\0', '\u{1b}', '\u{7f}', '\u{85}', '\u{b}', '\u{c}'] {
            assert!(Text::Lines.refuses(character), "{character:?}");
        }
        assert!(!Text::Line.refuses('ü') && !Text::Line.refuses('\u{2028}'));
    }

    #[test]
    fn a_name_doesnt_turn_around() {
        for character in ['\u{202A}', '\u{202E}', '\u{2066}', '\u{2069}'] {
            assert!(turns_around(character), "{character:?}");
        }
        for character in ['\u{2029}', '\u{206A}', '\u{200F}', 'a'] {
            assert!(!turns_around(character), "{character:?}");
        }
    }

    #[test]
    fn a_name_holds_no_character_that_cant_be_seen_but_the_joiners() {
        for character in [
            '\u{200B}', '\u{2060}', '\u{FEFF}', '\u{00AD}', '\u{2028}', '\u{2029}', '\u{3164}', '\u{115F}',
        ] {
            assert!(is_invisible(character), "{character:?}");
        }
        for character in ['\u{200C}', '\u{200D}', '\u{FE0F}', 'a', 'ü', ' '] {
            assert!(!is_invisible(character), "{character:?}");
        }
    }

    #[test]
    fn a_name_of_joiners_and_blanks_shows_nothing() {
        assert!(shows_nothing("\u{200D}"));
        assert!(shows_nothing(" \u{200C} \u{FE0F}"));
        assert!(!shows_nothing(
            "\u{645}\u{6CC}\u{200C}\u{62E}\u{648}\u{627}\u{647}\u{645}"
        ));
        assert!(!shows_nothing("\u{1F469}\u{200D}\u{1F4BB}"));
        assert!(!shows_nothing(""));
    }
}
