use once_cell::sync::Lazy;
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;

/// English letter names — the single home for letter-name readings
/// (issue #120). Used by abbreviation spelling, code-identifier spelling,
/// and lone-letter reading, so "x" sounds "икс" in every context.
/// Keys are lowercase.
pub static LETTER_NAMES: [(char, &str); 26] = [
    ('a', "эй"),
    ('b', "би"),
    ('c', "си"),
    ('d', "ди"),
    ('e', "и"),
    ('f', "эф"),
    ('g', "джи"),
    ('h', "эйч"),
    ('i', "ай"),
    ('j', "джей"),
    ('k', "кей"),
    ('l', "эл"),
    ('m', "эм"),
    ('n', "эн"),
    ('o', "о"),
    ('p', "пи"),
    ('q', "кью"),
    ('r', "ар"),
    ('s', "эс"),
    ('t', "ти"),
    ('u', "ю"),
    ('v', "ви"),
    ('w', "дабл ю"),
    ('x', "икс"),
    ('y', "вай"),
    ('z', "зет"),
];

/// Look up an English letter name case-insensitively.
pub fn letter_name(c: char) -> Option<&'static str> {
    let lower = c.to_ascii_lowercase();
    LETTER_NAMES
        .iter()
        .find(|(k, _)| *k == lower)
        .map(|(_, v)| *v)
}

/// IT terms with established Russian pronunciation.
///
/// Keys are lowercase English. Values are Russian phonetic spelling.
/// Words matching simple transliteration output are handled by `transliterate_simple`.
pub static IT_TERMS: Lazy<HashMap<&'static str, &'static str>> = Lazy::new(|| {
    let mut m = HashMap::new();
    // Programming languages (special syntax or differs from transliteration)
    m.insert("c++", "си плюс плюс");
    m.insert("c#", "си шарп");
    m.insert("f#", "эф шарп");
    m.insert("elixir", "эликсир");
    m.insert("clojure", "кложур");
    m.insert("pascal", "паскаль");
    m.insert("php", "пи эйч пи");
    m.insert("sql", "эс кью эл");
    m.insert("html", "эйч ти эм эл");
    m.insert("css", "си эс эс");
    m.insert("xml", "икс эм эл");
    m.insert("json", "джейсон");
    m.insert("yaml", "ямл");
    m.insert("js", "джи эс");
    m.insert("ts", "ти эс");
    // English numerals (where transliteration differs from expected)
    m.insert("zero", "зиро");
    m.insert("seven", "сэвен");
    m.insert("eleven", "илэвен");
    m.insert("twelve", "твелв");
    m.insert("thirteen", "сёртин");
    m.insert("seventeen", "сэвентин");
    // Common code terms
    m.insert("eval", "эвал");
    m.insert("plus", "плас");
    m.insert("succ", "сак");

    m.insert("synthesize", "синтесайз");
    m.insert("addition", "эдишн");
    // Common type/term names
    m.insert("uint", "юинт");
    m.insert("float", "флоат");
    m.insert("double", "дабл");
    m.insert("trait", "трейт");
    m.insert("traits", "трейтс");
    m.insert("await", "эвейт");
    m.insert("private", "прайвит");
    m.insert("template", "темплейт");
    // Git/VCS terms
    m.insert("merge", "мёрдж");
    m.insert("rebase", "рибейз");
    m.insert("stash", "стэш");
    // Development process
    m.insert("review", "ревью");
    m.insert("debug", "дебаг");
    m.insert("bug", "баг");
    m.insert("agile", "эджайл");
    m.insert("scrum", "скрам");
    // Architecture/Code
    m.insert("framework", "фреймворк");
    m.insert("library", "лайбрари");
    m.insert("callback", "коллбэк");
    m.insert("promise", "промис");
    m.insert("handler", "хендлер");
    m.insert("middleware", "мидлвэр");
    m.insert("endpoint", "эндпоинт");
    m.insert("router", "роутер");
    m.insert("service", "сервис");
    // Data
    m.insert("cache", "кэш");
    m.insert("queue", "кью");
    m.insert("null", "налл");
    m.insert("undefined", "андефайнд");
    // Infrastructure
    m.insert("container", "контейнер");
    m.insert("kubernetes", "кубернетис");
    m.insert("cluster", "кластер");
    m.insert("node", "нод");
    m.insert("nginx", "энджинкс");
    m.insert("backup", "бэкап");
    m.insert("client", "клиент");
    // Testing
    m.insert("stub", "стаб");
    // Build
    m.insert("build", "билд");
    m.insert("bundle", "бандл");
    m.insert("compile", "компайл");
    // Programming languages
    m.insert("python", "пайтон");
    m.insert("typescript", "тайпскрипт");
    m.insert("rust", "раст");
    // Frameworks and tools
    m.insert("react", "риакт");
    m.insert("angular", "ангуляр");
    m.insert("vue", "вью");
    m.insert("svelte", "свелт");
    m.insert("django", "джанго");
    m.insert("fastapi", "фаст эй пи ай");
    m.insert("github", "гитхаб");
    m.insert("tauri", "таури");
    m.insert("pnpm", "пнпм");
    m.insert("npm", "нпм");
    m.insert("npx", "нпкс");
    // Additional common terms
    m.insert("daily", "дейли");
    m.insert("standup", "стендап");
    m.insert("tech", "тек");
    m.insert("debt", "дет");
    m.insert("code", "код");
    m.insert("practice", "практис");
    m.insert("case", "кейс");
    // Composition guard: "uses"/"used"/"using" need the silent-e stem.
    m.insert("use", "юз");
    // Deliberate exception to "no redundant entries": the raw transliteration
    // is already correct, but without an entry an uppercase token falls
    // through to letter-by-letter spelling ("TEST" -> "ти и эс ти"). Short and
    // vowel-poor upcased tokens are spelled out by design, so the curated
    // lookup is the only thing that keeps these words readable. Pinned by
    // the all-caps reading tests (#292).
    m.insert("app", "апп");
    m.insert("best", "бест");
    m.insert("branch", "бранч");
    m.insert("class", "класс");
    m.insert("const", "конст");
    m.insert("data", "дата");
    m.insert("doc", "док");
    m.insert("docs", "докс");
    m.insert("flask", "фласк");
    m.insert("hot", "хот");
    m.insert("impl", "импл");
    m.insert("jira", "джира");
    m.insert("mock", "мок");
    m.insert("nat", "нат");
    m.insert("next", "некст");
    m.insert("opt", "опт");
    m.insert("png", "пи эн джи");
    m.insert("pod", "под");
    m.insert("pull", "пулл");
    m.insert("repo", "репо");
    m.insert("smell", "смелл");
    m.insert("spec", "спек");
    m.insert("sync", "синк");
    m.insert("ten", "тен");
    m.insert("test", "тест");
    m.insert("web", "веб");
    m.insert("world", "уорлд");
    // Same guard, for the one pruned semantic word that is vowel-poor enough
    // for the all-caps rule to spell it: "STRING" must not become "эс ти ар
    // ай эн джи". The reading is the transliteration, not a translation.
    m.insert("string", "стринг");

    // Words the retired multi-word phrase table used to fix up: curated here so
    // a phrase reads correctly however its words are separated (#287).
    m.insert("stack", "стэк");
    // "live" is a guard for inflections, but "living" is /ˈlɪvɪŋ/, not the
    // adjective stem; this entry shadows the wrong composition.
    m.insert("living", "ливинг");
    m.insert("dry", "драй");
    m.insert("run", "ран");
    m.insert("edge", "эдж");
    // Common words in paths/URLs
    m.insert("user", "юзер");
    m.insert("users", "юзерс");
    m.insert("support", "саппорт");
    m.insert("files", "файлс");
    m.insert("download", "даунлоад");
    m.insert("upload", "аплоад");
    m.insert("api", "эй пи ай");
    m.insert("ui", "ю ай");
    m.insert("ai", "эй ай");
    m.insert("src", "сорс");
    m.insert("tmp", "темп");
    m.insert("etc", "етс");
    // File extensions
    m.insert("pdf", "пэ дэ эф");
    m.insert("txt", "тэкст");
    m.insert("csv", "си эс ви");
    m.insert("md", "эм ди");
    m.insert("jpg", "джейпег");
    m.insert("svg", "эс ви джи");
    m.insert("mp3", "эм пэ три");
    m.insert("mp4", "эм пэ четыре");
    // Common words
    m.insert("hello", "хеллоу");
    m.insert("tutorial", "тьюториал");
    // Composition and all-caps guards: the exact reading is rule-equivalent,
    // but these stems are needed by inflected forms (`driving`, `types`,
    // `pages`, ...) and keep short all-caps tokens from being spelled out.
    m.insert("byte", "байт");
    m.insert("change", "чейндж");
    m.insert("device", "девайс");
    m.insert("drive", "драйв");
    m.insert("example", "экзампл");
    m.insert("file", "файл");
    m.insert("home", "хоум");
    m.insert("interface", "интерфейс");
    m.insert("line", "лайн");
    m.insert("live", "лайв");
    m.insert("mime", "майм");
    m.insert("module", "модуль");
    m.insert("override", "оверрайд");
    m.insert("page", "пейдж");
    m.insert("package", "пэкэдж");
    m.insert("pipe", "пайп");
    m.insert("release", "релиз");
    m.insert("site", "сайт");
    m.insert("size", "сайз");
    m.insert("slack", "слэк");
    m.insert("stage", "стейдж");
    m.insert("trace", "трейс");
    m.insert("type", "тайп");
    // Common magic-e exceptions the rules cannot distinguish.
    m.insert("come", "кам");
    m.insert("give", "гив");
    m.insert("have", "хэв");
    m.insert("love", "лав");
    m.insert("move", "мув");
    m.insert("prove", "прув");
    m.insert("rule", "рул");
    m.insert("some", "сам");
    // Common words the spelling rules still misread (silent "e" contexts the
    // rules cannot distinguish, irregular digraphs) — issues #139/#306
    m.insert("above", "эбав");
    m.insert("acknowledge", "экнолидж");
    m.insert("advance", "эдванс");
    m.insert("anyone", "эниуан");
    m.insert("anything", "энитинг");
    m.insert("anywhere", "энивер");
    m.insert("apple", "эпл");
    m.insert("done", "дан");
    m.insert("function", "фанкшин");
    m.insert("everyone", "эвриуан");
    m.insert("gone", "гон");
    m.insert("none", "нан");
    m.insert("one", "уан");
    m.insert("method", "мэтод");
    m.insert("people", "пипл");
    m.insert("someone", "самуан");
    m.insert("ascii", "аски");
    m.insert("browser", "браузэр");
    m.insert("false", "фолс");
    m.insert("guide", "гайд");
    m.insert("image", "имидж");
    m.insert("issue", "ишью");
    m.insert("mode", "мод");
    m.insert("source", "сорс");
    // Read as a word by the all-caps heuristic ("виндоус"), but the common
    // reading drops the "ow" digraph — curated here so the word-like rule
    // never reaches it (#290).
    m.insert("windows", "виндовс");
    // Extra IT terms formerly backed only by exception fallback
    m.insert("ajax", "эйджакс");
    m.insert("cd", "си ди");
    m.insert("crud", "крад");
    m.insert("graphql", "граф кью эл");
    m.insert("imap", "ай мап");
    m.insert("ios", "ай оу эс");
    m.insert("iot", "ай о ти");
    m.insert("jpeg", "джейпег");
    m.insert("macos", "мак оу эс");
    m.insert("oauth", "о аус");
    m.insert("true", "тру");
    m
});

