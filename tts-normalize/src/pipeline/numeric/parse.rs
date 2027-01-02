//! Candidate scanner and parser for the numeric span layer.
//!
//! The scanner walks the text once and, at every position that can start a
//! numeric construct, tries to consume the whole construct — digits, the
//! separators that belong to them, and the words that belong to the expression
//! (units, currencies, scale words, month names, reference prefixes). The
//! parser does not classify: it records the shape and leaves the reading to
//! [`super::read`], so a construct is either consumed whole or not at all.

use super::context::is_cyrillic;
use super::lexicon::{self, Currency, DEGREE, DEGREE_CELSIUS, Reference, Scale, UNIT_TOKENS, Unit};
use super::markers;

/// First year the layer reads as a calendar year.
pub(crate) const YEAR_MIN: u64 = 1000;
/// Last year the layer reads as a calendar year.
pub(crate) const YEAR_MAX: u64 = 2199;

/// Whether `value` is a calendar year the layer reads as an ordinal.
pub(crate) fn is_year(value: u64) -> bool {
    (YEAR_MIN..=YEAR_MAX).contains(&value)
}

/// A word that turns a four-digit value into a calendar year.
///
/// The vocabulary lives in one enum: the scanner (which consumes the word after
/// a date or a range) and the reader (which selects the case from it) match on
/// the same variants, so a form cannot be supported by one side and forgotten
/// by the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum YearWord {
    /// "год" — nominative singular.
    Nominative,
    /// "года" — genitive singular.
    Genitive,
    /// "году" — dative or prepositional singular, chosen by the preposition.
    Dative,
    /// "годом" — instrumental singular.
    Instrumental,
    /// "годе" — prepositional singular.
    Prepositional,
    /// "годы" — nominative plural, the closing word of a year range.
    Plural,
    /// "годов" — genitive plural.
    PluralGenitive,
    /// "годах" — prepositional plural.
    PluralPrepositional,
    /// "г." — the abbreviation after a date or a year.
    Abbreviation,
    /// "гг." — the range abbreviation.
    RangeAbbreviation,
}

impl YearWord {
    /// The form a token names, without punctuation and case-insensitively.
    fn from_token(token: &str) -> Option<Self> {
        match token {
            "год" => Some(Self::Nominative),
            "года" => Some(Self::Genitive),
            "году" => Some(Self::Dative),
            "годом" => Some(Self::Instrumental),
            "годе" => Some(Self::Prepositional),
            "годы" => Some(Self::Plural),
            "годов" => Some(Self::PluralGenitive),
            "годах" => Some(Self::PluralPrepositional),
            "г." => Some(Self::Abbreviation),
            // A dropped period is still the range abbreviation.
            "гг." | "гг" => Some(Self::RangeAbbreviation),
            _ => None,
        }
    }

    /// The form a token names, trying the exact spelling before lowercasing.
    ///
    /// Russian year words are normally lowercase, so the common path allocates
    /// nothing; only a token that actually carries an uppercase letter is
    /// lowercased, which keeps a capitalized "Год" working.
    pub(crate) fn from_token_ci(token: &str) -> Option<Self> {
        Self::from_token(token).or_else(|| {
            if token.chars().any(char::is_uppercase) {
                Self::from_token(&token.to_lowercase())
            } else {
                None
            }
        })
    }

    /// Whether the word closes a range of two year bounds ("2010–2015 годы").
    pub(crate) fn is_range_word(self) -> bool {
        matches!(
            self,
            Self::Nominative
                | Self::Plural
                | Self::PluralGenitive
                | Self::PluralPrepositional
                | Self::RangeAbbreviation
        )
    }

    /// Whether the word can head a two-digit decade ("в 30-х годах", "в
    /// 90-е гг.").
    pub(crate) fn is_decade_head(self) -> bool {
        matches!(
            self,
            Self::Nominative
                | Self::Genitive
                | Self::Dative
                | Self::Plural
                | Self::PluralGenitive
                | Self::PluralPrepositional
                | Self::RangeAbbreviation
        )
    }

    /// Whether the word may follow a written date's year ("15 января 2024 года").
    pub(crate) fn follows_date(self) -> bool {
        matches!(self, Self::Nominative | Self::Genitive | Self::Abbreviation)
    }
}

/// Punctuation a sentence or Markdown may glue to the year word.
///
/// The period is in the set because [`YearWord::from_token`] runs first: the
/// dot of "г." and "гг." is part of the abbreviation, while a sentence-final
/// period is stripped by the retry.
const YEAR_WORD_PUNCTUATION: &[char] = &[
    '.', ',', ';', ':', '!', '?', '…', ')', '»', '"', '\'', '—', '–', '*', '_', '`', '~', ']', '}',
];

/// Whether `ch` ends a line, for the paragraph boundary in [`year_word_at`].
fn is_line_break(ch: char) -> bool {
    matches!(
        ch,
        '\n' | '\r' | '\u{0b}' | '\u{0c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// A year word that follows `pos`, matched case-insensitively and ignoring
/// punctuation glued to it ("2024 год,", "2024 году.", "**2024 год**").
///
/// The word may sit on the next source line (a hard wrap), but a blank line is
/// a paragraph boundary: the year and its word must belong to one paragraph.
/// The exact token is tried first so the abbreviation keeps its period; a
/// trailing-punctuation retry follows, and it too stops at the period of
/// "г."/"гг." when another mark follows ("г.**", "г.,"). The returned end is
/// the end of the word itself, never the following punctuation: a caller that
/// consumes the word leaves sentence punctuation in the text.
pub(crate) fn year_word_at(text: &str, pos: usize) -> Option<(YearWord, usize)> {
    let mut start = pos;
    let mut line_breaks = 0;
    let mut after_cr = false;
    for ch in text[pos..].chars() {
        if !ch.is_whitespace() {
            break;
        }
        // `\r\n` is one line break, not two.
        if is_line_break(ch) && !(ch == '\n' && after_cr) {
            line_breaks += 1;
            if line_breaks > 1 {
                return None;
            }
        }
        after_cr = ch == '\r';
        start += ch.len_utf8();
    }
    let (token_end, token) = read_token(text, start);
    if let Some(word) = YearWord::from_token_ci(token) {
        return Some((word, token_end));
    }
    let mut end = token_end;
    while let Some(ch) = text[start..end].chars().next_back() {
        if !YEAR_WORD_PUNCTUATION.contains(&ch) {
            break;
        }
        // The period belongs to an abbreviation ("г.", "гг.") even when
        // another mark follows it ("г.**", "г.,").
        if ch == '.' && YearWord::from_token_ci(&text[start..end]).is_some() {
            break;
        }
        end -= ch.len_utf8();
    }
    YearWord::from_token_ci(&text[start..end]).map(|word| (word, end))
}

/// Ordinal suffix inventory shared by the scanner and the reader.
///
/// The scanner only accepts what the reader can decline, and the reader's
/// match is exhaustive, so a suffix cannot be half-supported. Variants that a
/// letter alone cannot disambiguate keep the reading decision together
/// ("-х" is a cardinal genitive or an ordinal plural prepositional).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum OrdinalSuffix {
    /// `-ые` / `-ие` — plural nominative.
    Nominative,
    /// `-ых` / `-их` — plural genitive.
    Genitive,
    /// `-ым` / `-им` — plural dative.
    Dative,
    /// `-ми` / `-ыми` / `-ими` — plural instrumental.
    Instrumental,
    /// `-го` / `-его` / `-ого` — masculine singular genitive.
    MascGenitive,
    /// `-му` / `-ому` — masculine singular dative.
    MascDative,
    /// `-ом` / `-ем` — masculine singular prepositional.
    MascPrepositional,
    /// `-ый` / `-ий` — masculine singular nominative.
    MascNominative,
    /// `-я` / `-ая` — feminine singular nominative.
    FeminineNominative,
    /// `-ю` / `-ую` — feminine singular accusative.
    FeminineAccusative,
    /// `-ой` — feminine singular oblique (the forms coincide).
    FeminineOblique,
    /// `-е` / `-ое` — neuter singular nominative.
    NeuterNominative,
    /// `-х` — cardinal genitive or ordinal plural prepositional.
    AmbiguousX,
    /// `-м` — ordinal instrumental or prepositional.
    AmbiguousM,
    /// `-й` — masculine nominative or feminine oblique.
    AmbiguousFeminine,
    /// `st` / `nd` / `rd` / `th` glued to the digits ("1st"): an English
    /// ordinal, which the Russian reader leaves untouched.
    English,
}

impl OrdinalSuffix {
    /// Match a suffix at the start of `text` (after the dash).
    ///
    /// Longest spelling first, so "-ого" is not read as "-го" and "-ими" not
    /// as "-ми"; a suffix glued to another letter is part of a word, not of a
    /// number.
    fn at(text: &str) -> Option<(Self, usize)> {
        const SUFFIXES: [(&str, OrdinalSuffix); 28] = [
            ("ыми", OrdinalSuffix::Instrumental),
            ("ими", OrdinalSuffix::Instrumental),
            ("его", OrdinalSuffix::MascGenitive),
            ("ого", OrdinalSuffix::MascGenitive),
            ("ому", OrdinalSuffix::MascDative),
            ("ая", OrdinalSuffix::FeminineNominative),
            ("ое", OrdinalSuffix::NeuterNominative),
            ("ые", OrdinalSuffix::Nominative),
            ("ие", OrdinalSuffix::Nominative),
            ("ых", OrdinalSuffix::Genitive),
            ("их", OrdinalSuffix::Genitive),
            ("ым", OrdinalSuffix::Dative),
            ("им", OrdinalSuffix::Dative),
            ("ую", OrdinalSuffix::FeminineAccusative),
            ("ом", OrdinalSuffix::MascPrepositional),
            ("ем", OrdinalSuffix::MascPrepositional),
            ("ой", OrdinalSuffix::FeminineOblique),
            ("ый", OrdinalSuffix::MascNominative),
            ("ий", OrdinalSuffix::MascNominative),
            ("ми", OrdinalSuffix::Instrumental),
            ("го", OrdinalSuffix::MascGenitive),
            ("му", OrdinalSuffix::MascDative),
            ("м", OrdinalSuffix::AmbiguousM),
            ("х", OrdinalSuffix::AmbiguousX),
            ("й", OrdinalSuffix::AmbiguousFeminine),
            ("я", OrdinalSuffix::FeminineNominative),
            ("е", OrdinalSuffix::NeuterNominative),
            ("ю", OrdinalSuffix::FeminineAccusative),
        ];
        for (suffix, kind) in SUFFIXES {
            let Some(after) = text.strip_prefix(suffix) else {
                continue;
            };
            if after.starts_with(|c: char| c.is_alphabetic()) {
                continue;
            }
            return Some((kind, suffix.len()));
        }
        None
    }
}

// ── Span model ────────────────────────────────────────────────────────────────

/// A numeric sign the reading prepends ("минус", "плюс").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sign {
    Minus,
    Plus,
}

