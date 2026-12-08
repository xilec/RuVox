//! Stress, `ё` and pauses of a normalized sentence.
//!
//! The input is lower-case Russian words and marks, next to the words or after
//! a space. A `+` before a vowel is the stress set by the user; any other `+`
//! is dropped. The order of the stage: user marks, hyphenated words, `ё`,
//! homographs, overrides, one vowel, the dictionary, the model. Every word of
//! the result that has a vowel has a stress.
//!
//! Files read from the text directory, by fixed name: `stress.dict` (required),
//! `yo.dict`, `yo_extra.tsv`, `homographs.tsv`, `stress_overrides.tsv`,
//! `hyphen.tsv`, `no_pause_words.txt`, `e_to_eh.tsv`, `homographs_priors.tsv`,
//! and `stress.onnx` with `stress_vocab.txt`. A file that is not there turns
//! its part off; only `stress.dict` is required.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::error::{Error, Result};

use super::TextRange;
use super::homographs::HomographTable;
use super::letters::{
    fold_yo, has_yo, is_russian_word, is_stressed_word, is_vowel, letter_at, letter_count,
    without_marks,
};
use super::stress_dict::{Marks, StressDict};
use super::stress_model::StressModel;
use super::table::{read_table, split, table_error};

const DICTIONARY_FILE: &str = "stress.dict";
const YO_FILE: &str = "yo.dict";
const YO_EXTRA_FILE: &str = "yo_extra.tsv";
const HOMOGRAPHS_FILE: &str = "homographs.tsv";
const OVERRIDES_FILE: &str = "stress_overrides.tsv";
const HYPHEN_FILE: &str = "hyphen.tsv";
const NO_PAUSE_FILE: &str = "no_pause_words.txt";
const E_TO_EH_FILE: &str = "e_to_eh.tsv";
const MODEL_FILE: &str = "stress.onnx";
const MODEL_VOCABULARY_FILE: &str = "stress_vocab.txt";
const HOMOGRAPH_PRIORS_FILE: &str = "homographs_priors.tsv";

/// The stage parameters.
#[derive(Debug, Clone, Default)]
pub struct StressParams {
    /// Check the checksums of the dictionaries at load: reads the files whole.
    pub verify_dictionaries: bool,
}

/// What decided the stress of a word.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StressSource {
    #[default]
    None,
    User,
    Clitic,
    Override,
    HomographRule,
    HomographDefault,
    HomographModel,
    NoVowels,
    OneVowel,
    Dictionary,
    Yo,
    Model,
    Fallback,
}

/// How a part of a hyphenated word is joined with its neighbour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Join {
    #[default]
    None,
    /// The part reads as one word with the next part.
    Next,
    /// The part reads as one word with the previous part.
    Previous,
}

/// A word, a part of a hyphenated word or a separator of one symbol, in the
/// order of the text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StressItem {
    pub is_word: bool,
    /// As it stands in the text, without stress marks.
    pub written: String,
    /// With `ё` restored.
    pub text: String,
    /// A `+` before every stressed vowel.
    pub stressed: String,
    /// What decided the stress of the word.
    pub source: StressSource,
    /// The part reads as one word with this neighbour part.
    pub join: Join,
    /// The first part of a compound word in -о/-е: stressed as its stem.
    pub compound: bool,
    /// The range of the written word in the stress input; for a joined
    /// hyphenated word the range covers all its parts.
    pub source_range: TextRange,
}

impl StressItem {
    fn word(written: String, stressed: String, source_range: TextRange) -> Self {
        Self {
            is_word: true,
            written: written.clone(),
            text: written,
            stressed,
            source_range,
            ..Self::default()
        }
    }

    fn separator(symbol: &str, source_range: TextRange) -> Self {
        Self {
            written: symbol.to_string(),
            text: symbol.to_string(),
            stressed: symbol.to_string(),
            source_range,
            ..Self::default()
        }
    }
}

/// The text with a `+` before every stressed letter.
#[allow(dead_code)]
pub(crate) fn stressed_text(items: &[StressItem]) -> String {
    items.iter().map(|item| item.stressed.as_str()).collect()
}

/// The parsed tables and the model of the stress stage.
pub struct Stresser {
    dictionary: StressDict,
    yo: Option<StressDict>,
    yo_extra: BTreeMap<String, String>,
    overrides: BTreeMap<String, String>,
    e_to_eh: BTreeMap<String, String>,
    yo_first: BTreeMap<String, String>,
    homographs: Option<HomographTable>,
    prefixes: BTreeSet<String>,
    suffixes: BTreeSet<String>,
    letter_names: BTreeSet<String>,
    no_pause: Vec<Vec<String>>,
    model: Option<StressModel>,
    /// The prevailing reading of a word and the confidence the other reading
    /// needs. Kept for the homograph stage even without its models.
    priors: BTreeMap<String, Prior>,
}

impl std::fmt::Debug for Stresser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stresser")
            .field("words", &self.dictionary.len())
            .finish()
    }
}

/// The prevailing reading of a homograph.
#[derive(Debug, Clone)]
struct Prior {
    reading: String,
    #[allow(dead_code)] // only a homograph model uses it; there are none here
    confidence: f64,
}