/// General English vocabulary with an established Russian reading.
///
/// [`IT_TERMS`] holds technical terms; this table holds everyday words the
/// spelling rules get wrong. Both are consulted before the rule-based
/// transliteration, and the identifier normalizer reads them the same way the
/// prose phase does — a word must not sound different just because it is
/// wrapped in backticks.
///
/// Keys and values are lowercase; keep the list curated rather than complete:
/// a word belongs here only when the rules produce a reading a Russian
/// speaker would not recognize.
pub static ENGLISH_WORDS: Lazy<HashMap<&'static str, &'static str>> = Lazy::new(|| {
    let mut m = HashMap::new();
    // Development-process words
    m.insert("cleanup", "клинап");
    m.insert("untracked", "антрэкед");
    m.insert("view", "вью");
    m.insert("plugin", "плагин");
    m.insert("unavailable", "анэвейлабл");
    m.insert("turn", "тёрн");
    // Layout and project vocabulary.
    m.insert("width", "видс");
    m.insert("changelog", "чейнджлог");
    m.insert("qmetrics", "кью метрикс");
    // Git and shells
    m.insert("head", "хээд");
    m.insert("force", "форс");
    m.insert("forge", "фордж");
    // Everyday homographs of the rules
    m.insert("office", "офис");
    m.insert("session", "сэшон");
    // Places, infrastructure and prose words whose rule reading is wrong.
    // Collected while reviewing the "Africa" article narration (see the
    // project memory); the rules read Cairo as "кэйро" and bucket as "букет".
    m.insert("access", "эксэс");
    m.insert("accra", "аккра");
    m.insert("alexandria", "александрия");
    m.insert("algiers", "алжир");
    m.insert("article", "артикл");
    m.insert("authority", "оторити");
    m.insert("bank", "бэнк");
    m.insert("basemaps", "бейсмапс");
    m.insert("bucket", "бакет");
    m.insert("bulawayo", "булавайо");
    m.insert("cairo", "каир");
    m.insert("casablanca", "касабланка");
    m.insert("chinese", "чайниз");
    m.insert("college", "колледж");
    m.insert("commission", "комишн");
    m.insert("corporation", "корпорейшн");
    m.insert("dam", "дэм");
    m.insert("dams", "дэмз");
    m.insert("djibouti", "джибути");
    m.insert("early", "ёрли");
    m.insert("earth", "ёрс");
    m.insert("economy", "икономи");
    m.insert("electric", "электрик");
    m.insert("electricity", "электрисити");
    m.insert("electrification", "электрификейшн");
    m.insert("elizabeth", "элизабет");
    m.insert("encyclopaedia", "инсайклопедия");
    m.insert("engineering", "энджиниэринг");
    m.insert("escom", "эском");
    m.insert("eskom", "эском");
    m.insert("exchange", "иксчейндж");
    m.insert("falls", "фолз");
    m.insert("gombe", "гомбе");
    m.insert("government", "гавернмент");
    m.insert("graaff", "грааф");
    m.insert("historical", "хисторикл");
    m.insert("johannesburg", "йоханнесбург");
    m.insert("kabete", "кабете");
    m.insert("kainji", "каинджи");
    m.insert("kenya", "кения");
    m.insert("kenyan", "кенийский");
    m.insert("khartoum", "хартум");
    m.insert("kikuyu", "кикую");
    m.insert("learning", "лёрнинг");
    m.insert("lighting", "лайтинг");
    m.insert("loanda", "луанда");
    m.insert("machine", "машин");
    m.insert("mombasa", "момбаса");
    m.insert("multiple", "малтипл");
    m.insert("nairobi", "найроби");
    m.insert("natural", "нэчерал");
    m.insert("niger", "нигер");
    m.insert("nigeria", "нигерия");
    m.insert("nigerian", "нигерийский");
    m.insert("officer", "офисер");
    m.insert("oran", "оран");
    m.insert("population", "попьюлейшн");
    m.insert("populations", "попьюлейшнс");
    m.insert("power", "пауэр");
    m.insert("pretoria", "претория");
    m.insert("science", "сайенс");
    m.insert("scientific", "сайентифик");
    m.insert("segregation", "сегрегейшн");
    m.insert("society", "сосайети");
    m.insert("station", "стэйшн");
    m.insert("supply", "саплай");
    m.insert("sustainable", "састейнэбл");
    m.insert("tanganyika", "танганьика");
    m.insert("tangier", "тангер");
    m.insert("telephone", "телефон");
    m.insert("town", "таун");
    m.insert("transportation", "транспортейшн");
    m.insert("unicef", "юнисеф");
    m.insert("water", "уотер");
    m.insert("works", "уоркс");
    m.insert("years", "йирс");
    m
});

/// The curated reading of an English word: [`IT_TERMS`] first, then
/// [`ENGLISH_WORDS`], then [`FUNCTION_WORDS`].
///
/// Kept here so the prose phase and the identifier normalizer resolve words
/// through one chain instead of two drifting tables.
pub fn curated_reading(lower: &str) -> Option<&'static str> {
    IT_TERMS
        .get(lower)
        .or_else(|| ENGLISH_WORDS.get(lower))
        .or_else(|| FUNCTION_WORDS.get(lower))
        .copied()
}