/// An approximation prefix the scanner consumes together with the number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Approx {
    /// "~" → "около" and the genitive.
    Tilde,
    /// "≈" → "примерно".
    Almost,
    /// "±" → "плюс-минус".
    PlusMinus,
}

/// A mixed number's fractional tail.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MixedFraction {
    Half,
    Quarter,
    ThreeQuarters,
}

/// The time part of a clock value.
#[derive(Clone, Debug)]
pub(crate) struct Time {
    pub hours: String,
    pub minutes: String,
    pub seconds: Option<String>,
}

/// One side of a slash ratio: a digit run with an optional decimal tail.
/// A comma tail reads naturally ("шестьдесят пять целых шесть десятых"), a
/// dot tail keeps the technical register ("шестьдесят пять точка шесть").
#[derive(Clone, Debug, Default)]
pub(crate) struct RatioSide {
    pub int: String,
    pub comma_frac: Option<String>,
    pub dot_frac: Option<String>,
}

/// A number literal with everything that was attached to it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Number {
    pub sign: Option<Sign>,
    pub approx: Option<Approx>,
    /// Currency symbol before the number ("$5", "€ 20").
    pub currency_prefix: Option<Currency>,
    pub int: String,
    pub grouped: bool,
    /// A Latin letter run glued to the digits ("3B", "30k", "4.5M"). An
    /// approximation prefix or a decimal number claims one; a run glued to a
    /// plain integer stays with the abbreviation layer.
    pub letters: Option<String>,
    pub dot_groups: Vec<String>,
    pub comma_frac: Option<String>,
    pub time: Option<Time>,
    pub slash_groups: Vec<RatioSide>,
    pub ordinal_suffix: Option<OrdinalSuffix>,
    pub version_suffix: Option<&'static str>,
    /// Digits after a pre-release suffix word ("1.2.0-rc1" → "1").
    pub version_suffix_digits: Option<String>,
    pub leading_dot: bool,
    pub half: Option<MixedFraction>,
}

impl Number {
    /// One dot group is a decimal or a version, two or more a version.
    fn is_dot_decimal(&self) -> bool {
        self.dot_groups.len() == 1
            && self.comma_frac.is_none()
            && self.time.is_none()
            && self.slash_groups.is_empty()
    }

    /// Whether the reading has a numeral head an approximation prefix can put
    /// in the genitive. A time, a dotted group, an ordinal or a mixed fraction
    /// reads as a phrase of its own, so the prefix keeps its case and reads
    /// «примерно» instead of forcing a case the phrase cannot form.
    pub(crate) fn has_declinable_head(&self) -> bool {
        self.time.is_none()
            && !self.leading_dot
            && self.dot_groups.is_empty()
            && self.ordinal_suffix.is_none()
            && self.version_suffix.is_none()
            && self.half.is_none()
    }

    /// Whether the number is a bare integer with no other shape.
    pub(crate) fn is_plain_integer(&self) -> bool {
        self.dot_groups.is_empty()
            && self.letters.is_none()
            && self.comma_frac.is_none()
            && self.time.is_none()
            && self.slash_groups.is_empty()
            && self.ordinal_suffix.is_none()
            && self.version_suffix.is_none()
            && !self.leading_dot
            && self.half.is_none()
    }

    /// Whether the number is a decimal with a fraction: a single dotted
    /// group, a comma fraction or a leading-dot decimal.
    fn is_decimal(&self) -> bool {
        self.time.is_none()
            && self.slash_groups.is_empty()
            && self.ordinal_suffix.is_none()
            && self.version_suffix.is_none()
            && self.half.is_none()
            && (self.comma_frac.is_some() || self.dot_groups.len() == 1)
    }

    /// Whether the number is a plain integer or a decimal fraction.
    fn is_plain_or_decimal(&self) -> bool {
        self.is_plain_integer() || self.is_decimal()
    }
}

/// A date whose day and month are known.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Date {
    pub day: u32,
    pub month: u32,
    pub year: Option<u32>,
    /// The approximation prefix the date was read with, rendered before it.
    pub approx: Option<Approx>,
}

/// The trailing construct the number owns.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TrailingKind {
    Percent,
    Unit(Unit),
    Currency(Currency),
    Scale(Scale),
    /// "г." after a year → "года".
    YearAbbreviation,
    /// "годы"/"гг." after a year range → "год".
    YearRange,
    /// "5+" → "и больше".
    Plus,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Trailing {
    pub kind: TrailingKind,
    /// Currency after a scale word ("5 тыс. ₽").
    pub currency: Option<Currency>,
}

// The layer is a transient parse artifact: boxing the large variants would
// only add an allocation per span, while a span is consumed immediately.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub(crate) enum Body {
    Number(Number),
    Date(Date),
    /// "2024-12" — a month and its year, which must not read as a range.
    YearMonth {
        year: u32,
        month: u32,
    },
    Range {
        left: Number,
        right: Number,
    },
    Reference {
        kind: Reference,
        number: Number,
    },
    Phone {
        groups: Vec<String>,
        labeled: bool,
    },
    /// "г. Москва" — the city abbreviation.
    City,
    /// A roman century ("XX век").
    Roman {
        value: u32,
        /// The reading must spell out "век" ("XX в.").
        abbreviated: bool,
    },
}

/// One recognised candidate and the byte range it replaces.
#[derive(Clone, Debug)]
pub(crate) struct Span {
    pub start: usize,
    pub end: usize,
    pub body: Body,
    pub trailing: Option<Trailing>,
}

