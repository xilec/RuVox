//! Homographs: the default reading of a word and rules that choose another
//! one by the neighbouring words.
//!
//! The table (`homographs.tsv`):
//!
//! ```text
//! @NAME<TAB>words by commas                      a class of words
//! %NAME<TAB>rules with the variants A and B      a template of rules
//! word<TAB>default<TAB>rules | %NAME(variantA,variantB)
//! ```
//!
//! Rules are `condition[&condition...]=>variant` separated by `;`; the first
//! one that holds wins. The variant `?` stops the rules: the word is read as
//! if none held. A condition is `kind:values by commas`, a value is a word or
//! a `@NAME` class:
//!
//! - `p`, `n`, `pp`, `nn` — the previous word, the next one, the one before
//!   the previous, the one after the next is in the list (`^`: no word on the
//!   left, `$`: none on the right);
//! - `ps`, `ns` — the previous/next word ends with a value and is longer;
//! - `pst`, `nst` — the previous/next word starts with a value;
//! - `rs` — some word further right in the same piece ends with a value and is
//!   longer.
//!
//! A variant is the word with `+` before the stressed vowels (none for a word
//! without vowels); it may differ from the word in е/ё only. Words are
//! compared without the difference between `е` and `ё`.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::Result;

use super::letters::{fold_yo, is_stressed_word, without_marks};
use super::table::{read_table, table_error};
/// The neighbour of a word a condition looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Neighbour {
    Previous,
    Next,
    BeforePrevious,
    AfterNext,
    AnyFollowing,
}

/// How a neighbour is compared with a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Match {
    Whole,
    Ending,
    Beginning,
}

#[derive(Debug, Clone)]
struct Condition {
    neighbour: Neighbour,
    compare: Match,
    values: BTreeSet<String>,
}

#[derive(Debug, Clone)]
struct Rule {
    conditions: Vec<Condition>,
    /// Empty: the rule stops the search and lets the default decide.
    variant: String,
}

#[derive(Debug, Clone, Default)]
struct RowData {
    default_variant: String,
    rules: Vec<Rule>,
    variants: Vec<String>,
}

/// The parsed `homographs.tsv`.
#[derive(Debug)]
pub struct HomographTable {
    rows: BTreeMap<String, RowData>,
}

/// The reading of a word by the table.
#[derive(Debug, Clone)]
pub(crate) struct Choice {
    pub variant: String,
    /// `true` when a rule chose it, `false` for the default reading.
    pub by_rule: bool,
}

impl HomographTable {
    /// The neighbour sentinel for "no word on the left".
    pub(crate) const NO_WORD_BEFORE: &'static str = "^";
    /// The neighbour sentinel for "no word on the right".
    pub(crate) const NO_WORD_AFTER: &'static str = "$";