/// Fold Latin diacritics and common ligatures to their ASCII base letters.
///
/// Latin prose reaches the English-word phase as it was written; French names
/// such as `Société` or `Lourenço` must fold before transliteration so the
/// ASCII spelling rules can read the whole word. The input is composed first
/// so a decomposed accent cluster (typical of macOS pasteboard data) folds the
/// same way as its precomposed form. Combining marks attached to a foldable
/// base are dropped; non-Latin characters and their marks are left untouched,
/// so a Cyrillic `й` is not reduced to `и`.
pub(crate) fn fold_latin_diacritics(text: &str) -> String {
    let composed: String = text.nfc().collect();
    let mut folded = String::with_capacity(composed.len());
    let mut chars = composed.chars().peekable();
    while let Some(character) = chars.next() {
        let mut attached_marks = String::new();
        while let Some(&next) = chars.peek() {
            if is_combining_mark(next) {
                attached_marks.push(next);
                chars.next();
            } else {
                break;
            }
        }
        if fold_latin_character(character, &mut folded) {
            continue;
        }
        folded.push(character);
        folded.push_str(&attached_marks);
    }
    folded
}

fn is_combining_mark(character: char) -> bool {
    unicode_normalization::char::canonical_combining_class(character) != 0
}

/// Fold one character; returns whether it was a foldable Latin base. A
/// compatibility decomposition (`ǆ` → `dž`, `ﬁ` → `fi`) is folded recursively
/// only when it starts with an ASCII letter, so Cyrillic/Greek compatibility
/// forms are not rewritten.
fn fold_latin_character(character: char, folded: &mut String) -> bool {
    let ligature = match character {
        'ß' => Some("ss"),
        'æ' | 'Æ' => Some("ae"),
        'œ' | 'Œ' => Some("oe"),
        'ø' | 'Ø' => Some("o"),
        'ł' | 'Ł' => Some("l"),
        'đ' | 'Đ' | 'ð' | 'Ð' => Some("d"),
        'þ' | 'Þ' => Some("th"),
        'ħ' | 'Ħ' => Some("h"),
        'ı' => Some("i"),
        'ŋ' | 'Ŋ' => Some("n"),
        'ŧ' | 'Ŧ' => Some("t"),
        'ſ' => Some("s"),
        _ => None,
    };
    if let Some(replacement) = ligature {
        folded.push_str(replacement);
        return true;
    }
    if character.is_ascii() {
        folded.push(character);
        return true;
    }
    let decomposition: String = character.nfkd().collect();
    if !decomposition
        .chars()
        .next()
        .is_some_and(|part| part.is_ascii_alphabetic())
    {
        return false;
    }
    for part in decomposition.chars() {
        if is_combining_mark(part) {
            continue;
        }
        if !fold_latin_character(part, folded) {
            folded.push(part);
        }
    }
    true
}

/// Common function words whose reading the spelling rules get wrong.
///
/// Kept apart from [`IT_TERMS`]: those are technical terms, while these are the
/// words every English sentence carries, and the rules read "the" as "те" and
/// "and" as "анд".
pub static FUNCTION_WORDS: Lazy<HashMap<&'static str, &'static str>> =
    Lazy::new(|| [("the", "зэ"), ("and", "энд")].into_iter().collect());

/// Recognized English inflection suffixes for bounded morphology on known IT
/// stems. A suffix that merely ends in a shorter one is listed first (`ments`
/// and `ers` before `s`, `ies` before `es`) so the full suffix wins and the
/// stem is not truncated.
const INFLECTION_SUFFIXES: [&str; 12] = [
    "ation", "able", "ally", "ment", "ments", "ing", "ers", "er", "ies", "es", "ed", "s",
];

fn is_vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

fn is_back_vowel(c: char) -> bool {
    matches!(c, 'a' | 'o' | 'u')
}

fn short_vowel(c: char) -> &'static str {
    match c {
        'a' => "а",
        'e' => "е",
        'i' => "и",
        'o' => "о",
        'u' => "у",
        'y' => "и",
        _ => "",
    }
}

fn long_vowel(c: char) -> &'static str {
    match c {
        'a' => "ей",
        'e' => "и",
        'i' => "ай",
        'o' => "оу",
        'u' => "ю",
        'y' => "ай",
        _ => "",
    }
}

