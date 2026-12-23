mod profiles;

use super::*;
use crate::dictionary::DictionaryEntry;

// ── Unit-level sanity tests ────────────────────────────────────────────────

#[test]
fn pipeline_empty_input() {
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text(""), "");
}

#[test]
fn pipeline_plain_russian() {
    let mut p = TTSPipeline::new();
    let input = "Привет мир";
    assert_eq!(p.process_text(input), "Привет мир");
}

#[test]
fn pipeline_invalid_time_falls_through_to_numbers() {
    // Invariant: the time parser rejects an out-of-range clock value, leaving
    // the digits for the number reader, so "25:00" is not narrated as a clock.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("В 25:00 встреча"),
        "В двадцать пять:ноль встреча"
    );
}

#[test]
fn pipeline_number_inline() {
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("Версия 3"), "Версия три");
}

#[test]
fn pipeline_mermaid_marker() {
    let mut p = TTSPipeline::new();
    let input = "```mermaid\ngraph TD\nA-->B\n```";
    assert_eq!(p.process_text(input), "Тут мермэйд диаграмма");
}

#[test]
fn pipeline_code_block_mode_default_is_brief() {
    let p = TTSPipeline::new();
    assert_eq!(p.code_block_mode(), CodeBlockMode::Brief);
}

#[test]
fn pipeline_code_block_mode_switch_changes_narration() {
    let mut p = TTSPipeline::new();
    let input = "```python\nprint('hi')\n```";
    assert_eq!(p.process_text(input), "далее следует пример кода на пайтон");
    p.set_code_block_mode(CodeBlockMode::Full);
    assert_eq!(
        p.process_text(input),
        "принт открывающая скобка хи закрывающая скобка"
    );
}

#[test]
fn pipeline_char_mapping_nonempty() {
    let mut p = TTSPipeline::new();
    let input = "getUserData";
    let (result, mapping) = p.process_with_char_mapping(input);
    assert!(!result.is_empty());
    assert_eq!(mapping.original, input);
    assert!(!mapping.char_map.is_empty());
}

#[test]
fn pipeline_process_vs_char_mapping_consistent() {
    let mut p = TTSPipeline::new();
    let input = "Файл весит 100MB и версия v2.3.1.";
    let direct = p.process_text(input);
    let (mapped, _) = p.process_with_char_mapping(input);
    assert_eq!(direct, mapped);
}

// Pre-normalization (quotes, dashes, whitespace collapse, tilde) is covered
// solely by golden fixtures: quotes_dashes, whitespace_newline_collapse,
// tilde_approx (src-tauri/tests/fixtures/pipeline/).

// ── Numbers adjacent to letters ──────────────────────────────────────────

#[test]
fn pipeline_number_before_terminal_dot_is_read() {
    // Regression (#111): the number guard treated every trailing dot as a
    // decimal/version separator, so a number before a sentence-ending
    // period was left as unreadable digits.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("Встреча в 5."), "Встреча в пять.");
    assert_eq!(
        p.process_text("Сначала пункт 3. Потом пункт 4."),
        "Сначала пункт три. Потом пункт четыре."
    );
}

#[test]
fn pipeline_dot_between_digits_stays_separator() {
    // A float-like fragment keeps its version-path reading ("точка …"),
    // not two independently expanded numbers — the tightened guard must
    // not change this path.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Остаток 3.14 в конце"),
        "Остаток три точка четырнадцать в конце"
    );
}

#[test]
fn pipeline_leading_dot_decimal_is_read_as_zero_point() {
    // Regression (#147): the number guard skipped any digit directly
    // preceded by a dot, so a bare decimal fraction survived as
    // unreadable digits. Read it as a proper decimal, identical to the
    // explicit-zero form.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("Вес .5 кг"), "Вес ноль точка пять кг");
    assert_eq!(
        p.process_text(".75 вероятность"),
        "ноль точка семь пять вероятность"
    );
}

#[test]
fn pipeline_leading_dot_decimal_after_letter_is_untouched() {
    // A dot preceded by a letter belongs to a dotted label ("example.5"),
    // not a decimal — the leading-dot phase must skip it, and the number
    // phase guard keeps the digit unexpanded as before.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("файл example.5"), "файл экзампл.5");
}

#[test]
fn pipeline_float_keeps_version_reading() {
    // "1.5" is consumed by the version phase before the leading-dot
    // phase runs — no double-consume, no "ноль" prefix.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("Точность 1.5"), "Точность один точка пять");
}

#[test]
fn pipeline_percentage_range_is_read_as_a_unit() {
    // Regression (#112): after the percentages-before-ranges phase swap
    // the trailing "20%" was consumed alone, leaving "10-" with a bare
    // dash. The percentage-range phase must claim "N-M%" as one region.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Рост на 10-20% за квартал"),
        "Рост на от десяти до двадцати процентов за квартал"
    );
    // Whitespace around the dash and before "%" is tolerated.
    assert_eq!(
        p.process_text("10 - 20 %"),
        "от десяти до двадцати процентов"
    );
}

#[test]
fn pipeline_percentage_range_glued_to_letter_is_not_a_range() {
    // A digit glued to a letter is not a range bound: "\b" rejects the
    // percentage-range match, so no "от … до …" reading. The letter-digit
    // token is narrated as a whole and the plain percentage phase still
    // claims "20%" on its own (the "-" provides its boundary).
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("метрика x10-20%"),
        "метрика икс десять-двадцать процентов"
    );
}

#[test]
fn pipeline_plain_range_and_percentage_unchanged() {
    // The new phase must not steal plain ranges or plain percentages.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("диапазон 10-20"),
        "диапазон от десяти до двадцати"
    );
    assert_eq!(
        p.process_text("загрузка 20%"),
        "загрузка двадцать процентов"
    );
}

#[test]
fn pipeline_number_adjacent_to_letter_is_narrated() {
    // A letter+digit token is narrated by the English phase: the letter run
    // and the digit run each get their existing reading (#313).
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Запусти v1 сейчас"),
        "Запусти ви один сейчас"
    );
    assert_eq!(
        p.process_text("Координата x2 равна"),
        "Координата икс два равна"
    );
    assert_eq!(
        p.process_text("Файл app2 лежит тут"),
        "Файл апп два лежит тут"
    );
}

#[test]
fn trim_fixup_handles_multibyte_input() {
    // Regression: char_map is indexed by codepoints, but the trim
    // fixup used &str::len() (bytes), so the post-trim slice
    // panicked whenever the surrounding text contained multi-byte
    // characters (any Cyrillic / non-ASCII).
    let mut pipeline = TTSPipeline::new();
    let (result, mapping) = pipeline.process_with_char_mapping("  привет мир  ");
    assert!(!result.starts_with(char::is_whitespace));
    assert!(!result.ends_with(char::is_whitespace));
    assert_eq!(mapping.char_map.len(), result.chars().count());
}

#[test]
fn pipeline_english_word_embedded_in_earlier_word() {
    // Regression: replacements were applied via literal `TrackedText::replace`,
    // which hit the shorter word embedded in an earlier longer token
    // ("use" inside "user"), leaving Latin debris for Silero.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("user use"), "юзер юз");
    assert_eq!(p.process_text("use user"), "юз юзер");
    assert_eq!(p.process_text("tests test"), "тестс тест");
    assert_eq!(p.process_text("test tests"), "тест тестс");
}

#[test]
fn pipeline_phrase_words_read_from_the_dictionary() {
    // Regression (#287): a phrase used to be transliterated word by word
    // with the wrong readings ("стак трейс"); its words are curated now, so
    // the reading does not depend on how the words are separated.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("stack trace"), "стэк трейс");
    assert_eq!(p.process_text("stack\ntrace"), "стэк\nтрейс");
    assert_eq!(p.process_text("stack  trace"), "стэк трейс");
    assert_eq!(p.process_text("stack\ttrace"), "стэк трейс");
    assert_eq!(
        p.process_text("Перед merge request нужен code review."),
        "Перед мёрдж реквест нужен код ревью."
    );
    assert_eq!(
        p.process_text("hot fix и live reload, dry run и edge case"),
        "хот фикс и лайв релоуд, драй ран и эдж кейс"
    );
}

#[test]
fn pipeline_phrase_words_respect_user_dictionary() {
    // The user dictionary pre-pass runs before English resolution, so an
    // overridden word wins over its curated reading.
    let mut p = TTSPipeline::new();
    p.user_dictionary.insert(DictionaryEntry {
        from: "stack".to_string(),
        to: "стек".to_string(),
        forms: Vec::new(),
    });
    assert_eq!(p.process_text("stack trace"), "стек трейс");
}

#[test]
fn pipeline_number_embedded_in_earlier_number() {
    // Regression (#75): same literal-replace bug in the numbers phase —
    // "1" replaced inside "10", "42" inside "142".
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("10:1"), "десять:один");
    assert_eq!(
        p.process_text("Счёт 10:1 в нашу пользу."),
        "Счёт десять:один в нашу пользу."
    );
    // A space-separated three-digit group is a thousands separator, so
    // "42 142" is one number; the regression this test guards (replacing
    // "42" inside "142") still shows in the ungrouped "142 42" above.
    assert_eq!(p.process_text("142 42"), "сто сорок два сорок два");
    assert_eq!(p.process_text("42 142"), "сорок две тысячи сто сорок два");
}

#[test]
fn pipeline_single_latin_letters_read_by_name() {
    // Lone letters used to stay Latin (re_english_words required 2+
    // letters) and were silently dropped by Silero.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Переменная x равна 5"),
        "Переменная икс равна пять"
    );
    assert_eq!(p.process_text("пункты a и I"), "пункты эй и ай");
}

#[test]
fn pipeline_single_letters_not_tracked_as_unknown() {
    // Letter-name spelling is a dictionary lookup, not a transliteration
    // fallback — it must not enter the unknown-words map.
    let mut p = TTSPipeline::new();
    p.process_text("Переменная x равна 5");
    assert!(p.english_normalizer.get_unknown_words().is_empty());
}

#[test]
fn pipeline_word_like_all_caps_read_as_words() {
    // Long vowel-rich all-caps tokens are words, not initialisms: they are
    // transliterated instead of spelled letter by letter, and follow the
    // tracking rules of any transliterated word.
    let mut p = TTSPipeline::new();
    // "y" counts as a vowel, so "SYSTEM" is a word too. One call: the
    // unknown-words map is cleared at the start of every process call.
    assert_eq!(
        p.process_text("DEVELOPER LINUX UBUNTU JAVASCRIPT SYSTEM"),
        "девелопер линукс убунту джаваскрипт систем"
    );
    let unknown = p.english_normalizer.get_unknown_words();
    for word in ["developer", "linux", "ubuntu", "javascript", "system"] {
        assert!(unknown.contains_key(word), "{word} must be tracked");
    }
}

#[test]
fn every_noop_entry_keeps_its_all_caps_reading() {
    // The entries whose curated reading equals the raw transliteration only
    // carry information where transliteration is not consulted — above
    // all, they stop an all-caps token from being spelled out. Pin every
    // one of them, so deleting a guard cannot stay invisible to tests.
    use crate::pipeline::normalizers::english::{IT_TERMS, transliterate_simple};

    let mut p = TTSPipeline::new();
    let guards: Vec<(&str, &str)> = IT_TERMS
        .iter()
        .filter(|(word, reading)| transliterate_simple(word) == **reading)
        .map(|(word, reading)| (*word, *reading))
        .collect();
    assert!(guards.len() >= 28, "guard set shrank unexpectedly");
    for (word, reading) in guards {
        assert_eq!(
            p.process_text(&word.to_uppercase()),
            reading,
            "{word} lost its all-caps reading"
        );
    }
}

#[test]
fn pipeline_caps_guard_entries_keep_short_all_caps_words_readable() {
    // These words have no useful lowercase information (the transliteration
    // already matches the curated reading) but their entries keep an
    // uppercase token from falling through to letter-by-letter spelling;
    // #292 removed every other no-op, so this is the only reason they stay.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("TEST DATA APP CLASS WEB STRING"),
        "тест дата апп класс веб стринг"
    );
}

#[test]
fn pipeline_short_or_vowel_poor_all_caps_stay_spelled() {
    // The heuristic must not swallow the abbreviation class it exists to
    // distinguish words from.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("API HTML SQL"),
        "эй пи ай эйч ти эм эл эс кью эл"
    );
    // "SPARK" is absent from every table and one vowel in five letters is
    // below the threshold, so the length/vowel boundary itself is locked.
    assert_eq!(p.process_text("SPARK"), "эс пи эй ар кей");
    // "JSON" is short but also curated: the table wins before the rule.
    assert_eq!(p.process_text("JSON"), "джейсон");
}

#[test]
fn pipeline_curated_readings_outrank_word_like_rule() {
    // Word-like tokens that are curated keep their curated reading and are
    // not transliterated.
    let mut p = TTSPipeline::new();
    // One call, so the empty-map assertion below covers every token: if
    // the word-like rule ran before the curated tables, all three would be
    // transliterated and tracked.
    assert_eq!(
        p.process_text("KUBERNETES OAUTH WINDOWS MACOS BROWSER"),
        "кубернетис о аус виндовс мак оу эс браузэр"
    );
    assert!(p.english_normalizer.get_unknown_words().is_empty());
}

#[test]
fn pipeline_short_all_caps_guards_stay_words() {
    // These four-letter tokens are too short for the word-like all-caps
    // heuristic, so the curated entries are the only thing that keeps them
    // from being spelled letter by letter (#306 review).
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("FILE PAGE TYPE BYTE SIZE LINE SITE MIME PIPE HOME LIVE SLACK"),
        "файл пейдж тайп байт сайз лайн сайт майм пайп хоум лайв слэк"
    );
}

#[test]
fn pipeline_all_caps_inflected_it_terms_composed() {
    // Regression (#288): the all-uppercase abbreviation branch used to run
    // before inflection composition, so an all-caps inflected form of a
    // known IT term was spelled letter by letter. Composition now runs
    // first and is case-independent, matching the mixed-case path.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("SUPPORTING"), "саппортинг");
    assert_eq!(p.process_text("BUILDING"), "билдинг");
    assert_eq!(p.process_text("PACKAGES"), "пэкэджес");
    // Composition is a curated lookup, not the transliteration fallback,
    // so the composed form must not enter the unknown-words map.
    assert!(p.english_normalizer.get_unknown_words().is_empty());
}

#[test]
fn pipeline_composed_forms_not_tracked_while_fallback_is() {
    // Spec: "Inflected IT-term form composed" — a composed form is read from
    // the curated stem and never lands in the unknown-words map. Pin the
    // whole chain (mixed case, several suffixes), and in the same test prove
    // the map still receives a genuine fallback reading: otherwise "map is
    // empty" would also pass if tracking had been disabled entirely.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Supporting supports using caches libraries Compilation"),
        "саппортинг саппортс юзинг кэшес лайбрарис компайлашн"
    );
    assert!(p.english_normalizer.get_unknown_words().is_empty());

    p.process_text("xyzzy");
    assert!(
        p.english_normalizer
            .get_unknown_words()
            .contains_key("xyzzy"),
        "the transliteration fallback must still report unknown words"
    );
}

#[test]
fn pipeline_pure_abbreviations_keep_letter_readings() {
    // The composition helper fires only on a recognized suffix over a
    // curated stem: pure abbreviations still read letter by letter (or via
    // their `AS_WORD` entry) and are never recorded as unknown words.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("API"), "эй пи ай");
    assert_eq!(p.process_text("CPU"), "си пи ю");
    assert_eq!(p.process_text("JSON"), "джейсон");
    assert_eq!(p.process_text("HTML"), "эйч ти эм эл");
    assert_eq!(p.process_text("SQL"), "эс кью эл");
    assert_eq!(p.process_text("XYZ"), "икс вай зет");
    assert!(p.english_normalizer.get_unknown_words().is_empty());
}