// ── Scanner ───────────────────────────────────────────────────────────────────

/// Scan `text` for numeric candidates.
///
/// `expand_units` gates the unit family at parse time: with units left to the
/// engine, a construct carrying a unit, percentage, currency or scale word is
/// not claimed, so its digits stay with the symbol.
pub(crate) fn scan(text: &str, expand_units: bool) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut pos = 0;
    while pos < text.len() {
        let ch = text[pos..].chars().next().expect("a char at a boundary");
        let candidate = if ch.is_ascii_digit() {
            if digit_start_allowed(text, pos) {
                parse_at_digit(text, pos, None, expand_units, Letters::Denied)
            } else {
                None
            }
        } else {
            parse_at_symbol(text, pos, expand_units)
        };
        match candidate {
            Some(span) if span.end > pos => {
                pos = span.end;
                spans.push(span);
            }
            // A parser always advances; treating a zero-width span as a miss
            // keeps a future shape bug from stalling the scan.
            Some(_) | None => pos += ch.len_utf8(),
        }
    }
    spans
}

/// Whether a digit run at `pos` belongs to the numeric layer.
///
/// Fragments another phase owns are skipped here rather than being partially
/// consumed: a digit glued to a letter is an alphanumeric identifier token
/// ("x86", "H264"), a digit after `.`-after-letter is a dotted label
/// ("example.5"). A digit after a letter-prefixed `-` is an identifier part
/// ("UTF-8"), and a digit after a slash stays with the alphanumeric
/// abbreviation phase only when that slash closes an all-caps abbreviation
/// token ("HTTP/2"); every other prose slash lets the number after it read
/// normally ("A/1", "foo/2", "60,1/65,6").
fn digit_start_allowed(text: &str, pos: usize) -> bool {
    let Some(prev) = text[..pos].chars().next_back() else {
        return true;
    };
    if prev.is_ascii_digit() || prev.is_alphabetic() || prev == '_' {
        return false;
    }
    if prev == '.' {
        return !text[..pos - 1]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.');
    }
    if prev == '\\' {
        return false;
    }
    if prev == '/' {
        return !slash_owns_abbreviation(text, pos - 1);
    }
    if prev == '-' {
        return text[..pos - 1]
            .chars()
            .next_back()
            .is_none_or(|c| is_cyrillic(c) || (!c.is_alphabetic() && c != '_'));
    }
    true
}

/// Whether the slash at `slash` closes an all-caps abbreviation token
/// (`HTTP/2`, `HTTP/1.1`) that the alphanumeric abbreviation phase reads as one
/// unit. The numeric layer leaves the digit to that phase; every other prose
/// slash lets the number after it read normally (`A/1`, `foo/2`, `60,1/65,6`).
fn slash_owns_abbreviation(text: &str, slash: usize) -> bool {
    let Some(run_start) = text[..slash]
        .char_indices()
        .rev()
        .take_while(|(_, character)| character.is_ascii_uppercase())
        .last()
        .map(|(index, _)| index)
    else {
        return false;
    };
    crate::pipeline::re_alnum_abbrev_slash()
        .find_at(text, run_start)
        .is_some_and(|token| token.start() == run_start && token.end() > slash + 1)
}

fn is_word_start(text: &str, pos: usize) -> bool {
    text[..pos]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric() && c != '_')
}

fn parse_at_symbol(text: &str, pos: usize, expand_units: bool) -> Option<Span> {
    let ch = text[pos..].chars().next()?;
    match ch {
        '~' => parse_approx(text, pos, Approx::Tilde, expand_units),
        '≈' => parse_approx(text, pos, Approx::Almost, expand_units),
        '±' => parse_approx(text, pos, Approx::PlusMinus, expand_units),
        '$' | '€' | '£' | '₽' => parse_currency_prefix(text, pos, expand_units),
        '№' => parse_reference(text, pos, expand_units),
        '+' | '-' | '−' => parse_signed_or_phone(text, pos, expand_units),
        '.' => parse_leading_dot(text, pos, expand_units),
        'v' | 'V' if is_word_start(text, pos) => {
            parse_version_prefix(text, pos, expand_units).or_else(|| parse_roman(text, pos))
        }
        'г' | 'Г' => {
            parse_city_prefix(text, pos).or_else(|| parse_reference(text, pos, expand_units))
        }
        c if c.is_alphabetic() && is_word_start(text, pos) => {
            parse_roman(text, pos).or_else(|| parse_reference(text, pos, expand_units))
        }
        _ => None,
    }
}

fn parse_approx(text: &str, pos: usize, approx: Approx, expand_units: bool) -> Option<Span> {
    if !is_word_start(text, pos) {
        return None;
    }
    let symbol_len = text[pos..].chars().next()?.len_utf8();
    let cursor = skip_spaces(text, pos + symbol_len);
    // The prefix may modify a bare number/date/range or a currency amount:
    // `~$5` is the same approximation as `~5`, just with the currency sign in
    // front. Without this branch the tilde survives into the engine input,
    // where the alphabet-gated engines cannot read it.
    let mut span = if text[cursor..].starts_with(|c: char| c.is_ascii_digit()) {
        parse_at_digit(text, cursor, None, expand_units, Letters::Allowed)?
    } else {
        parse_currency_prefix(text, cursor, expand_units)?
    };
    match &mut span.body {
        Body::Number(number) => number.approx = Some(approx),
        // The prefix of a range lives in its left bound: `read_range` renders
        // it once, and the bound's own reading ignores it.
        Body::Range { left, .. } => left.approx = Some(approx),
        // A date keeps its own case, so the prefix reads «примерно» and the
        // date is not forced into the genitive the numeric bodies take.
        Body::Date(date) => date.approx = Some(approx),
        _ => return None,
    }
    span.start = pos;
    Some(span)
}

fn parse_currency_prefix(text: &str, pos: usize, expand_units: bool) -> Option<Span> {
    if !is_word_start(text, pos) {
        return None;
    }
    let symbol = &text[pos..pos + text[pos..].chars().next()?.len_utf8()];
    let currency = Currency::from_symbol(symbol)?;
    let cursor = skip_spaces(text, pos + symbol.len());
    if !text[cursor..].starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut span = parse_at_digit(text, cursor, None, expand_units, Letters::Denied)?;
    let Body::Number(ref mut number) = span.body else {
        return None;
    };
    number.currency_prefix = Some(currency);
    span.start = pos;
    Some(span)
}

fn parse_signed_or_phone(text: &str, pos: usize, expand_units: bool) -> Option<Span> {
    if let Some(phone) = parse_phone(text, pos, false) {
        let mut phone = phone;
        phone.start = pos;
        return Some(phone);
    }
    let ch = text[pos..].chars().next()?;
    let sign = match ch {
        '+' => Sign::Plus,
        '-' => Sign::Minus,
        '−' => Sign::Minus,
        _ => return None,
    };
    if ch != '−' && !sign_start_allowed(text, pos) {
        return None;
    }
    let cursor = pos + ch.len_utf8();
    if !text[cursor..].starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut span = parse_at_digit(text, cursor, Some(sign), expand_units, Letters::Denied)?;
    span.start = pos;
    Some(span)
}

/// A sign may start a number at the beginning of the text or after an opening
/// bracket or operator — never after an ordinary word, so a command-line flag
/// ("head -50") keeps its hyphen.
fn sign_start_allowed(text: &str, pos: usize) -> bool {
    let before = text[..pos].trim_end_matches([' ', '\u{a0}', '\t', '\n']);
    match before.chars().next_back() {
        None => true,
        Some(c) => "([{«\"'=:>+,;".contains(c),
    }
}

fn parse_leading_dot(text: &str, pos: usize, expand_units: bool) -> Option<Span> {
    let after_dot = pos + 1;
    if !text[after_dot..].starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // A dot after a letter is a dotted label ("example.5"), not a decimal.
    if text[..pos]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
    {
        return None;
    }
    let mut parser = NumParser::new(text, after_dot);
    let frac = parser.digits()?;
    let mut number = Number {
        int: "0".to_string(),
        leading_dot: true,
        comma_frac: Some(frac),
        ..Number::default()
    };
    let (trailing, mut end) = parse_trailing(text, parser.pos, &number, expand_units)?;
    if trailing.is_none() && number.is_decimal() {
        if let Some((run, run_end)) = letter_run(text, end) {
            number.letters = Some(run);
            end = run_end;
        }
    }
    Some(Span {
        start: pos,
        end,
        body: Body::Number(number),
        trailing,
    })
}