/// Transliterate one lowercase ASCII alphabetic run with English spelling
/// rules. The rules are intentionally approximate: English orthography is not
/// regular, so `IT_TERMS` keeps the irregular readings the rules cannot
/// express.
fn transliterate_word(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let n = chars.len();
    if n == 0 {
        return String::new();
    }
    // `-able`/`-ible` after a long stem are unstressed suffixes; standalone
    // "able" keeps the magic-e reading.
    if n > 6 && word.ends_with("able") {
        return format!("{}абле", transliterate_word(&word[..n - 4]));
    }
    if n > 6 && word.ends_with("ible") {
        return format!("{}ибле", transliterate_word(&word[..n - 4]));
    }
    // `-ate` must be recognized before the `ea` digraph inside it.
    if n > 4 && word.ends_with("ate") {
        return format!("{}эйт", transliterate_word(&word[..n - 3]));
    }

    // A final silent `e` makes the nearest preceding vowel long ("file",
    // "page", "type"). `-mple` is short ("example"), and the suffix rules below
    // handle `-age`, `-ive`, `-ate`, `-ade` before this fallback.
    let silent_e = n >= 3
        && chars[n - 1] == 'e'
        && !is_vowel(chars[n - 2])
        && chars[..n - 1].iter().any(|c| is_vowel(*c));
    // A final "-le" after a consonant cluster keeps the preceding vowel short
    // ("apple", "simple", "angle"); after a single consonant it is magic
    // ("table", "cable", "able").
    let le_cluster = n >= 5
        && chars[n - 1] == 'e'
        && chars[n - 2] == 'l'
        && !is_vowel(chars[n - 3])
        && !is_vowel(chars[n - 4]);
    let magic_disabled = word.ends_with("mple") || le_cluster;
    let mut long_at = None;
    if silent_e && !magic_disabled {
        if let Some((index, _)) = chars[..n - 1]
            .iter()
            .enumerate()
            .rev()
            .find(|(_, c)| is_vowel(**c))
        {
            long_at = Some(index);
        }
    }

    let mut out = String::with_capacity(n * 2);
    let mut i = 0;
    while i < n {
        let rest = &word[i..];

        // ── Suffixes and multi-letter rules ─────────────────────────────────
        if rest.starts_with("tion") {
            out.push_str("шн");
            i += 4;
            continue;
        }
        if rest.starts_with("sion") {
            out.push_str("жн");
            i += 4;
            continue;
        }
        if rest.starts_with("ture") {
            out.push_str("че");
            i += 4;
            continue;
        }
        if rest.starts_with("cial") || rest.starts_with("tial") {
            out.push_str("шл");
            i += 4;
            continue;
        }
        if rest.starts_with("sure") {
            out.push_str(if i > 0 && is_vowel(chars[i - 1]) {
                "жер"
            } else {
                "шер"
            });
            i += 4;
            continue;
        }
        // "engine" is /ˈendʒɪn/, not the magic-e reading.
        if rest.starts_with("gine") && i + 4 == n {
            out.push_str("джин");
            i += 4;
            continue;
        }
        // `-age` after a long word is the unstressed /ɪdʒ/ ("package",
        // "message"), while a short word keeps the magic-e /eɪdʒ/ ("page",
        // "stage").
        if rest.starts_with("age") && i + 3 == n && n > 5 {
            out.push_str("эдж");
            i += 3;
            continue;
        }
        if rest.starts_with("ive")
            && i + 3 == n
            && n > 5
            && ![
                "arrive", "derive", "survive", "archive", "revive", "contrive", "strive",
                "deprive", "connive", "thrive",
            ]
            .contains(&word)
        {
            out.push_str("ив");
            i += 3;
            continue;
        }
        if rest.starts_with("ade") && i + 3 == n && n > 4 {
            out.push_str("ейд");
            i += 3;
            continue;
        }
        if rest.starts_with("le") && i + 2 == n && silent_e {
            out.push('л');
            i += 2;
            continue;
        }
        if rest.starts_with("ck") {
            out.push('к');
            i += 2;
            continue;
        }
        if rest.starts_with("qu") {
            out.push_str("кв");
            i += 2;
            continue;
        }
        if rest.starts_with("sh") {
            out.push('ш');
            i += 2;
            continue;
        }
        if rest.starts_with("ch") {
            out.push('ч');
            i += 2;
            continue;
        }
        if rest.starts_with("ph") {
            out.push('ф');
            i += 2;
            continue;
        }
        if rest.starts_with("eigh") {
            // `eigh` is /eɪ/: "eight", "weigh". Checked before `igh` so the
            // silent `gh` does not turn the leading `e` into a vowel of its own.
            out.push_str("эй");
            i += 4;
            continue;
        }
        if rest.starts_with("igh") {
            // Silent `gh` after a long `i`: "light" is /laɪt/, not "лигт".
            out.push_str("ай");
            i += 3;
            continue;
        }
        if rest.starts_with("wh") {
            out.push('в');
            i += 2;
            continue;
        }
        if rest.starts_with("gh") {
            out.push('г');
            i += 2;
            continue;
        }
        if rest.starts_with("ng")
            && !chars
                .get(i + 2)
                .is_some_and(|next| matches!(next, 'e' | 'i' | 'y'))
        {
            out.push_str("нг");
            i += 2;
            continue;
        }
        if rest.starts_with("th") {
            // Decision table from #306: "с" before a back vowel, "т"
            // elsewhere. "method" and common function words are irregular and
            // stay curated in `IT_TERMS`.
            let next = chars.get(i + 2).copied();
            out.push(if next.is_some_and(is_back_vowel) {
                'с'
            } else {
                'т'
            });
            i += 2;
            continue;
        }

        // ── Vowel digraphs ─────────────────────────────────────────────────
        let digraph = if rest.starts_with("ai") || rest.starts_with("ay") {
            Some(("эй", 2))
        } else if rest.starts_with("ea") || rest.starts_with("ee") || rest.starts_with("ie") {
            Some(("и", 2))
        } else if rest.starts_with("oa") {
            Some(("оу", 2))
        } else if rest.starts_with("oo") {
            Some(("у", 2))
        } else if rest.starts_with("ou") {
            Some(("ау", 2))
        } else if rest.starts_with("ow") {
            Some(("оу", 2))
        } else if rest.starts_with("ue") {
            Some(("ю", 2))
        } else if rest.starts_with("ui") {
            Some(("уи", 2))
        } else if rest.starts_with("au") || rest.starts_with("aw") {
            Some(("о", 2))
        } else if rest.starts_with("ew") {
            Some(("ью", 2))
        } else if rest.starts_with("ey") {
            Some(("эй", 2))
        } else if rest.starts_with("oi") || rest.starts_with("oy") {
            Some(("ой", 2))
        } else {
            None
        };
        if let Some((reading, len)) = digraph {
            out.push_str(reading);
            i += len;
            continue;
        }

        let c = chars[i];

        // Final silent e (not consumed by a suffix above).
        if c == 'e' && i + 1 == n && silent_e {
            i += 1;
            continue;
        }

        if is_vowel(c) {
            if long_at == Some(i) {
                if c == 'a' && i == 0 {
                    out.push_str("эй");
                } else {
                    out.push_str(long_vowel(c));
                }
            } else if c == 'a' && rest.starts_with("ack") {
                // "black", "package": the checked vowel is short /æ/.
                out.push('э');
            } else if c == 'e' && i == 0 && matches!(chars.get(1), Some('n' | 'x' | 'r')) {
                // Word-initial "en-/ex-/er-" reads /e/ ("engine", "example").
                out.push('э');
            } else {
                out.push_str(short_vowel(c));
            }
            i += 1;
            continue;
        }

        match c {
            'c' => {
                let soft = chars
                    .get(i + 1)
                    .is_some_and(|next| matches!(next, 'e' | 'i' | 'y'));
                out.push(if soft { 'с' } else { 'к' });
            }
            'g' => {
                let hard_g = [
                    "anger",
                    "beget",
                    "begin",
                    "began",
                    "begun",
                    "bigger",
                    "biggest",
                    "budget",
                    "digger",
                    "eager",
                    "finger",
                    "forget",
                    "forgotten",
                    "gadget",
                    "get",
                    "gift",
                    "git",
                    "giga",
                    "girl",
                    "give",
                    "given",
                    "giver",
                    "giving",
                    "gizmo",
                    "hunger",
                    "longer",
                    "stronger",
                    "suggest",
                    "target",
                    "tiger",
                    "together",
                    "trigger",
                    "widget",
                    "younger",
                ]
                .iter()
                .any(|prefix| word.starts_with(prefix));
                let soft = chars.get(i + 1).is_some_and(|next| match next {
                    'e' | 'i' => !hard_g,
                    'y' => true,
                    _ => false,
                });
                out.push_str(if soft { "дж" } else { "г" });
            }
            's' => {
                let prev_vowel = i > 0 && is_vowel(chars[i - 1]);
                let next_vowel = chars.get(i + 1).is_some_and(|next| is_vowel(*next));
                out.push(if prev_vowel && next_vowel { 'з' } else { 'с' });
            }
            'x' => out.push_str(if chars.get(i + 1).is_some_and(|next| is_vowel(*next)) {
                "кз"
            } else {
                "кс"
            }),
            'b' => out.push('б'),
            'd' => out.push('д'),
            'f' => out.push('ф'),
            'h' => out.push('х'),
            'j' => out.push_str("дж"),
            'k' => out.push('к'),
            'l' => out.push('л'),
            'm' => out.push('м'),
            'n' => out.push('н'),
            'p' => out.push('п'),
            'q' => out.push('к'),
            'r' => out.push('р'),
            't' => out.push('т'),
            'v' => out.push('в'),
            'w' => out.push('в'),
            'z' => out.push('з'),
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

/// Normalizes an English word to Russian phonetic spelling.
///
/// Lookup order:
/// 1. Built-in curated tables: `IT_TERMS`, then `ENGLISH_WORDS`.
/// 2. Bounded inflection composition for known `IT_TERMS` stems.
/// 3. Spelling-rule transliteration via `transliterate_simple`.
///
/// Multi-word input has no reading of its own: the pipeline's per-word pass
/// feeds this function one `\b([A-Za-z]+)\b` token at a time, so every reading
/// lives in the single-word tables, including the former multi-word phrases
/// whose words are curated individually (change `retire-multi-word-phrases`).
///
/// User-supplied overrides do not live here: the user dictionary is applied
/// by the pipeline's dedicated pre-pass phase before English-word resolution
/// (change `user-dictionary`), which supersedes the former `custom_terms`
/// hook.
pub struct EnglishNormalizer {
    unknown_words: HashMap<String, String>,
}

impl Default for EnglishNormalizer {
    fn default() -> Self {
        Self::new()
    }
}

impl EnglishNormalizer {
    pub fn new() -> Self {
        Self {
            unknown_words: HashMap::new(),
        }
    }

    /// Normalize an English word.
    ///
    /// `track_unknown` — if `true`, words resolved via transliteration are
    /// stored in `unknown_words` for later inspection.
    pub fn normalize(&mut self, text: &str, track_unknown: bool) -> String {
        if text.is_empty() {
            return text.to_string();
        }

        let text_lower = fold_latin_diacritics(&text.to_lowercase());

        // 1. Built-in curated tables: IT_TERMS, then everyday English words.
        if let Some(v) = IT_TERMS.get(text_lower.as_str()) {
            return v.to_string();
        }
        if let Some(v) = ENGLISH_WORDS.get(text_lower.as_str()) {
            return v.to_string();
        }

        // 2. Bounded morphology for known IT stems (base reading + suffix reading)
        if let Some(composed) = self.compose_inflection(&text_lower) {
            return composed;
        }

        // 3. Transliteration fallback
        let result = transliterate_simple(&text_lower);

        if track_unknown && !self.unknown_words.contains_key(text_lower.as_str()) {
            self.unknown_words
                .insert(text_lower.clone(), result.clone());
        }

        result
    }

    /// Compose a curated `IT_TERMS` stem reading with the transliterated
    /// inflection suffix, e.g. "supporting" → "саппортинг".
    ///
    /// Fires only when the (case-insensitive) word ends in a recognized English
    /// inflection suffix (`INFLECTION_SUFFIXES`) and its base is a curated
    /// `IT_TERMS` entry. The base is the stripped stem, the stripped stem with a
    /// dropped silent "e" restored ("uses" → `use` + "es"), or — for "-ies" —
    /// `stem + "y"` ("libraries" → `library`). Returns `None` for every
    /// other word — in particular for pure abbreviations such as "html" — so
    /// callers never get an arbitrary word transliterated through this path.
    pub fn compose_inflection(&self, word: &str) -> Option<String> {
        let word_lower = word.to_lowercase();
        for suffix in INFLECTION_SUFFIXES {
            if word_lower.len() <= suffix.len() {
                continue;
            }
            let Some(stem) = word_lower.strip_suffix(suffix) else {
                continue;
            };
            // A one-letter stem cannot hold a curated reading; two letters are
            // reachable only through the silent-e restoration below ("us" →
            // "use").
            if stem.len() < 2 {
                continue;
            }

            if suffix == "ies" {
                // "-ies" is the plural of "-y", so only a real "-y" base
                // composes ("libraries" → `library`); a stem that happens
                // to end in "ies" otherwise ("species") must not compose. The
                // Russian reading drops the base's trailing "й", because the
                // plural adds a single "с".
                if let Some(base) = IT_TERMS.get(format!("{stem}y").as_str()) {
                    let trimmed = base.strip_suffix('й').unwrap_or(base);
                    return Some(format!("{trimmed}с"));
                }
                continue;
            }

            // Exact stem hit keeps its precedence and its minimum length, so
            // already-working forms are untouched.
            if stem.len() >= 3 {
                if let Some(base) = IT_TERMS.get(stem) {
                    return Some(format!("{}{}", base, inflection_suffix_reading(suffix)));
                }
            }

            // The stem may have dropped a silent "e" before this suffix
            // ("us" → "use", "cach" → "cache"). "-ally" is excluded: it
            // attaches to an "-al" base ("practical" → "practically"), so a
            // restored silent "e" would compose the wrong base ("practice" →
            // "практисалли").
            if suffix == "ally" {
                continue;
            }
            let restored = format!("{stem}e");
            let Some(base) = IT_TERMS.get(restored.as_str()) else {
                continue;
            };
            // English spells a syllabic "es" only after a sibilant stem
            // ("uses" → "юзес", "caches" → "кэшес"); a non-sibilant stem takes
            // the plain "s" plural ("packages" → "пэкэджес"), which a shorter
            // suffix composes.
            if suffix == "es" && !es_reading_is_syllabic(stem) {
                continue;
            }
            return Some(format!("{}{}", base, inflection_suffix_reading(suffix)));
        }
        None
    }

    /// Returns a snapshot of words resolved via transliteration fallback.
    pub fn get_unknown_words(&self) -> &HashMap<String, String> {
        &self.unknown_words
    }

    /// Clear the unknown-words tracking map.
    pub fn clear_unknown_words(&mut self) {
        self.unknown_words.clear();
    }
}

/// Read a recognized inflection suffix in composition.
///
/// The standalone spelling rules read "able" as "эйбл", but the unstressed
/// suffix in a derived form is /əbl/ ("nullable" → "наллабле", not
/// "наллэйбл"). Keep that established composition reading here rather than
/// teaching the general rules a context they cannot see.
fn inflection_suffix_reading(suffix: &str) -> String {
    match suffix {
        "able" => "абле".to_string(),
        // The suffix is unstressed; word-initial "er-" would read "эр".
        "er" => "ер".to_string(),
        "ers" => "ерс".to_string(),
        _ => transliterate_simple(suffix),
    }
}

/// Whether the English "-es" plural of a curated base that dropped a silent "e"
/// (`stem`, without that "e") is spelled with a syllabic "ес".
///
/// The plural is syllabic only after a sibilant ("uses" → "юзес", "caches" →
/// "кэшес"); any other stem takes a plain "s" ("packages" → "пэкэджес").
fn es_reading_is_syllabic(stem: &str) -> bool {
    ["ch", "sh", "s", "z", "x", "c", "g"]
        .iter()
        .any(|ending| stem.ends_with(ending))
}

/// Transliterate an ASCII lowercase string to Russian using English spelling
/// rules.
///
/// Non-ASCII / non-alpha characters (digits, punctuation) are passed through
/// as-is. The rules cover silent/magic `e`, vowel digraphs, soft `c`/`g`,
/// voiced `s` between vowels, `-tion`/`-sion`/`-ture`/`-cial`/`-tial`, `th`,
/// `ck`/`qu`/`x`/`-le`, and the common `-age`/`-ive`/`-ate`/`-ade` endings.
pub fn transliterate_simple(input: &str) -> String {
    let input_lower = input.to_lowercase();
    let mut result = String::with_capacity(input_lower.len() * 2);
    let mut chars = input_lower.chars().peekable();

    while let Some(character) = chars.next() {
        if character.is_ascii_alphabetic() {
            let mut word = String::from(character);
            while let Some(next) = chars.peek().copied() {
                if !next.is_ascii_alphabetic() {
                    break;
                }
                word.push(next);
                chars.next();
            }
            result.push_str(&transliterate_word(&word));
        } else {
            result.push(character);
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_case::test_case;

    fn normalizer() -> EnglishNormalizer {
        EnglishNormalizer::new()
    }

    // ── IT_TERMS dictionary ───────────────────────────────────────────────────

    #[test_case("feature" => "фиче"; "feature")]
    #[test_case("branch" => "бранч"; "branch")]
    #[test_case("merge" => "мёрдж"; "merge")]
    #[test_case("commit" => "коммит"; "commit")]
    #[test_case("pull" => "пулл"; "pull")]
    #[test_case("checkout" => "чекаут"; "checkout")]
    #[test_case("rebase" => "рибейз"; "rebase")]
    #[test_case("stash" => "стэш"; "stash")]
    fn it_terms_git(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("review" => "ревью"; "review")]
    #[test_case("deploy" => "деплой"; "deploy")]
    #[test_case("release" => "релиз"; "release")]
    #[test_case("debug" => "дебаг"; "debug")]
    #[test_case("bug" => "баг"; "bug")]
    #[test_case("scrum" => "скрам"; "scrum")]
    #[test_case("agile" => "эджайл"; "agile")]
    fn it_terms_dev_process(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("cleanup" => "клинап"; "cleanup")]
    #[test_case("plugin" => "плагин"; "plugin")]
    #[test_case("unavailable" => "анэвейлабл"; "unavailable")]
    #[test_case("turn" => "тёрн"; "turn")]
    #[test_case("head" => "хээд"; "head")]
    #[test_case("office" => "офис"; "office")]
    #[test_case("session" => "сэшон"; "session")]
    #[test_case("untracked" => "антрэкед"; "untracked")]
    #[test_case("view" => "вью"; "view")]
    #[test_case("force" => "форс"; "force")]
    #[test_case("forge" => "фордж"; "forge")]
    #[test_case("bucket" => "бакет"; "bucket")]
    #[test_case("cairo" => "каир"; "cairo")]
    #[test_case("nairobi" => "найроби"; "nairobi")]
    #[test_case("science" => "сайенс"; "science")]
    #[test_case("light" => "лайт"; "light")]
    #[test_case("high" => "хай"; "high")]
    #[test_case("eight" => "эйт"; "eight")]
    #[test_case("eighty" => "эйти"; "eighty")]
    #[test_case("lighting" => "лайтинг"; "lighting")]
    #[test_case("nigeria" => "нигерия"; "nigeria")]
    #[test_case("historical" => "хисторикл"; "historical")]
    #[test_case("nigerian" => "нигерийский"; "nigerian")]
    #[test_case("kenyan" => "кенийский"; "kenyan")]
    #[test_case("world" => "уорлд"; "world")]
    fn everyday_english_words(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test]
    fn everyday_words_have_one_home_and_short_caps_mirrors() {
        use crate::pipeline::normalizers::abbreviations::{as_word, is_word_like};
        use crate::pipeline::normalizers::code::CodeIdentifierNormalizer;

        // One word, one home: the tables are consulted in sequence, but a
        // duplicate would let a later edit change the reading in one place and
        // leave the other stale.
        let code = CodeIdentifierNormalizer::new();
        for (word, reading) in ENGLISH_WORDS.iter() {
            assert!(!IT_TERMS.contains_key(word), "{word} is also in IT_TERMS");
            assert!(
                !FUNCTION_WORDS.contains_key(word),
                "{word} is also in FUNCTION_WORDS"
            );
            assert!(!code.contains_builtin(word), "{word} is also in CODE_WORDS");

            // A token too short or too vowel-poor for the word-like rule is
            // spelled by the all-caps branch, so `AS_WORD` has to mirror the
            // curated reading ("HEAD" → «хээд», "VIEW" → «вью»).
            if !is_word_like(word) {
                assert_eq!(
                    as_word().get(word),
                    Some(reading),
                    "{word} needs an AS_WORD mirror"
                );
            }
        }
    }

    #[test_case("framework" => "фреймворк"; "framework")]
    #[test_case("library" => "лайбрари"; "library")]
    #[test_case("package" => "пэкэдж"; "package")]
    #[test_case("module" => "модуль"; "module")]
    #[test_case("interface" => "интерфейс"; "interface")]
    #[test_case("callback" => "коллбэк"; "callback")]
    #[test_case("promise" => "промис"; "promise")]
    #[test_case("handler" => "хендлер"; "handler")]
    #[test_case("listener" => "листенер"; "listener")]
    #[test_case("middleware" => "мидлвэр"; "middleware")]
    #[test_case("endpoint" => "эндпоинт"; "endpoint")]
    #[test_case("router" => "роутер"; "router")]
    #[test_case("controller" => "контроллер"; "controller")]
    #[test_case("service" => "сервис"; "service")]
    fn it_terms_architecture(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("cache" => "кэш"; "cache")]
    #[test_case("queue" => "кью"; "queue")]
    #[test_case("null" => "налл"; "null")]
    #[test_case("undefined" => "андефайнд"; "undefined")]
    #[test_case("default" => "дефолт"; "default")]
    #[test_case("index" => "индекс"; "index")]
    #[test_case("query" => "квери"; "query")]
    fn it_terms_data(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    // ── Pruned IT_TERMS entries read by transliteration (#292) ──────────────

    #[test_case("array" => "аррэй"; "array")]
    #[test_case("object" => "обджект"; "object")]
    #[test_case("repository" => "репозитори"; "repository")]
    #[test_case("boolean" => "булин"; "boolean")]
    #[test_case("refactor" => "рефактор"; "refactor")]
    #[test_case("index" => "индекс"; "redundant index")]
    #[test_case("commit" => "коммит"; "redundant commit")]
    #[test_case("deploy" => "деплой"; "redundant deploy")]
    fn pruned_it_terms_read_by_transliteration(word: &str) -> String {
        // IT_TERMS holds pronunciation only: semantic translations and
        // redundant entries are gone, so these words fall through to the
        // spelling-rule transliteration (#292).
        normalizer().normalize(word, false)
    }

    #[test]
    fn pruned_it_terms_are_tracked_as_unknown() {
        // A pruned word is no longer curated, so the fallback records it in the
        // unknown-words map; a curated one would not be recorded.
        let mut en = normalizer();
        for word in ["repository", "index", "array"] {
            en.normalize(word, true);
            assert!(
                en.get_unknown_words().contains_key(word),
                "{word} is not curated anymore and must be tracked"
            );
        }
    }

    // Words that spelling-rule transliteration still misreads (silent "e" etc.) — #139.
    // "file" is the reported case: it was read "филе" while "files" already
    // had the correct "файлс" entry.
    #[test_case("file" => "файл"; "file")]
    #[test_case("byte" => "байт"; "byte")]
    #[test_case("page" => "пейдж"; "page")]
    #[test_case("site" => "сайт"; "site")]
    #[test_case("type" => "тайп"; "type_")]
    #[test_case("size" => "сайз"; "size")]
    #[test_case("line" => "лайн"; "line")]
    #[test_case("guide" => "гайд"; "guide")]
    #[test_case("image" => "имидж"; "image")]
    #[test_case("stage" => "стейдж"; "stage")]
    #[test_case("change" => "чейндж"; "change")]
    #[test_case("issue" => "ишью"; "issue")]
    #[test_case("device" => "девайс"; "device")]
    #[test_case("drive" => "драйв"; "drive")]
    #[test_case("mime" => "майм"; "mime")]
    #[test_case("pipe" => "пайп"; "pipe")]
    #[test_case("mode" => "мод"; "mode")]
    #[test_case("source" => "сорс"; "source")]
    #[test_case("true" => "тру"; "true_")]
    #[test_case("false" => "фолс"; "false_")]
    fn it_terms_misread_words(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    // Extensions read letter-by-letter, like "html" — issue #140.
    #[test_case("pdf" => "пэ дэ эф"; "pdf")]
    #[test_case("csv" => "си эс ви"; "csv")]
    #[test_case("svg" => "эс ви джи"; "svg")]
    #[test_case("png" => "пи эн джи"; "png")]
    #[test_case("jpg" => "джейпег"; "jpg")]
    fn it_terms_file_extensions_spelled(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    // Letter names in curated acronyms match `letter_name` (#282).
    #[test_case("html" => "эйч ти эм эл"; "html")]
    #[test_case("xml" => "икс эм эл"; "xml")]
    #[test_case("sql" => "эс кью эл"; "sql")]
    #[test_case("graphql" => "граф кью эл"; "graphql")]
    fn it_terms_acronyms_use_the_spelling_letter_name(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("succ" => "сак"; "succ")]
    fn it_terms_mispronounced_words(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test]
    fn dictionaries_agree_on_shared_keys() {
        use crate::pipeline::normalizers::abbreviations::{as_word, special_cases};

        // A word shared by two dictionaries must not have two readings: the
        // path that happens to win would otherwise decide pronunciation.
        for (word, reading) in IT_TERMS.iter() {
            if let Some(other) = as_word().get(word) {
                assert_eq!(reading, other, "{word} disagrees with AS_WORD");
            }
            if let Some(other) = special_cases().get(word) {
                assert_eq!(reading, other, "{word} disagrees with SPECIAL_CASES");
            }
        }
    }

    #[test_case("docker" => "докер"; "docker")]
    #[test_case("container" => "контейнер"; "container")]
    #[test_case("kubernetes" => "кубернетис"; "kubernetes")]
    #[test_case("cluster" => "кластер"; "cluster")]
    #[test_case("node" => "нод"; "node")]
    #[test_case("pod" => "под"; "pod")]
    #[test_case("nginx" => "энджинкс"; "nginx")]
    #[test_case("backup" => "бэкап"; "backup")]
    #[test_case("client" => "клиент"; "client")]
    fn it_terms_infrastructure(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("test" => "тест"; "test")]
    #[test_case("mock" => "мок"; "mock")]
    #[test_case("stub" => "стаб"; "stub")]
    #[test_case("spec" => "спек"; "spec")]
    #[test_case("build" => "билд"; "build")]
    #[test_case("bundle" => "бандл"; "bundle")]
    #[test_case("compile" => "компайл"; "compile")]
    #[test_case("webpack" => "вебпэк"; "webpack")]
    fn it_terms_testing_and_build(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("python" => "пайтон"; "python")]
    #[test_case("typescript" => "тайпскрипт"; "typescript")]
    #[test_case("rust" => "раст"; "rust")]
    #[test_case("golang" => "голанг"; "golang")]
    #[test_case("kotlin" => "котлин"; "kotlin")]
    fn it_terms_languages(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("react" => "риакт"; "react")]
    #[test_case("angular" => "ангуляр"; "angular")]
    #[test_case("vue" => "вью"; "vue")]
    #[test_case("svelte" => "свелт"; "svelte")]
    #[test_case("next" => "некст"; "next")]
    #[test_case("express" => "экспресс"; "express")]
    #[test_case("django" => "джанго"; "django")]
    #[test_case("flask" => "фласк"; "flask")]
    #[test_case("fastapi" => "фаст эй пи ай"; "fastapi")]
    #[test_case("laravel" => "ларавел"; "laravel")]
    #[test_case("redis" => "редис"; "redis")]
    #[test_case("mongo" => "монго"; "mongo")]
    #[test_case("postgres" => "постгрес"; "postgres")]
    #[test_case("github" => "гитхаб"; "github")]
    #[test_case("jira" => "джира"; "jira")]
    #[test_case("slack" => "слэк"; "slack")]
    #[test_case("postman" => "постман"; "postman")]
    fn it_terms_frameworks(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("c++" => "си плюс плюс"; "cpp")]
    #[test_case("c#" => "си шарп"; "csharp")]
    #[test_case("f#" => "эф шарп"; "fsharp")]
    fn it_terms_special_syntax(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    // ── Case insensitivity ────────────────────────────────────────────────────

    #[test_case("Feature" => "фиче"; "feature")]
    #[test_case("BRANCH" => "бранч"; "branch")]
    #[test_case("Merge" => "мёрдж"; "merge")]
    #[test_case("COMMIT" => "коммит"; "commit")]
    fn case_insensitive(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    // ── Former multi-word phrases now read word by word ─────────────────────
    //
    // The curated phrase table was retired (change `retire-multi-word-phrases`):
    // the phrases that did not equal the concatenation of their word readings
    // (`stack trace`, `live reload`, `dry run`, `edge case`) got the missing
    // words curated in `IT_TERMS` instead, so a phrase reads the same however
    // its words are separated — a space, a tab, or a line break.

    /// Reads a phrase the way the pipeline's per-word pass does.
    fn per_word(phrase: &str) -> String {
        phrase
            .split_whitespace()
            .map(|word| normalizer().normalize(word, false))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test_case("pull request" => "пулл реквест"; "pull_request")]
    #[test_case("merge request" => "мёрдж реквест"; "merge_request")]
    #[test_case("code review" => "код ревью"; "code_review")]
    #[test_case("feature branch" => "фиче бранч"; "feature_branch")]
    #[test_case("stack trace" => "стэк трейс"; "stack_trace")]
    #[test_case("daily standup" => "дейли стендап"; "daily_standup")]
    #[test_case("hot fix" => "хот фикс"; "hot_fix")]
    #[test_case("hot reload" => "хот релоуд"; "hot_reload")]
    #[test_case("live reload" => "лайв релоуд"; "live_reload")]
    #[test_case("dry run" => "драй ран"; "dry_run")]
    #[test_case("tech debt" => "тек дет"; "tech_debt")]
    #[test_case("code smell" => "код смелл"; "code_smell")]
    #[test_case("best practice" => "бест практис"; "best_practice")]
    #[test_case("use case" => "юз кейс"; "use_case")]
    #[test_case("edge case" => "эдж кейс"; "edge_case")]
    fn phrase_readings(phrase: &str) -> String {
        per_word(phrase)
    }

    /// The words that used to be fixed up by the phrase table are curated
    /// single words now, so no phrase entry is needed to read them.
    #[test_case("stack" => "стэк"; "stack")]
    #[test_case("live" => "лайв"; "live")]
    #[test_case("dry" => "драй"; "dry")]
    #[test_case("run" => "ран"; "run")]
    #[test_case("edge" => "эдж"; "edge")]
    fn former_phrase_words_are_curated(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    /// The verb form keeps its own reading instead of composing the curated
    /// adjective stem: "living" is /ˈlɪvɪŋ/, not /ˈlaɪvɪŋ/.
    #[test]
    fn living_does_not_compose_the_live_stem() {
        assert_eq!(normalizer().normalize("living", false), "ливинг");
    }

    // ── Transliteration (simple fallback), no duplicate elsewhere ────────────

    #[test_case("ship" => "шип"; "ship")]
    #[test_case("chip" => "чип"; "chip")]
    #[test_case("sing" => "синг"; "sing")]
    #[test_case("back" => "бэк"; "back")]
    #[test_case("phone" => "фоун"; "phone")]
    #[test_case("see" => "си"; "see")]
    #[test_case("moon" => "мун"; "moon")]
    #[test_case("rain" => "рэйн"; "rain")]
    #[test_case("boy" => "бой"; "boy")]
    #[test_case("mp3" => "мп3"; "preserves_digits_mp3")]
    #[test_case("v8" => "в8"; "preserves_digits_v8")]
    #[test_case("" => ""; "empty")]
    fn translit_only(word: &str) -> String {
        transliterate_simple(word)
    }

    // ── Spelling rules (#306) ────────────────────────────────────────────────

    #[test_case("file" => "файл"; "silent_e_file")]
    #[test_case("page" => "пейдж"; "silent_e_page")]
    #[test_case("size" => "сайз"; "silent_e_size")]
    #[test_case("type" => "тайп"; "silent_e_type")]
    #[test_case("use" => "юз"; "silent_e_use")]
    #[test_case("name" => "нейм"; "silent_e_name")]
    #[test_case("compose" => "компоуз"; "silent_e_compose")]
    #[test_case("drive" => "драйв"; "silent_e_drive")]
    #[test_case("table" => "тейбл"; "final_le_table")]
    #[test_case("example" => "экзампл"; "final_le_example")]
    #[test_case("rain" => "рэйн"; "digraph_ai")]
    #[test_case("see" => "си"; "digraph_ee")]
    #[test_case("moon" => "мун"; "digraph_oo")]
    #[test_case("boy" => "бой"; "digraph_oy")]
    #[test_case("cow" => "коу"; "digraph_ow")]
    #[test_case("boat" => "боут"; "digraph_oa")]
    #[test_case("city" => "сити"; "soft_c")]
    #[test_case("generic" => "дженерик"; "soft_g")]
    #[test_case("engine" => "энджин"; "soft_g_engine")]
    #[test_case("gitlab" => "гитлаб"; "hard_g_gitlab")]
    #[test_case("music" => "музик"; "voiced_s_music")]
    #[test_case("repository" => "репозитори"; "voiced_s_repository")]
    #[test_case("system" => "систем"; "unvoiced_s_system")]
    #[test_case("version" => "вержн"; "suffix_sion")]
    #[test_case("special" => "спешл"; "suffix_cial")]
    #[test_case("partial" => "паршл"; "suffix_tial")]
    #[test_case("feature" => "фиче"; "suffix_ture")]
    #[test_case("thin" => "тин"; "th_front_vowel")]
    #[test_case("black" => "блэк"; "checked_a_ck")]
    #[test_case("quick" => "квик"; "qu_and_ck")]
    #[test_case("box" => "бокс"; "x_ks")]
    #[test_case("get" => "гет"; "hard_g_get")]
    #[test_case("target" => "таргет"; "hard_g_target")]
    #[test_case("begin" => "бегин"; "hard_g_begin")]
    #[test_case("arrive" => "аррайв"; "ive_after_v")]
    #[test_case("derive" => "дерайв"; "ive_after_v_derive")]
    #[test_case("the" => "те"; "silent_e_the")]
    #[test_case("she" => "ше"; "silent_e_she")]
    #[test_case("acceptable" => "аксептабле"; "able_suffix")]
    #[test_case("possible" => "поссибле"; "ible_suffix")]
    #[test_case("trade" => "трейд"; "ade_suffix")]
    #[test_case("sure" => "шер"; "sure_after_consonant")]
    #[test_case("package" => "пэкэдж"; "target_package")]
    fn spelling_rules(word: &str) -> String {
        transliterate_simple(word)
    }

    #[test_case("method" => "мэтод"; "method")]
    #[test_case("function" => "фанкшин"; "function")]
    #[test_case("above" => "эбав"; "above")]
    #[test_case("apple" => "эпл"; "apple")]
    #[test_case("module" => "модуль"; "module")]
    fn verified_irregular_readings(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test_case("driver" => "драйвер"; "driver")]
    #[test_case("driving" => "драйвинг"; "driving")]
    #[test_case("types" => "тайпс"; "types")]
    #[test_case("pages" => "пейджес"; "pages")]
    #[test_case("packages" => "пэкэджес"; "packages")]
    #[test_case("changing" => "чейнджинг"; "changing")]
    #[test_case("tracing" => "трейсинг"; "tracing")]
    fn guard_stems_keep_inflections(word: &str) -> String {
        normalizer().normalize(word, false)
    }

    #[test]
    fn rule_readings_are_used_without_dictionary_entries() {
        // #292 named these two semantic translations. Both are now read by the
        // phonetic rules; "package" stays as a composition guard for
        // "packages", while "feature" needs no entry at all.
        assert_eq!(IT_TERMS.get("package"), Some(&"пэкэдж"));
        assert!(!IT_TERMS.contains_key("feature"));
        assert_eq!(normalizer().normalize("package", false), "пэкэдж");
        assert_eq!(normalizer().normalize("feature", false), "фиче");
    }

    // ── Transliteration fallback: dedup of two call paths ────────────────────
    //
    // The same (word, expected) pairs used to be asserted twice: once directly
    // via `transliterate_simple`, once indirectly via `EnglishNormalizer::normalize`
    // (these words are not in IT_TERMS, so normalize() falls back to
    // transliterate_simple() internally). Both invariants are preserved here in
    // a single table instead of two separate test groups.

    #[test_case("push", "пуш"; "push")]
    #[test_case("fix", "фикс"; "fix")]
    #[test_case("sprint", "спринт"; "sprint")]
    #[test_case("lint", "линт"; "lint")]
    #[test_case("javascript", "джаваскрипт"; "javascript")]
    #[test_case("swift", "свифт"; "swift")]
    #[test_case("java", "джава"; "java")]
    #[test_case("ruby", "руби"; "ruby")]
    #[test_case("scala", "скала"; "scala")]
    #[test_case("spring", "спринг"; "spring")]
    #[test_case("gitlab", "гитлаб"; "gitlab")]
    #[test_case("figma", "фигма"; "figma")]
    #[test_case("kafka", "кафка"; "kafka")]
    #[test_case("server", "сервер"; "server")]
    fn translit_fallback_matches_normalize(word: &str, expected: &str) {
        assert_eq!(transliterate_simple(word), expected);
        assert_eq!(normalizer().normalize(word, false), expected);
    }

    // ── Unknown word tracking ─────────────────────────────────────────────────

    #[test]
    fn test_unknown_word_tracking_enabled() {
        let mut en = normalizer();
        // "xyzzy" is not in IT_TERMS → tracked
        let result = en.normalize("xyzzy", true);
        assert!(!result.is_empty());
        assert!(en.get_unknown_words().contains_key("xyzzy"));
        assert_eq!(en.get_unknown_words()["xyzzy"], result);
    }

    #[test]
    fn test_unknown_word_tracking_disabled() {
        let mut en = normalizer();
        en.normalize("xyzzy", false);
        assert!(!en.get_unknown_words().contains_key("xyzzy"));
    }

    #[test]
    fn test_known_word_not_tracked() {
        let mut en = normalizer();
        en.normalize("api", true);
        assert!(!en.get_unknown_words().contains_key("api"));
    }

    #[test]
    fn test_composed_form_not_tracked_but_raw_fallback_is() {
        // A composed inflected form (here with a restored silent "e") resolves
        // from a curated reading, so it is not an unknown word; a stem that no
        // longer composes through "-ies" falls back to transliteration and is
        // tracked.
        let mut en = normalizer();
        en.normalize("uses", true);
        assert!(!en.get_unknown_words().contains_key("uses"));
        en.normalize("species", true);
        assert!(en.get_unknown_words().contains_key("species"));
    }

    #[test_case("supports"; "plain plural")]
    #[test_case("supported"; "-ed")]
    #[test_case("supporting"; "-ing")]
    #[test_case("supporter"; "-er")]
    #[test_case("packages"; "non-sibilant -es")]
    #[test_case("nullable"; "-able")]
    #[test_case("building"; "silent-e -ing from build")]
    #[test_case("using"; "silent-e -ing from use")]
    #[test_case("used"; "silent-e -ed from use")]
    #[test_case("caches"; "sibilant -es")]
    #[test_case("cached"; "sibilant -ed from cache")]
    #[test_case("libraries"; "-ies")]
    #[test_case("compilation"; "-ation")]
    fn composed_forms_are_not_tracked(word: &str) {
        // Composition is a curated lookup, not the transliteration fallback, so
        // no composed form may enter the unknown-words map — whichever suffix
        // built it (spec: "Inflected IT-term form composed").
        let mut en = normalizer();
        en.normalize(word, true);
        assert!(
            !en.get_unknown_words().contains_key(word),
            "{word} composed from a curated stem and must not be tracked"
        );
    }

    #[test]
    fn practically_is_not_composed_and_stays_tracked() {
        // "-ally" is not a silent-e suffix, so "practically" resolves through
        // the plain transliteration fallback — and that path must keep
        // reporting it as unknown, otherwise tracking silently stops working.
        let mut en = normalizer();
        en.normalize("practically", true);
        assert_eq!(
            en.get_unknown_words()
                .get("practically")
                .map(String::as_str),
            Some("практикалли")
        );
    }

    #[test]
    fn test_clear_unknown_words() {
        let mut en = normalizer();
        en.normalize("xyzzy", true);
        en.normalize("quux", true);
        assert_eq!(en.get_unknown_words().len(), 2);
        en.clear_unknown_words();
        assert!(en.get_unknown_words().is_empty());
    }

    #[test]
    fn test_unknown_word_deduplicated() {
        let mut en = normalizer();
        let r1 = en.normalize("xyzzy", true);
        let r2 = en.normalize("xyzzy", true);
        assert_eq!(r1, r2);
        assert_eq!(en.get_unknown_words().len(), 1);
    }

    // ── Empty / edge cases ────────────────────────────────────────────────────

    #[test]
    fn test_empty_string() {
        let mut en = EnglishNormalizer::new();
        assert_eq!(en.normalize("", false), "");
    }

    // ── English morphological variants ───────────────────────────────────────

    #[test_case("support" => "саппорт"; "support")]
    #[test_case("supports" => "саппортс"; "supports")]
    #[test_case("supported" => "саппортед"; "supported")]
    #[test_case("supporting" => "саппортинг"; "supporting")]
    #[test_case("supporter" => "саппортер"; "supporter")]
    #[test_case("feature" => "фиче"; "feature")]
    #[test_case("features" => "фичес"; "features")]
    #[test_case("using" => "юзинг"; "using")]
    #[test_case("uses" => "юзес"; "uses")]
    #[test_case("used" => "юзед"; "used")]
    #[test_case("caches" => "кэшес"; "caches")]
    #[test_case("cached" => "кэшед"; "cached")]
    #[test_case("libraries" => "лайбрарис"; "libraries")]
    #[test_case("compilation" => "компайлашн"; "compilation")]
    #[test_case("practically" => "практикалли"; "practically")]
    #[test_case("null" => "налл"; "null")]
    #[test_case("nullable" => "наллабле"; "nullable")]
    #[test_case("build" => "билд"; "build")]
    #[test_case("building" => "билдинг"; "building")]
    #[test_case("builds" => "билдс"; "builds")]
    fn english_morphological_forms(word: &str) -> String {
        EnglishNormalizer::new().normalize(word, false)
    }

    // ── Inflection composition helper (#288) ─────────────────────────────────

    #[test]
    fn compose_inflection_composes_known_stems() {
        // The helper is the single source of truth for inflection phonetics,
        // shared by `normalize` and the pipeline's all-caps path.
        let en = EnglishNormalizer::new();
        assert_eq!(
            en.compose_inflection("supporting").as_deref(),
            Some("саппортинг")
        );
        assert_eq!(
            en.compose_inflection("building").as_deref(),
            Some("билдинг")
        );
        assert_eq!(en.compose_inflection("features"), None);
    }

    #[test]
    fn compose_inflection_is_case_insensitive() {
        // Composition does not depend on the word's letter case, so an
        // all-uppercase inflected form composes the curated stem reading too.
        let en = EnglishNormalizer::new();
        assert_eq!(
            en.compose_inflection("SUPPORTING").as_deref(),
            Some("саппортинг")
        );
        assert_eq!(en.compose_inflection("USES").as_deref(), Some("юзес"));
        assert_eq!(
            en.compose_inflection("LIBRARIES").as_deref(),
            Some("лайбрарис")
        );
    }

    #[test]
    fn compose_inflection_restores_dropped_silent_e() {
        // The stripped stem dropped a silent "e" ("us" → "use", "cach" →
        // "cache"); the restored base composes instead of degrading.
        let en = EnglishNormalizer::new();
        assert_eq!(en.compose_inflection("using").as_deref(), Some("юзинг"));
        assert_eq!(en.compose_inflection("uses").as_deref(), Some("юзес"));
        assert_eq!(en.compose_inflection("used").as_deref(), Some("юзед"));
        assert_eq!(en.compose_inflection("caches").as_deref(), Some("кэшес"));
        assert_eq!(en.compose_inflection("cached").as_deref(), Some("кэшед"));
    }

    #[test]
    fn compose_inflection_keeps_plain_s_for_non_sibilant_stems() {
        // A restored stem that is not sibilant takes the plain "s" plural: the
        // shorter suffix composes "feature" rather than "фичаес".
        let en = EnglishNormalizer::new();
        assert_eq!(en.compose_inflection("features"), None);
        assert_eq!(
            en.compose_inflection("supports").as_deref(),
            Some("саппортс")
        );
    }

    #[test]
    fn compose_inflection_does_not_restore_silent_e_for_ally() {
        // "-ally" attaches to an "-al" base ("practical" → "practically"), so a
        // restored silent "e" would compose the wrong base; the helper must not
        // compose "practice" + "ally" ("практисалли").
        let en = EnglishNormalizer::new();
        assert_eq!(en.compose_inflection("practically"), None);
    }

    #[test]
    fn compose_inflection_reads_ies_from_y_stem() {
        // "-ies" is the plural of "-y": the base reading drops its trailing "й"
        // because the plural adds a single "с".
        let en = EnglishNormalizer::new();
        assert_eq!(
            en.compose_inflection("libraries").as_deref(),
            Some("лайбрарис")
        );
    }

    #[test]
    fn compose_inflection_returns_none_for_abbreviations() {
        // A pure abbreviation has no recognized suffix with a curated stem, so
        // the helper must not transliterate it — otherwise letter-by-letter
        // readings would regress. A stem that is not a "-y" base must not
        // compose through the "-ies" branch either ("species" from "spec").
        let en = EnglishNormalizer::new();
        assert_eq!(en.compose_inflection("html"), None);
        assert_eq!(en.compose_inflection("API"), None);
        assert_eq!(en.compose_inflection("json"), None);
        assert_eq!(en.compose_inflection("species"), None);
    }

    #[test]
    fn latin_diacritics_fold_decomposed_ligatures_and_keep_non_latin() {
        assert_eq!(fold_latin_diacritics("Socie\u{301}te\u{301}"), "Societe");
        assert_eq!(fold_latin_diacritics("i\u{307}"), "i");
        assert_eq!(
            fold_latin_diacritics("Straße œuvre Æsir"),
            "Strasse oeuvre aesir"
        );
        assert_eq!(fold_latin_diacritics("ǆ ﬁ"), "dz fi");
        assert_eq!(fold_latin_diacritics("Йогурт ёж"), "Йогурт ёж");
    }
}