// ── Scheme-less URLs ─────────────────────────────────────────────────────

#[test]
fn pipeline_schemeless_www_domain() {
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Сайт www.example.com недоступен"),
        "Сайт ввв точка экзампл точка ком недоступен"
    );
}

#[test]
fn pipeline_schemeless_bare_domain_with_path() {
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("документация на docs.python.org/3/tutorial"),
        "документация на докс точка пайтон точка орг слэш три слэш тьюториал"
    );
}

#[test]
fn pipeline_schemeless_domain_keeps_sentence_punctuation() {
    // The sentence-ending dot is not part of the domain and must not be
    // read as "точка".
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Смотри example.com, там документация."),
        "Смотри экзампл точка ком, там документация."
    );
}

#[test]
fn pipeline_schemeless_skips_email_domain() {
    // The email pass consumes the whole address first; the domain inside
    // must not be re-matched as a bare domain.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Пишите на user@example.com"),
        "Пишите на юзер собака экзампл точка ком"
    );
}

#[test]
fn pipeline_schemeless_false_positive_guards() {
    // Filenames (suffix not in TLD_MAP) and versions (numeric last label)
    // must not be detected as bare domains.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("открой file.txt и config.yaml"),
        "открой файл.тэкст и конфиг.ямл"
    );
    assert_eq!(
        p.process_text("версия 1.2.3"),
        "версия один точка два точка три"
    );
}

#[test]
fn pipeline_schemeless_skips_path_internal_segment() {
    // "site.dev" inside a file path is a directory, not a domain.
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Файл /home/site.dev/main.py лежит тут"),
        "Файл слэш хоум слэш сайт точка дев слэш мэйн точка пи лежит тут"
    );
    // Same guard for Windows-style separators: "app.dev" after a
    // backslash must not be read as a domain, and the path itself is read like
    // a rooted POSIX one — a drive-prefixed token is a path, not prose.
    assert_eq!(
        p.process_text(r"путь C:\projects\app.dev\main.py тут"),
        "путь си двоеточие бэкслэш проджектс бэкслэш апп точка дев бэкслэш мэйн точка пи тут"
    );
}

// ── Profile gating ────────────────────────────────────────────────────────

/// The strictest and the most permissive profiles the pipeline supports.
fn native_profile() -> &'static TextProfile {
    &profiles::NATIVE_EN_PROFILE
}

#[test]
fn identifier_ranges_merge_the_patterns_claims() {
    // The kebab pattern claims the whole token while the camel pattern
    // claims the identifier nested inside it; a later phase must see one
    // range covering both, or its binary search misses the outer one.
    assert_eq!(
        find_identifier_ranges("my-app-getUserData-flag"),
        vec![(0, 23)]
    );
    assert_eq!(
        find_identifier_ranges("getUserData и my_snake_case"),
        vec![(0, 11), (15, 28)]
    );
}

#[test]
fn overlap_check_uses_half_open_ranges() {
    let ranges = vec![(0, 3), (7, 10)];
    assert!(overlaps_ranges(&ranges, 2, 8));
    assert!(overlaps_ranges(&ranges, 8, 9));
    assert!(!overlaps_ranges(&ranges, 3, 7));
    assert!(!overlaps_ranges(&ranges, 10, 12));
}

#[test]
fn native_profile_keeps_prose_latin() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Kubernetes нужен кластер", native_profile());
    assert_eq!(out.text, "Kubernetes нужен кластер");
}

// ── Single quotes ────────────────────────────────────────────────────────

#[test]
fn a_profile_without_a_single_quote_reading_gets_the_double_quote() {
    let mut p = TTSPipeline::new();
    // The typographic apostrophe is folded to `'` first; the profile then decides
    // whether the engine sees it at all.
    let folded = p.process_for_engine("'цитата' и ’ёж’", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(folded.text, "\"цитата\" и \"ёж\"");

    let kept = p.process_for_engine("'цитата'", &profiles::SILERO_PROFILE);
    assert_eq!(kept.text, "'цитата'");
}

#[test]
fn native_profile_keeps_identifiers_and_abbreviations() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Вызови getUserData() через API", native_profile());
    assert_eq!(out.text, "Вызови getUserData() через API");
}

#[test]
fn identifier_route_is_independent_of_prose_route() {
    let mut p = TTSPipeline::new();
    let mut profile = *native_profile();
    profile.route.identifier = Reading::Narrate;
    let out = p.process_for_engine("getUserData и Kubernetes", &profile);
    assert_eq!(out.text, "гет юзер дата и Kubernetes");
}

// ── English reading setting ──────────────────────────────────────────────

#[test]
fn english_reading_auto_follows_the_engine_capability() {
    let mut p = TTSPipeline::new();
    let native = p.process_for_engine("Kubernetes нужен кластер", &profiles::TERATTS_PROFILE);
    assert_eq!(native.text, "Kubernetes нужен кластер");
    assert_eq!(native.spans.len(), 1, "spans: {:?}", native.spans);

    let narrated = p.process_for_engine("Kubernetes нужен кластер", &profiles::SILERO_PROFILE);
    assert_eq!(narrated.text, "кубернетис нужен кластер");
    assert!(narrated.spans.is_empty(), "spans: {:?}", narrated.spans);
}

#[test]
fn english_reading_native_falls_back_when_the_engine_cannot_read_latin() {
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Native);
    let out = p.process_for_engine("Kubernetes нужен кластер", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "кубернетис нужен кластер");
    assert!(out.spans.is_empty(), "spans: {:?}", out.spans);
}

#[test]
fn english_reading_narrated_transliterates_on_a_capable_engine() {
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("Kubernetes нужен кластер", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "кубернетис нужен кластер");
    assert!(out.spans.is_empty(), "spans: {:?}", out.spans);
    assert_eq!(
        out.mapping.char_map.len(),
        out.text.chars().count(),
        "highlighting keeps one mapping entry per output codepoint"
    );
}

#[test]
fn everyday_english_words_read_from_the_curated_table() {
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine(
        "cleanup HEAD Office Session untracked view plugin turn unavailable",
        &profiles::TERATTS_PROFILE,
    );
    assert_eq!(
        out.text,
        "клинап хээд офис сэшон антрэкед вью плагин тёрн анэвейлабл"
    );
    // The curated lookup runs in any letter case: the all-caps form must not
    // fall back to letter-by-letter spelling.
    assert_eq!(p.process_text("VIEW"), "вью");
}

#[test]
fn a_lone_plus_between_code_spans_is_read_as_a_word() {
    // A literal plus is the stress marker in TeraTTS's own frontend: left alone
    // it reached the model as a mark pointing at nothing and made the engine's
    // timestamp alignment see one word more than the source, failing the whole
    // synthesis ("word count changed during preparation: 20 -> 21").
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine(
        "`resEdit` + `applyEdit` прогоняются по хэшам",
        &profiles::TERATTS_PROFILE,
    );
    assert_eq!(out.text, "рес едит плюс аппли едит прогоняются по хэшам");
    assert_eq!(
        out.mapping.char_map.len(),
        out.text.chars().count(),
        "every codepoint of the reading keeps its own position"
    );
}

#[test]
fn a_plus_inside_a_word_is_a_spoken_operator_too() {
    // "a+b" is an expression the reader expects to hear, and a plus that ends up
    // glued after normalization (a version range "1.2.7+/1.3.x" becomes
    // "семь+слэш") is the same punctuation, not a stress mark.
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("если a+b больше", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "если эй плюс би больше");
}

#[test]
fn a_dictionary_stress_mark_survives() {
    // TeraTTS reads a mark as a pronunciation hint, so the mark a dictionary
    // reading carries must not be spoken as "плюс".
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_mark());
    let out = p.process_for_engine("в moskva сегодня", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "в М+осква сегодня");
}

#[test]
fn a_mark_shaped_plus_without_a_dictionary_entry_is_spoken() {
    // "а+а" has the shape of a stress mark but belongs to no reading, so it is
    // an expression and reads aloud; only an entry's own mark is kept.
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("зам+ок и а+а", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "зам плюс ок и а плюс а");
}

#[test]
fn a_run_of_pluses_reads_once_per_sign() {
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("счёт ++ в конце", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "счёт плюс плюс в конце");
}

#[test]
fn backticked_words_read_like_prose() {
    // Inline code used to bypass the English word tables and transliterate
    // letter by letter: `view` sounded «виев», `force` — «форке» and `forge` —
    // «форге», while the same words in prose read «вью», «форс», «фордж».
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine(
        "`--force`, `forge`, `plugin` и `view`",
        &profiles::TERATTS_PROFILE,
    );
    assert_eq!(out.text, "форс, фордж, плагин и вью");
}

#[test]
fn backticked_flag_with_a_symbol_keeps_the_underscore_split() {
    // A symbol in the same span routes the words through the special-symbol
    // branch; a dashed and underscored flag must still split at underscores,
    // like it does in a span without the symbol.
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("`→ --dry_run`", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "стрелка драй ран");
}

#[test]
fn backticked_path_reads_through_the_path_normalizer() {
    // A path in inline code used to be transliterated character by character
    // («~/.дсх/кордис.паткх.ймл»): the vowel-less clusters are unreadable, so
    // the engine skipped the fragment. It must read like a path in prose.
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("`~/.dsh/cordis.patch.yml`", &profiles::TERATTS_PROFILE);
    assert_eq!(
        out.text,
        "тильда слэш точка дш слэш кордис точка патч точка имл"
    );
}

#[test]
fn quotation_marks_do_not_change_a_word_reading() {
    // Phase 2 rewrites «...» to plain quotes; the English phase then reads the
    // word exactly as it reads it outside quotes.
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("«force» и force"), "форс и форс");
}

#[test]
fn narrated_prose_keeps_native_identifiers() {
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("Kubernetes и getUserData()", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "кубернетис и getUserData()");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    let span = &out.spans[0];
    assert_eq!(span.kind, SpanKind::CodeIdentifier);
    assert_eq!(span.lang, Some("en"));
    assert_eq!(span_text(&out.text, span), "getUserData");
    assert_eq!(out.mapping.char_map.len(), out.text.chars().count());
}

/// The digit-inside scan must feed the native route too: a profile that leaves
/// identifiers to the engine has to mark `Wav2Vec2` as one span instead of
/// handing the raw Latin token to the engine unannotated.
#[test]
fn a_latin_token_with_an_internal_digit_is_a_native_identifier() {
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("Модель Wav2Vec2 работает", native_profile());
    assert_eq!(out.text, "Модель Wav2Vec2 работает");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    let span = &out.spans[0];
    assert_eq!(span.kind, SpanKind::CodeIdentifier);
    assert_eq!(span_text(&out.text, span), "Wav2Vec2");
}

/// TeraTTS reads Latin natively but expands digits; a digit-bearing token
/// cannot stay for the engine because its alphabet has no digit.
#[test]
fn a_latin_token_with_an_internal_digit_is_narrated_when_teratts_expands_digits() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Модель Wav2Vec2 работает", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "Модель вав два век два работает");
    assert!(out.spans.is_empty(), "spans: {:?}", out.spans);
}

#[test]
fn narrated_prose_keeps_native_identifiers_after_a_special_term() {
    // "C++" is rewritten before the English matches are collected; the
    // protected identifier ranges must be taken after that rewrite or the
    // shifted offsets would let the phase transliterate the identifier.
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("C++ и getUserData()", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "си плюс плюс и getUserData()");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(span_text(&out.text, &out.spans[0]), "getUserData");
}

#[test]
fn narrated_prose_keeps_native_identifiers_nested_in_a_kebab_token() {
    // The whole token is one identifier range: without merging the kebab
    // and camel claims, `flag` would slip past the overlap check and be
    // transliterated while the rest stayed Latin.
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Narrated);
    let out = p.process_for_engine("my-app-getUserData-flag", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "my-app-getUserData-flag");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(
        span_text(&out.text, &out.spans[0]),
        "my-app-getUserData-flag"
    );
}

#[test]
fn native_setting_keeps_both_native_routes_on_a_capable_engine() {
    let mut p = TTSPipeline::new();
    p.set_english_reading(EnglishReading::Native);
    let out = p.process_for_engine("Kubernetes и getUserData()", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "Kubernetes и getUserData()");
    let kinds: Vec<_> = out.spans.iter().map(|span| span.kind).collect();
    assert_eq!(kinds, vec![SpanKind::ProseLatin, SpanKind::CodeIdentifier]);
}

#[test]
fn native_digits_leave_numbers_untouched() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("42 сервера и версия 1.2.3", native_profile());
    assert_eq!(out.text, "42 сервера и версия 1.2.3");
}

#[test]
fn native_units_expand_digits_but_keep_the_percentage() {
    let mut p = TTSPipeline::new();
    let mut profile = *native_profile();
    profile.digits = Digits::Expanded;
    let out = p.process_for_engine("рост 50% и 42 сервера", &profile);
    assert_eq!(out.text, "рост 50% и сорок два сервера");
}

#[test]
fn native_units_leave_every_unit_fragment_untouched() {
    // The unit phases own these fragments as a whole; with units gated off,
    // the digit phases must not consume the number and strand the unit.
    let mut p = TTSPipeline::new();
    let mut profile = *native_profile();
    profile.digits = Digits::Expanded;
    for input in ["12.5%", "10-20%", "50 %", "1.5 GB", "512 KB", "2 min"] {
        let out = p.process_for_engine(input, &profile);
        assert_eq!(out.text, input, "{input} must stay with its unit");
    }
    // Untouched fragments outside a unit still expand.
    let out = p.process_for_engine("12.5 и 7 штук", &profile);
    assert_eq!(out.text, "двенадцать точка пять и семь штук");
}

#[test]
fn markdown_list_numbers_follow_the_digits_route() {
    let mut p = TTSPipeline::new();
    let mut profile = *native_profile();
    profile.digits = Digits::Expanded;
    let out = p.process_for_engine("1. Первое", &profile);
    assert_eq!(out.text, "первое:Первое");

    let out = p.process_for_engine("1. Первое", native_profile());
    assert_eq!(out.text, "1. Первое", "the marker itself is a number");
}

#[test]
fn indented_and_doubled_space_numbered_list_markers_are_structure() {
    let mut p = TTSPipeline::new();
    let input = "    1.  Трансляция адресов\n    2.  Защита\n\n1.  Драйвер\n2.  Устройство";
    let out = p.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
    assert_eq!(
        out.text,
        "первое:Трансляция адресов\nвторое:Защита\n\nпервое:Драйвер\nвторое:Устройство"
    );
}

#[test]
fn doubled_spaces_do_not_keep_structural_markers() {
    let mut p = TTSPipeline::new();
    let input = "##   Заголовок\n\n*   пункт\n+   ещё\n\n>   цитата\n\n- [ ]   задача\n\nШаблон {{   name   }}";
    let out = p.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
    assert_eq!(
        out.text,
        "Заголовок\n\nпункт\nещё\n\nцитата\n\nзадача\n\nШаблон нейм"
    );
}

#[test]
fn escaped_markers_at_line_start_stay_literal() {
    let mut p = TTSPipeline::new();
    let cases = [
        (r"\# Заголовок", "решётка Заголовок"),
        (r"\+ пункт", "плюс пункт"),
        (r"1\. Пункт", "один. Пункт"),
        (r"\+  пункт", "плюс пункт"),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
    }
}