impl Stresser {
    /// Read the files of the stage from `dir`.
    pub fn load(dir: &Path, params: &StressParams) -> Result<Self> {
        let verify = params.verify_dictionaries;
        let dictionary = StressDict::load(&dir.join(DICTIONARY_FILE), DICTIONARY_FILE, verify)?;

        let yo = match read_optional(dir, YO_FILE)? {
            Some(data) => Some(StressDict::from_bytes(YO_FILE, data, verify)?),
            None => None,
        };

        let mut yo_extra = BTreeMap::new();
        if let Some(text) = read_text(dir, YO_EXTRA_FILE)? {
            for row in read_table(&text) {
                if row.fields.len() < 2 || row.fields[0].is_empty() {
                    return Err(table_error(
                        YO_EXTRA_FILE,
                        row.line,
                        "expected 2 tab-separated fields",
                    ));
                }
                let word = row.fields[0];
                let with_yo = row.fields[1];
                if !is_russian_word(with_yo) || fold_yo(with_yo) != fold_yo(word) {
                    return Err(table_error(
                        YO_EXTRA_FILE,
                        row.line,
                        format!("'{with_yo}' is not '{word}' with 'ё'"),
                    ));
                }
                yo_extra.insert(word.to_string(), with_yo.to_string());
            }
        }

        let mut overrides = BTreeMap::new();
        if let Some(text) = read_text(dir, OVERRIDES_FILE)? {
            for row in read_table(&text) {
                if row.fields.len() < 2 || row.fields[0].is_empty() {
                    return Err(table_error(
                        OVERRIDES_FILE,
                        row.line,
                        "expected 2 tab-separated fields",
                    ));
                }
                let word = row.fields[0];
                let stressed = row.fields[1];
                let letters = fold_yo(&without_marks(stressed));
                let parts = split(&letters, '-');
                // A word with a vowel is given with its stress.
                let has_stress =
                    stressed.contains('+') || parts.iter().all(|part| count_vowels(part) == 0);
                if !is_stressed_hyphenated(stressed) || letters != fold_yo(word) || !has_stress {
                    return Err(table_error(
                        OVERRIDES_FILE,
                        row.line,
                        format!("'{stressed}' is not '{word}' with '+' before the stressed vowels"),
                    ));
                }
                overrides.insert(word.to_string(), stressed.to_string());
            }
        }

        let mut e_to_eh = BTreeMap::new();
        if let Some(text) = read_text(dir, E_TO_EH_FILE)? {
            let mut ending_classes: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for row in read_table(&text) {
                if row.fields.len() < 2 || row.fields[0].is_empty() {
                    return Err(table_error(
                        E_TO_EH_FILE,
                        row.line,
                        "expected 2 tab-separated fields",
                    ));
                }
                let stem = row.fields[0];
                let hard = row.fields[1];
                if stem.starts_with('@') {
                    let endings = split(hard, ',').into_iter().map(String::from).collect();
                    if ending_classes.insert(stem.to_string(), endings).is_some() {
                        return Err(table_error(
                            E_TO_EH_FILE,
                            row.line,
                            format!("the class '{stem}' is repeated"),
                        ));
                    }
                    continue;
                }
                let mut same = is_russian_word(stem)
                    && is_russian_word(hard)
                    && letter_count(stem) == letter_count(hard)
                    && stem != hard;
                for index in 0..letter_count(stem) {
                    if !same {
                        break;
                    }
                    let left = letter_at(stem, index);
                    let right = letter_at(hard, index);
                    same = left == right || (left == Some('е') && right == Some('э'));
                }
                if !same {
                    return Err(table_error(
                        E_TO_EH_FILE,
                        row.line,
                        format!("'{hard}' is not '{stem}' with 'э' for 'е'"),
                    ));
                }
                let mut endings = Vec::new();
                for item in split(row.fields.get(2).copied().unwrap_or(""), ',') {
                    if item.is_empty() || !item.starts_with('@') {
                        endings.push(item.to_string());
                    } else if let Some(found) = ending_classes.get(item) {
                        endings.extend(found.iter().cloned());
                    } else {
                        return Err(table_error(
                            E_TO_EH_FILE,
                            row.line,
                            format!("unknown class '{item}'"),
                        ));
                    }
                }
                for ending in endings {
                    if !ending.is_empty() && !is_russian_word(&ending) {
                        return Err(table_error(
                            E_TO_EH_FILE,
                            row.line,
                            format!("'{ending}' is not an ending"),
                        ));
                    }
                    if e_to_eh
                        .insert(format!("{stem}{ending}"), format!("{hard}{ending}"))
                        .is_some()
                    {
                        return Err(table_error(
                            E_TO_EH_FILE,
                            row.line,
                            format!("the word '{stem}{ending}' is already in the table"),
                        ));
                    }
                }
            }
        }

        let homographs = match read_text(dir, HOMOGRAPHS_FILE)? {
            Some(text) => Some(HomographTable::parse(&text, HOMOGRAPHS_FILE)?),
            None => None,
        };

        let mut prefixes = BTreeSet::new();
        let mut suffixes = BTreeSet::new();
        let mut letter_names = BTreeSet::new();
        let mut yo_first = BTreeMap::new();
        if let Some(text) = read_text(dir, HYPHEN_FILE)? {
            for row in read_table(&text) {
                if row.fields.len() < 2 || row.fields[0].is_empty() {
                    return Err(table_error(
                        HYPHEN_FILE,
                        row.line,
                        "expected 2 tab-separated fields",
                    ));
                }
                match row.fields[0] {
                    "prefix" => {
                        prefixes.insert(row.fields[1].to_string());
                    }
                    "suffix" => {
                        suffixes.insert(row.fields[1].to_string());
                    }
                    "letters" => {
                        for name in split(row.fields[1], ',') {
                            letter_names.insert(name.to_string());
                        }
                    }
                    "yo" => {
                        let part = row.fields[1];
                        if !is_russian_word(part) || !has_yo(part) {
                            return Err(table_error(
                                HYPHEN_FILE,
                                row.line,
                                format!("'{part}' is not a word with 'ё'"),
                            ));
                        }
                        yo_first.insert(fold_yo(part), part.to_string());
                    }
                    kind => {
                        return Err(table_error(
                            HYPHEN_FILE,
                            row.line,
                            format!(
                                "unknown kind '{kind}': expected prefix, suffix, letters or yo"
                            ),
                        ));
                    }
                }
            }
        }

        let mut no_pause = Vec::new();
        if let Some(text) = read_text(dir, NO_PAUSE_FILE)? {
            for row in read_table(&text) {
                if row.fields.is_empty() || row.fields[0].is_empty() {
                    return Err(table_error(
                        NO_PAUSE_FILE,
                        row.line,
                        "expected 1 tab-separated field",
                    ));
                }
                let mut phrase = Vec::new();
                for by_space in split(row.fields[0], ' ') {
                    for word in split(by_space, '-') {
                        if !word.is_empty() {
                            phrase.push(fold_yo(word));
                        }
                    }
                }
                if !phrase.is_empty() {
                    no_pause.push(phrase);
                }
            }
            no_pause.sort_by_key(|phrase| std::cmp::Reverse(phrase.len()));
        }

        let mut priors = BTreeMap::new();
        if let Some(text) = read_text(dir, HOMOGRAPH_PRIORS_FILE)? {
            for row in read_table(&text) {
                if row.fields.len() < 3 || row.fields[0].is_empty() {
                    return Err(table_error(
                        HOMOGRAPH_PRIORS_FILE,
                        row.line,
                        "expected 3 tab-separated fields",
                    ));
                }
                let word = row.fields[0];
                let reading = row.fields[1];
                let strength = row.fields[2];
                let is_reading = is_russian_word(word)
                    && !has_yo(word)
                    && is_stressed_word(reading)
                    && reading.matches('+').count() == 1
                    && fold_yo(&without_marks(reading)) == word;
                let is_strength = matches!(strength, "strong" | "mild" | "none");
                let confidence = match strength {
                    "strong" | "mild" => 0.9,
                    _ => 0.0,
                };
                if !is_reading
                    || !is_strength
                    || priors
                        .insert(
                            word.to_string(),
                            Prior {
                                reading: reading.to_string(),
                                confidence,
                            },
                        )
                        .is_some()
                {
                    return Err(table_error(
                        HOMOGRAPH_PRIORS_FILE,
                        row.line,
                        "expected a new word, its reading and strong, mild or none",
                    ));
                }
            }
        }

        let model = if dir.join(MODEL_FILE).is_file() {
            let vocabulary = dir.join(MODEL_VOCABULARY_FILE);
            if !vocabulary.is_file() {
                return Err(Error::BundleCorrupt(format!(
                    "model vocabulary '{}' is missing",
                    vocabulary.display()
                )));
            }
            Some(StressModel::load(&dir.join(MODEL_FILE), &vocabulary)?)
        } else {
            None
        };

        Ok(Self {
            dictionary,
            yo,
            yo_extra,
            overrides,
            e_to_eh,
            yo_first,
            homographs,
            prefixes,
            suffixes,
            letter_names,
            no_pause,
            model,
            priors,
        })
    }