    /// Parse the table named `name`; errors name the line.
    pub(crate) fn parse(data: &str, name: &str) -> Result<Self> {
        let mut classes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut templates: BTreeMap<String, String> = BTreeMap::new();
        let mut rows: BTreeMap<String, RowData> = BTreeMap::new();

        for row in read_table(data) {
            let fail = |what: String| table_error(name, row.line, what);
            if row.fields.len() < 2 || row.fields[0].is_empty() {
                return Err(fail(
                    "expected at least two tab-separated fields".to_string(),
                ));
            }
            let key = row.fields[0];
            let mut chars = key.chars();
            let first = chars.next().unwrap_or('\0');
            if first == '@' {
                let mut words = BTreeSet::new();
                for word in super::table::split(row.fields[1], ',') {
                    if word.is_empty() {
                        return Err(fail(format!("an empty word in the class '{key}'")));
                    }
                    words.insert(fold_yo(word));
                }
                if classes.insert(key.to_string(), words).is_some() {
                    return Err(fail(format!("the class '{key}' is repeated")));
                }
                continue;
            }
            if first == '%' {
                if templates
                    .insert(key.to_string(), row.fields[1].to_string())
                    .is_some()
                {
                    return Err(fail(format!("the template '{key}' is repeated")));
                }
                continue;
            }

            let word = fold_yo(key);
            let check_variant = |variant: &str| -> Result<()> {
                if !is_stressed_word(variant) || fold_yo(&without_marks(variant)) != word {
                    return Err(fail(format!(
                        "the variant '{variant}' is not the word '{key}'"
                    )));
                }
                if !variant.contains('+') && has_vowel(variant) {
                    return Err(fail(format!("the variant '{variant}' has no stress")));
                }
                Ok(())
            };

            let mut parsed = RowData {
                default_variant: row.fields[1].to_string(),
                ..RowData::default()
            };
            check_variant(&parsed.default_variant)?;

            let mut spec = row.fields.get(2).copied().unwrap_or("").to_string();
            let mut variant_a = String::new();
            let mut variant_b = String::new();
            if spec.starts_with('%') {
                let open = spec.find('(');
                let comma = open.and_then(|open| spec[open..].find(',').map(|at| at + open));
                if open.is_none() || comma.is_none() || !spec.ends_with(')') {
                    return Err(fail("expected %NAME(variantA,variantB)".to_string()));
                }
                let (open, comma) = (open.unwrap(), comma.unwrap());
                let name = &spec[..open];
                let Some(found) = templates.get(name) else {
                    return Err(fail(format!("unknown template '{name}'")));
                };
                variant_a = spec[open + 1..comma].to_string();
                variant_b = spec[comma + 1..spec.len() - 1].to_string();
                spec = found.clone();
            }

            for piece in super::table::split(&spec, ';') {
                let text = piece.trim_matches(' ');
                if text.is_empty() {
                    continue;
                }
                let Some(arrow) = text.find("=>") else {
                    return Err(fail(format!("expected 'condition=>variant' in '{text}'")));
                };
                let mut rule = Rule {
                    conditions: Vec::new(),
                    variant: text[arrow + 2..].to_string(),
                };
                if !variant_a.is_empty() && rule.variant == "A" {
                    rule.variant = variant_a.clone();
                } else if !variant_b.is_empty() && rule.variant == "B" {
                    rule.variant = variant_b.clone();
                }
                if rule.variant == "?" {
                    rule.variant.clear();
                } else {
                    check_variant(&rule.variant)?;
                }
                for condition_text in super::table::split(&text[..arrow], '&') {
                    let Some(colon) = condition_text.find(':') else {
                        return Err(fail(format!(
                            "expected 'kind:values' in '{condition_text}'"
                        )));
                    };
                    let kind = &condition_text[..colon];
                    let Some((neighbour, compare)) = condition_kind(kind) else {
                        return Err(fail(format!("unknown condition '{kind}'")));
                    };
                    let mut condition = Condition {
                        neighbour,
                        compare,
                        values: BTreeSet::new(),
                    };
                    for value in super::table::split(&condition_text[colon + 1..], ',') {
                        if value.is_empty() {
                            return Err(fail(format!("an empty value in '{condition_text}'")));
                        }
                        if let Some(name) = value.strip_prefix('@') {
                            let full = format!("@{name}");
                            let Some(found) = classes.get(&full) else {
                                return Err(fail(format!("unknown class '{full}'")));
                            };
                            condition.values.extend(found.iter().cloned());
                        } else {
                            condition.values.insert(fold_yo(value));
                        }
                    }
                    rule.conditions.push(condition);
                }
                parsed.rules.push(rule);
            }

            parsed.variants.push(parsed.default_variant.clone());
            for rule in &parsed.rules {
                if !rule.variant.is_empty() && !parsed.variants.contains(&rule.variant) {
                    parsed.variants.push(rule.variant.clone());
                }
            }
            if rows.insert(word, parsed).is_some() {
                return Err(fail(format!("the word '{key}' is already in the table")));
            }
        }
        Ok(Self { rows })
    }

    /// The readings of a word of the table: the default one, then those of its
    /// rules; `None` for another word.
    pub(crate) fn variants(&self, word: &str) -> Option<&[String]> {
        self.rows.get(word).map(|row| row.variants.as_slice())
    }

    /// The reading of `word` by its neighbours.
    ///
    /// The neighbours are folded (`ё` as `е`); the sentinels stand for "no
    /// word" on the left and on the right. `following` are the words after
    /// `word` up to the next mark.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply(
        &self,
        word: &str,
        previous: &str,
        next: &str,
        before_previous: &str,
        after_next: &str,
        following: &[String],
    ) -> Option<Choice> {
        let row = self.rows.get(word)?;
        let neighbours = [previous, next, before_previous, after_next];
        let holds = |condition: &Condition| -> bool {
            if condition.neighbour == Neighbour::AnyFollowing {
                return following.iter().any(|other| {
                    condition
                        .values
                        .iter()
                        .any(|value| ends_with_strictly(other, value))
                });
            }
            let neighbour = neighbours[condition.neighbour as usize];
            if condition.compare == Match::Whole {
                return condition.values.contains(neighbour);
            }
            if neighbour == Self::NO_WORD_BEFORE || neighbour == Self::NO_WORD_AFTER {
                return false;
            }
            condition
                .values
                .iter()
                .any(|value| match condition.compare {
                    Match::Ending => ends_with_strictly(neighbour, value),
                    Match::Beginning => neighbour.starts_with(value.as_str()),
                    Match::Whole => unreachable!(),
                })
        };
        for rule in &row.rules {
            if rule.conditions.iter().all(holds) {
                if rule.variant.is_empty() {
                    break;
                }
                return Some(Choice {
                    variant: rule.variant.clone(),
                    by_rule: true,
                });
            }
        }
        Some(Choice {
            variant: row.default_variant.clone(),
            by_rule: false,
        })
    }
}

