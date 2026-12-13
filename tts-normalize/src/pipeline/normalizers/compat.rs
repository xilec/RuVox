//! Compatibility forms of the characters a pasted math page carries: letterlike
//! letters (`ℝ`, `ℕ`, `ℤ`, …), super/subscripts (`ⁿ`, `²`, `₁`, `⁻¹`) and vulgar
//! fractions (`½`, `⅓`, `⅛`, …).
//!
//! Each one is a letter, a digit or a sign written in a compatibility form. The
//! pipeline spells its reading here instead of mapping it to the base character:
//! a replacement is frozen for the later phases — their matchers skip it — so an
//! `ℝ` mapped to `R` would never reach the Latin phase.
//!
//! The fraction reading stays context-aware: a fraction that follows a
//! standalone number belongs to the numeric phase, which reads `3½` as a mixed
//! fraction; a fraction glued to a letter (`a3½`) is an identifier that phase
//! declines and is spoken here instead.

use std::collections::HashMap;
use std::sync::OnceLock;

/// How a compatibility form is read.
pub enum Reading {
    /// A fixed Russian name: a letterlike letter or a sign.
    Word(&'static str),
    /// A digit, read by the numeric layer's own table.
    Digit(char),
    /// A vulgar fraction, read by the numeric layer's fraction words; the
    /// denominator stays in one home instead of being spelled again here.
    Fraction { numerator: u64, denominator: u64 },
}

/// The compatibility forms the phase rewrites, with their readings.
pub const GLYPHS: &[(char, Reading)] = &[
    ('ℝ', Reading::Word("эр")),
    ('ℕ', Reading::Word("эн")),
    ('ℤ', Reading::Word("зэ")),
    ('ℚ', Reading::Word("ку")),
    ('ℂ', Reading::Word("цэ")),
    ('ℍ', Reading::Word("аш")),
    ('ℙ', Reading::Word("пэ")),
    ('ⁿ', Reading::Word("эн")),
    ('ⁱ', Reading::Word("и")),
    ('⁰', Reading::Digit('0')),
    ('¹', Reading::Digit('1')),
    ('²', Reading::Digit('2')),
    ('³', Reading::Digit('3')),
    ('⁴', Reading::Digit('4')),
    ('⁵', Reading::Digit('5')),
    ('⁶', Reading::Digit('6')),
    ('⁷', Reading::Digit('7')),
    ('⁸', Reading::Digit('8')),
    ('⁹', Reading::Digit('9')),
    ('₀', Reading::Digit('0')),
    ('₁', Reading::Digit('1')),
    ('₂', Reading::Digit('2')),
    ('₃', Reading::Digit('3')),
    ('₄', Reading::Digit('4')),
    ('₅', Reading::Digit('5')),
    ('₆', Reading::Digit('6')),
    ('₇', Reading::Digit('7')),
    ('₈', Reading::Digit('8')),
    ('₉', Reading::Digit('9')),
    ('⁺', Reading::Word("плюс")),
    ('⁻', Reading::Word("минус")),
    ('⁼', Reading::Word("равно")),
    ('₊', Reading::Word("плюс")),
    ('₋', Reading::Word("минус")),
    ('₌', Reading::Word("равно")),
    (
        '½',
        Reading::Fraction {
            numerator: 1,
            denominator: 2,
        },
    ),
    (
        '¼',
        Reading::Fraction {
            numerator: 1,
            denominator: 4,
        },
    ),
    (
        '¾',
        Reading::Fraction {
            numerator: 3,
            denominator: 4,
        },
    ),
    (
        '⅐',
        Reading::Fraction {
            numerator: 1,
            denominator: 7,
        },
    ),
    (
        '⅑',
        Reading::Fraction {
            numerator: 1,
            denominator: 9,
        },
    ),
    (
        '⅒',
        Reading::Fraction {
            numerator: 1,
            denominator: 10,
        },
    ),
    (
        '⅓',
        Reading::Fraction {
            numerator: 1,
            denominator: 3,
        },
    ),
    (
        '⅔',
        Reading::Fraction {
            numerator: 2,
            denominator: 3,
        },
    ),
    (
        '⅕',
        Reading::Fraction {
            numerator: 1,
            denominator: 5,
        },
    ),
    (
        '⅖',
        Reading::Fraction {
            numerator: 2,
            denominator: 5,
        },
    ),
    (
        '⅗',
        Reading::Fraction {
            numerator: 3,
            denominator: 5,
        },
    ),
    (
        '⅘',
        Reading::Fraction {
            numerator: 4,
            denominator: 5,
        },
    ),
    (
        '⅙',
        Reading::Fraction {
            numerator: 1,
            denominator: 6,
        },
    ),
    (
        '⅚',
        Reading::Fraction {
            numerator: 5,
            denominator: 6,
        },
    ),
    (
        '⅛',
        Reading::Fraction {
            numerator: 1,
            denominator: 8,
        },
    ),
    (
        '⅜',
        Reading::Fraction {
            numerator: 3,
            denominator: 8,
        },
    ),
    (
        '⅝',
        Reading::Fraction {
            numerator: 5,
            denominator: 8,
        },
    ),
    (
        '⅞',
        Reading::Fraction {
            numerator: 7,
            denominator: 8,
        },
    ),
];

/// The reading of a compatibility form, `None` for an ordinary character.
pub fn reading(character: char) -> Option<&'static Reading> {
    static READINGS: OnceLock<HashMap<char, &'static Reading>> = OnceLock::new();
    READINGS
        .get_or_init(|| {
            GLYPHS
                .iter()
                .map(|(glyph, reading)| (*glyph, reading))
                .collect()
        })
        .get(&character)
        .copied()
}