    /// Stress the text, restore `ё` and resolve homographs.
    pub fn stress(&mut self, text: &str) -> Result<Vec<StressItem>> {
        let mut items = self.parse(text);
        let parts: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.is_word)
            .map(|(index, _)| index)
            .collect();
        for &index in &parts {
            self.restore_yo(&mut items[index]);
        }
        self.read_homographs(&mut items, &parts);
        for &index in &parts {
            if items[index].source == StressSource::None {
                self.stress_word(&mut items[index]);
            }
        }
        Ok(items)
    }

    /// The word is in the stress dictionary, or the dictionary of `ё` has it.
    pub fn knows_word(&self, word: &str) -> bool {
        if self.dictionary.find(word).is_some() {
            return true;
        }
        // The dictionary of 'ё' keeps a word under its spelling with 'е' and
        // marks the letters that are 'ё'.
        let Some(yo) = self.yo.as_ref() else {
            return false;
        };
        let Some(marks) = yo.find(&fold_yo(word)) else {
            return false;
        };
        for (letter, ch) in word.chars().enumerate() {
            if ch == 'ё' && !marks.test(letter) {
                return false;
            }
        }
        true
    }

    /// The word counts of the tables; used by the tests and by the pipeline to
    /// report the loaded bundle.
    pub(crate) fn no_pause_phrases(&self) -> &[Vec<String>] {
        &self.no_pause
    }

    /// The `е` -> `э` respellings of the acoustic input.
    pub(crate) fn e_to_eh(&self) -> &BTreeMap<String, String> {
        &self.e_to_eh
    }

    fn parse(&self, text: &str) -> Vec<StressItem> {
        // A '+' is a stress only before a vowel: any other one is dropped
        // before the words are found. The original range of every surviving
        // character is kept, so a dropped mark never shifts the reported
        // source ranges of the words after it.
        let mut cleaned = String::with_capacity(text.len());
        let mut originals: Vec<(usize, usize)> = Vec::new();
        let mut chars = text.char_indices().peekable();
        while let Some((begin, ch)) = chars.next() {
            let end = begin + ch.len_utf8();
            if ch == '+' && !chars.peek().is_some_and(|(_, next)| is_vowel(*next)) {
                continue;
            }
            cleaned.push(ch);
            originals.push((begin, end));
        }
        let text = cleaned.as_str();
        let symbols: Vec<(char, usize)> = text
            .char_indices()
            .map(|(begin, value)| (value, begin))
            .collect();
        // The input range of a range in the cleaned text; every range is
        // character-aligned, so the first and the last character decide it.
        let original_range = |range: TextRange| -> TextRange {
            let first = symbols.partition_point(|(_, begin)| *begin < range.begin);
            let last = symbols
                .partition_point(|(_, begin)| *begin < range.end())
                .saturating_sub(1);
            let Some((start, _)) = originals.get(first) else {
                return TextRange::new(text.len(), 0);
            };
            let end = originals.get(last).map(|(_, end)| *end).unwrap_or(*start);
            TextRange::new(*start, end.saturating_sub(*start))
        };
        let count = symbols.len();
        let begin_of = |index: usize| -> usize {
            if index < count {
                symbols[index].1
            } else {
                text.len()
            }
        };
        let is_word_symbol = |index: usize| {
            index < count
                && (super::letters::is_russian_lower(symbols[index].0) || symbols[index].0 == '+')
        };

        let mut items = Vec::new();
        let mut i = 0;
        while i < count {
            if !is_word_symbol(i) {
                let symbol = &text[begin_of(i)..begin_of(i + 1)];
                items.push(StressItem::separator(
                    symbol,
                    original_range(TextRange::new(begin_of(i), symbol.len())),
                ));
                i += 1;
                continue;
            }
            let mut end = i;
            // A hyphen belongs to a word only between its letters.
            while is_word_symbol(end)
                || (end < count && symbols[end].0 == '-' && is_word_symbol(end + 1))
            {
                end += 1;
            }
            let word_begin = begin_of(i);
            let word_end = begin_of(end);
            let word = &text[word_begin..word_end];
            i = end;

            let part_ranges = part_ranges(word_begin, word);

            // A hyphenated word may have an override as a whole (with a mark
            // of the user it is not found): its parts are stressed as the
            // override says and read as one word.
            if word.contains('-') {
                if let Some(stressed) = self.overrides.get(word) {
                    let written_parts = split(word, '-');
                    let stressed_parts = split(stressed, '-');
                    for (index, part) in stressed_parts.iter().enumerate() {
                        if index > 0 {
                            let hyphen =
                                original_range(TextRange::new(part_ranges[index].begin - 1, 1));
                            items.push(StressItem::separator("-", hyphen));
                        }
                        let Some(written) = written_parts.get(index) else {
                            continue;
                        };
                        let mut item = StressItem::word(
                            without_marks(written),
                            (*part).to_string(),
                            original_range(part_ranges[index]),
                        );
                        item.text = without_marks(part);
                        item.source = StressSource::Override;
                        item.join = if index + 1 < stressed_parts.len() {
                            Join::Next
                        } else {
                            Join::None
                        };
                        items.push(item);
                    }
                    continue;
                }
            }

            let mut group = Vec::new();
            for (index, part) in split(word, '-').iter().enumerate() {
                if index > 0 {
                    let hyphen = original_range(TextRange::new(part_ranges[index].begin - 1, 1));
                    items.push(StressItem::separator("-", hyphen));
                }
                group.push(items.len());
                let written = without_marks(part);
                let mut item = StressItem::word(
                    written,
                    (*part).to_string(),
                    original_range(part_ranges[index]),
                );
                if part.contains('+') {
                    item.source = StressSource::User;
                }
                items.push(item);
            }
            if group.len() > 1 {
                self.mark_hyphenated(&mut items, &group);
            }
        }
        items
    }

    /// The parts of a hyphenated word that have no stress of their own become
    /// clitics.
    fn mark_hyphenated(&self, items: &mut [StressItem], group: &[usize]) {
        let count = group.len();
        let make_clitic = |item: &mut StressItem, join: Join| {
            item.source = StressSource::Clitic;
            item.join = join;
        };
        let is_free = |item: &StressItem| item.source == StressSource::None;

        // A part before a hyphen that reads with 'ё' ("темно-синий").
        for &current in group.iter().take(count.saturating_sub(1)) {
            if is_free(&items[current]) {
                if let Some(found) = self.yo_first.get(&items[current].text).cloned() {
                    items[current].text = found.clone();
                    items[current].stressed = found;
                }
            }
        }
        let by_letters = group
            .iter()
            .all(|index| self.letter_names.contains(&items[*index].text));
        for (index, &current) in group.iter().enumerate() {
            if by_letters {
                // Spelled by letters ("эс-эм-эс"): one word stressed on the
                // last part.
                if index + 1 < count && is_free(&items[current]) {
                    make_clitic(&mut items[current], Join::Next);
                }
            } else if is_free(&items[current]) {
                let set = if index == 0 {
                    &self.prefixes
                } else {
                    &self.suffixes
                };
                if set.contains(&items[current].text) {
                    make_clitic(
                        &mut items[current],
                        if index == 0 {
                            Join::Next
                        } else {
                            Join::Previous
                        },
                    );
                }
            }
        }
        for index in 0..count.saturating_sub(1) {
            if by_letters {
                break;
            }
            let current = group[index];
            let next = group[index + 1];
            let one_vowel = count_vowels(&items[current].text) == 1;
            // Of two neighbour parts of one vowel only the second is stressed
            // ("из-за").
            if one_vowel
                && count_vowels(&items[next].text) == 1
                && is_free(&items[current])
                && is_free(&items[next])
            {
                make_clitic(&mut items[current], Join::Next);
            }
            let last = items[current].text.chars().next_back();
            items[current].compound = is_free(&items[current])
                && !one_vowel
                && matches!(last, Some('о') | Some('е'))
                && items[next].source != StressSource::Clitic;
        }
        // A word (the parts joined to each other) where no part is left to take
        // the stress: its first part with a vowel is stressed as an ordinary
        // word.
        let mut begin = 0;
        while begin < count {
            let mut end = begin + 1;
            while end < count
                && (items[group[end - 1]].join == Join::Next
                    || items[group[end]].join == Join::Previous)
            {
                end += 1;
            }
            let mut first = None;
            let mut has_stress = false;
            for &index in &group[begin..end] {
                if count_vowels(&items[index].text) > 0 {
                    first = first.or(Some(index));
                    has_stress = has_stress || items[index].source != StressSource::Clitic;
                }
            }
            if let (Some(index), false) = (first, has_stress) {
                // It stays joined to its word.
                items[index].source = StressSource::None;
            }
            begin = end;
        }
    }

    fn restore_yo(&self, part: &mut StressItem) {
        if part.source != StressSource::None || has_yo(&part.text) || !part.text.contains('е') {
            return;
        }
        if let Some(extra) = self.yo_extra.get(&part.text) {
            part.text = extra.clone();
        } else if let Some(marks) = self.yo.as_ref().and_then(|yo| yo.find(&part.text)) {
            let mut restored = String::with_capacity(part.text.len());
            for (index, ch) in part.text.chars().enumerate() {
                if ch == 'е' && marks.test(index) {
                    restored.push('ё');
                } else {
                    restored.push(ch);
                }
            }
            part.text = restored;
        }
        part.stressed = part.text.clone();
    }

    fn read_homographs(&self, items: &mut [StressItem], parts: &[usize]) {
        // The bundle has no homograph models: the mode is the rules only.
        if self.homographs.is_none() && self.priors.is_empty() {
            return;
        }
        let count = parts.len();
        // The neighbours inside a piece without marks: only spaces and hyphens
        // lie between the words.
        let folded: Vec<String> = parts
            .iter()
            .map(|index| fold_yo(&items[*index].text))
            .collect();
        let mut joined = vec![false; count];
        for index in 1..count {
            joined[index] = items[parts[index - 1] + 1..parts[index]]
                .iter()
                .all(|separator| separator.text == " " || separator.text == "-");
        }
        let mut following = vec![0usize; count];
        for index in (1..count).rev() {
            following[index - 1] = if joined[index] {
                following[index] + 1
            } else {
                0
            };
        }
        for index in 0..count {
            let part = parts[index];
            if items[part].source != StressSource::None || has_yo(&items[part].text) {
                continue;
            }
            let Some(table) = self.homographs.as_ref() else {
                if let Some(prior) = self.priors.get(&items[part].text) {
                    set_variant(
                        &mut items[part],
                        &prior.reading,
                        StressSource::HomographDefault,
                    );
                }
                continue;
            };
            let Some(variants) = table.variants(&folded[index]) else {
                if let Some(prior) = self.priors.get(&items[part].text) {
                    set_variant(
                        &mut items[part],
                        &prior.reading,
                        StressSource::HomographDefault,
                    );
                }
                continue;
            };
            let previous = if joined[index] {
                folded[index - 1].as_str()
            } else {
                HomographTable::NO_WORD_BEFORE
            };
            let before_previous = if joined[index] && joined[index - 1] {
                folded[index - 2].as_str()
            } else {
                HomographTable::NO_WORD_BEFORE
            };
            let after = |at: usize| -> &str {
                if at < count && joined[at] {
                    folded[at].as_str()
                } else {
                    HomographTable::NO_WORD_AFTER
                }
            };
            let next = after(index + 1);
            let after_next = if next == HomographTable::NO_WORD_AFTER {
                next
            } else {
                after(index + 2)
            };
            let end = (index + 1 + following[index]).min(count);
            let choice = table
                .apply(
                    &folded[index],
                    previous,
                    next,
                    before_previous,
                    after_next,
                    &folded[index + 1..end],
                )
                .unwrap_or_else(|| unreachable!("the word was found in the table: {variants:?}"));
            set_variant(
                &mut items[part],
                &choice.variant,
                if choice.by_rule {
                    StressSource::HomographRule
                } else {
                    StressSource::HomographDefault
                },
            );
        }
    }

    /// The first part of a compound word ("северо-", "русско-") takes the
    /// stress of its stem from the dictionary.
    fn stress_compound(&self, part: &mut StressItem) -> bool {
        let Some((stem_end, _)) = part.text.char_indices().next_back() else {
            return false;
        };
        let stem = part.text[..stem_end].to_string();
        for ending in ["", "ий", "ый", "ой", "а", "я"] {
            let Some(mut marks) = self.dictionary.find(&format!("{stem}{ending}")) else {
                continue;
            };
            for index in letter_count(&stem)..super::stress_dict::MAX_LETTERS + 1 {
                marks.reset(index);
            }
            if marks_vowel(&part.text, &marks) {
                mark_letters(part, &marks, StressSource::Dictionary);
                return true;
            }
        }
        false
    }

    fn stress_word(&mut self, part: &mut StressItem) {
        let letters = letter_count(&part.text);
        let mut vowels = 0;
        let mut last_vowel = 0;
        let mut vowel_before_last = 0;
        for (index, ch) in part.text.chars().enumerate() {
            if is_vowel(ch) {
                vowels += 1;
                vowel_before_last = last_vowel;
                last_vowel = index;
            }
        }
        if vowels == 0 {
            part.source = StressSource::NoVowels;
        } else if let Some(found) = self.overrides.get(&part.text).cloned() {
            set_variant(part, &found, StressSource::Override);
        } else if vowels == 1 {
            mark_letter(part, last_vowel, StressSource::OneVowel);
        } else if part.compound && self.stress_compound(part) {
            // The stem of the compound gave the stress.
        } else if let Some(marks) = self.dictionary.find(&part.text) {
            if marks_vowel(&part.text, &marks) {
                mark_letters(part, &marks, StressSource::Dictionary);
            } else {
                self.continue_stress_word(part, letters, vowel_before_last);
            }
        } else {
            self.continue_stress_word(part, letters, vowel_before_last);
        }
    }

    fn continue_stress_word(
        &mut self,
        part: &mut StressItem,
        letters: usize,
        vowel_before_last: usize,
    ) {
        if let Some(index) = last_yo_letter(&part.text) {
            mark_letter(part, index, StressSource::Yo);
            return;
        }
        if let Some(model) = self.model.as_mut() {
            if letters <= model.max_letters() {
                match model.stressed_letter(&part.text) {
                    Ok(index) => {
                        mark_letter(part, index, StressSource::Model);
                        return;
                    }
                    Err(error) => {
                        // A word the model cannot serve falls back instead of
                        // failing the whole sentence.
                        tracing::warn!("stress model: {error}");
                    }
                }
            }
        }
        mark_letter(part, vowel_before_last, StressSource::Fallback);
    }
}