#[test]
fn doubled_spaces_do_not_keep_footnote_markers() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Текст[^1]\n\n  [^1]:  сноска", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "Текст\n\nсноска");
}

#[test]
fn a_glued_link_keeps_its_number_readable() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("CVE.[12](#fn:12)\n\nТекст", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "CVE. двенадцать\n\nТекст");
}

#[test]
fn markdown_blockquote_markers_are_not_read() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("> цитата\n>> вложенная", native_profile());
    assert_eq!(out.text, "цитата\nвложенная");
    let out = p.process_for_engine("сравнение a > b", native_profile());
    assert_eq!(
        out.text, "сравнение a  больше  b",
        "an inline comparison is narrated, not read as a blockquote marker"
    );
}

#[test]
fn markdown_table_rows_read_as_label_and_values() {
    let mut p = TTSPipeline::new();
    let mut profile = *native_profile();
    profile.reads_latin_natively = false;
    profile.digits = Digits::Expanded;
    let out = p.process_for_engine(
        "| Движок | Качество |\n|---|---|\n| GigaEdge | 83 | 73 |\n| Piper | 58 |",
        &profile,
    );
    assert_eq!(
        out.text,
        "Движок. Качество.\nGigaEdge. восемьдесят три; семьдесят три.\nпайпер. пятьдесят восемь."
    );
}

#[test]
fn a_pipe_line_without_a_delimiter_row_is_not_a_table() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("a | b\nc | d", native_profile());
    // The table phase does not claim a pipe line without a delimiter row, and
    // the leftover-symbol phase reads the bars as boundaries either way: no
    // engine alphabet carries them.
    assert_eq!(out.text, "a b\nc d");
}

#[test]
fn a_table_without_outer_pipes_reads_the_same() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("A | B\n---|---\n1 | 2", native_profile());
    assert_eq!(out.text, "A. B.\n1. 2.");
}

#[test]
fn table_alignment_colons_are_not_spoken() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("| A | B |\n|:---|---:|\n| 1 | 2 |", native_profile());
    assert_eq!(out.text, "A. B.\n1. 2.");
}

#[test]
fn a_table_label_ending_in_a_colon_gets_one_stop() {
    let mut p = TTSPipeline::new();
    let mut profile = *native_profile();
    profile.reads_latin_natively = false;
    profile.digits = Digits::Expanded;
    let out = p.process_for_engine("| Метрика: | 5 |\n|---|---|", &profile);
    assert_eq!(out.text, "Метрика. пять.");
}

#[test]
fn a_stray_delimiter_row_is_dropped() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine(
        "| A | B |\n|---|---|\n| 1 | 2 |\n| C | D |\n|---|---|\n| 3 | 4 |",
        native_profile(),
    );
    assert_eq!(out.text, "A. B.\n1. 2.\nC. D.\n3. 4.");
}

#[test]
fn table_cells_keep_their_own_sentence_punctuation() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("| A | B. |\n|---|---|\n| C | D?! |", native_profile());
    assert_eq!(out.text, "A. B.\nC. D?!");
}

#[test]
fn table_empty_cells_do_not_produce_empty_sentences() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("| A | | C |\n|---|---|---|\n| 1 | | 2 |", native_profile());
    assert_eq!(out.text, "A. C.\n1. 2.");
}

#[test]
fn user_dictionary_applies_under_a_native_profile() {
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "kubernetes".to_string(),
        to: "кубернетес".to_string(),
        forms: Vec::new(),
    });
    p.set_user_dictionary(dict);
    let out = p.process_for_engine("Kubernetes кластер", native_profile());
    assert_eq!(out.text, "кубернетес кластер");
}

#[test]
fn narrated_fragments_are_not_read_twice() {
    // A second pass must not re-read what the first already narrated: URLs and
    // identifiers are the fragments whose narration emits new Latin.
    let mut p = TTSPipeline::new();
    for input in [
        "https://example.com/path/to/page",
        "Вызови getUserData сейчас",
        "Рост 50% и 1.5 GB, дата 12.05.2024",
    ] {
        let once = p.process_text(input);
        let twice = p.process_text(&once);
        assert_eq!(once, twice, "second pass changed {input:?}");
    }
}

#[test]
fn transliteration_is_not_applied_twice() {
    let mut p = TTSPipeline::new();
    let once = p
        .process_for_engine("Вызови getUserData() через API", &profiles::SILERO_PROFILE)
        .text;
    assert_eq!(once, "Вызови гет юзер дата через эй пи ай");
    let again = p.process_for_engine(&once, &profiles::SILERO_PROFILE).text;
    assert_eq!(again, once);
}

#[test]
fn drop_profile_turns_prose_parentheses_into_word_boundaries() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Вызови getUserData() через API", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "Вызови гет юзер дата через эй пи ай");

    let glued = p.process_for_engine("текст(примечание)ещё", &profiles::SILERO_PROFILE);
    assert_eq!(glued.text, "текст примечание ещё");
}

#[test]
fn keep_profile_preserves_prose_parentheses() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine(
        "Вызови getUserData() через API",
        &profiles::GIGAEDGE_PROFILE,
    );
    assert_eq!(out.text, "Вызови гет юзер дата() через эй пи ай");
}

#[test]
fn number_expansion_is_not_applied_twice() {
    let mut p = TTSPipeline::new();
    let once = p
        .process_for_engine("42 сервера", &profiles::SILERO_PROFILE)
        .text;
    assert_eq!(once, "сорок два сервера");
    let again = p.process_for_engine(&once, &profiles::SILERO_PROFILE).text;
    assert_eq!(again, once);
}

// ── Span annotations ──────────────────────────────────────────────────────

/// The output slice a span covers, so assertions read in text terms.
fn span_text(text: &str, span: &Span) -> String {
    text.chars()
        .skip(span.start)
        .take(span.end - span.start)
        .collect()
}

#[test]
fn alphanumeric_abbreviations_are_narrated_on_both_routes() {
    let mut p = TTSPipeline::new();
    for profile in [&profiles::TERATTS_PROFILE, native_profile()] {
        let out = p.process_for_engine("IPv6 и HTTP/2", profile);
        assert!(
            !out.text.contains("IPv") && !out.text.contains("HTTP"),
            "mixed-script fragment left: {:?}",
            out.text
        );
        assert!(
            out.text.contains("шесть") && out.text.contains("два"),
            "digits missing: {:?}",
            out.text
        );
    }
}

#[test]
fn dotted_abbreviation_versions_read_whole() {
    let mut p = TTSPipeline::new();
    for (input, expected) in [
        ("HTTP/1.1", "эйч ти ти пи слэш один точка один"),
        ("HTTP/2.0", "эйч ти ти пи слэш два точка ноль"),
        ("HTTP2.0", "эйч ти ти пи два точка ноль"),
        ("IPv6.1", "ай пи ви шесть точка один"),
    ] {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
        assert!(
            !out.text.chars().any(|c| c.is_ascii_digit()),
            "a digit reached the narrated text: {:?}",
            out.text
        );
    }
}

/// A Latin run glued to a Cyrillic letter sits inside one Unicode word, so a
/// `\b`-bounded scan never saw it. The script change is a word boundary: the
/// runs must be separated so the identifier and English phases read the Latin
/// part, and a narrated profile never hands the engine raw `Export`.
#[test]
fn a_latin_run_glued_to_cyrillic_is_a_separate_word() {
    let mut p = TTSPipeline::new();
    for (input, expected) in [
        (
            "столкновенияExport to Sheets",
            "столкновения экспорт то шитс",
        ),
        ("Exportстолкновения", "экспорт столкновения"),
        ("столкновенияSociété", "столкновения сосит"),
        ("словоgetUserData", "слово гет юзер дата"),
        ("сетьIPv6", "сеть ай пи ви шесть"),
        ("словоExportслово", "слово экспорт слово"),
        ("Export`foo`", "экспорт фу"),
        ("Export&#1080;", "экспорт и"),
    ] {
        let out = p.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
        assert_only_engine_alphabet(&out.text, input);
    }

    // A Latin-native engine keeps the Latin spelling; the boundary separates
    // the words and makes the Latin run annotatable at its own position.
    let native = p.process_for_engine("столкновенияExport to Sheets", &profiles::TERATTS_PROFILE);
    assert_eq!(native.text, "столкновения Export to Sheets");
    let prose: Vec<String> = native
        .spans
        .iter()
        .filter(|span| span.kind == SpanKind::ProseLatin)
        .map(|span| span_text(&native.text, span))
        .collect();
    assert_eq!(prose, ["Export", "to", "Sheets"]);

    // The separator can also sit at the edge of a reading an earlier phase
    // committed (inline code, an HTML entity); a Cyrillic run can carry
    // combining marks or come from the extended Cyrillic script.
    let decomposed = p.process_for_engine("слова\u{0301}Export", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(decomposed.text, "слова\u{0301} экспорт");
    let extended = p.process_for_engine("ꙀExport", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(extended.text, "Ꙁ экспорт");
}

#[test]
fn audit_readings_are_spoken_in_prose() {
    let mut p = TTSPipeline::new();
    let cases = [
        (
            "Ветка feat/quality-metrics-ui готова",
            "Ветка фит слэш квалити метрикс ю ай готова",
        ),
        (
            "правки в ai/rules/conventions.md",
            "правки в эй ай слэш рулс слэш конвеншнс.эм ди",
        ),
        ("путь a//b", "путь эй слэш слэш би"),
        ("scrollWidth = clientWidth", "скролл видс равно клиент видс"),
        ("a=b", "эй равно би"),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
        assert!(
            !out.text.contains('/') && !out.text.contains('='),
            "a slash or equals reached the output: {:?}",
            out.text
        );
    }
}

#[test]
fn hex_hashes_read_character_by_character() {
    let mut p = TTSPipeline::new();
    let cases = [
        ("50c6792", "пять ноль си шесть семь девять два"),
        ("7ec8812", "семь и си восемь восемь один два"),
        // A hex-shaped code token that is not a hash still reads per
        // character: it is an identifier, not a word.
        ("cafe01", "си эй эф и ноль один"),
        ("b7cd7a19", "би семь си ди семь эй один девять"),
        ("d29bf20", "ди два девять би эф два ноль"),
        (
            "b87685eac8e2",
            "би восемь семь шесть восемь пять и эй си восемь и два",
        ),
        ("`d29bf20`", "ди два девять би эф два ноль"),
        (
            "`session-b7cd7a19-5d38-4cbd-aa89-b87685eac8e2`",
            "сэшон би семь си ди семь эй один девять пять д три восемь четыре кбд аа восемь девять би восемь семь шесть восемь пять и эй си восемь и два",
        ),
        ("`f34168f;`", "эф три четыре один шесть восемь эф"),
        ("`(b7cd7a19)`", "би семь си ди семь эй один девять"),
        ("B7CD7A19", "би семь си ди семь эй один девять"),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
        assert!(!out.text.chars().any(|c| c.is_ascii_alphanumeric()));
    }

    // An all-digit token is a number, not a hash.
    let digits = p.process_for_engine("506792", &profiles::SILERO_PROFILE);
    assert_eq!(digits.text, "пятьсот шесть тысяч семьсот девяносто два");
}

#[test]
fn commit_hash_dictionary_override_and_native_route() {
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry::new("b7cd7a19", "би семь си"));
    p.set_user_dictionary(dict);
    let narrated = p.process_for_engine("b7cd7a19", &profiles::SILERO_PROFILE);
    assert_eq!(narrated.text, "би семь си");

    let inline = p.process_for_engine("`(b7cd7a19)`", &profiles::SILERO_PROFILE);
    assert_eq!(inline.text, "би семь си");

    let mut native_pipeline = TTSPipeline::new();
    let teratts = native_pipeline.process_for_engine("b7cd7a19", &profiles::TERATTS_PROFILE);
    assert_eq!(teratts.text, "би семь си ди семь эй один девять");
    assert!(teratts.spans.is_empty(), "spans: {:?}", teratts.spans);

    let native = native_pipeline.process_for_engine("b7cd7a19", native_profile());
    assert_eq!(native.text, "b7cd7a19");
    assert_eq!(native.spans[0].kind, SpanKind::CodeIdentifier);
    assert_eq!(native.spans[0].lang, Some("en"));
    assert_eq!(span_text(&native.text, &native.spans[0]), "b7cd7a19");
}

#[test]
fn audit_dictionary_entries_read_as_curated() {
    let mut p = TTSPipeline::new();
    let cases = [
        ("tauri", "таури"),
        ("qmetrics", "кью метрикс"),
        ("changelog", "чейнджлог"),
        ("md", "эм ди"),
        ("ui", "ю ай"),
        ("ai", "эй ай"),
        ("pnpm", "пнпм"),
        ("npm", "нпм"),
        ("npx", "нпкс"),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
    }
}

#[test]
fn camel_case_identifier_parts_read_by_prose_rules() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("scrollWidth", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "скролл видс");
}

#[test]
fn letter_digit_tokens_are_narrated_with_the_profile_route() {
    let mut p = TTSPipeline::new();
    let cases = [
        ("p95", "пи девяносто пять"),
        ("v2", "ви два"),
        ("x86", "икс восемьдесят шесть"),
        ("sha256", "ша двести пятьдесят шесть"),
        ("mp3", "эм пэ три"),
        ("H264", "эйч двести шестьдесят четыре"),
        ("3d", "три ди"),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
        assert!(
            !out.text.chars().any(|c| c.is_ascii_alphabetic()),
            "Latin left for a narrating profile: {:?}",
            out.text
        );
    }

    let native = p.process_for_engine("p95 и sha256", native_profile());
    assert_eq!(native.text, "p95 и sha256");
    let kinds: Vec<_> = native.spans.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        vec![SpanKind::CodeIdentifier, SpanKind::CodeIdentifier]
    );
    assert_eq!(span_text(&native.text, &native.spans[0]), "p95");
    assert_eq!(span_text(&native.text, &native.spans[1]), "sha256");
}

#[test]
fn mixed_case_letter_digit_tokens_are_narrated_as_identifiers() {
    // A digit glued to the word leaves no word boundary, so the English scan
    // could not see the token and the one-case letter-digit rule skipped it too;
    // the identifier phase owns the whole token instead (#450).
    let mut p = TTSPipeline::new();
    let cases = [
        ("Qwen4", "квен четыре"),
        ("Web3", "веб три"),
        ("Kimi2", "кими два"),
        ("Claude4", "клод четыре"),
        ("iPhone14", "ай фоун четырнадцать"),
        ("getUserData2", "гет юзер дата два"),
        ("DeepSeek3", "дип сик три"),
        ("ChatGPT4", "чат джи пи ти четыре"),
        ("GPT4o", "джи пи ти четыре о"),
        ("Qwen2.5", "квен два точка пять"),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
        assert!(
            !out.text.chars().any(|c| c.is_ascii_alphanumeric()),
            "Latin or digits left for a narrating profile: {input:?} -> {:?}",
            out.text
        );
    }
}

#[test]
fn decimal_letter_runs_are_narrated_as_one_span() {
    // A decimal followed by a glued Latin letter run used to fall between the
    // numeric and alphanumeric phases: `4.5M` left `4.` in the text and `.5M`
    // left the `M` glued to the word. A decimal range sharing one run has the
    // same gap. They must all read like the spaced forms.
    let mut p = TTSPipeline::new();
    let cases = [
        ("4.5M", "четыре точка пять эм"),
        ("1,5M", "полтора эм"),
        (".5M", "ноль точка пять эм"),
        ("10.5k", "десять точка пять кей"),
        ("1.5–2.5M", "от полутора до двух с половиной эм"),
        ("1,5–2,5M", "от полутора до двух с половиной эм"),
        ("30–35.5M", "от тридцати до тридцати пяти с половиной эм"),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
        assert!(
            !out.text.chars().any(|c| c.is_ascii_alphanumeric()),
            "Latin or digits left for a narrating profile: {input:?} -> {:?}",
            out.text
        );
    }
}