fn parse_version_prefix(text: &str, pos: usize, expand_units: bool) -> Option<Span> {
    let after = pos + 1;
    if !text[after..].starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // Only a dotted version is claimed here; "v1" is an alphanumeric token the
    // mixed-token phase reads as a whole.
    let mut parser = NumParser::new(text, after);
    let int = parser.digits()?;
    if !parser.text[parser.pos..].starts_with('.') {
        return None;
    }
    let (number, number_end) = parse_number_tail(parser, int, None)?;
    let (trailing, end) = parse_trailing(text, number_end, &number, expand_units)?;
    if trailing.is_none() && text[end..].chars().next().is_some_and(char::is_alphabetic) {
        return None;
    }
    Some(Span {
        start: pos,
        end,
        body: Body::Number(number),
        trailing,
    })
}

fn parse_city_prefix(text: &str, pos: usize) -> Option<Span> {
    if !is_word_start(text, pos) {
        return None;
    }
    let unit_len = text[pos..].chars().next()?.len_utf8();
    if !text[pos + unit_len..].starts_with('.') {
        return None;
    }
    let after = skip_spaces(text, pos + unit_len + 1);
    match text[after..].chars().next() {
        Some(c) if c.is_uppercase() => Some(Span {
            start: pos,
            end: pos + unit_len + 1,
            body: Body::City,
            trailing: None,
        }),
        _ => None,
    }
}

fn parse_roman(text: &str, pos: usize) -> Option<Span> {
    let mut end = pos;
    for ch in text[pos..].chars() {
        if matches!(ch, 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M') {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    if end == pos {
        return None;
    }
    let word_pos = skip_spaces(text, end);
    let (word_end, word) = read_word(text, word_pos);
    let word = word.to_lowercase();
    let value = roman_value(&text[pos..end])?;
    // A century may be written with the word ("XX веке") or with the
    // one-letter abbreviation ("XX в."); the abbreviation is consumed so the
    // reading can spell the word out.
    let abbreviated = if matches!(word.as_str(), "век" | "веке" | "века" | "веков")
    {
        false
    } else if word == "в" && text[word_end..].starts_with('.') {
        true
    } else {
        return None;
    };
    Some(Span {
        start: pos,
        end: if abbreviated { word_end + 1 } else { end },
        body: Body::Roman { value, abbreviated },
        trailing: None,
    })
}

fn roman_value(roman: &str) -> Option<u32> {
    let mut total = 0u32;
    let mut previous = 0u32;
    for ch in roman.chars().rev() {
        let value = match ch {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => return None,
        };
        if value < previous {
            if total < value {
                return None;
            }
            total -= value;
        } else {
            total += value;
            previous = value;
        }
    }
    (1..=39).contains(&total).then_some(total)
}

fn parse_reference(text: &str, pos: usize, expand_units: bool) -> Option<Span> {
    if !is_word_start(text, pos) && !text[pos..].starts_with('№') {
        return None;
    }
    let (kind, prefix_len) = lexicon::match_reference(&text[pos..])?;
    let cursor = skip_spaces(text, pos + prefix_len);
    let colon = usize::from(text[cursor..].starts_with(':'));
    let after_colon = skip_spaces(text, cursor + colon);
    if kind == Reference::Phone {
        if let Some(phone) = parse_phone(text, after_colon, true) {
            let mut phone = phone;
            phone.start = pos;
            return Some(phone);
        }
        return None;
    }
    if !text[after_colon..].starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let span = parse_at_digit(text, after_colon, None, expand_units, Letters::Denied)?;
    let Body::Number(number) = span.body else {
        return None;
    };
    Some(Span {
        start: pos,
        end: span.end,
        body: Body::Reference { kind, number },
        trailing: None,
    })
}

/// A phone number read in groups: digits separated by spaces, parentheses or
/// dashes ("+7 (999) 123-45-67").
fn parse_phone(text: &str, pos: usize, labeled: bool) -> Option<Span> {
    let mut cursor = pos;
    let mut sign = false;
    match text[cursor..].chars().next() {
        Some('+') => {
            sign = true;
            cursor += 1;
        }
        Some('8') if labeled => {}
        _ => return None,
    }
    // An unlabeled digit run is only a phone at a word start; inside a sum
    // or an identifier it is not.
    if !labeled && !is_word_start(text, pos) {
        return None;
    }
    let mut groups: Vec<String> = Vec::new();
    loop {
        let before = cursor;
        while let Some(ch) = text[cursor..].chars().next() {
            if matches!(ch, '(' | ' ' | '\u{a0}' | '-' | '\u{2013}') {
                cursor += ch.len_utf8();
            } else {
                break;
            }
        }
        let (end, digits) = read_digits(text, cursor);
        if digits.is_empty() || digits.len() > 7 {
            cursor = before;
            break;
        }
        cursor = end;
        groups.push(digits.to_string());
        if text[cursor..].starts_with(')') {
            cursor += 1;
        }
        if groups.len() >= 6 {
            break;
        }
        let probe = skip_spaces(text, cursor);
        if probe == cursor && !text[cursor..].starts_with('-') && !text[cursor..].starts_with('(') {
            break;
        }
    }
    // A plausible phone has at least three groups and ten digits; a long
    // run may only be the final local number ("+7 921 1234567").
    if groups.len() < 3 {
        return None;
    }
    let total_digits: usize = groups.iter().map(String::len).sum();
    if total_digits < 10 {
        return None;
    }
    if groups
        .iter()
        .position(|group| group.len() > 4)
        .is_some_and(|index| index + 1 != groups.len())
    {
        return None;
    }
    if sign {
        groups.insert(0, "+".to_string());
    }
    Some(Span {
        start: pos,
        end: cursor,
        body: Body::Phone { groups, labeled },
        trailing: None,
    })
}

/// Whether a number may own a Latin letter run glued to its digits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Letters {
    /// A digit glued to a letter is an alphanumeric token ("3d", "46k") that
    /// the abbreviation phase reads as a whole; a decimal claims its run anyway.
    Denied,
    /// The approximation prefix claims the token, so the numeric layer reads
    /// the number and names the letters ("~3B").
    Allowed,
}

/// The thousand scale spelled as a bare lower-case "k" right after a number
/// ("30k"). A token that continues with an identifier character is not one:
/// "30kb" is a size and "30k2" is a code, so both keep their own reading.
fn scale_run(text: &str, pos: usize) -> Option<Scale> {
    let rest = text[pos..].strip_prefix('k')?;
    if rest
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(Scale::Thousand)
}

/// Whether the rest of a token starts with a dash of any width. A letter run
/// followed by one is a compound name ("4-35B-A3B"), not a range suffix.
fn starts_with_dash(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_some_and(|c| matches!(c, '-' | '–' | '—'))
}

/// The ASCII Latin letter run starting at `pos`, with the end of the run.
fn letter_run(text: &str, pos: usize) -> Option<(String, usize)> {
    let run: String = text[pos..]
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if run.is_empty() {
        return None;
    }
    let end = pos + run.len();
    // A digit or an underscore after the run keeps the token whole: "3B5" is
    // an alphanumeric token, not a number with a letter suffix.
    if text[end..]
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return None;
    }
    Some((run, end))
}

// ── Digit candidates ──────────────────────────────────────────────────────────

/// Parse everything that can start with a digit at `pos`.
fn parse_at_digit(
    text: &str,
    pos: usize,
    sign: Option<Sign>,
    expand_units: bool,
    letters: Letters,
) -> Option<Span> {
    if let Some(span) = parse_date(text, pos) {
        return Some(span);
    }
    if let Some(span) = parse_time(text, pos) {
        return Some(span);
    }
    if let Some(span) = parse_month_date(text, pos) {
        return Some(span);
    }
    parse_plain(text, pos, sign, expand_units, letters)
}