/// Whether the digits before `end` are a plain integer the numeric phase reads
/// together with a trailing vulgar fraction (`3½` reads «три с половиной»).
///
/// A decimal does not qualify: the numeric phase stops after the fraction
/// (`12,5` and `12.5` break before the half glyph), so the glyph would be left
/// to the engine. `false` sends it through the compatibility reading instead.
pub fn number_ends_at(text: &str, end: usize) -> bool {
    let mut start = end;
    let mut digits = false;
    let mut decimal = false;
    for (position, character) in text[..end].char_indices().rev() {
        if character.is_ascii_digit() {
            digits = true;
            start = position;
        } else if (character == '.' || character == ',') && digits {
            decimal = true;
            start = position;
        } else {
            break;
        }
    }
    if !digits || decimal {
        return false;
    }
    !text[..start]
        .chars()
        .next_back()
        .is_some_and(|previous| previous.is_alphanumeric() || previous == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_case::test_case;

    #[test]
    fn every_glyph_has_one_reading() {
        let mut seen: Vec<char> = GLYPHS.iter().map(|(glyph, _)| *glyph).collect();
        let count = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), count, "a glyph is listed twice");
        for (glyph, reading) in GLYPHS {
            let named = match reading {
                Reading::Word(word) => !word.is_empty(),
                Reading::Digit(digit) => digit.is_ascii_digit(),
                Reading::Fraction {
                    numerator,
                    denominator,
                } => *numerator < *denominator && *denominator > 1,
            };
            assert!(named, "{glyph:?} has no reading");
        }
    }

    #[test]
    fn every_vulgar_fraction_is_listed() {
        let fractions = "½¼¾⅐⅑⅒⅓⅔⅕⅖⅗⅘⅙⅚⅛⅜⅝⅞";
        for glyph in fractions.chars() {
            assert!(
                matches!(reading(glyph), Some(Reading::Fraction { .. })),
                "{glyph:?} is missing from the table"
            );
        }
    }

    #[test_case("3" => true; "standalone")]
    // A decimal keeps the fraction away from the numeric phase: `parse_number`
    // stops after "12,5", so the half would be left to the engine.
    #[test_case("12.5" => false; "dot_decimal")]
    #[test_case("12,5" => false; "comma_decimal")]
    #[test_case("a12,5" => false; "identifier_decimal")]
    #[test_case("3." => false; "trailing_dot")]
    #[test_case("1e3" => false; "exponent")]
    #[test_case("a3" => false; "identifier")]
    #[test_case("_3" => false; "underscore")]
    #[test_case("" => false; "empty")]
    fn number_standalone(text: &str) -> bool {
        number_ends_at(text, text.len())
    }
}