#[test]
fn leading_dot_decimal_matches_dotted_before_scale() {
    let mut p = TTSPipeline::new();
    for (leading_input, dotted_input, expected) in [
        (".5 тыс.", "0.5 тыс.", "ноль целых пять десятых тысячи"),
        (
            ".5 млн $",
            "0.5 млн $",
            "ноль целых пять десятых миллиона долларов",
        ),
    ] {
        let leading = p.process_for_engine(leading_input, &profiles::SILERO_PROFILE);
        let dotted = p.process_for_engine(dotted_input, &profiles::SILERO_PROFILE);
        assert_eq!(
            leading.text, dotted.text,
            "{leading_input:?} must read like {dotted_input:?}"
        );
        assert_eq!(leading.text, expected, "input: {leading_input:?}");
    }
}

#[test]
fn a_whole_token_dictionary_entry_still_owns_a_mixed_case_letter_digit_token() {
    // A user who hit #450 could add the exact token to the dictionary; the
    // identifier phase claims it now, so the whole-token entry must outrank the
    // split the same way it does in the hyphenated-key pass.
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry::new("qwen4", "кьюэн четыре"));
    p.set_user_dictionary(dict);
    let out = p.process_for_engine("Qwen4", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "кьюэн четыре");
}

#[test]
fn mixed_case_letter_digit_tokens_stay_native_and_are_annotated() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Qwen4 и getUserData2 и GPT4o и Qwen2.5", native_profile());
    assert_eq!(out.text, "Qwen4 и getUserData2 и GPT4o и Qwen2.5");
    let kinds: Vec<_> = out.spans.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        vec![
            SpanKind::CodeIdentifier,
            SpanKind::CodeIdentifier,
            SpanKind::CodeIdentifier,
            SpanKind::CodeIdentifier
        ]
    );
    assert_eq!(span_text(&out.text, &out.spans[0]), "Qwen4");
    assert_eq!(span_text(&out.text, &out.spans[1]), "getUserData2");
    assert_eq!(span_text(&out.text, &out.spans[2]), "GPT4o");
    assert_eq!(span_text(&out.text, &out.spans[3]), "Qwen2.5");
}

#[test]
fn letter_digit_token_respects_the_digits_route() {
    let mut p = TTSPipeline::new();
    let profile = TextProfile {
        digits: Digits::Native,
        units: Units::Native,
        ..profiles::SILERO_PROFILE
    };
    let out = p.process_for_engine("p95", &profile);
    assert_eq!(out.text, "пи 95");
}

#[test]
fn narrating_profile_produces_no_spans() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Вызови getUserData() через API", &profiles::SILERO_PROFILE);
    assert!(out.spans.is_empty(), "unexpected spans: {:?}", out.spans);
}

#[test]
fn native_prose_run_is_annotated_with_its_language() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Kubernetes нужен", native_profile());
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    let span = &out.spans[0];
    assert_eq!(span.kind, SpanKind::ProseLatin);
    assert_eq!(span.lang, Some("en"));
    assert_eq!(span_text(&out.text, span), "Kubernetes");
}

#[test]
fn native_identifier_and_prose_are_annotated_separately() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Вызови getUserData через API", native_profile());
    let kinds: Vec<_> = out.spans.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, vec![SpanKind::CodeIdentifier, SpanKind::ProseLatin]);
    assert_eq!(span_text(&out.text, &out.spans[0]), "getUserData");
    assert_eq!(span_text(&out.text, &out.spans[1]), "API");
}

#[test]
fn native_code_block_is_kept_verbatim_and_annotated() {
    let mut p = TTSPipeline::new();
    p.set_code_block_mode(CodeBlockMode::Full);
    let input = "Пример:\n\n```rust\nlet x = 42;\nif x == 0 { return; }\n```";
    let out = p.process_for_engine(input, &profiles::TERATTS_PROFILE);

    assert_eq!(out.text, "Пример:\n\nlet x = 42; if x == 0 { return; }");
    assert!(
        !out.text
            .chars()
            .any(|c| { matches!(c as u32, 0xE000..=0xF8FF) }),
        "a private-use placeholder leaked into the output"
    );
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    let span = &out.spans[0];
    assert_eq!(span.kind, SpanKind::CodeBlock);
    assert_eq!(span.lang, Some("en"));
    assert_eq!(
        span_text(&out.text, span),
        "let x = 42; if x == 0 { return; }"
    );

    // Every output codepoint of the block maps to the whole source block:
    // the same collapse the narrated-full path has.
    let block_start = input[..input.find("```rust").unwrap()].chars().count();
    let block_end = input.chars().count();
    for entry in &out.mapping.char_map[span.start..span.end] {
        assert_eq!(*entry, (block_start, block_end));
    }
}

#[test]
fn brief_mode_wins_over_a_native_code_route() {
    let mut p = TTSPipeline::new();
    p.set_code_block_mode(CodeBlockMode::Brief);
    let out = p.process_for_engine("```rust\nlet x = 42;\n```", &profiles::TERATTS_PROFILE);

    assert_eq!(out.text, "далее следует пример кода на раст");
    assert!(out.spans.is_empty(), "spans: {:?}", out.spans);
}

#[test]
fn piper_narrates_prose_but_keeps_code() {
    let mut p = TTSPipeline::new();
    p.set_code_block_mode(CodeBlockMode::Full);
    let out = p.process_for_engine(
        "Kubernetes:\n```rust\nlet x = 42;\n```",
        &profiles::PIPER_PROFILE,
    );

    assert_eq!(out.text, "кубернетис:\nlet x = 42;");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(out.spans[0].kind, SpanKind::CodeBlock);
}

#[test]
fn dictionary_does_not_rewrite_native_code() {
    let mut p = TTSPipeline::new();
    p.set_code_block_mode(CodeBlockMode::Full);
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "let".to_string(),
        to: "лет".to_string(),
        forms: Vec::new(),
    });
    p.set_user_dictionary(dict);
    let out = p.process_for_engine("```rust\nlet x = 42;\n```", &profiles::TERATTS_PROFILE);

    assert_eq!(out.text, "let x = 42;");
}

#[test]
fn every_native_block_is_restored_in_place() {
    let mut p = TTSPipeline::new();
    p.set_code_block_mode(CodeBlockMode::Full);
    let out = p.process_for_engine(
        "```rust\nlet a = 1;\n```\nсередина\n```rust\nlet b = 2;\n```",
        &profiles::TERATTS_PROFILE,
    );

    assert_eq!(out.text, "let a = 1;\nсередина\nlet b = 2;");
    assert_eq!(out.spans.len(), 2, "spans: {:?}", out.spans);
    assert_eq!(span_text(&out.text, &out.spans[0]), "let a = 1;");
    assert_eq!(span_text(&out.text, &out.spans[1]), "let b = 2;");
}

#[test]
fn pasted_private_use_glyphs_do_not_confuse_the_restore() {
    let mut p = TTSPipeline::new();
    p.set_code_block_mode(CodeBlockMode::Full);
    let out = p.process_for_engine(
        "\u{e000}\u{e000}\n```rust\nlet a = 1;\n```",
        &profiles::TERATTS_PROFILE,
    );

    assert_eq!(out.text, "\u{e000}\u{e000}\nlet a = 1;");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(span_text(&out.text, &out.spans[0]), "let a = 1;");
}

#[test]
fn dictionary_override_is_annotated_in_output_coordinates() {
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "docker".to_string(),
        to: "доккер".to_string(),
        forms: Vec::new(),
    });
    p.set_user_dictionary(dict);
    let out = p.process_for_engine("Запусти docker сейчас", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "Запусти доккер сейчас");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(out.spans[0].kind, SpanKind::DictionaryOverride);
    assert_eq!(out.spans[0].lang, None);
    assert_eq!(span_text(&out.text, &out.spans[0]), "доккер");
}

#[test]
fn spans_shift_with_earlier_replacements() {
    // The code block expands before the Latin word is annotated, so the
    // span must follow the output text, not its original offset.
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("```rust\nlet a = 1;\n```\nKubernetes тут", native_profile());
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(span_text(&out.text, &out.spans[0]), "Kubernetes");
}

#[test]
fn empty_input_produces_no_spans() {
    let mut p = TTSPipeline::new();
    assert!(p.process_for_engine("", native_profile()).spans.is_empty());
    assert!(
        p.process_for_engine("   \n\t ", native_profile())
            .spans
            .is_empty()
    );
}

#[test]
fn dictionary_override_inside_a_native_identifier_drops_the_identifier_span() {
    // "get-user" is one kebab identifier, and the dictionary replaces only
    // its second part: the identifier annotation would claim "get-юзер" as
    // Latin, so it gives way to the override instead.
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "user".to_string(),
        to: "юзер".to_string(),
        forms: Vec::new(),
    });
    p.set_user_dictionary(dict);
    let out = p.process_for_engine("вызови get-user сейчас", native_profile());
    assert_eq!(out.text, "вызови get-юзер сейчас");
    // "юзер" gives way to the override; what is left of the identifier is a
    // plain Latin run, which the engine reads natively.
    let kinds: Vec<(SpanKind, String)> = out
        .spans
        .iter()
        .map(|span| (span.kind, span_text(&out.text, span)))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (SpanKind::ProseLatin, "get".to_string()),
            (SpanKind::DictionaryOverride, "юзер".to_string())
        ]
    );
    assert!(
        out.spans
            .iter()
            .all(|span| span.lang.is_some() == (span.kind == SpanKind::ProseLatin)),
        "only the Latin run carries a language: {:?}",
        out.spans
    );
}

#[test]
fn dictionary_override_wins_over_a_native_identifier_span() {
    // The identifier and the dictionary both claim this fragment; the more
    // specific decision must win and the overlap must not survive as two
    // spans (the recordings happen on either side of the dictionary pass).
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "getuserdata".to_string(),
        to: "получить данные".to_string(),
        forms: Vec::new(),
    });
    p.set_user_dictionary(dict);
    let out = p.process_for_engine("Вызови getUserData сейчас", native_profile());
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(out.spans[0].kind, SpanKind::DictionaryOverride);
    assert_eq!(span_text(&out.text, &out.spans[0]), "получить данные");
}

// ── Dictionary stress marks (change `dictionary-stress-marks`) ──────────

fn dictionary_with_mark() -> UserDictionary {
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "moskva".to_string(),
        to: "М+осква".to_string(),
        forms: Vec::new(),
    });
    dict
}

#[test]
fn stress_mark_reaches_a_profile_that_declares_it() {
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_mark());
    let out = p.process_for_engine("в moskva сегодня", &profiles::SILERO_NATIVE_PROFILE);
    assert_eq!(out.text, "в М+осква сегодня");
    // The mark travels with the replacement, so the override span still
    // covers the whole word and maps back to the original token.
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(span_text(&out.text, &out.spans[0]), "М+осква");
    let word_start = "в ".chars().count();
    let ranges: Vec<(usize, usize)> =
        out.mapping.char_map[word_start..word_start + "М+осква".chars().count()].to_vec();
    for (s, e) in ranges {
        let mapped: String = out.mapping.original.chars().skip(s).take(e - s).collect();
        assert_eq!(
            mapped, "moskva",
            "every replacement character, the mark included, maps onto the word"
        );
    }
}

#[test]
fn the_stress_decision_is_rederived_on_every_run() {
    // Switching engines on one pipeline must not inherit the previous
    // run's decision: the flag is set from the profile on each call.
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_mark());
    let input = "в moskva сегодня";

    let marked = p
        .process_for_engine(input, &profiles::SILERO_NATIVE_PROFILE)
        .text;
    assert_eq!(marked, "в М+осква сегодня");

    let stripped = p.process_for_engine(input, &profiles::SILERO_PROFILE).text;
    assert_eq!(stripped, "в Москва сегодня");
    assert!(!stripped.contains('+'), "no mark leaks: {stripped:?}");

    let marked_again = p
        .process_for_engine(input, &profiles::SILERO_NATIVE_PROFILE)
        .text;
    assert_eq!(
        marked_again, marked,
        "the previous run's decision must not stick to the pipeline"
    );
}

// ── Cyrillic dictionary keys (change `dictionary-cyrillic-keys`) ────────

fn dictionary_with_cyrillic_mark() -> UserDictionary {
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "замок".to_string(),
        to: "зам+ок".to_string(),
        forms: Vec::new(),
    });
    dict
}

#[test]
fn a_cyrillic_entry_replaces_its_exact_word() {
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_cyrillic_mark());
    let out = p.process_for_engine("старый замок стоит", &profiles::SILERO_NATIVE_PROFILE);
    assert_eq!(out.text, "старый зам+ок стоит");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(out.spans[0].kind, SpanKind::DictionaryOverride);
    assert_eq!(
        out.spans[0].lang, None,
        "a Russian word needs no language tag"
    );
    assert_eq!(span_text(&out.text, &out.spans[0]), "зам+ок");
}

#[test]
fn a_single_form_entry_matches_case_insensitively_but_not_inflections() {
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_cyrillic_mark());
    let upper = p.process_for_engine("старый ЗАМОК стоит", &profiles::SILERO_NATIVE_PROFILE);
    assert_eq!(
        upper.text, "старый зам+ок стоит",
        "the typed case is replaced"
    );
    let inflected = p.process_for_engine("старого замка нет", &profiles::SILERO_NATIVE_PROFILE);
    assert_eq!(
        inflected.text, "старого замка нет",
        "an inflected form is a different key"
    );
    assert!(inflected.spans.is_empty(), "spans: {:?}", inflected.spans);
}

#[test]
fn listed_inflected_forms_are_replaced_and_unlisted_ones_are_left_alone() {
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry::with_forms(
        "замок",
        "зам+ок",
        ["замка", "замке"],
    ));
    p.set_user_dictionary(dict);

    let out = p.process_for_engine(
        "старого замка и замке нет, а замки стоят",
        &profiles::SILERO_NATIVE_PROFILE,
    );
    assert_eq!(out.text, "старого зам+ок и зам+ок нет, а замки стоят");
    assert_eq!(out.spans.len(), 2, "spans: {:?}", out.spans);
    for span in &out.spans {
        assert_eq!(span.kind, SpanKind::DictionaryOverride);
        assert_eq!(span_text(&out.text, span), "зам+ок");
    }
}

#[test]
fn a_cyrillic_entry_strips_the_mark_without_stress_support() {
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_cyrillic_mark());
    let out = p.process_for_engine("старый замок стоит", &profiles::SILERO_PROFILE);
    // Stripping a mark from the entry's own word yields the input text, so
    // the recorded span is what proves the entry fired at all.
    assert_eq!(out.text, "старый замок стоит");
    assert!(!out.text.contains('+'), "no mark leaks: {:?}", out.text);
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(out.spans[0].kind, SpanKind::DictionaryOverride);
    assert_eq!(span_text(&out.text, &out.spans[0]), "замок");
}

#[test]
fn a_latin_only_dictionary_leaves_russian_words_alone() {
    // The Cyrillic scan is skipped entirely; this pins that the skip cannot
    // change the output for a dictionary that has no Cyrillic key.
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "docker".to_string(),
        to: "доккер".to_string(),
        forms: Vec::new(),
    });
    p.set_user_dictionary(dict);
    let out = p.process_for_engine("Запусти docker и замок", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "Запусти доккер и замок");
}