/// The neighbour and the match of a condition kind.
fn condition_kind(kind: &str) -> Option<(Neighbour, Match)> {
    Some(match kind {
        "p" => (Neighbour::Previous, Match::Whole),
        "n" => (Neighbour::Next, Match::Whole),
        "pp" => (Neighbour::BeforePrevious, Match::Whole),
        "nn" => (Neighbour::AfterNext, Match::Whole),
        "ps" => (Neighbour::Previous, Match::Ending),
        "ns" => (Neighbour::Next, Match::Ending),
        "pst" => (Neighbour::Previous, Match::Beginning),
        "nst" => (Neighbour::Next, Match::Beginning),
        "rs" => (Neighbour::AnyFollowing, Match::Ending),
        _ => return None,
    })
}

fn ends_with_strictly(text: &str, ending: &str) -> bool {
    text.len() > ending.len() && text.ends_with(ending)
}

pub(crate) fn has_vowel(word: &str) -> bool {
    word.chars().any(super::letters::is_vowel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;
    use crate::text::letters::is_russian_word;

    fn table() -> HomographTable {
        let data = concat!(
            "# test table\n",
            "@PREV\tта,эта\n",
            "@ACC\tна,в\n",
            "%T\tp:@PREV=>A; n:слово=>B\n",
            "дома\tд+ома\t%T(д+ома,дом+а)\n",
            "село\tсел+о\tp:мой=>с+ело; pp:не=>с+ело; nn:же=>с+ело; n:$=>с+ело; p:^=>с+ело\n",
            "луна\tлун+а\tps:ого=>л+уна; pst:пре=>л+уна; rs:ет=>л+уна\n",
            "гора\tгор+а\tn:на=>?; p:^=>г+ора\n",
            "замок\tз+амок\tp:@ACC=>зам+ок; p:^=>з+амок\n",
            "ёлка\t+ёлка\tp:^=>+ёлка\n",
        );
        HomographTable::parse(data, "homographs.tsv").unwrap()
    }

    fn choice(
        table: &HomographTable,
        word: &str,
        inputs: (&str, &str, &str, &str, &[&str]),
    ) -> (String, bool) {
        let (previous, next, before_previous, after_next, following) = inputs;
        let following: Vec<String> = following.iter().map(|value| value.to_string()).collect();
        let choice = table
            .apply(
                word,
                previous,
                next,
                before_previous,
                after_next,
                &following,
            )
            .unwrap();
        (choice.variant, choice.by_rule)
    }

    #[test]
    fn default_reading_is_without_a_rule() {
        assert_eq!(
            choice(&table(), "дома", ("мой", "дом", "^", "^", &[])),
            ("д+ома".to_string(), false)
        );
    }

    #[test]
    fn whole_word_conditions_match_neighbours() {
        let table = table();
        assert_eq!(
            choice(&table, "дома", ("та", "дом", "^", "^", &[])),
            ("д+ома".to_string(), true)
        );
        assert_eq!(
            choice(&table, "дома", ("эта", "дом", "^", "^", &[])),
            ("д+ома".to_string(), true)
        );
        assert_eq!(
            choice(&table, "дома", ("мой", "слово", "^", "^", &[])),
            ("дом+а".to_string(), true)
        );
        // The previous word of "село" is checked, then the one before it.
        assert_eq!(
            choice(&table, "село", ("мой", "дом", "^", "^", &[])),
            ("с+ело".to_string(), true)
        );
        assert_eq!(
            choice(&table, "село", ("дом", "дом", "не", "^", &[])),
            ("с+ело".to_string(), true)
        );
        assert_eq!(
            choice(&table, "село", ("дом", "дом", "^", "же", &[])),
            ("с+ело".to_string(), true)
        );
    }

    #[test]
    fn ending_and_beginning_conditions() {
        let table = table();
        assert_eq!(
            choice(&table, "луна", ("крутого", "дом", "^", "^", &[])),
            ("л+уна".to_string(), true)
        );
        assert_eq!(
            choice(&table, "луна", ("прежний", "дом", "^", "^", &[])),
            ("л+уна".to_string(), true)
        );
        // ps is not a whole-word match: the neighbour must be longer.
        assert_eq!(
            choice(&table, "луна", ("ого", "дом", "^", "^", &[])),
            ("лун+а".to_string(), false)
        );
    }

    #[test]
    fn any_following_word_condition() {
        let table = table();
        assert_eq!(
            choice(&table, "луна", ("дом", "дом", "^", "^", &["живет"])),
            ("л+уна".to_string(), true)
        );
        // The following word must be longer than the value.
        assert_eq!(
            choice(&table, "луна", ("дом", "дом", "^", "^", &["ет"])),
            ("лун+а".to_string(), false)
        );
    }

    #[test]
    fn sentinels_stand_for_no_neighbour() {
        let table = table();
        assert_eq!(
            choice(&table, "село", ("^", "дом", "^", "^", &[])),
            ("с+ело".to_string(), true)
        );
        assert_eq!(
            choice(&table, "село", ("дом", "$", "^", "^", &[])),
            ("с+ело".to_string(), true)
        );
        // A sentinel is not an ending.
        assert_eq!(
            choice(&table, "луна", ("^", "дом", "^", "^", &[])),
            ("лун+а".to_string(), false)
        );
    }

    #[test]
    fn question_mark_stops_the_rules() {
        let table = table();
        assert_eq!(
            choice(&table, "гора", ("мой", "на", "^", "^", &[])),
            ("гор+а".to_string(), false)
        );
        assert_eq!(
            choice(&table, "гора", ("^", "дом", "^", "^", &[])),
            ("г+ора".to_string(), true)
        );
    }

    #[test]
    fn classes_are_folded_and_applied() {
        let table = table();
        assert_eq!(
            choice(&table, "замок", ("на", "дом", "^", "^", &[])),
            ("зам+ок".to_string(), true)
        );
        assert_eq!(
            choice(&table, "елка", ("^", "дом", "^", "^", &[])),
            ("+ёлка".to_string(), true)
        );
        // The word is looked up with 'ё' folded to 'е'.
        assert!(table.variants("елка").is_some());
        assert!(table.variants("ёлка").is_none());
        assert_eq!(table.variants("елка").unwrap().len(), 1);
    }

    #[test]
    fn malformed_tables_are_rejected_with_the_line() {
        let cases = [
            (
                "дома\tд+ома\tp:мой=>д+ома\nдома\tд+ома\n",
                "already in the table",
            ),
            ("@C\tа\n@C\tб\n", "is repeated"),
            ("дом\tд+ом\tp:@MISSING=>д+ом\n", "unknown class"),
            ("дом\tд+ом\tp:мой=>д+м\n", "is not the word"),
            ("дом\tд+ом\tp:мой->д+ом\n", "condition=>variant"),
            ("дом\tд+ом\tx:мой=>д+ом\n", "unknown condition"),
            ("дом\n", "two tab-separated"),
            ("дом\tд+ом\t%MISSING(д+ом,дом+а)\n", "unknown template"),
        ];
        for (data, expected) in cases {
            let error = HomographTable::parse(data, "homographs.tsv").unwrap_err();
            assert!(matches!(error, Error::BundleCorrupt(_)), "{data:?}");
            let text = format!("{error}");
            assert!(text.contains("homographs.tsv"), "{data:?}: {text}");
            assert!(text.contains(expected), "{data:?}: {text}");
        }
    }

    #[test]
    fn rows_without_rules_parse() {
        let table = HomographTable::parse("дом\tд+ом\n", "homographs.tsv").unwrap();
        let choice = table.apply("дом", "^", "$", "^", "^", &[]).unwrap();
        assert_eq!(choice.variant, "д+ом");
        assert!(!choice.by_rule);
    }

    #[test]
    fn unstressed_variant_is_rejected() {
        let error = HomographTable::parse("дом\tдом\n", "homographs.tsv").unwrap_err();
        assert!(format!("{error}").contains("has no stress"));
    }

    #[test]
    fn russian_word_is_required() {
        assert!(!is_russian_word("Дом"));
        let error = HomographTable::parse("Дом\tд+ом\n", "homographs.tsv").unwrap_err();
        assert!(format!("{error}").contains("is not the word"));
    }
}