fn parse_plain(
    text: &str,
    pos: usize,
    sign: Option<Sign>,
    expand_units: bool,
    letters: Letters,
) -> Option<Span> {
    let mut parser = NumParser::new(text, pos);
    let int = parser.digits()?;
    let (mut number, number_end) = parse_number_tail(parser, int, sign)?;

    if let Some((mut right, right_end)) = parse_range_rhs(text, number_end) {
        let (mut trailing, mut end) = parse_range_trailing(text, right_end, &right, expand_units)?;
        // A lower-case k glued to the right bound is the thousand scale,
        // shared by the range ("30–35k"); it is claimed before any letter run,
        // and only when both bounds are plain integers the range can read.
        if trailing.is_none() && number.is_plain_integer() && right.is_plain_integer() {
            if let Some(scale) = scale_run(text, end) {
                trailing = Some(Trailing {
                    kind: TrailingKind::Scale(scale),
                    currency: None,
                });
                end += 1;
            }
        }
        // A range shares its letter run ("30–35B", "1.5–2.5M", "~30–35B"):
        // without a prefix only bounds that can take a run (plain integers or
        // decimals) claim one, so the left bound is read too. A compound token
        // ("4-35B-A3B") keeps the abbreviation layer.
        let numeric_pair = number.is_plain_or_decimal() && right.is_plain_or_decimal();
        if trailing.is_none() && (letters == Letters::Allowed || numeric_pair) {
            if let Some((run, run_end)) = letter_run(text, end) {
                // Only the prefix case may take a run that a dash continues:
                // the token is a compound name, not a range with a suffix.
                if letters == Letters::Allowed || !starts_with_dash(&text[run_end..]) {
                    right.letters = Some(run);
                    end = run_end;
                }
            }
        }
        if trailing.is_none() && text[end..].chars().next().is_some_and(char::is_alphabetic) {
            return None;
        }
        return Some(Span {
            start: pos,
            end,
            body: Body::Range {
                left: number,
                right,
            },
            trailing,
        });
    }

    let (mut trailing, mut end) = parse_trailing(text, number_end, &number, expand_units)?;
    // "с 1990 по 2020 годы" spreads a year range over two numbers; the right
    // bound owns the plural so it reads as the final "... год".
    if trailing.is_none() && matches!(word_before(text, pos).as_str(), "по" | "с") {
        if let Some((year_trailing, year_end)) = year_plural_after(text, end) {
            trailing = Some(year_trailing);
            end = year_end;
        }
    }
    // A lower-case k glued to a plain integer is the thousand scale ("30k"):
    // the abbreviation phase would spell it as a letter name, while the scale
    // reads the count with a declined «тысяча». An upper-case K names a
    // resolution standard ("4K") and stays with that phase.
    if trailing.is_none() && number.is_plain_integer() {
        if let Some(scale) = scale_run(text, end) {
            trailing = Some(Trailing {
                kind: TrailingKind::Scale(scale),
                currency: None,
            });
            end += 1;
        }
    }

    // An approximation prefix, a decimal or a dotted version reads a glued
    // letter run itself (the decimal matches its spaced form); a plain
    // integer's letter run stays with the abbreviation layer.
    if trailing.is_none()
        && (letters == Letters::Allowed || number.is_decimal() || !number.dot_groups.is_empty())
    {
        if let Some((run, run_end)) = letter_run(text, end) {
            number.letters = Some(run);
            end = run_end;
        }
    }

    // A digit glued to a letter is an alphanumeric token ("3d", "42x", "1а") that the
    // mixed-token phase reads as a whole; a known unit ("100MB") already
    // claimed the letters above, and a dotted version's dotted groups keep
    // their own technical reading instead of leaving the digits raw. A Greek
    // letter is not an identifier part: in a formula the number stands on its
    // own ("2π" reads «два пи»).
    if trailing.is_none()
        && number.dot_groups.is_empty()
        && text[end..]
            .chars()
            .next()
            .is_some_and(|character| character.is_alphabetic() && !is_greek_letter(character))
    {
        return None;
    }
    Some(Span {
        start: pos,
        end,
        body: Body::Number(number),
        trailing,
    })
}

/// Continue a number after its integer part: digit groups, decimals, dotted
/// groups, a slash fraction, an ordinal suffix, a version suffix or a mixed
/// fraction tail.
fn parse_number_tail(
    mut parser: NumParser<'_>,
    int: String,
    sign: Option<Sign>,
) -> Option<(Number, usize)> {
    let mut number = Number {
        sign,
        int,
        ..Number::default()
    };

    loop {
        if number.comma_frac.is_none()
            && number.dot_groups.is_empty()
            && number.slash_groups.is_empty()
        {
            if let Some(group) = parser.space_group() {
                number.int.push_str(&group);
                number.grouped = true;
                continue;
            }
        }
        if number.comma_frac.is_none()
            && number.dot_groups.is_empty()
            && number.slash_groups.is_empty()
        {
            if let Some(frac) = parser.comma_fraction() {
                number.comma_frac = Some(frac);
                continue;
            }
        }
        if number.dot_groups.len() < 3
            && number.comma_frac.is_none()
            && number.slash_groups.is_empty()
        {
            if let Some(group) = parser.dot_group() {
                number.dot_groups.push(group);
                continue;
            }
        }
        // A slash ratio may follow an integer, a comma decimal or a single dot
        // decimal. A version (two or more dot groups) keeps its own reading.
        if number.slash_groups.len() < 2 && number.dot_groups.len() <= 1 {
            if let Some(group) = parser.slash_group() {
                number.slash_groups.push(group);
                continue;
            }
        }
        break;
    }

    // A pre-release suffix belongs to a dotted version ("1.0.0-beta").
    if !number.dot_groups.is_empty() {
        if let Some((word, digits, length)) = version_suffix_at(&parser.text[parser.pos..]) {
            number.version_suffix = Some(word);
            number.version_suffix_digits = digits;
            parser.pos += length;
            // A dot group after the suffix belongs to the suffix digits, so
            // "1.0.0-beta.2" reads "…бета два" and not "…два бета".
            if let Some(group) = parser.dot_group() {
                match &mut number.version_suffix_digits {
                    Some(digits) => digits.push_str(&group),
                    None => number.version_suffix_digits = Some(group),
                }
            }
        }
    }

    // An ordinal suffix is a dash plus a case ending ("5-й", "21-го").
    if number.dot_groups.is_empty() && number.comma_frac.is_none() && number.slash_groups.is_empty()
    {
        if let Some(rest) = parser.text[parser.pos..].strip_prefix('-') {
            if let Some((suffix, length)) = OrdinalSuffix::at(rest) {
                number.ordinal_suffix = Some(suffix);
                parser.pos += 1 + length;
            }
        }
    }

    // An English ordinal suffix is glued to the digits ("1st", "21st"); it
    // has no Russian case, so only the English construct reader uses it and
    // the Russian reader leaves the token to the alphanumeric phase.
    if number.ordinal_suffix.is_none()
        && number.dot_groups.is_empty()
        && number.comma_frac.is_none()
        && number.slash_groups.is_empty()
    {
        if let Some((suffix, length)) = english_ordinal_suffix_at(&parser.text[parser.pos..]) {
            number.ordinal_suffix = Some(suffix);
            parser.pos += length;
        }
    }

    if let Some((half, length)) = half_at(&parser.text[parser.pos..]) {
        number.half = Some(half);
        parser.pos += length;
    }

    let end = parser.pos;
    Some((number, end))
}

/// A dash between two numbers.
fn parse_range_rhs(text: &str, pos: usize) -> Option<(Number, usize)> {
    let dash_start = skip_spaces(text, pos);
    let dash = text[dash_start..].chars().next()?;
    if !matches!(dash, '-' | '–' | '—') {
        return None;
    }
    let after = skip_spaces(text, dash_start + dash.len_utf8());
    if !text[after..].starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut parser = NumParser::new(text, after);
    let int = parser.digits()?;
    parse_number_tail(parser, int, None)
}

// ── Dates and times ──────────────────────────────────────────────────────────