#[test]
fn entries_of_both_scripts_apply_in_text_order() {
    // The two candidate scans each yield a sorted run; the merged list must
    // stay sorted because the replacement applies back to front.
    let mut p = TTSPipeline::new();
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "docker".to_string(),
        to: "доккер".to_string(),
        forms: Vec::new(),
    });
    dict.insert(DictionaryEntry {
        from: "замок".to_string(),
        to: "зам+ок".to_string(),
        forms: Vec::new(),
    });
    p.set_user_dictionary(dict);

    let cyrillic_first =
        p.process_for_engine("старый замок и docker", &profiles::SILERO_NATIVE_PROFILE);
    assert_eq!(cyrillic_first.text, "старый зам+ок и доккер");

    let latin_first =
        p.process_for_engine("docker и старый замок", &profiles::SILERO_NATIVE_PROFILE);
    assert_eq!(latin_first.text, "доккер и старый зам+ок");
}

#[test]
fn the_pre_pass_pattern_covers_every_letter_the_validator_accepts() {
    // The validator, the pre-pass regex, and the TS mirror each spell out
    // the Russian alphabet; this pins the two Rust copies to one another,
    // so a letter cannot be accepted and then never matched.
    for c in ('а'..='я').chain(['ё', 'Ё']).chain('А'..='Я') {
        let word = format!("{c}{c}{c}");
        assert!(
            crate::dictionary::validate_entry(&word, &word).is_ok(),
            "the validator rejects {c:?}"
        );
        assert_eq!(
            re_user_dict_token_cyrillic()
                .find(&word)
                .map(|m| m.as_str()),
            Some(word.as_str()),
            "the pre-pass does not match a word built from {c:?}"
        );
    }
}

#[test]
fn e_and_yo_are_different_keys() {
    let mut dict = UserDictionary::default();
    dict.insert(DictionaryEntry {
        from: "все".to_string(),
        to: "вс+е".to_string(),
        forms: Vec::new(),
    });
    assert_eq!(dict.resolve("все", true).as_deref(), Some("вс+е"));
    assert_eq!(
        dict.resolve("всё", true),
        None,
        "ё is a different letter, so the entry must not fire on it"
    );
}

// ── Hyphenated dictionary keys (change `add-hyphenated-dictionary-keys`) ─

fn dictionary_with_hyphenated(entries: &[(&str, &str)]) -> UserDictionary {
    let mut dict = UserDictionary::default();
    for (from, to) in entries {
        dict.insert(DictionaryEntry::new(*from, *to));
    }
    dict
}

#[test]
fn a_hyphenated_entry_replaces_the_whole_token() {
    // The code-identifier phase would split "UTF-8" into "UTF" + "8", so
    // the whole-token pass has to resolve it first.
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_hyphenated(&[("UTF-8", "у тэф восемь")]));
    let out = p.process_for_engine("Вызови UTF-8 сейчас", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "Вызови у тэф восемь сейчас");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(out.spans[0].kind, SpanKind::DictionaryOverride);
    assert_eq!(out.spans[0].lang, None);
    assert_eq!(span_text(&out.text, &out.spans[0]), "у тэф восемь");
}

#[test]
fn a_hyphenated_entry_matches_case_insensitively() {
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_hyphenated(&[("UTF-8", "у тэф восемь")]));
    let upper = p.process_for_engine("UTF-8", &profiles::SILERO_PROFILE);
    assert_eq!(upper.text, "у тэф восемь");
    let lower = p.process_for_engine("utf-8", &profiles::SILERO_PROFILE);
    assert_eq!(lower.text, "у тэф восемь");
    let mixed = p.process_for_engine("Utf-8", &profiles::SILERO_PROFILE);
    assert_eq!(mixed.text, "у тэф восемь");
}

#[test]
fn a_whole_token_entry_outranks_its_parts() {
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_hyphenated(&[
        ("e", "и"),
        ("mail", "мэйл"),
        ("e-mail", "имейл"),
    ]));
    let out = p.process_for_engine("напиши e-mail", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "напиши имейл");
}

#[test]
fn part_entries_still_apply_without_a_whole_token_entry() {
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_hyphenated(&[("utf", "у тэф")]));
    let out = p.process_for_engine("UTF-8", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "у тэф восемь");
}

#[test]
fn a_hyphenated_entry_does_not_rewrite_a_longer_identifier() {
    // A partial replacement would leave a mixed-script fragment
    // ("имейл-signature") that no later phase owns.
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_hyphenated(&[("e-mail", "имейл")]));
    let out = p.process_for_engine("e-mail-signature", &profiles::SILERO_PROFILE);
    assert!(!out.text.contains("имейл"), "text: {:?}", out.text);
    assert!(
        out.spans
            .iter()
            .all(|span| span.kind != SpanKind::DictionaryOverride),
        "spans: {:?}",
        out.spans
    );
}

#[test]
fn a_hyphenated_entry_applies_under_a_native_identifier_route() {
    // The native route never runs the kebab normalizer, so the override has
    // to come from the pass that runs ahead of the identifier phase.
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_hyphenated(&[("e-mail", "имейл")]));
    let out = p.process_for_engine("напиши e-mail и getUserData", native_profile());
    assert_eq!(out.text, "напиши имейл и getUserData");
    let spans: Vec<(SpanKind, String)> = out
        .spans
        .iter()
        .map(|span| (span.kind, span_text(&out.text, span)))
        .collect();
    assert_eq!(
        spans,
        vec![
            (SpanKind::DictionaryOverride, "имейл".to_string()),
            (SpanKind::CodeIdentifier, "getUserData".to_string()),
        ],
        "the override claims its token, the rest of the identifiers stay native"
    );
    assert_eq!(out.spans[1].lang, Some("en"));
}

#[test]
fn a_hyphenated_cyrillic_entry_replaces_the_whole_word() {
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_hyphenated(&[("по-русски", "по русски")]));
    let out = p.process_for_engine("говори по-русски", &profiles::SILERO_NATIVE_PROFILE);
    assert_eq!(out.text, "говори по русски");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(span_text(&out.text, &out.spans[0]), "по русски");
}

#[test]
fn inline_code_resolves_a_hyphenated_entry_on_the_whole_token() {
    // Inline code is normalized in phase 5, before any dictionary pass, so
    // the kebab normalizer has to carry the same whole-token lookup.
    let mut p = TTSPipeline::new();
    p.set_user_dictionary(dictionary_with_hyphenated(&[("e-mail", "имейл")]));
    let out = p.process_for_engine("поле `e-mail` пустое", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "поле имейл пустое");
}

#[test]
fn the_hyphenated_pattern_matches_every_letter_the_validator_accepts() {
    // The validator and the candidate pattern each spell out the alphabets;
    // this pins them to one another, so a letter cannot be accepted and
    // then never matched.
    for c in ('a'..='z')
        .chain('A'..='Z')
        .chain('а'..='я')
        .chain(['ё', 'Ё'])
        .chain('А'..='Я')
    {
        let word = format!("{c}{c}-{c}{c}");
        assert!(
            crate::dictionary::validate_entry(&word, &word).is_ok(),
            "the validator rejects {c:?}"
        );
        assert_eq!(
            re_user_dict_hyphenated().find(&word).map(|m| m.as_str()),
            Some(word.as_str()),
            "the whole-token pass does not match a token built from {c:?}"
        );
    }
}

/// The engine text must carry no markup characters: TeraTTS reads `<` and
/// `>` only as its own tag syntax and rejects the segment, while the
/// alphabet-gated engines silently drop the character and lose the
/// comparison or redirect it belonged to. Asserted across every shipping
/// profile because no profile reads a stray bracket natively.
#[test]
fn pipeline_never_emits_markup_characters_for_prose() {
    let cases = [
        "Перенаправьте вывод в 2>/dev/null",
        "Значение a > b",
        "Значение a < b",
        "Тег <div> тут",
        "Метод возвращает `Cow<str>` при потере",
        "Смотри <https://example.com/ путь>",
        "если a >= b",
        "если a <= b",
        "стрелка -> туда",
        "**жирный** текст",
        "_курсив_ и __жирный__",
        "2*3=6",
        "**kwargs и args",
        "файл `*.rs`",
        "__init__.py",
    ];
    for profile in [
        &profiles::SILERO_PROFILE,
        &profiles::SILERO_NATIVE_PROFILE,
        &profiles::PIPER_PROFILE,
        &profiles::TERATTS_PROFILE,
    ] {
        for input in cases {
            let mut p = TTSPipeline::new();
            let text = p.process_for_engine(input, profile).text;
            assert!(
                !text.contains('<')
                    && !text.contains('>')
                    && !text.contains('*')
                    && !text.contains('_'),
                "profile left markup in {text:?} for input {input:?}"
            );
        }
    }
}

/// Markdown emphasis is structure, not speech: the markers carry no sound and
/// a model alphabet without `*` (GigaEdge, Silero) made the preview refuse the
/// whole text (issue #441). The bolded numbered item also pins the phase
/// order — emphasis is stripped before the list marker is rewritten.
#[test]
fn pipeline_strips_markdown_emphasis() {
    let cases = [
        ("**жирный** текст", "жирный текст"),
        ("_курсив_ и __жирный__", "курсив и жирный"),
        ("***оба***", "оба"),
        ("**1. Пункт**", "первое:Пункт"),
        ("* пункт", "пункт"),
        ("+ пункт", "пункт"),
        ("2*3", "два умножить три"),
        ("2**3", "два степень три"),
        ("get_user_data", "гет юзер дата"),
        ("слово**склейка**слово", "слово склейка слово"),
        ("a ** b", "эй би"),
        ("2 * 3", "два три"),
        ("**жирный *курсив***", "жирный курсив"),
    ];
    for (input, expected) in cases {
        let mut p = TTSPipeline::new();
        assert_eq!(p.process_text(input), expected, "input {input:?}");
    }
}

/// The incident text (2026-11-10): the inline-code phase narrates each
/// identifier part, so `Cow<str>` becomes `ков<стр>` — produced inside an
/// already-replaced region, where `TrackedText` refuses every later edit. The
/// prose bracket phase therefore could not see it, and TeraTTS rejected the
/// whole generation with `text_invalid_tags`. The reading and the position it
/// maps back to are pinned here; the case is also part of the cross-profile
/// markup sweep above.
#[test]
fn pipeline_reads_brackets_inside_narrated_inline_code() {
    let input = "Метод возвращает `Cow<str>` при потере";
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine(input, &profiles::TERATTS_PROFILE);
    assert_eq!(
        out.text, "Метод возвращает ков меньше стр больше при потере",
        "markup from the inline-code phase reached the engine text"
    );

    // The reading points back at the bracket inside the code fragment. It
    // inherits the inline-code replacement's range — every codepoint of a
    // replacement maps to the whole replaced source range, so the exact
    // bracket position is not recoverable here.
    let bracket = input[..input.find('<').unwrap()].chars().count();
    let reading = out.text[..out.text.find("меньше").unwrap()].chars().count();
    let range = out
        .mapping
        .get_original_range(reading, reading + "меньше".chars().count());
    assert!(
        range.0 <= bracket && bracket < range.1,
        "the reading maps to {range:?}, which does not cover the bracket at {bracket}"
    );
}

/// The incident text: a shell redirect with no spaces around the bracket.
/// The exact reading is pinned here (and by the `teratts/shell_redirect`
/// golden fixture) so a wording change shows up in review.
#[test]
fn pipeline_reads_a_shell_redirect_bracket() {
    let mut p = TTSPipeline::new();
    assert_eq!(
        p.process_text("Перенаправьте вывод в 2>/dev/null"),
        "Перенаправьте вывод в два больше слэш дев слэш налл"
    );
}

/// Multi-character operators keep their own reading: the bracket phase
/// runs after the operator phase and never splits `>=` into `>` + `=`.
#[test]
fn pipeline_operator_phase_owns_multi_character_brackets() {
    let mut p = TTSPipeline::new();
    // Compared with collapsed whitespace: a narrated reading is inserted
    // space-padded, and the padding is an implementation detail.
    let reading = p
        .process_text("если a >= b")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(reading, "если эй больше или равно би");
}

// ── English-context numbers ──────────────────────────────────────────────

#[test]
fn english_context_numbers_read_in_english_when_narrated() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 2024 we shipped 3 releases.", &profiles::SILERO_PROFILE);
    assert!(
        out.text.contains("ту саузенд твенти-фо"),
        "narrated reading: {}",
        out.text
    );
    assert!(out.text.contains(" фри "), "narrated reading: {}", out.text);
    assert!(out.spans.is_empty(), "spans: {:?}", out.spans);
}

#[test]
fn english_context_numbers_are_spelled_on_the_native_route() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 2024 we shipped 3 releases.", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "In twenty twenty-four we shipped three releases.");
    let texts: Vec<String> = out
        .spans
        .iter()
        .map(|span| span_text(&out.text, span))
        .collect();
    assert_eq!(
        texts.join("|"),
        "In|twenty twenty-four|we|shipped|three|releases"
    );
    assert!(
        out.spans
            .iter()
            .all(|span| span.kind == SpanKind::ProseLatin && span.lang == Some("en")),
        "spans: {:?}",
        out.spans
    );
}

#[test]
fn english_context_number_at_the_sentence_start_is_english() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("2024 was the year.", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "twenty twenty-four was the year.");
    assert!(
        out.spans
            .iter()
            .any(|span| span_text(&out.text, span) == "twenty twenty-four"),
        "spans: {:?}",
        out.spans
    );
}

#[test]
fn digits_are_transparent_behind_a_comma() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 2024, 3 releases.", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "In twenty twenty-four, three releases.");
    let texts: Vec<String> = out
        .spans
        .iter()
        .map(|span| span_text(&out.text, span))
        .collect();
    assert!(
        texts.iter().any(|text| text == "twenty twenty-four"),
        "spans: {texts:?}"
    );
    assert!(texts.iter().any(|text| text == "three"), "spans: {texts:?}");
}

#[test]
fn cyrillic_sentence_keeps_the_number_russian() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Установи Python 3.", &profiles::SILERO_PROFILE);
    assert!(
        out.text.ends_with(" три."),
        "narrated reading: {}",
        out.text
    );
    assert!(out.spans.is_empty(), "spans: {:?}", out.spans);
}

#[test]
fn identifier_beside_a_number_is_not_english_prose() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("getUserData 3", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "getUserData три");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(span_text(&out.text, &out.spans[0]), "getUserData");
}

#[test]
fn constructs_read_in_english_in_english_prose() {
    let mut p = TTSPipeline::new();
    let percent = p.process_for_engine("In 5% we trust", &profiles::SILERO_PROFILE);
    assert!(percent.text.contains("файв пёрсэнт"), "{}", percent.text);

    let money = p.process_for_engine("In $5 we trust", &profiles::SILERO_PROFILE);
    assert!(money.text.contains("файв долларс"), "{}", money.text);
}

#[test]
fn a_bare_approximated_number_keeps_the_russian_reading() {
    let mut p = TTSPipeline::new();
    let approx = p.process_for_engine("In ~5 we trust", &profiles::SILERO_PROFILE);
    assert!(approx.text.contains("около"), "{}", approx.text);
    assert!(!approx.text.contains("файв"), "{}", approx.text);
}

#[test]
fn approximate_money_reads_before_the_currency_on_gigaedge() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("**~$5**", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "около пяти долларов");
}

#[test]
fn function_words_use_the_curated_readings() {
    let mut p = TTSPipeline::new();
    for input in ["The API and the cache", "THE API AND the cache"] {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert!(
            out.text.contains("зэ эй пи ай энд зэ кэш"),
            "{input}: {}",
            out.text
        );
    }
}

