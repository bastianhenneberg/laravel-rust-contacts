//! What a text someone writes may hold: no control characters, which a database may refuse (PostgreSQL can't store
//! NUL) and a terminal or another program may act on, and in a name no character that turns the text around.

use laravel::validation::{Field, RuleError, ValidationRule};

use crate::messages::{NAME_TURNED_AROUND, TEXT_CONTROL_CHARACTER};

/// The rule of a text field, by what the field holds.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Text {
    /// A name of a person or an organization: one line, without characters that change the direction it reads in.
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
        if matches!(self, Self::Name) && text.chars().any(turns_around) {
            return Err(field.reject(NAME_TURNED_AROUND));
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
}