fn parse_date(text: &str, pos: usize) -> Option<Span> {
    let mut parser = NumParser::new(text, pos);
    let first = parser.digits()?;
    let separator = parser.peek()?;
    if !matches!(separator, '.' | '-' | '/') {
        return None;
    }
    parser.pos += 1;
    let second = parser.digits()?;

    if parser.peek() == Some(separator) {
        let save = parser.pos;
        parser.pos += 1;
        if let Some(third) = parser.digits() {
            let third_end = parser.pos;
            let tail_rejects = separator == '.' && date_has_version_tail(text, third_end);
            if let Some(date) = classify_date(&first, &second, &third).filter(|_| !tail_rejects) {
                // A dotted DD.MM.YY triple is also a dotted version; only a
                // date marker in the clause can separate the two. Without
                // one, fall through to the plain-number parser whose dotted
                // reading is the neutral «точка» form.
                let ambiguous = separator == '.'
                    && first.len() != 4
                    && third.len() == 2
                    && !markers::dotted_date_confirmed(text, pos, third_end);
                if !ambiguous {
                    let end = consume_optional_year_word(text, third_end);
                    return Some(Span {
                        start: pos,
                        end,
                        body: Body::Date(date),
                        trailing: None,
                    });
                }
            }
        }
        parser.pos = save;
    }

    // "2024-12" is a month and its year, not a range.
    if separator == '-' && first.len() == 4 && (1..=2).contains(&second.len()) {
        let year: u32 = first.parse().ok()?;
        let month: u32 = second.parse().ok()?;
        if is_year(u64::from(year)) && (1..=12).contains(&month) {
            return Some(Span {
                start: pos,
                end: parser.pos,
                body: Body::YearMonth { year, month },
                trailing: None,
            });
        }
    }
    None
}

fn classify_date(first: &str, second: &str, third: &str) -> Option<Date> {
    let (day, month, year) = if first.len() == 4 {
        (
            third.parse::<u32>().ok()?,
            second.parse::<u32>().ok()?,
            first.parse::<u32>().ok()?,
        )
    } else {
        let year = match third.len() {
            4 => third.parse::<u32>().ok()?,
            2 => 2000 + third.parse::<u32>().ok()?,
            _ => return None,
        };
        (
            first.parse::<u32>().ok()?,
            second.parse::<u32>().ok()?,
            year,
        )
    };
    if !(1..=31).contains(&day) || !(1..=12).contains(&month) || !is_year(u64::from(year)) {
        return None;
    }
    Some(Date {
        day,
        month,
        year: Some(year),
        approx: None,
    })
}

/// Consume a year word that follows a numeric date's year.
///
/// The word is consumed but its punctuation is not, so a sentence-final period
/// stays where the source put it.
fn consume_optional_year_word(text: &str, pos: usize) -> usize {
    match year_word_at(text, pos) {
        Some((word, end)) if word.follows_date() => end,
        _ => pos,
    }
}