fn read_optional(dir: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    let path = dir.join(name);
    match std::fs::read(&path) {
        Ok(data) => Ok(Some(data)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::BundleCorrupt(format!(
            "cannot read {}: {error}",
            path.display()
        ))),
    }
}

fn read_text(dir: &Path, name: &str) -> Result<Option<String>> {
    match read_optional(dir, name)? {
        Some(data) => Ok(Some(String::from_utf8(data).map_err(|error| {
            Error::BundleCorrupt(format!(
                "{name}: invalid UTF-8 at byte {}",
                error.utf8_error().valid_up_to()
            ))
        })?)),
        None => Ok(None),
    }
}

/// The source ranges of the `-`-separated parts of a word starting at `begin`.
fn part_ranges(begin: usize, word: &str) -> Vec<TextRange> {
    let mut ranges = Vec::new();
    let mut offset = 0;
    for part in split(word, '-') {
        ranges.push(TextRange::new(begin + offset, part.len()));
        offset += part.len() + 1;
    }
    ranges
}

fn set_variant(part: &mut StressItem, variant: &str, source: StressSource) {
    part.text = without_marks(variant);
    part.stressed = variant.to_string();
    part.source = source;
}

fn mark_letters(part: &mut StressItem, marks: &Marks, source: StressSource) {
    part.stressed.clear();
    for (index, ch) in part.text.chars().enumerate() {
        if marks.test(index) && is_vowel(ch) {
            part.stressed.push('+');
        }
        part.stressed.push(ch);
    }
    part.source = source;
}