#[test]
fn a_construct_in_a_cyrillic_sentence_keeps_the_russian_reading() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Установи 5 кг.", &profiles::SILERO_PROFILE);
    assert!(out.text.contains("пять килограммов"), "{}", out.text);
}

#[test]
fn the_native_route_spells_the_construct() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 5% we trust", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "In five percent we trust");
    let spans: Vec<_> = out
        .spans
        .iter()
        .filter(|span| span_text(&out.text, span) == "five percent")
        .collect();
    assert_eq!(spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(spans[0].kind, crate::pipeline::spans::SpanKind::ProseLatin);
    assert_eq!(spans[0].lang, Some("en"));
}

#[test]
fn a_spelled_construct_maps_back_to_the_source_span() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 5% we trust", &profiles::TERATTS_PROFILE);
    let reading = "five percent";
    let start = out.text.find(reading).expect("the construct is spelled");
    let reading_chars = out.text[..start].chars().count();
    let end = reading_chars + reading.chars().count();
    assert!(
        out.mapping.char_map[reading_chars..end]
            .iter()
            .all(|&(from, to)| (from, to) == (3, 5)),
        "mapping: {:?}",
        &out.mapping.char_map[reading_chars..end]
    );
}

#[test]
fn a_russian_context_construct_keeps_the_russian_reading_on_the_native_route() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("Установи 5 кг.", &profiles::TERATTS_PROFILE);
    assert!(out.text.contains("пять килограммов"), "{}", out.text);
}

#[test]
fn the_native_route_spells_every_construct_family() {
    let cases = [
        ("In 5% we trust", "In five percent we trust", "five percent"),
        (
            "Loaded 100 MB today",
            "Loaded one hundred megabytes today",
            "one hundred megabytes",
        ),
        (
            "Version 1.2.3 shipped",
            "Version one point two point three shipped",
            "one point two point three",
        ),
        (
            "It landed on 12.05.2024 today",
            "It landed on the twelfth of May, twenty twenty-four today",
            "the twelfth of May, twenty twenty-four",
        ),
        (
            "It grew 10-20 builds",
            "It grew ten to twenty builds",
            "ten to twenty",
        ),
        (
            "The clock showed 09:30 today",
            "The clock showed nine thirty today",
            "nine thirty",
        ),
        ("Paid 5 € today", "Paid five euros today", "five euros"),
        (
            "In 2024-12 we shipped",
            "In December twenty twenty-four we shipped",
            "December twenty twenty-four",
        ),
        ("See № 5 here", "See number five here", "number five"),
        ("The 1st release", "The first release", "first"),
    ];
    for (input, expected, reading) in cases {
        let mut p = TTSPipeline::new();
        let out = p.process_for_engine(input, &profiles::TERATTS_PROFILE);
        assert_eq!(out.text, expected, "{input}");
        let spans: Vec<_> = out
            .spans
            .iter()
            .filter(|span| span_text(&out.text, span) == reading)
            .collect();
        assert_eq!(spans.len(), 1, "{input}: spans {:?}", out.spans);
        assert_eq!(
            spans[0].kind,
            crate::pipeline::spans::SpanKind::ProseLatin,
            "{input}"
        );
        assert_eq!(spans[0].lang, Some("en"), "{input}");
    }
}

#[test]
fn a_native_sentence_with_several_constructs_gets_one_span_each() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine(
        "Version 1.2.3 shipped on 12.05.2024 in 10-20 builds.",
        &profiles::TERATTS_PROFILE,
    );
    assert_eq!(
        out.text,
        "Version one point two point three shipped on the twelfth of May, twenty twenty-four in ten to twenty builds."
    );
    let spans: Vec<_> = out
        .spans
        .iter()
        .map(|span| span_text(&out.text, span))
        .collect();
    for reading in [
        "one point two point three",
        "the twelfth of May, twenty twenty-four",
        "ten to twenty",
    ] {
        assert_eq!(
            spans.iter().filter(|text| *text == reading).count(),
            1,
            "spans: {spans:?}"
        );
    }
}

#[test]
fn a_spelled_date_is_not_relabelled_as_an_identifier() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine(
        "The release landed on 12.05.2024.",
        &profiles::TERATTS_PROFILE,
    );
    assert!(out.text.contains("twenty twenty-four"), "{}", out.text);
    assert!(
        !out.spans
            .iter()
            .any(|span| span.kind == crate::pipeline::spans::SpanKind::CodeIdentifier),
        "spans: {:?}",
        out.spans
    );
}

#[test]
fn an_english_ordinal_reads_on_the_narrated_route() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In the 1st release", &profiles::SILERO_PROFILE);
    assert_eq!(out.text, "ин зэ фёст релиз");
}

#[test]
fn an_identifier_in_the_sentence_does_not_veto_a_construct() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 100 MB of getUserData", &profiles::SILERO_PROFILE);
    assert!(out.text.contains("уан хандрэд мегабайтс"), "{}", out.text);
    assert!(!out.text.contains("100"), "{}", out.text);
}

#[test]
fn zero_padded_pair_is_still_a_cardinal() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 07 we trust", &profiles::SILERO_PROFILE);
    assert!(out.text.contains("сэвен"), "{}", out.text);

    let native = p.process_for_engine("In 07 we trust", &profiles::TERATTS_PROFILE);
    assert_eq!(native.text, "In seven we trust");
    assert!(
        native
            .spans
            .iter()
            .any(|span| span_text(&native.text, span) == "seven"),
        "spans: {:?}",
        native.spans
    );
}

#[test]
fn grouped_cardinal_reads_in_english() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 10 000 words", &profiles::SILERO_PROFILE);
    assert!(out.text.contains("тен саузенд"), "{}", out.text);
}

#[test]
fn a_list_marker_does_not_veto_the_item_number() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("1. 2024 was the year.", &profiles::TERATTS_PROFILE);
    assert!(out.text.contains("первое"), "marker: {}", out.text);
    assert_eq!(out.text, "первое:twenty twenty-four was the year.");
    assert!(
        out.spans
            .iter()
            .any(|span| span_text(&out.text, span) == "twenty twenty-four"),
        "spans: {:?}",
        out.spans
    );
}

#[test]
fn a_url_reading_is_not_english_prose() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine(
        "Check https://example.com 2024 now",
        &profiles::SILERO_PROFILE,
    );
    assert!(
        out.text.contains("две тысячи двадцать четыре"),
        "{}",
        out.text
    );
}

#[test]
fn a_spelled_reading_maps_back_to_the_digits() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 2024 we shipped.", &profiles::TERATTS_PROFILE);
    let reading = "twenty twenty-four";
    let start = out.text.find(reading).expect("the number is spelled");
    let reading_chars = out.text[..start].chars().count();
    let reading_len = reading.chars().count();
    for entry in &out.mapping.char_map[reading_chars..reading_chars + reading_len] {
        assert_eq!(
            *entry,
            (3, 7),
            "every spelled character maps to the source digits"
        );
    }
    assert!(
        out.spans
            .iter()
            .any(|span| span_text(&out.text, span) == reading),
        "one prose span covers the whole reading: {:?}",
        out.spans
    );
}

#[test]
fn a_number_glued_to_a_hyphenated_word_is_not_an_identifier() {
    let mut p = TTSPipeline::new();
    let out = p.process_for_engine("In 2024-only builds.", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "In twenty twenty-four-only builds.");
    assert!(
        out.spans.iter().any(|span| {
            span.kind == SpanKind::ProseLatin && span_text(&out.text, span) == "twenty twenty-four"
        }),
        "spans: {:?}",
        out.spans
    );
    assert!(
        out.spans
            .iter()
            .all(|span| span.kind != SpanKind::CodeIdentifier),
        "a spelled number must not be relabelled: {:?}",
        out.spans
    );
}
#[test]
fn leftover_slash_and_equals_skip_native_code() {
    let mut p = TTSPipeline::new();
    p.set_code_block_mode(CodeBlockMode::Full);
    let out = p.process_for_engine(
        "```rust\nlet x = a / b;\n```\nснаружи a/b и c=d",
        &profiles::TERATTS_PROFILE,
    );
    assert!(
        out.text.contains("let x = a / b;"),
        "native code must stay verbatim: {:?}",
        out.text
    );
    assert!(
        out.text.contains("слэш") && out.text.contains("равно"),
        "prose around the block must be spoken: {:?}",
        out.text
    );
}

/// Inline code and identifiers read their digits as numbers: no engine
/// alphabet carries a digit, so a version or a commit hash in backticks used to
/// surface the "unreadable character" card (issue #444).
#[test]
fn pipeline_spells_digits_in_inline_code() {
    let cases = [
        ("`v0.7.0`", "в ноль точка семь точка ноль"),
        ("`f34168f`", "эф три четыре один шесть восемь эф"),
        ("`utf8`", "ю ти эф восемь"),
    ];
    for (input, expected) in cases {
        let mut p = TTSPipeline::new();
        assert_eq!(p.process_text(input), expected, "input {input:?}");
    }
}

#[test]
fn slash_ratios_without_a_simple_fraction_read_both_numbers() {
    let mut p = TTSPipeline::new();
    let cases = [
        (
            "покрытием 23/28 = 82 %",
            "покрытием двадцать три слэш двадцать восемь равно восемьдесят два процента",
        ),
        ("18/18", "восемнадцать слэш восемнадцать"),
        (
            "13/22/24",
            "тринадцать слэш двадцать два слэш двадцать четыре",
        ),
        ("23/28 %", "двадцать три слэш двадцать восемь процентов"),
        ("23/28 км", "двадцать три слэш двадцать восемь километров"),
        ("23/28 ₽", "двадцать три слэш двадцать восемь рублей"),
        ("23/28 тыс.", "двадцать три слэш двадцать восемь тысяч"),
        ("1/0000123", "один слэш ноль ноль ноль ноль один два три"),
        (
            "2023/2024 г.",
            "две тысячи двадцать три слэш две тысячи двадцать четвёртого года",
        ),
        (
            "1/0000123 %",
            "один слэш ноль ноль ноль ноль один два три процентов",
        ),
        (
            "23/0000123 км",
            "двадцать три слэш ноль ноль ноль ноль один два три километров",
        ),
        (
            "23/0000123 ₽",
            "двадцать три слэш ноль ноль ноль ноль один два три рублей",
        ),
        (
            "23/0000123 тыс.",
            "двадцать три слэш ноль ноль ноль ноль один два три тысяч",
        ),
        (
            "2023/0002024 г.",
            "две тысячи двадцать три слэш ноль ноль ноль два ноль два четыре года",
        ),
        (
            "60,1/65,6 кг",
            "шестьдесят целых одна десятая слэш шестьдесят пять целых шесть десятых килограмма",
        ),
        (
            "1/65,6 %",
            "один слэш шестьдесят пять целых шесть десятых процента",
        ),
        (
            "60,1/65,6 ₽",
            "шестьдесят целых одна десятая слэш шестьдесят пять целых шесть десятых рубля",
        ),
        (
            "60,1/65,6 тыс.",
            "шестьдесят целых одна десятая слэш шестьдесят пять целых шесть десятых тысячи",
        ),
        (
            "60.1/65.6 кг",
            "шестьдесят точка один слэш шестьдесят пять точка шесть килограммов",
        ),
        (
            "60.1/65.6 %",
            "шестьдесят точка один слэш шестьдесят пять точка шесть процентов",
        ),
        (
            "60.1/65.6 ₽",
            "шестьдесят точка один слэш шестьдесят пять точка шесть рублей",
        ),
        (
            "60.1/65.6 тыс.",
            "шестьдесят точка один слэш шестьдесят пять целых шесть десятых тысячи",
        ),
        (
            "1/0000123,5",
            "один слэш ноль ноль ноль ноль один два три точка пять",
        ),
        (
            "1/0000123,5 %",
            "один слэш ноль ноль ноль ноль один два три точка пять процентов",
        ),
        ("AB/2x", "эй би слэш два икс"),
        ("HTTP/2", "эйч ти ти пи слэш два"),
        ("HTTP/1.1", "эйч ти ти пи слэш один точка один"),
        ("05/11", "пять слэш одиннадцать"),
        (
            "60.1/65.6 тыс. ₽",
            "шестьдесят точка один слэш шестьдесят пять целых шесть десятых тысячи рублей",
        ),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
        assert!(
            !out.text.chars().any(|c| c.is_ascii_digit()),
            "a digit reached the narrated text: {:?}",
            out.text
        );
    }

    let out = p.process_for_engine("1/1000000000000 %", &profiles::SILERO_PROFILE);
    assert!(
        out.text.starts_with("один слэш один ноль"),
        "unexpected ratio reading: {:?}",
        out.text
    );
    assert!(
        out.text.ends_with(" процентов"),
        "trailing percent dropped: {:?}",
        out.text
    );
    assert!(!out.text.contains(|c: char| c.is_ascii_alphanumeric()));
    let out = p.process_for_engine("1/1000000000000.5 %", &profiles::SILERO_PROFILE);
    assert!(
        out.text.starts_with("один слэш один ноль"),
        "unexpected decimal ratio reading: {:?}",
        out.text
    );
    assert!(
        out.text.ends_with(" точка пять процентов"),
        "trailing percent dropped from a decimal ratio: {:?}",
        out.text
    );
    assert!(!out.text.contains(|c: char| c.is_ascii_alphanumeric()));
}

#[test]
fn a_slash_after_a_cyrillic_word_is_not_a_rooted_path() {
    let mut p = TTSPipeline::new();
    let cases = [
        ("ветки/worktree удалены", "ветки слэш ворктри удалены"),
        (
            "CI/релиз/доки/OpenSpec. Все три",
            "си ай слэш релиз слэш доки слэш оупен спек. Все три",
        ),
        ("Файл /OpenSpec. Конец", "Файл слэш опенспек. Конец"),
    ];
    for (input, expected) in cases {
        let out = p.process_for_engine(input, &profiles::SILERO_PROFILE);
        assert_eq!(out.text, expected, "input: {input:?}");
    }
}

/// A Unicode list bullet is the same Markdown construct as `*` and `+`: the
/// marker is structure, the item text is what gets read.
#[test]
fn unicode_list_markers_are_structure() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine(
        "• доступность\n‣ поведение\n◦ внешний вид\n▪ тесты\n▫ документация\n⁃ сводка",
        &profiles::GIGAEDGE_PROFILE,
    );
    assert_eq!(
        out.text,
        "доступность\nповедение\nвнешний вид\nтесты\nдокументация\nсводка"
    );
}

/// A glyph no phase reads and no engine alphabet carries is a word boundary,
/// not a character for the engine: the engine contract must never see one.
#[test]
fn unreadable_symbols_become_separators() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine("готово ✔ и провал ✘", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "готово и провал");
    let out = pipeline.process_for_engine("множество ● пустое", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "множество пустое");
    let out = pipeline.process_for_engine("множество●пустое", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(
        out.text, "множество пустое",
        "a glued glyph still separates its neighbours"
    );
    assert_only_engine_alphabet(&out.text, "stray-symbols");

    // A Native code block sits behind a private-use placeholder until the
    // mapping is built: the pass must not erase the block's own glyphs.
    let mut pipeline = TTSPipeline::new();
    pipeline.set_code_block_mode(CodeBlockMode::Full);
    let out = pipeline.process_for_engine(
        "Пример:\n\n```rust\n✔ let x = 42;\n```",
        &profiles::TERATTS_PROFILE,
    );
    assert_eq!(out.text, "Пример:\n\n✔ let x = 42;");
}

