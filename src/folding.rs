//! Text folded into the form a contact is sorted and found by.

use icu_properties::CodePointSetData;
use icu_properties::props::DefaultIgnorableCodePoint;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The text in lowercase, without accents, with `ß` as `ss`, without the characters that show nothing on their own
/// (Unicode's default ignorable code points, such as the zero width joiner), and with every other character that is
/// neither a letter, a digit nor one of `@`, `.`, `-` and `+` as a space: `Müller-Lüdenscheidt` and
/// `muller-ludenscheidt` fold alike, and so do `Ada` and `Ada` with a joiner in it.
///
/// The folded text holds none of the characters a `like` or `glob` pattern gives a meaning (`%`, `_`, `\`, `*`, `?`,
/// `[`), so a folded word may stand in a pattern as it is.
pub(crate) fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    let ignorable = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    for character in text
        .nfkd()
        .filter(|character| !is_combining_mark(*character) && !ignorable.contains(*character))
    {
        if character.is_alphanumeric() || matches!(character, '@' | '.' | '-' | '+') {
            match character {
                'ß' | 'ẞ' => folded.push_str("ss"),
                _ => folded.extend(character.to_lowercase()),
            }
        } else {
            folded.push(' ');
        }
    }
    folded
}

/// The text folded as German writes it without umlauts, `ä`, `ö` and `ü` as `ae`, `oe` and `ue`, so that a search for
/// `mueller` finds `Müller`; nothing when the text has no umlaut.
pub(crate) fn fold_umlauts(text: &str) -> Option<String> {
    let mut spelled = String::with_capacity(text.len());
    let mut changed = false;
    for character in text.nfc() {
        let replacement = match character {
            'ä' | 'Ä' => "ae",
            'ö' | 'Ö' => "oe",
            'ü' | 'Ü' => "ue",
            _ => {
                spelled.push(character);
                continue;
            }
        };
        spelled.push_str(replacement);
        changed = true;
    }
    changed.then(|| fold(&spelled))
}

/// The first `count` folded words of a text, each at most once and cut to `length` characters, in the order they first
/// appear: what a search looks for, whatever its text holds.
pub(crate) fn words(text: &str, count: usize, length: usize) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in fold(text).split_whitespace() {
        if words.len() == count {
            break;
        }
        let word: String = word.chars().take(length).collect();
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_joiner_folds_away_instead_of_parting_the_word() {
        assert_eq!(fold("A\u{200D}da Love\u{200C}lace"), "ada lovelace");
        assert_eq!(fold("Ada\u{FE0F}"), "ada");
    }

    #[test]
    fn case_accents_and_sharp_s_fold_away() {
        assert_eq!(fold("Müller"), "muller");
        assert_eq!(fold("MÜLLER"), "muller");
        assert_eq!(fold("Straße"), "strasse");
        assert_eq!(fold("STRAẞE"), "strasse");
        assert_eq!(fold("José Núñez"), "jose nunez");
        assert_eq!(fold("Ångström"), "angstrom");
    }

    #[test]
    fn compatibility_forms_fold_to_their_plain_letters() {
        assert_eq!(fold("ﬁsch"), "fisch");
        assert_eq!(fold("Ｍüller"), "muller");
    }

    #[test]
    fn letters_of_other_scripts_stay() {
        assert_eq!(fold("Иванов"), "иванов");
        assert_eq!(fold("山田"), "山田");
    }

    #[test]
    fn the_characters_of_addresses_and_numbers_stay() {
        assert_eq!(fold("Taylor@Bücher.de"), "taylor@bucher.de");
        assert_eq!(fold("+4940123456"), "+4940123456");
        assert_eq!(fold("Müller-Lüdenscheidt"), "muller-ludenscheidt");
    }

    #[test]
    fn pattern_characters_become_spaces() {
        assert_eq!(fold("a_b%c\\d*e?f[g]"), "a b c d e f g ");
        assert_eq!(fold("O'Brien"), "o brien");
    }

    #[test]
    fn umlauts_are_also_spelled_out() {
        assert_eq!(fold_umlauts("Müller").as_deref(), Some("mueller"));
        assert_eq!(fold_umlauts("ÄRGER Über Öl").as_deref(), Some("aerger ueber oel"));
        assert_eq!(fold_umlauts("Mu\u{308}ller").as_deref(), Some("mueller"));
        assert_eq!(fold_umlauts("Straße"), None);
        assert_eq!(fold_umlauts("José"), None);
    }

    #[test]
    fn words_are_folded_and_counted_once() {
        assert_eq!(words("  Müller  040 müller ", 10, 100), ["muller", "040"]);
        assert_eq!(words(" \t ", 10, 100), Vec::<String>::new());
        assert_eq!(words("%_", 10, 100), Vec::<String>::new());
    }

    #[test]
    fn words_keep_to_their_count_and_length() {
        assert_eq!(words("a b a c d", 3, 100), ["a", "b", "c"]);
        assert_eq!(words("Müllerstraße kurz", 10, 6), ["muller", "kurz"]);
        assert_eq!(words("abcdef abcxyz", 10, 3), ["abc"]);
    }
}