/// An entry of a dictionary that marks no vowel of the word is no entry: the
/// word goes on to the next stage.
fn marks_vowel(word: &str, marks: &Marks) -> bool {
    word.chars()
        .enumerate()
        .any(|(index, ch)| marks.test(index) && is_vowel(ch))
}

fn mark_letter(part: &mut StressItem, letter: usize, source: StressSource) {
    let at = part
        .text
        .char_indices()
        .nth(letter)
        .map(|(index, _)| index)
        .unwrap_or(part.text.len());
    part.stressed = part.text.clone();
    part.stressed.insert(at, '+');
    part.source = source;
}

fn count_vowels(word: &str) -> usize {
    word.chars().filter(|ch| is_vowel(*ch)).count()
}

fn last_yo_letter(word: &str) -> Option<usize> {
    let chars: Vec<char> = word.chars().collect();
    chars.iter().rposition(|ch| *ch == 'ё')
}

/// A word with its marks that may have hyphens between its parts.
fn is_stressed_hyphenated(stressed: &str) -> bool {
    split(stressed, '-')
        .iter()
        .all(|part| is_stressed_word(part))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;
    use crate::text::stress_dict::test_support::encode;

    fn bundle(files: &[(&str, &[u8])]) -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        for (name, data) in files {
            std::fs::write(dir.path().join(name), data).unwrap();
        }
        let path = dir.path().to_path_buf();
        (dir, path)
    }

    fn dictionary() -> Vec<u8> {
        encode(
            &[
                ("замок", &[1]),
                ("кот", &[2]),
                ("молоко", &[2]),
                ("север", &[1]),
            ],
            4,
        )
    }

    fn stresser(extra: &[(&str, &[u8])]) -> (TempDir, Stresser) {
        let mut files: Vec<(&str, &[u8])> = vec![("stress.dict", &[])];
        let data = dictionary();
        files[0].1 = &data;
        let (dir, path) = bundle(&files);
        for (name, value) in extra {
            std::fs::write(path.join(name), value).unwrap();
        }
        let stresser = Stresser::load(&path, &StressParams::default()).unwrap();
        (dir, stresser)
    }

    fn words(items: &[StressItem]) -> Vec<&StressItem> {
        items.iter().filter(|item| item.is_word).collect()
    }

    fn stressed(items: &[StressItem]) -> Vec<String> {
        words(items)
            .iter()
            .map(|item| item.stressed.clone())
            .collect()
    }

    #[test]
    fn missing_dictionary_is_bundle_corruption() {
        let dir = tempfile::tempdir().unwrap();
        let error = Stresser::load(dir.path(), &StressParams::default()).unwrap_err();
        assert!(matches!(error, Error::BundleCorrupt(_)));
    }

    #[test]
    fn explicit_user_stress_is_kept() {
        let (_dir, mut stresser) = stresser(&[]);
        let items = stresser.stress("з+амок").unwrap();
        let word = words(&items)[0];
        assert_eq!(word.written, "замок");
        assert_eq!(word.text, "замок");
        assert_eq!(word.stressed, "з+амок");
        assert_eq!(word.source, StressSource::User);
        assert_eq!(word.source_range, TextRange::new(0, "з+амок".len()));
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn stray_plus_is_dropped() {
        let (_dir, mut stresser) = stresser(&[]);
        let items = stresser.stress("кот+").unwrap();
        let word = words(&items)[0];
        assert_eq!(word.stressed, "к+от");
        assert_eq!(word.source, StressSource::OneVowel);
    }

    #[test]
    fn a_stray_mark_does_not_shift_later_source_ranges() {
        let (_dir, mut stresser) = stresser(&[]);
        let input = "кот+ и мир";
        let items = stresser.stress(input).unwrap();
        for item in items.iter().filter(|item| item.is_word) {
            assert_eq!(
                &input[item.source_range.begin..item.source_range.end()],
                item.written,
                "{item:?}"
            );
        }
    }

    #[test]
    fn dictionary_word_is_stressed() {
        let (_dir, mut stresser) = stresser(&[]);
        let items = stresser.stress("замок").unwrap();
        let word = words(&items)[0];
        assert_eq!(word.stressed, "з+амок");
        assert_eq!(word.source, StressSource::Dictionary);
        assert!(stresser.knows_word("замок"));
        assert!(stresser.knows_word("молоко"));
        assert!(!stresser.knows_word("замка"));
    }

    #[test]
    fn one_vowel_and_no_vowels_are_marked() {
        let (_dir, mut stresser) = stresser(&[]);
        let items = stresser.stress("сок м").unwrap();
        let words = words(&items);
        assert_eq!(words[0].stressed, "с+ок");
        assert_eq!(words[0].source, StressSource::OneVowel);
        assert_eq!(words[1].stressed, "м");
        assert_eq!(words[1].source, StressSource::NoVowels);
    }

    #[test]
    fn yo_is_restored_from_the_dictionary() {
        let yo = encode(&[("елка", &[0])], 4);
        let (_dir, mut stresser) = stresser(&[("yo.dict", &yo)]);
        let items = stresser.stress("елка").unwrap();
        let word = words(&items)[0];
        assert_eq!(word.written, "елка");
        assert_eq!(word.text, "ёлка");
        assert_eq!(word.stressed, "+ёлка");
        assert_eq!(word.source, StressSource::Yo);
        assert!(stresser.knows_word("ёлка"));
        assert!(!stresser.knows_word("свет"));
    }

    #[test]
    fn yo_extra_changes_the_reading() {
        let (_dir, mut stresser) = stresser(&[("yo_extra.tsv", "еще\tещё\n".as_bytes())]);
        let items = stresser.stress("еще").unwrap();
        assert_eq!(words(&items)[0].text, "ещё");
    }

    #[test]
    fn override_beats_the_dictionary_and_the_variant() {
        let (_dir, mut stresser) = stresser(&[(
            "stress_overrides.tsv",
            "спотифай\tспотиф+ай\nзамок\tзам+ок\n".as_bytes(),
        )]);
        let items = stresser.stress("спотифай замок").unwrap();
        assert_eq!(stressed(&items), vec!["спотиф+ай", "зам+ок"]);
        assert_eq!(words(&items)[0].source, StressSource::Override);
    }

    #[test]
    fn hyphenated_prefix_is_a_clitic() {
        let (_dir, mut stresser) =
            stresser(&[("hyphen.tsv", "prefix\tпо\nsuffix\tто\n".as_bytes())]);
        let items = stresser.stress("по-русски").unwrap();
        let words = words(&items);
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].source, StressSource::Clitic);
        assert_eq!(words[0].join, Join::Next);
        assert_eq!(words[1].stressed, "р+усски");
    }

    #[test]
    fn hyphenated_compound_is_stressed_by_its_stem() {
        let (_dir, mut stresser) = stresser(&[]);
        let items = stresser.stress("северо-западный").unwrap();
        let words = words(&items);
        assert_eq!(words.len(), 2);
        assert!(words[0].compound);
        assert_eq!(words[0].stressed, "с+еверо");
        assert_eq!(words[0].source, StressSource::Dictionary);
        assert_eq!(words[1].stressed, "зап+адный");
        // Each part keeps its own stress.
    }

    #[test]
    fn one_vowel_parts_stress_the_second_one() {
        let (_dir, mut stresser) = stresser(&[]);
        let items = stresser.stress("кто-то").unwrap();
        let words = words(&items);
        assert_eq!(words[0].source, StressSource::Clitic);
        assert_eq!(words[0].join, Join::Next);
        assert_eq!(words[1].stressed, "т+о");
    }

    #[test]
    fn hyphenated_override_is_split_into_parts() {
        let (_dir, mut stresser) = stresser(&[(
            "stress_overrides.tsv",
            "северо-западный\tс+еверо-западный\n".as_bytes(),
        )]);
        let items = stresser.stress("северо-западный").unwrap();
        let words = words(&items);
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].join, Join::Next);
        assert_eq!(words[0].source, StressSource::Override);
        assert_eq!(words[1].source, StressSource::Override);
        assert_eq!(stressed_text(&items), "с+еверо-западный");
    }

    #[test]
    fn homograph_rules_choose_the_reading() {
        let homographs = concat!(
            "дома\tд+ома\tp:мой=>дом+а\n",
            "@GEN\tбез,для\n",
            "%T\tp:@GEN=>A\n",
            "поля\tп+оля\t%T(пол+я,п+оля)\n",
        );
        let (_dir, mut stresser) = stresser(&[("homographs.tsv", homographs.as_bytes())]);
        let items = stresser.stress("мой дома").unwrap();
        assert_eq!(words(&items)[1].stressed, "дом+а");
        assert_eq!(words(&items)[1].source, StressSource::HomographRule);
        let items = stresser.stress("дом дома").unwrap();
        assert_eq!(words(&items)[1].stressed, "д+ома");
        assert_eq!(words(&items)[1].source, StressSource::HomographDefault);
        let items = stresser.stress("без поля").unwrap();
        assert_eq!(words(&items)[1].stressed, "пол+я");
        assert_eq!(words(&items)[1].source, StressSource::HomographRule);
    }

    #[test]
    fn homograph_priors_give_the_default_reading() {
        let (_dir, mut stresser) = stresser(&[(
            "homographs_priors.tsv",
            "стена\tстен+а\tstrong\n".as_bytes(),
        )]);
        let items = stresser.stress("стена").unwrap();
        assert_eq!(words(&items)[0].stressed, "стен+а");
        assert_eq!(words(&items)[0].source, StressSource::HomographDefault);
    }

    #[test]
    fn every_word_with_a_vowel_gets_one_stress() {
        let (_dir, mut stresser) = stresser(&[]);
        let items = stresser
            .stress("замок, молоко; северо-западный и кто-то ещё")
            .unwrap();
        // Group the parts by Join::Next so joined hyphenated words count as
        // one word.
        let mut groups: Vec<String> = Vec::new();
        let mut current = String::new();
        for word in words(&items) {
            current.push_str(&word.stressed);
            if word.join != Join::Next {
                groups.push(std::mem::take(&mut current));
            }
        }
        for group in groups {
            let pluses = group.matches('+').count();
            let vowels = count_vowels(&group);
            if vowels == 0 {
                assert_eq!(pluses, 0, "{group}");
            } else {
                assert_eq!(pluses, 1, "{group}");
                let chars: Vec<char> = group.chars().collect();
                for (index, ch) in chars.iter().enumerate() {
                    if *ch == '+' {
                        assert!(chars.get(index + 1).is_some_and(|next| is_vowel(*next)));
                    }
                }
            }
        }
    }

    #[test]
    fn no_pause_file_is_sorted_by_length() {
        let (_dir, stresser) =
            stresser(&[("no_pause_words.txt", "к сожалению\nконечно\n".as_bytes())]);
        let phrases = stresser.no_pause_phrases();
        assert_eq!(phrases.len(), 2);
        assert_eq!(phrases[0], vec!["к", "сожалению"]);
        assert_eq!(phrases[1], vec!["конечно"]);
    }

    #[test]
    fn malformed_tables_name_the_file_and_the_line() {
        let cases: [(&str, &str); 3] = [
            ("stress_overrides.tsv", "замок\tзамок\n"),
            ("hyphen.tsv", "unknown\tпо\n"),
            ("homographs_priors.tsv", "стена\tстена\tnone\n"),
        ];
        for (name, data) in cases {
            let error = {
                let (_dir, path) = bundle(&[("stress.dict", &dictionary())]);
                std::fs::write(path.join(name), data).unwrap();
                Stresser::load(&path, &StressParams::default()).unwrap_err()
            };
            let text = format!("{error}");
            assert!(text.contains(name), "{name}: {text}");
            assert!(text.contains(":1:"), "{name}: {text}");
        }
    }

    #[test]
    fn invalid_utf8_names_the_file_and_the_offset() {
        let (_dir, path) = bundle(&[("stress.dict", &dictionary())]);
        std::fs::write(path.join("yo_extra.tsv"), [0xFFu8, 0xFE]).unwrap();
        let error = Stresser::load(&path, &StressParams::default()).unwrap_err();
        let text = format!("{error}");
        assert!(text.contains("yo_extra.tsv"), "{text}");
        assert!(text.contains("offset") || text.contains("byte 0"), "{text}");
    }

    /// Bundle-gated: the real `stress.onnx` stresses a word no dictionary
    /// knows. Skipped when `GIGAEDGE_BUNDLE` is unset.
    #[test]
    fn model_stresses_an_unknown_word() {
        let Some(bundle) = std::env::var_os("GIGAEDGE_BUNDLE") else {
            return;
        };
        let dir = PathBuf::from(bundle).join("text").join("ru");
        if !dir.join(MODEL_FILE).is_file() {
            return;
        }
        let mut stresser = Stresser::load(&dir, &StressParams::default()).unwrap();
        let word = ["фырпырка", "жъщфыр", "кюжъфы"]
            .into_iter()
            .find(|word| !stresser.knows_word(word))
            .expect("a word the dictionary does not know");
        let items = stresser.stress(word).unwrap();
        let item = words(&items)[0];
        assert_eq!(
            item.source,
            StressSource::Model,
            "{word}: {}",
            item.stressed
        );
        assert_eq!(item.stressed.matches('+').count(), 1);
        let chars: Vec<char> = item.stressed.chars().collect();
        for (index, ch) in chars.iter().enumerate() {
            if *ch == '+' {
                assert!(chars.get(index + 1).is_some_and(|next| is_vowel(*next)));
            }
        }
    }
}