/// A letterlike letter and a super/subscript are the same character in a
/// compatibility form: each reads as its name instead of reaching the engine,
/// while a fraction that follows a digit keeps the numeric reading.
#[test]
fn compatibility_glyphs_are_read() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine("ℝ², 10⁻³, 3½, ½.", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(
        out.text,
        "эр два, десять минус три, три с половиной, одна вторая."
    );

    // The Greek and symbol phases pad their readings with spaces, so the words
    // are compared, not the exact spacing the later phases leave behind.
    let out = pipeline.process_for_engine("A ∖ B и φ₁", &profiles::GIGAEDGE_PROFILE);
    let words: Vec<&str> = out.text.split_whitespace().collect();
    assert_eq!(words.join(" "), "эй минус би и фи один");
    assert_only_engine_alphabet(&out.text, "letterlike-math");

    // A fraction glued to a digit that continues an identifier is not the
    // numeric phase's (`a3½` is a token it declines): the glyph is still spoken
    // instead of reaching the engine.
    let out = pipeline.process_for_engine("a3½", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "эй три одна вторая");
}

/// Every compatibility form the table knows is read: the pipeline turns it into
/// Russian words, so neither the glyph nor a silent drop is the outcome.
#[test]
fn every_compatibility_form_is_read() {
    for (glyph, _) in compat::GLYPHS {
        let mut pipeline = TTSPipeline::new();
        let out = pipeline.process_for_engine(&glyph.to_string(), &profiles::GIGAEDGE_PROFILE);
        assert!(
            !out.text.is_empty()
                && out.text.chars().all(|character| character.is_whitespace()
                    || ('\u{0430}'..='\u{044f}').contains(&character)
                    || character == 'ё'
                    || character == ' '),
            "{glyph:?} left {:?}",
            out.text
        );
    }
}

/// A decimal number does not take the half glyph: the numeric phase stops after
/// the fraction, so the glyph is spoken by the compatibility reading instead of
/// reaching the engine.
#[test]
fn a_half_after_a_decimal_is_read() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine("12,5½", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "двенадцать с половиной одна вторая");
    assert_only_engine_alphabet(&out.text, "decimal-half");
}

/// The GigaEdge voice alphabet (`voice.json` in the bundle) is the strictest
/// one the app ships: lower-case Cyrillic and a handful of separators, with no
/// digit, no Latin and no bracket. The acoustic contract also drops `^` (it
/// reserves the caret for its own pauses), so the keep-set checked here leaves
/// it out as well: a character outside it is exactly what turns into the
/// "Символ вне алфавита движка" card, so a Markdown construct may not leave one
/// behind.
const GIGAEDGE_ALPHABET: &str = "_ ~*.,;:?!-()\"абвгдеёжзийклмнопрстуфхцчшщъыьэюя";

fn assert_only_engine_alphabet(text: &str, case: &str) {
    for character in text.chars() {
        if character.is_whitespace() {
            continue;
        }
        let folded = character.to_lowercase().next().unwrap_or(character);
        assert!(
            GIGAEDGE_ALPHABET.contains(folded),
            "case {case}: {character:?} survives in {text:?}"
        );
    }
}

#[test]
fn pipeline_reads_every_markdown_construct() {
    let cases: [(&str, &str); 27] = [
        ("atx", "## Установка\n\n### Ещё заголовок"),
        (
            "setext",
            "Заголовок\n=========\n\nПодзаголовок\n-----------",
        ),
        ("emphasis", "**жирный** *курсив* ***оба*** ~~зачёркнутый~~"),
        (
            "inline-code",
            "Вызови `get_user`, версия `v0.7.0`, хеш `f34168f`",
        ),
        (
            "inline-code-apostrophe",
            "Заголовок `Sheet::title` принимает `'static` и `impl IntoElement + 'static`",
        ),
        ("fenced", "```python\ndef hello():\n    print('hi')\n```"),
        ("fenced-tilde", "~~~rust\nfn main() {}\n~~~"),
        ("indented", "    код в четыре пробела\n    ещё строка"),
        (
            "links",
            "См. [документацию](https://example.com/docs) и <https://example.com>",
        ),
        ("image", "![схема](https://example.com/a.png) подпись"),
        ("ref-link", "Текст [ссылка][1]\n\n[1]: https://example.com"),
        ("blockquote", "> Цитата с **выделением**\n> вторая строка"),
        ("nested-quote", "> > Вложенная цитата"),
        ("bullets", "* пункт\n+ второй\n- третий"),
        ("ordered", "1. Первый\n2. Второй\n10. Десятый"),
        ("task-list", "- [ ] задача\n- [x] сделано"),
        (
            "table",
            "| Движок | Статус |\n|---|---|\n| GigaEdge | готов |",
        ),
        ("hr", "Текст\n\n---\n\n***\n\n___"),
        ("html", "<div>текст</div>\n\n<!-- комментарий -->"),
        ("escape", r"Звёздочка \* не курсив"),
        ("footnote", "Текст[^1]\n\n[^1]: сноска"),
        ("hash-ref", "Смотри #360 и #441, C# и цвет #fff"),
        ("template", "Шаблон {{ name }} и {% if %}"),
        (
            "url-frag",
            "https://example.com/page#section и mail@example.com",
        ),
        ("math", "Формула $x^2 + y^2$ и блок $$a=b$$"),
        (
            "latex-math",
            r"Формула \(n = z^2 \cdot p(1-p) / E^2\) и \(z \approx 1.96\)",
        ),
        ("latex-display", r"Блок \[x^2 + y^2\]"),
    ];
    for (case, input) in cases {
        let mut pipeline = TTSPipeline::new();
        let out = pipeline.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
        assert_only_engine_alphabet(&out.text, case);
    }
}

/// GigaEdge folds `'` to `"` before the inline-code pass. The committed
/// replacement inside `` `'static` `` used to make `TrackedText::sub` skip the
/// whole span and leave its backticks in the engine input.
#[test]
fn inline_code_with_a_folded_apostrophe_is_still_read_as_code() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine(
        "`'static` и `impl IntoElement + 'static`",
        &profiles::GIGAEDGE_PROFILE,
    );
    assert_eq!(out.text, "статик и импл инто элемент статик");
    assert_only_engine_alphabet(&out.text, "inline-code-apostrophe");
    let mixed = pipeline.process_for_engine("'цитата' и `'static`", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(mixed.text, "\"цитата\" и статик");
}

#[test]
fn pipeline_reads_the_remaining_markdown_constructs() {
    let cases: [(&str, &str, &str); 14] = [
        (
            "setext",
            "Заголовок\n=========\n\nПодзаголовок\n-----------",
            "Заголовок\n\nПодзаголовок",
        ),
        (
            "fenced-tilde",
            "~~~rust\nfn main() {}\n~~~",
            "далее следует пример кода на раст",
        ),
        ("strike", "~~зачёркнутый~~ текст", "зачёркнутый текст"),
        (
            "ref-link",
            "Текст [ссылка][1]\n\n[1]: https://example.com",
            "Текст ссылка",
        ),
        (
            "image",
            "![схема](https://example.com/a.png)",
            "Картинка с описанием: схема",
        ),
        (
            "task-list",
            "- [ ] задача\n- [x] сделано",
            "задача\nсделано",
        ),
        ("footnote", "Текст[^1]\n\n[^1]: сноска", "Текст\n\nсноска"),
        ("escape", r"Звёздочка \* не курсив", "Звёздочка не курсив"),
        (
            "hash-ref",
            "Смотри #360 и #441",
            "Смотри номер триста шестьдесят и номер четыреста сорок один",
        ),
        (
            "autolink",
            "См. <https://example.com>",
            "См. эйч ти ти пи эс двоеточие слэш слэш экзампл точка ком",
        ),
        (
            "math",
            "Формула $x^2 + y^2$",
            "Формула икс в степени два плюс вай в степени два",
        ),
        (
            "latex-math",
            r"Формула \(a \cdot b \approx c\)",
            "Формула эй умножить би приблизительно равно си",
        ),
        (
            "latex-display",
            r"Формула \[x^2 + 1\]",
            "Формула икс в степени два плюс один",
        ),
        ("template", "Шаблон {{ name }}", "Шаблон нейм"),
    ];
    for (case, input, expected) in cases {
        let mut pipeline = TTSPipeline::new();
        let out = pipeline.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
        assert_eq!(out.text, expected, "case {case}");
    }
}