/// Whether a dotted date candidate continues as a version token instead of
/// ending there: another dot group, a pre-release suffix or a glued word.
///
/// A glued Russian year word ("31.12.2024г.", "15.01.24года") belongs to
/// the date and is consumed by [`consume_optional_year_word`], so it is not
/// a version tail.
fn date_has_version_tail(text: &str, pos: usize) -> bool {
    let rest = &text[pos..];
    if rest
        .strip_prefix('.')
        .is_some_and(|tail| tail.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    {
        return true;
    }
    if version_suffix_at(rest).is_some() {
        return true;
    }
    if year_word_at(text, pos).is_some_and(|(word, _)| word.follows_date()) {
        return false;
    }
    rest.chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

fn parse_month_date(text: &str, pos: usize) -> Option<Span> {
    let (day_end, day) = read_digits(text, pos);
    if day.is_empty() || day.len() > 2 {
        return None;
    }
    let day: u32 = day.parse().ok()?;
    if !(1..=31).contains(&day) {
        return None;
    }
    let word_start = skip_spaces(text, day_end);
    let (word_end, word) = read_word(text, word_start);
    let month = lexicon::month_from_genitive(&word.to_lowercase())?;
    let mut end = word_end;
    // Optional year after the month.
    let mut year = None;
    let year_start = skip_spaces(text, end);
    let (year_end, year_digits) = read_digits(text, year_start);
    if year_digits.len() == 4 {
        let value: u32 = year_digits.parse().ok()?;
        if is_year(u64::from(value)) {
            year = Some(value);
            end = consume_optional_year_word(text, year_end);
        }
    }
    Some(Span {
        start: pos,
        end,
        body: Body::Date(Date {
            day,
            month,
            year,
            approx: None,
        }),
        trailing: None,
    })
}

fn parse_time(text: &str, pos: usize) -> Option<Span> {
    let (hours_end, hours) = read_digits(text, pos);
    if hours.is_empty() || hours.len() > 2 {
        return None;
    }
    if !text[hours_end..].starts_with(':') {
        return None;
    }
    let (minutes_end, minutes) = read_digits(text, hours_end + 1);
    if minutes.len() != 2 {
        return None;
    }
    let mut end = minutes_end;
    let mut seconds = None;
    if text[end..].starts_with(':') {
        let (seconds_end, value) = read_digits(text, end + 1);
        if value.len() == 2 {
            seconds = Some(value.to_string());
            end = seconds_end;
        }
    }
    let hours_value: u32 = hours.parse().ok()?;
    let minutes_value: u32 = minutes.parse().ok()?;
    let seconds_value: u32 = seconds.as_deref().unwrap_or("0").parse().ok()?;
    if hours_value > 23 || minutes_value > 59 || seconds_value > 59 {
        return None;
    }
    let time = Time {
        hours: hours.to_string(),
        minutes: minutes.to_string(),
        seconds,
    };
    Some(Span {
        start: pos,
        end,
        body: Body::Number(Number {
            int: hours.to_string(),
            time: Some(time),
            ..Number::default()
        }),
        trailing: None,
    })
}

// ── Trailing constructs ──────────────────────────────────────────────────────

/// Parse the construct attached after a number: a unit, percentage, currency,
/// scale word, year abbreviation or a plus sign. Returns the trailing construct
/// (if any) and the end of the text the span owns.
fn parse_trailing(
    text: &str,
    pos: usize,
    number: &Number,
    expand_units: bool,
) -> Option<(Option<Trailing>, usize)> {
    let start = skip_spaces(text, pos);

    if text[start..].starts_with('%') {
        if !expand_units {
            return None;
        }
        return Some((
            Some(Trailing {
                kind: TrailingKind::Percent,
                currency: None,
            }),
            start + 1,
        ));
    }

    if start == pos
        && text[start..].starts_with('+')
        && !text[start + 1..].starts_with(|c: char| c.is_alphanumeric())
    {
        return Some((
            Some(Trailing {
                kind: TrailingKind::Plus,
                currency: None,
            }),
            start + 1,
        ));
    }

    if let Some(currency) = currency_at(&text[start..]) {
        if !expand_units {
            return None;
        }
        return Some((
            Some(Trailing {
                kind: TrailingKind::Currency(currency),
                currency: None,
            }),
            start + currency_symbol_len(&text[start..]),
        ));
    }

    // Scale words and money abbreviations ("млн", "тыс.", "руб.", "коп.").
    let (_token_end, token) = read_token(text, start);
    let token = token.trim_end_matches([',', ';', ':', '!', '?', ')', '»', '"']);
    let token_lower = token.to_lowercase();
    if let Some(scale) = Scale::from_token(&token_lower) {
        if !expand_units {
            return None;
        }
        let mut end = start + token.len();
        let mut currency = None;
        let after = skip_spaces(text, end);
        if let Some(currency_kind) = currency_at(&text[after..]) {
            currency = Some(currency_kind);
            end = after + currency_symbol_len(&text[after..]);
        }
        return Some((
            Some(Trailing {
                kind: TrailingKind::Scale(scale),
                currency,
            }),
            end,
        ));
    }
    // A currency word can end a sentence ("5 USD."); the period is not part
    // of the abbreviation there. A period that does belong to it ("руб.")
    // was already accepted by the exact lookup, which keeps consuming it.
    let (currency_token, currency_end) = match token_lower.strip_suffix('.') {
        Some(stripped) if Currency::from_symbol(&token_lower).is_none() => {
            (stripped, start + token.len() - 1)
        }
        _ => (token_lower.as_str(), start + token.len()),
    };
    if let Some(currency) = Currency::from_symbol(currency_token) {
        if !expand_units {
            return None;
        }
        return Some((
            Some(Trailing {
                kind: TrailingKind::Currency(currency),
                currency: None,
            }),
            currency_end,
        ));
    }

    // "г." after a year is the year abbreviation; after any other number the
    // "г" is a gram unit and the dot stays as punctuation.
    if is_year_value(&number.int) {
        if let Some((YearWord::Abbreviation, end)) = year_word_at(text, pos) {
            return Some((
                Some(Trailing {
                    kind: TrailingKind::YearAbbreviation,
                    currency: None,
                }),
                end,
            ));
        }
    }

    if text[start..].starts_with('°') {
        if !expand_units {
            return None;
        }
        let after_degree = skip_spaces(text, start + '°'.len_utf8());
        let (unit_end, degree) = read_word(text, after_degree);
        if degree == "C" || degree == "С" {
            return Some((
                Some(Trailing {
                    kind: TrailingKind::Unit(Unit {
                        forms: DEGREE_CELSIUS,
                        size_unit: false,
                    }),
                    currency: None,
                }),
                unit_end,
            ));
        }
        return Some((
            Some(Trailing {
                kind: TrailingKind::Unit(Unit {
                    forms: DEGREE,
                    size_unit: false,
                }),
                currency: None,
            }),
            start + '°'.len_utf8(),
        ));
    }

    if let Some((unit, length)) = unit_at(&text[start..]) {
        // With units left to the engine the whole construct belongs to the
        // unit symbol, so the number must not be claimed either.
        if !expand_units {
            return None;
        }
        // A dotted decimal keeps a physical unit in the text (the technical
        // register is "ноль точка пять кг"), but owns size units ("1.5em")
        // and percentages.
        if (number.is_dot_decimal() || number.leading_dot) && !unit.size_unit {
            return Some((None, pos));
        }
        return Some((
            Some(Trailing {
                kind: TrailingKind::Unit(unit),
                currency: None,
            }),
            start + length,
        ));
    }

    Some((None, pos))
}

/// Trailing construct of a range: a year-range word ("годы", "гг.") or a unit,
/// percentage or currency shared by both bounds.
fn parse_range_trailing(
    text: &str,
    pos: usize,
    right: &Number,
    expand_units: bool,
) -> Option<(Option<Trailing>, usize)> {
    if let Some((word, end)) = year_word_at(text, pos) {
        if word.is_range_word() {
            return Some((
                Some(Trailing {
                    kind: TrailingKind::YearRange,
                    currency: None,
                }),
                end,
            ));
        }
    }

    parse_trailing(text, pos, right, expand_units)
}

/// The word immediately before `pos`, lowercased ("по" in "с 1990 по 2020").
fn word_before(text: &str, pos: usize) -> String {
    let before = text[..pos].trim_end_matches([' ', '\u{a0}', '\t', '\n']);
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphabetic())
        .last()
        .map(|(i, _)| i)
        .unwrap_or(before.len());
    before[start..].to_lowercase()
}

/// A trailing "годы"/"гг." after the right bound of a word year range.
fn year_plural_after(text: &str, pos: usize) -> Option<(Trailing, usize)> {
    let (word, end) = year_word_at(text, pos)?;
    if !matches!(word, YearWord::Plural | YearWord::RangeAbbreviation) {
        return None;
    }
    Some((
        Trailing {
            kind: TrailingKind::YearRange,
            currency: None,
        },
        end,
    ))
}

fn currency_at(text: &str) -> Option<Currency> {
    let ch = text.chars().next()?;
    Currency::from_symbol(ch.to_string().as_str())
}

fn currency_symbol_len(text: &str) -> usize {
    text.chars().next().map_or(0, char::len_utf8)
}

fn unit_at(text: &str) -> Option<(Unit, usize)> {
    for token in UNIT_TOKENS {
        let Some(candidate) = text.get(..token.len()) else {
            continue;
        };
        if candidate.to_lowercase() != token {
            continue;
        }
        let after = text.get(token.len()..).and_then(|rest| rest.chars().next());
        if after.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        return lexicon::lookup_unit(token).map(|unit| (unit, token.len()));
    }
    None
}

/// Whether `character` is a Greek letter (the block and its extended forms).
///
/// A Greek letter after a digit is a formula (`2π`), not the tail of an
/// alphanumeric identifier, so it does not cancel the number.
fn is_greek_letter(character: char) -> bool {
    ('\u{0370}'..='\u{03FF}').contains(&character) || ('\u{1F00}'..='\u{1FFF}').contains(&character)
}

fn is_year_value(digits: &str) -> bool {
    digits.len() == 4 && digits.parse::<u64>().is_ok_and(is_year)
}

// ── Suffix tables ────────────────────────────────────────────────────────────

/// An English ordinal suffix glued to the digits ("1st", "22nd", "3rd",
/// "4th"): the two letters must not be the beginning of a longer word.
fn english_ordinal_suffix_at(text: &str) -> Option<(OrdinalSuffix, usize)> {
    const SUFFIXES: [&str; 4] = ["st", "nd", "rd", "th"];
    let head = text.get(..2)?;
    if !SUFFIXES
        .iter()
        .any(|suffix| head.eq_ignore_ascii_case(suffix))
    {
        return None;
    }
    if text
        .get(2..)
        .is_some_and(|rest| rest.starts_with(|ch: char| ch.is_ascii_alphabetic()))
    {
        return None;
    }
    Some((OrdinalSuffix::English, 2))
}
fn version_suffix_at(text: &str) -> Option<(&'static str, Option<String>, usize)> {
    let rest = text.strip_prefix('-')?;
    let letters: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if letters.is_empty() {
        return None;
    }
    let word = lexicon::version_suffix_word(&letters)?;
    let digits: String = rest[letters.len()..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let length = 1 + letters.len() + digits.len();
    let digits = (!digits.is_empty()).then_some(digits);
    Some((word, digits, length))
}

fn half_at(text: &str) -> Option<(MixedFraction, usize)> {
    let ch = text.chars().next()?;
    let half = match ch {
        '½' => MixedFraction::Half,
        '¼' => MixedFraction::Quarter,
        '¾' => MixedFraction::ThreeQuarters,
        _ => return None,
    };
    Some((half, ch.len_utf8()))
}

// ── Small text helpers ───────────────────────────────────────────────────────

#[derive(Clone)]
struct NumParser<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> NumParser<'a> {
    fn new(text: &'a str, pos: usize) -> Self {
        Self { text, pos }
    }

    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    fn digits(&mut self) -> Option<String> {
        let start = self.pos;
        while self
            .text
            .as_bytes()
            .get(self.pos)
            .is_some_and(u8::is_ascii_digit)
        {
            self.pos += 1;
        }
        (self.pos > start).then(|| self.text[start..self.pos].to_string())
    }

    /// A space/NBSP-separated three-digit group of one number ("10 000").
    fn space_group(&mut self) -> Option<String> {
        let ch = self.peek()?;
        if ch != ' ' && ch != '\u{a0}' {
            return None;
        }
        let after = skip_spaces(self.text, self.pos);
        let digits: String = self.text[after..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.len() != 3 || self.text[after + 3..].starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        self.pos = after + 3;
        Some(digits)
    }

    fn comma_fraction(&mut self) -> Option<String> {
        let start = self.pos + 1;
        if !self.text[self.pos..].starts_with(',') {
            return None;
        }
        let digits: String = self.text[start..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.is_empty() {
            return None;
        }
        self.pos = start + digits.len();
        Some(digits)
    }

    fn dot_group(&mut self) -> Option<String> {
        let start = self.pos + 1;
        if !self.text[self.pos..].starts_with('.') {
            return None;
        }
        let digits: String = self.text[start..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.is_empty() {
            return None;
        }
        self.pos = start + digits.len();
        Some(digits)
    }

    fn slash_group(&mut self) -> Option<RatioSide> {
        if !self.text[self.pos..].starts_with('/') {
            return None;
        }
        let mut parser = NumParser::new(self.text, self.pos + 1);
        let int = parser.digits()?;
        let mut comma_frac = None;
        let mut dot_frac = None;
        if let Some(frac) = parser.comma_fraction() {
            comma_frac = Some(frac);
        } else if let Some(frac) = parser.dot_group() {
            dot_frac = Some(frac);
        }
        self.pos = parser.pos;
        Some(RatioSide {
            int,
            comma_frac,
            dot_frac,
        })
    }
}

pub(crate) fn skip_spaces(text: &str, pos: usize) -> usize {
    let mut cursor = pos;
    while let Some(ch) = text[cursor..].chars().next() {
        if ch == ' ' || ch == '\u{a0}' || ch == '\t' {
            cursor += ch.len_utf8();
        } else {
            break;
        }
    }
    cursor
}

pub(crate) fn read_digits(text: &str, pos: usize) -> (usize, &str) {
    let mut cursor = pos;
    while text.as_bytes().get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
    }
    (cursor, &text[pos..cursor])
}

pub(crate) fn read_word(text: &str, pos: usize) -> (usize, &str) {
    let mut cursor = pos;
    for ch in text[pos..].chars() {
        if ch.is_alphabetic() {
            cursor += ch.len_utf8();
        } else {
            break;
        }
    }
    (cursor, &text[pos..cursor])
}

fn read_token(text: &str, pos: usize) -> (usize, &str) {
    let mut cursor = pos;
    for ch in text[pos..].chars() {
        if ch.is_whitespace() {
            break;
        }
        cursor += ch.len_utf8();
    }
    (cursor, &text[pos..cursor])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roman_value_rejects_underflowing_numerals() {
        // Six I's before V (or six C's before D) would drive the reverse
        // accumulator negative; that input is not a roman numeral, and the
        // scanner must reject it instead of panicking.
        assert_eq!(roman_value("IIIIIIV"), None);
        assert_eq!(roman_value("CCCCCCD"), None);
        assert_eq!(roman_value("XIV"), Some(14));
        assert_eq!(roman_value("XXXIX"), Some(39));
    }

    #[test]
    fn ordinal_suffix_inventory_covers_the_reader() {
        assert_eq!(
            OrdinalSuffix::at("ого"),
            Some((OrdinalSuffix::MascGenitive, 6))
        );
        assert_eq!(
            OrdinalSuffix::at("ими"),
            Some((OrdinalSuffix::Instrumental, 6))
        );
        assert_eq!(
            OrdinalSuffix::at("ие"),
            Some((OrdinalSuffix::Nominative, 4))
        );
        assert_eq!(
            OrdinalSuffix::at("й день"),
            Some((OrdinalSuffix::AmbiguousFeminine, 2))
        );
        assert_eq!(
            OrdinalSuffix::at("ую"),
            Some((OrdinalSuffix::FeminineAccusative, 4))
        );
        assert_eq!(OrdinalSuffix::at("о"), None);
    }
    #[test]
    fn year_word_tokenizer_ignores_glued_punctuation() {
        fn token_at(text: &str, pos: usize) -> Option<(YearWord, &str)> {
            year_word_at(text, pos).map(|(word, end)| (word, &text[..end]))
        }
        assert_eq!(
            token_at("2024 год", 4),
            Some((YearWord::Nominative, "2024 год"))
        );
        assert_eq!(
            token_at("2024 год.", 4),
            Some((YearWord::Nominative, "2024 год"))
        );

        assert_eq!(
            token_at("2024 Год.", 4),
            Some((YearWord::Nominative, "2024 Год"))
        );
        assert_eq!(
            token_at("2024 года,", 4),
            Some((YearWord::Genitive, "2024 года"))
        );
        assert_eq!(
            token_at("2024 году)", 4),
            Some((YearWord::Dative, "2024 году"))
        );
        assert_eq!(
            token_at("2024 год**", 4),
            Some((YearWord::Nominative, "2024 год"))
        );
        assert_eq!(
            token_at("2024 г.", 4),
            Some((YearWord::Abbreviation, "2024 г."))
        );
        assert_eq!(
            token_at("2024 годы.", 4),
            Some((YearWord::Plural, "2024 годы"))
        );
        assert_eq!(
            token_at("2024\nгод.", 4),
            Some((YearWord::Nominative, "2024\nгод"))
        );
        assert_eq!(token_at("2024 годовой.", 4), None);
        assert_eq!(token_at("2024 ...", 4), None);
        assert_eq!(
            token_at("2024 г.,", 4),
            Some((YearWord::Abbreviation, "2024 г."))
        );
        assert_eq!(
            token_at("2024 г.**", 4),
            Some((YearWord::Abbreviation, "2024 г."))
        );
        assert_eq!(token_at("2024\n\nгод", 4), None);
        assert_eq!(
            token_at("2024\r\nгод", 4),
            Some((YearWord::Nominative, "2024\r\nгод"))
        );
        assert_eq!(token_at("2024\r\n\r\nгод", 4), None);
        assert_eq!(token_at("2024\u{2028}\u{2028}год", 4), None);
    }

    #[test]
    fn date_tail_guard_keeps_a_glued_year_word_only() {
        assert!(!date_has_version_tail("31.12.2024г.", 10));
        assert!(!date_has_version_tail("15.01.24года", 8));
        assert!(date_has_version_tail("15.01.2024abc", 10));
        assert!(date_has_version_tail("7.3.11.rc1", 6));
        assert!(date_has_version_tail("7.3.11.2", 6));
        assert!(date_has_version_tail("7.3.11-rc1", 6));
    }

    #[test]
    fn approximation_prefix_claims_ranges_and_letter_runs() {
        // A prefix owns the whole construct: a range stores the prefix in its
        // left bound, and a digit+letter token keeps the run on the number.
        let range = scan("~30–35B токенов", true);
        assert_eq!(range.len(), 1);
        let Body::Range { left, right } = &range[0].body else {
            panic!("expected a range, got {:?}", range[0].body);
        };
        assert_eq!(left.approx, Some(Approx::Tilde));
        assert_eq!(right.letters.as_deref(), Some("B"));

        let token = scan("~3B", true);
        assert_eq!(token.len(), 1);
        let Body::Number(number) = &token[0].body else {
            panic!("expected a number, got {:?}", token[0].body);
        };
        assert_eq!(number.approx, Some(Approx::Tilde));
        assert_eq!(number.letters.as_deref(), Some("B"));

        // Without a prefix the run belongs to the abbreviation layer, and a
        // model name must not turn into a range.
        assert!(scan("45B", true).is_empty());
        assert!(scan("Qwen4-35B-A3B", true).is_empty());
        // A digit glued to the run keeps the token whole.
        assert!(scan("~3B5", true).is_empty());
    }

    #[test]
    fn thousand_scale_k_is_claimed_before_a_letter_run() {
        let range = scan("30–35k токенов", true);
        assert_eq!(range.len(), 1);
        assert!(matches!(
            range[0].trailing.map(|trailing| trailing.kind),
            Some(TrailingKind::Scale(Scale::Thousand))
        ));
        // The plain number takes the same scale, with or without a prefix.
        let token = scan("~30k", true);
        assert_eq!(token.len(), 1);
        assert!(matches!(
            token[0].trailing.map(|trailing| trailing.kind),
            Some(TrailingKind::Scale(Scale::Thousand))
        ));
        assert!(matches!(
            scan("30k", true)
                .first()
                .and_then(|span| span.trailing.map(|trailing| trailing.kind)),
            Some(TrailingKind::Scale(Scale::Thousand))
        ));

        // An upper-case K names a resolution standard, not the scale.
        assert!(scan("4K", true).is_empty());
        // A token that continues after the k keeps its own reading: "kb" is a
        // size unit and "30k2" an alphanumeric token.
        assert!(matches!(
            scan("30kb", true)
                .first()
                .and_then(|span| span.trailing.map(|trailing| trailing.kind)),
            Some(TrailingKind::Unit(_))
        ));
        assert!(scan("30k2", true).is_empty());
    }

    #[test]
    fn a_range_shares_its_letter_run_without_a_prefix() {
        let range = scan("30–35B", true);
        assert_eq!(range.len(), 1);
        let Body::Range { right, .. } = &range[0].body else {
            panic!("expected a range, got {:?}", range[0].body);
        };
        assert_eq!(right.letters.as_deref(), Some("B"));
        // A compound token whose run a dash continues keeps the abbreviation
        // layer instead of becoming a range with a letter suffix.
        assert!(scan("4-35B-A3B", true).is_empty());
    }
}
