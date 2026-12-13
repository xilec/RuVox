//! Compatibility forms of the characters a pasted math page carries: letterlike
//! letters (`ℝ`, `ℕ`, `ℤ`, …), super/subscripts (`ⁿ`, `²`, `₁`, `⁻¹`) and vulgar
//! fractions (`½`, `⅓`).
//!
//! Each one is a letter, a digit or a sign written in a compatibility form. The
//! pipeline spells its reading here instead of mapping it to the base character:
//! a replacement is frozen for the later phases — their matchers skip it — so an
//! `ℝ` mapped to `R` would never reach the Latin phase.
//!
//! The fraction reading stays context-aware: a fraction that follows a digit
//! belongs to the numeric phase, which reads `3½` as «три с половиной».

/// How a compatibility form is read.
pub enum Reading {
    /// A fixed Russian name: a letterlike letter or a sign.
    Word(&'static str),
    /// A digit, read by the numeric layer's own table.
    Digit(char),
    /// A fraction, spoken only when it does not follow a digit.
    Fraction(&'static str),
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
    ('½', Reading::Fraction("одна вторая")),
    ('¼', Reading::Fraction("одна четвёртая")),
    ('¾', Reading::Fraction("три четвёртых")),
    ('⅓', Reading::Fraction("одна третья")),
    ('⅔', Reading::Fraction("две третьих")),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_has_one_reading() {
        let mut seen: Vec<char> = GLYPHS.iter().map(|(glyph, _)| *glyph).collect();
        let count = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), count, "a glyph is listed twice");
        for (glyph, reading) in GLYPHS {
            let named = match reading {
                Reading::Word(word) | Reading::Fraction(word) => !word.is_empty(),
                Reading::Digit(digit) => digit.is_ascii_digit(),
            };
            assert!(named, "{glyph:?} has no reading");
        }
    }
}