/// A LaTeX formula in prose used to lose its delimiters in the Markdown escape
/// pass, read `\cdot`/`\approx` as English words and leave the caret to
/// GigaEdge, whose acoustic contract reserves `^` for its own pauses.
#[test]
fn latex_math_reads_commands_and_power_readings_without_a_caret() {
    let mut pipeline = TTSPipeline::new();
    let formula = pipeline.process_for_engine(
        r"Формула \(n = z^2 \cdot p(1-p) / E^2\)",
        &profiles::GIGAEDGE_PROFILE,
    );
    assert_eq!(
        formula.text,
        "Формула эн равно зет в степени два умножить пи(один-пи) слэш и в степени два"
    );
    assert_only_engine_alphabet(&formula.text, "latex-report-formula");

    let short =
        pipeline.process_for_engine(r"При \(n=30\) и \(p=0.9\)", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(
        short.text,
        "При эн равно тридцать и пи равно ноль точка девять"
    );

    let dollar =
        pipeline.process_for_engine(r"Формула $a = b \cdot c$", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(dollar.text, "Формула эй равно би умножить си");

    let display =
        pipeline.process_for_engine(r"Блок $$z \approx 1.96$$", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(
        display.text,
        "Блок зет приблизительно равно один точка девяносто шесть"
    );

    let product = pipeline.process_for_engine(r"\(2 \cdot 3\)", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(product.text, "два умножить три");

    let glued_dollar = pipeline.process_for_engine(r"Слово$я = b$", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(glued_dollar.text, "Словоя равно би");

    let glued_latex = pipeline.process_for_engine(r"Слово\(я = b\)", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(glued_latex.text, "Слово я равно би");

    let glued_display = pipeline.process_for_engine(r"Слово$$я$$", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(glued_display.text, "Слово я");

    let unmatched = pipeline.process_for_engine(r"Скобка \( и текст", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(unmatched.text, "Скобка ( и текст");

    let unmatched_close =
        pipeline.process_for_engine(r"Скобка \) и текст", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(unmatched_close.text, "Скобка ) и текст");

    let unmatched_display =
        pipeline.process_for_engine(r"Скобка \[ и текст", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(unmatched_display.text, "Скобка и текст");

    let escaped = pipeline.process_for_engine(r"\\(a+b\\)", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(escaped.text, "(эй плюс би )");
    let inline_code = pipeline.process_for_engine("Символ `^` в коде", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(inline_code.text, "Символ каретка в коде");
}

/// Every command in the LaTeX math table speaks the canonical symbol reading
/// from the shared symbol tables, and the placeholder never reaches the text.
#[test]
fn every_supported_latex_math_command_reads_its_symbol() {
    let cases = [
        ("cdot", "умножить"),
        ("times", "умножить"),
        ("approx", "приблизительно равно"),
        ("neq", "не равно"),
        ("ne", "не равно"),
        ("le", "меньше или равно"),
        ("leq", "меньше или равно"),
        ("ge", "больше или равно"),
        ("geq", "больше или равно"),
        ("pm", "плюс минус"),
        ("div", "разделить"),
        ("sqrt", "корень"),
        ("infty", "бесконечность"),
        ("sum", "сумма"),
        ("prod", "произведение"),
        ("to", "стрелка"),
        ("rightarrow", "стрелка"),
        ("leftarrow", "стрелка влево"),
        ("leftrightarrow", "двунаправленная стрелка"),
        ("Rightarrow", "следует"),
        ("Leftarrow", "следует из"),
        ("Leftrightarrow", "эквивалентно"),
    ];
    let mut pipeline = TTSPipeline::new();
    for (command, expected) in cases {
        let input = format!(r"\(x \{command} y\)");
        let out = pipeline.process_for_engine(&input, &profiles::GIGAEDGE_PROFILE);
        assert_eq!(out.text, format!("икс {expected} вай"), "command {command}");
        assert_only_engine_alphabet(&out.text, command);
    }
}

/// The caret is a prose power on every profile, not a symbol an engine has to
/// tolerate (the shared code table keeps its «каретка» reading for inline code).
#[test]
fn caret_reads_as_a_power_on_every_profile() {
    for profile in [
        &profiles::GIGAEDGE_PROFILE,
        &profiles::TERATTS_PROFILE,
        &profiles::SILERO_PROFILE,
        &profiles::SILERO_NATIVE_PROFILE,
        &profiles::PIPER_PROFILE,
    ] {
        let mut pipeline = TTSPipeline::new();
        let out = pipeline.process_for_engine("Формула x^2 + y^2", profile);
        assert_eq!(out.text.matches("в степени").count(), 2, "{}", out.text);
        assert!(!out.text.contains('^'), "{}", out.text);
    }
}

/// A native-read code block is restored after the narrating phases, so its
/// caret is never routed through the prose power reading.
#[test]
fn caret_inside_a_native_code_block_is_restored_verbatim() {
    let mut pipeline = TTSPipeline::new();
    pipeline.set_code_block_mode(CodeBlockMode::Full);
    let out = pipeline.process_for_engine("```\nx^2\n```", &profiles::PIPER_PROFILE);
    assert_eq!(out.text, "x^2");
}

/// Regression for the Habr export: a run of two spaces in the alt and the
/// title is collapsed by the whitespace phase, and the Markdown stripper used
/// to skip the whole address range because it overlapped that replacement.
#[test]
fn doubled_spaces_in_a_markdown_image_do_not_leak_the_address() {
    let input = "![Примерно так силы Света общаются с посланниками Тьмы и побеждают  ](https://habrastorage.org/r/w1560/getpro/habr/upload_files/510/b97/88c/510b9788c9fbda4ab85dd6df14e020bc.jpg \"Примерно так силы Света общаются с посланниками Тьмы и побеждают  \")";
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
    assert!(
        !out.text.contains("хабр") && !out.text.contains("джейпег"),
        "image address leaked into the narration: {}",
        out.text
    );
}

#[test]
fn doubled_spaces_in_a_markdown_link_do_not_leak_the_address() {
    let input = "[документация](https://example.com/docs \"документация  \")";
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
    assert!(
        !out.text.contains("экзампл"),
        "link address leaked into the narration: {}",
        out.text
    );
}

#[test]
fn image_modes_shape_the_narration() {
    let input = "![Схема зала](https://example.com/a.png \"Схема зала\")";

    let mut pipeline = TTSPipeline::new();
    pipeline.set_image_mode(ImageMode::Describe);
    assert_eq!(
        pipeline.process_text(input),
        "Картинка с описанием: Схема зала"
    );

    let mut pipeline = TTSPipeline::new();
    pipeline.set_image_mode(ImageMode::Skip);
    assert!(pipeline.process_text(input).trim().is_empty());

    let mut pipeline = TTSPipeline::new();
    pipeline.set_image_mode(ImageMode::DescribeLink);
    let out = pipeline.process_text(input);
    assert!(
        out.starts_with("Картинка с описанием: Схема зала. Ссылка: "),
        "unexpected describe_link output: {out}"
    );
    assert!(!out.contains("https://"), "raw URL survived: {out}");
}

#[test]
fn an_image_without_alt_reads_the_placeholder() {
    let mut pipeline = TTSPipeline::new();
    assert_eq!(
        pipeline.process_text("![](https://example.com/a.png)"),
        "Картинка без описания"
    );
    pipeline.set_image_mode(ImageMode::DescribeLink);
    let out = pipeline.process_text("![](https://example.com/a.png)");
    assert!(
        out.starts_with("Картинка без описания. Ссылка: "),
        "unexpected describe_link output: {out}"
    );
}

#[test]
fn a_glued_image_keeps_the_word_boundary() {
    let mut pipeline = TTSPipeline::new();
    assert_eq!(
        pipeline.process_text("текст![схема](https://example.com/a.png)"),
        "текст Картинка с описанием: схема"
    );
}

#[test]
fn doubled_spaces_in_an_image_title_are_trimmed() {
    let input = "![Описание  ](https://example.com/a.png \"Описание  \")";
    let mut pipeline = TTSPipeline::new();
    assert_eq!(
        pipeline.process_text(input),
        "Картинка с описанием: Описание"
    );
}

#[test]
fn an_angle_bracket_destination_is_unwrapped() {
    let mut pipeline = TTSPipeline::new();
    pipeline.set_image_mode(ImageMode::DescribeLink);
    let out = pipeline.process_text("![схема](<https://example.com/a.png>)");
    assert!(
        out.starts_with("Картинка с описанием: схема. Ссылка: "),
        "unexpected describe_link output: {out}"
    );
    assert!(
        !out.contains('<') && !out.contains('>'),
        "angle brackets survived: {out}"
    );
    assert!(!out.contains("https://"), "raw URL survived: {out}");
}

#[test]
fn an_image_with_an_empty_destination_still_reads() {
    let mut pipeline = TTSPipeline::new();
    assert_eq!(pipeline.process_text("![]()"), "Картинка без описания");
    assert_eq!(pipeline.process_text("![]( )"), "Картинка без описания");
}

#[test]
fn pipeline_whitespace_only_input() {
    let mut p = TTSPipeline::new();
    assert_eq!(p.process_text("   "), "");
}

/// Collapse the whitespace runs the entity decoder leaves as word boundaries:
/// an engine ignores extra spacing, so the reading is what these tests pin.
fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn pipeline_reads_html_entities_and_windows_paths() {
    let cases: [(&str, &str, &str); 8] = [
        (
            "entities",
            "A &amp; B, &#171;цитата&#187; и дефис&#8212;тут",
            "эй амперсанд би, \"цитата\" и дефис-тут",
        ),
        (
            "entities-tag",
            "&lt;div&gt;текст&lt;/div&gt;",
            "меньше див больше текст меньше слэш див больше",
        ),
        ("nbsp", "до&nbsp;и&nbsp;после", "до и после"),
        ("unknown", "&foo; текст", "текст"),
        (
            "windows-path",
            r"путь C:\tmp\app.yml",
            "путь си двоеточие бэкслэш темп бэкслэш апп точка имл",
        ),
        ("stray-backslash", r"слэш \q и конец", "слэш кью и конец"),
        (
            "inline-code-amp",
            "символ `&` в коде",
            "символ амперсанд в коде",
        ),
        (
            "inline-code-pipe",
            "запусти `ls | grep`",
            "запусти лс пайп греп",
        ),
    ];
    for (case, input, expected) in cases {
        let mut pipeline = TTSPipeline::new();
        let out = pipeline.process_for_engine(input, &profiles::GIGAEDGE_PROFILE);
        assert_only_engine_alphabet(&out.text, case);
        assert_eq!(squeezed(&out.text), expected, "case {case}");
    }
}

#[test]
fn pipeline_reads_an_entity_like_the_character_it_encodes() {
    let mut pipeline = TTSPipeline::new();
    assert_eq!(
        pipeline.process_text("A &amp; B"),
        pipeline.process_text("A & B"),
        "an encoded ampersand reads like a literal one"
    );
    assert_eq!(pipeline.process_text("дефис&#8212;тут"), "дефис-тут");
    assert_eq!(pipeline.process_text("цифра &#49;"), "цифра один");
}

/// A bar that survived the table and math passes is a separator, not a
/// syllable: no engine alphabet carries it, so it becomes a word boundary.
#[test]
fn bars_are_read_as_word_boundaries() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine("график |х|", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "график х");
    let out = pipeline.process_for_engine("ти, |ти|)", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "ти, ти )");
}

/// A number directly before a Greek letter is a formula, not the head of an
/// identifier: the digit is spoken instead of reaching the engine.
#[test]
fn a_number_before_a_greek_letter_is_read() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine("0, 2π)", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "ноль, два пи )");
    assert_only_engine_alphabet(&out.text, "two-pi");
}

/// A number glued to a Cyrillic letter is a table label (`1а`), not a Latin
/// identifier: the numeric layer leaves digit+letter tokens to the mixed-token
/// phase, which only knew Latin, so the digit reached the engine unchanged.
#[test]
fn a_number_before_a_cyrillic_letter_is_read() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine(
        "**Таблица 1а. Доколониальные города и Эфиопия**",
        &profiles::GIGAEDGE_PROFILE,
    );
    assert_eq!(out.text, "Таблица один а. Доколониальные города и Эфиопия");
    assert_only_engine_alphabet(&out.text, "cyrillic-number-suffix");

    for (source, expected) in [
        ("из таблиц 1 и 1а", "из таблиц один и один а"),
        ("1а, 2б и 10в", "один а, два б и десять в"),
        ("2ГИС ведет", "два ГИС ведет"),
        ("а1", "а один"),
    ] {
        let out = pipeline.process_for_engine(source, &profiles::GIGAEDGE_PROFILE);
        assert_eq!(out.text, expected, "source {source:?}");
        assert_only_engine_alphabet(&out.text, source);
    }
    let narrated = pipeline.process_for_engine("1а и 2ГИС", &profiles::TERATTS_PROFILE);
    assert_eq!(narrated.text, "один а и два ГИС");
    assert!(narrated.spans.is_empty(), "spans: {:?}", narrated.spans);

    let native = pipeline.process_for_engine("1а и 2ГИС", native_profile());
    assert_eq!(native.text, "1а и 2ГИС");
    assert_eq!(native.spans.len(), 2);
    assert!(
        native
            .spans
            .iter()
            .all(|span| span.kind == SpanKind::CodeIdentifier)
    );
}

/// Latin prose with diacritics still belongs to the word: a regex that stops
/// at ASCII splits `Société`, and no phase reads the leftover accented fragment.
#[test]
fn accented_latin_words_are_narrated() {
    let mut pipeline = TTSPipeline::new();
    for (source, expected) in [
        ("Société des eaux du Caire", "сосит дес иукс ду кэйр"),
        (
            "Société des tramways algériens",
            "сосит дес трамвэйс алджеринс",
        ),
        ("Lourenço Marques", "лауренко марквес"),
        ("Socie\u{301}te\u{301}", "сосит"),
        ("İstanbul", "истанбул"),
    ] {
        let out = pipeline.process_for_engine(source, &profiles::GIGAEDGE_PROFILE);
        assert_eq!(out.text, expected, "source {source:?}");
        assert_only_engine_alphabet(&out.text, source);
    }

    let native = pipeline.process_for_engine("Société", &profiles::TERATTS_PROFILE);
    assert_eq!(native.text, "Société");
    assert_eq!(native.spans.len(), 1);
    assert_eq!(native.spans[0].kind, SpanKind::ProseLatin);

    let native_decomposed =
        pipeline.process_for_engine("Socie\u{301}te\u{301}", &profiles::TERATTS_PROFILE);
    assert_eq!(native_decomposed.text, "Socie\u{301}te\u{301}");
    assert_eq!(native_decomposed.spans.len(), 1);
    assert_eq!(native_decomposed.spans[0].kind, SpanKind::ProseLatin);
}

/// Accented Latin letter-digit tokens are not claimed by the ASCII mixed scan,
/// and a capitalized word before digits has no camelCase identifier owner.
#[test]
fn accented_latin_tokens_with_digits_are_read() {
    let mut pipeline = TTSPipeline::new();
    for (source, expected) in [
        ("1ère école", "один ир екоул"),
        ("2ème", "два им"),
        ("Société2", "сосит два"),
    ] {
        let out = pipeline.process_for_engine(source, &profiles::GIGAEDGE_PROFILE);
        assert_eq!(out.text, expected, "source {source:?}");
        assert_only_engine_alphabet(&out.text, source);
    }

    let teratts = pipeline.process_for_engine("Société2 и 1ère", &profiles::TERATTS_PROFILE);
    assert_eq!(teratts.text, "сосит два и один ир");
    assert!(teratts.spans.is_empty(), "spans: {:?}", teratts.spans);

    let native = pipeline.process_for_engine("Société2 и 1ère", native_profile());
    assert_eq!(native.text, "Société2 и 1ère");
    assert_eq!(
        native
            .spans
            .iter()
            .filter(|span| span.kind == SpanKind::CodeIdentifier)
            .count(),
        2
    );
}

/// TeraTTS expands digits while routing Latin prose and identifiers natively;
/// every digit-bearing token must be read (issue #494, `Taylor C602`).
#[test]
fn teratts_reads_the_reported_letter_digit_token() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine("Taylor C602", &profiles::TERATTS_PROFILE);
    assert_eq!(out.text, "Taylor си шестьсот два");
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(out.spans[0].kind, SpanKind::ProseLatin);
    assert_eq!(span_text(&out.text, &out.spans[0]), "Taylor");

    let cases = [
        ("p95", "пи девяносто пять"),
        ("v2", "ви два"),
        ("x86", "икс восемьдесят шесть"),
        ("sha256", "ша двести пятьдесят шесть"),
        ("H264", "эйч двести шестьдесят четыре"),
        ("3d", "три ди"),
        ("Qwen4", "квен четыре"),
        ("getUserData2", "гет юзер дата два"),
        ("GPT4o", "джи пи ти четыре о"),
        ("Wav2Vec2", "вав два век два"),
        ("1а", "один а"),
        ("2ГИС", "два ГИС"),
        ("Société2", "сосит два"),
        ("1ère", "один ир"),
        ("b7cd7a19", "би семь си ди семь эй один девять"),
        ("UTF-8", "ю ти эф восемь"),
        ("GLM-5", "джи эл эм пять"),
        ("my_app2", "май апп два"),
        ("get_user_data2", "гет юзер дата два"),
        ("Qwen2.5", "квен два точка пять"),
    ];
    for (source, expected) in cases {
        let out = pipeline.process_for_engine(source, &profiles::TERATTS_PROFILE);
        assert_eq!(out.text, expected, "source {source:?}");
        assert!(
            !out.text.chars().any(|c| c.is_ascii_digit()),
            "a digit reached TeraTTS for {source:?}: {:?}",
            out.text
        );
        assert!(
            out.spans.is_empty(),
            "spans for {source:?}: {:?}",
            out.spans
        );
    }

    let pure = pipeline.process_for_engine("Kubernetes и getUserData", &profiles::TERATTS_PROFILE);
    assert_eq!(pure.text, "Kubernetes и getUserData");
    let kinds: Vec<_> = pure.spans.iter().map(|span| span.kind).collect();
    assert_eq!(kinds, vec![SpanKind::ProseLatin, SpanKind::CodeIdentifier]);
}

#[test]
fn teratts_narrated_setting_reads_digit_tokens_and_keeps_digit_free_identifiers() {
    let mut pipeline = TTSPipeline::new();
    pipeline.set_english_reading(EnglishReading::Narrated);
    let out = pipeline.process_for_engine(
        "Taylor C602 и getUserData и getUserData2",
        &profiles::TERATTS_PROFILE,
    );
    assert_eq!(
        out.text,
        "тэйлор си шестьсот два и getUserData и гет юзер дата два"
    );
    assert_eq!(out.spans.len(), 1, "spans: {:?}", out.spans);
    assert_eq!(out.spans[0].kind, SpanKind::CodeIdentifier);
    assert_eq!(span_text(&out.text, &out.spans[0]), "getUserData");
}

/// A Cyrillic name followed by a hyphenated year is not a Latin identifier; the
/// numeric layer used to leave the year raw because the hyphen follows a letter.
#[test]
fn a_cyrillic_name_with_a_hyphenated_year_is_narrated() {
    let mut pipeline = TTSPipeline::new();
    let out =
        pipeline.process_for_engine("Кимберли-1882, Иджора-1923", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(
        out.text,
        "Кимберли-тысяча восемьсот восемьдесят два, Иджора-тысяча девятьсот двадцать три"
    );
    assert_only_engine_alphabet(&out.text, "cyrillic-hyphen-year");

    let latin = pipeline.process_for_engine("UTF-8 and GLM-5", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(latin.text, "ю ти эф восемь энд джи эл эм пять");

    let native_digits = pipeline.process_for_engine("Кимберли-1882", &profiles::NATIVE_EN_PROFILE);
    assert_eq!(native_digits.text, "Кимберли-1882");
}

/// A bare percent sign in a heading is not attached to a number; when units are
/// expanded it still has to become a word for engines without `%`.
#[test]
fn a_bare_percent_sign_is_spoken_when_units_are_expanded() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine(
        "Владение техникой, % домохозяйств",
        &profiles::GIGAEDGE_PROFILE,
    );
    assert_eq!(out.text, "Владение техникой, процент домохозяйств");
    assert_only_engine_alphabet(&out.text, "bare-percent");

    let native = pipeline.process_for_engine("12.5%", &profiles::NATIVE_EN_PROFILE);
    let native_bare = pipeline.process_for_engine("%", &profiles::NATIVE_EN_PROFILE);
    assert_eq!(native_bare.text, "%");
    assert_eq!(native.text, "12.5%");
}

/// A lone `@` outside an email is punctuation, not an address: it reads
/// «собака» on every profile so no alphabet-gated engine receives the sign.
#[test]
fn a_lone_at_sign_is_spoken() {
    let mut pipeline = TTSPipeline::new();
    let input = "Improved composer statistics by @tianyicui";
    let cases = [
        (
            &profiles::SILERO_PROFILE,
            "импровед композер статистикс би собака тианиикуи",
        ),
        (
            &profiles::SILERO_NATIVE_PROFILE,
            "импровед композер статистикс би собака тианиикуи",
        ),
        (
            &profiles::PIPER_PROFILE,
            "импровед композер статистикс би собака тианиикуи",
        ),
        (
            &profiles::GIGAEDGE_PROFILE,
            "импровед композер статистикс би собака тианиикуи",
        ),
        (
            &profiles::TERATTS_PROFILE,
            "Improved composer statistics by собака tianyicui",
        ),
    ];
    for (profile, expected) in cases {
        let out = pipeline.process_for_engine(input, profile);
        assert_eq!(out.text, expected);
        assert!(!out.text.contains('@'));
    }
}

/// A Latin token whose digit sits inside the letters was claimed by no scan and
/// reached the engine unchanged.
#[test]
fn a_latin_token_with_an_internal_digit_is_read() {
    let mut pipeline = TTSPipeline::new();
    for (source, expected) in [
        ("Wav2Vec2", "вав два век два"),
        ("Wav2vec", "вав два век"),
        ("WAV2VEC", "вав два век"),
    ] {
        let out = pipeline.process_for_engine(source, &profiles::GIGAEDGE_PROFILE);
        assert_eq!(out.text, expected, "source {source:?}");
    }
}

/// A dotted version after a name belongs to the same token: the kebab scan used
/// to claim `GLM-5`, leave `.3` and let the digit reach the engine.
#[test]
fn a_dotted_version_after_a_name_is_read() {
    let mut pipeline = TTSPipeline::new();
    let out = pipeline.process_for_engine("GLM-5.3.", &profiles::GIGAEDGE_PROFILE);
    assert_eq!(out.text, "джи эл эм пять точка три.");
    assert_only_engine_alphabet(&out.text, "named-version");
}
