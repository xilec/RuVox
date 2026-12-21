use super::english::letter_name;
use std::collections::HashMap;

fn digit_name(c: char) -> Option<&'static str> {
    Some(match c {
        '0' => "ноль",
        '1' => "один",
        '2' => "два",
        '3' => "три",
        '4' => "четыре",
        '5' => "пять",
        '6' => "шесть",
        '7' => "семь",
        '8' => "восемь",
        '9' => "девять",
        _ => return None,
    })
}
use std::sync::LazyLock;

static AS_WORD: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    [
        // Data formats
        ("json", "джейсон"),
        ("yaml", "ямл"),
        ("toml", "томл"),
        // Protocols/Standards
        ("rest", "рест"),
        ("ajax", "эйджакс"),
        ("crud", "крад"),
        ("cors", "корс"),
        ("oauth", "о аус"),
        // Image formats
        ("gif", "гиф"),
        ("jpeg", "джейпег"),
        // Memory
        ("ram", "рам"),
        ("rom", "ром"),
        ("width", "видс"),
        // Network
        ("lan", "лан"),
        ("wan", "ван"),
        // Architecture
        ("spa", "спа"),
        ("dom", "дом"),
        // Other
        ("gui", "гуи"),
        ("imap", "ай мап"),
        ("pop", "поп"),
        // DevOps
        ("devops", "девопс"),
        // Short everyday words that the all-caps rule would otherwise
        // spell letter by letter; they mirror `ENGLISH_WORDS`.
        ("head", "хээд"),
        ("view", "вью"),
        ("turn", "тёрн"),
        ("dam", "дэм"),
        ("bank", "бэнк"),
        ("dams", "дэмз"),
        ("falls", "фолз"),
        ("oran", "оран"),
        ("town", "таун"),
        ("works", "уоркс"),
    ]
    .into_iter()
    .collect()
});

static SPECIAL_CASES: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    [
        ("ios", "ай оу эс"),
        ("macos", "мак оу эс"),
        ("graphql", "граф кью эл"),
        ("iot", "ай о ти"),
    ]
    .into_iter()
    .collect()
});

pub struct AbbreviationNormalizer;

impl AbbreviationNormalizer {
    pub fn new() -> Self {
        AbbreviationNormalizer
    }

    /// Whether an all-uppercase token should be read as a word instead of
    /// spelled letter by letter: it must be word-like and absent from both
    /// curated abbreviation tables. `IT_TERMS` is checked by the pipeline
    /// before it reaches this branch, so curated readings always win.
    pub fn reads_as_word(&self, token: &str) -> bool {
        let lower = token.to_lowercase();
        is_word_like(token)
            && !AS_WORD.contains_key(lower.as_str())
            && !SPECIAL_CASES.contains_key(lower.as_str())
    }

    pub fn normalize(&self, abbrev: &str) -> String {
        if abbrev.is_empty() {
            return abbrev.to_string();
        }

        let lower = abbrev.to_lowercase();

        if let Some(&pronunciation) = SPECIAL_CASES.get(lower.as_str()) {
            return pronunciation.to_string();
        }

        if let Some(&pronunciation) = AS_WORD.get(lower.as_str()) {
            return pronunciation.to_string();
        }

        if abbrev.len() == 1 {
            let ch = lower.chars().next().unwrap();
            return letter_name(ch)
                .map(|s| s.to_string())
                .unwrap_or_else(|| abbrev.to_string());
        }

        if abbrev.chars().all(|c| c.is_ascii_alphabetic()) {
            return self.spell_out(abbrev);
        }

        self.handle_mixed(abbrev)
    }

    fn spell_out(&self, abbrev: &str) -> String {
        abbrev
            .to_lowercase()
            .chars()
            .map(|c| {
                letter_name(c)
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| c.to_string())
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn handle_mixed(&self, abbrev: &str) -> String {
        abbrev
            .to_lowercase()
            .chars()
            .map(|c| {
                if let Some(pronunciation) = letter_name(c) {
                    pronunciation.to_string()
                } else if let Some(pronunciation) = digit_name(c) {
                    pronunciation.to_string()
                } else if c == '/' {
                    "слэш".to_string()
                } else if c == '\\' {
                    "бэкслэш".to_string()
                } else if c == '.' {
                    "точка".to_string()
                } else {
                    c.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl Default for AbbreviationNormalizer {
    fn default() -> Self {
        Self::new()
    }
}

pub fn as_word() -> &'static HashMap<&'static str, &'static str> {
    &AS_WORD
}

pub fn special_cases() -> &'static HashMap<&'static str, &'static str> {
    &SPECIAL_CASES
}

/// Whether an all-uppercase token is word-like enough to be read with the
/// digraph transliteration instead of being spelled letter by letter.
///
/// Spelling is the fallback for unknown abbreviations, but it is unreadable for
/// long vowel-rich tokens ("DEVELOPER", "JAVASCRIPT"). The threshold is one
/// vowel per four letters with "y" counted as a vowel ("SYSTEM", "SYNTAX"), and
/// at least five letters so the short-abbreviation class ("API", "GPU", "JSON")
/// stays spelled. Consonant-only tokens ("HTML", "SQL") can never qualify.
pub fn is_word_like(token: &str) -> bool {
    if token.chars().count() < 5 {
        return false;
    }
    let vowels = token
        .chars()
        .filter(|c| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y'))
        .count();
    vowels * 4 >= token.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_case::test_case;

    fn normalizer() -> AbbreviationNormalizer {
        AbbreviationNormalizer::new()
    }

    #[test_case("JSON" => "джейсон"; "json")]
    #[test_case("YAML" => "ямл"; "yaml")]
    #[test_case("TOML" => "томл"; "toml")]
    #[test_case("REST" => "рест"; "rest")]
    #[test_case("AJAX" => "эйджакс"; "ajax")]
    #[test_case("CRUD" => "крад"; "crud")]
    #[test_case("CORS" => "корс"; "cors")]
    #[test_case("OAuth" => "о аус"; "oauth")]
    #[test_case("GIF" => "гиф"; "gif")]
    #[test_case("JPEG" => "джейпег"; "jpeg")]
    #[test_case("PNG" => "пи эн джи"; "png_spelled_out")]
    #[test_case("RAM" => "рам"; "ram")]
    #[test_case("ROM" => "ром"; "rom")]
    #[test_case("LAN" => "лан"; "lan")]
    #[test_case("WAN" => "ван"; "wan")]
    #[test_case("SPA" => "спа"; "spa")]
    #[test_case("DOM" => "дом"; "dom")]
    #[test_case("GUI" => "гуи"; "gui")]
    #[test_case("IMAP" => "ай мап"; "imap")]
    #[test_case("POP" => "поп"; "pop")]
    fn as_word_lookup(input: &str) -> String {
        normalizer().normalize(input)
    }

    #[test_case("HTTP/2" => "эйч ти ти пи слэш два"; "http-slash-two")]
    #[test_case("HTTP" => "эйч ти ти пи"; "http")]
    #[test_case("HTTPS" => "эйч ти ти пи эс"; "https")]
    #[test_case("HTML" => "эйч ти эм эл"; "html")]
    #[test_case("CSS" => "си эс эс"; "css")]
    #[test_case("XML" => "икс эм эл"; "xml")]
    #[test_case("URL" => "ю ар эл"; "url")]
    #[test_case("URI" => "ю ар ай"; "uri")]
    #[test_case("API" => "эй пи ай"; "api")]
    #[test_case("SDK" => "эс ди кей"; "sdk")]
    #[test_case("CLI" => "си эл ай"; "cli")]
    #[test_case("IDE" => "ай ди и"; "ide")]
    #[test_case("SSL" => "эс эс эл"; "ssl")]
    #[test_case("TLS" => "ти эл эс"; "tls")]
    #[test_case("SSH" => "эс эс эйч"; "ssh")]
    #[test_case("VPN" => "ви пи эн"; "vpn")]
    #[test_case("JWT" => "джей дабл ю ти"; "jwt")]
    #[test_case("XSS" => "икс эс эс"; "xss")]
    #[test_case("CSRF" => "си эс ар эф"; "csrf")]
    #[test_case("TCP" => "ти си пи"; "tcp")]
    #[test_case("UDP" => "ю ди пи"; "udp")]
    #[test_case("FTP" => "эф ти пи"; "ftp")]
    #[test_case("DNS" => "ди эн эс"; "dns")]
    #[test_case("SMTP" => "эс эм ти пи"; "smtp")]
    #[test_case("IP" => "ай пи"; "ip")]
    #[test_case("CPU" => "си пи ю"; "cpu")]
    #[test_case("GPU" => "джи пи ю"; "gpu")]
    #[test_case("SSD" => "эс эс ди"; "ssd")]
    #[test_case("HDD" => "эйч ди ди"; "hdd")]
    #[test_case("USB" => "ю эс би"; "usb")]
    #[test_case("HDMI" => "эйч ди эм ай"; "hdmi")]
    #[test_case("UI" => "ю ай"; "ui")]
    #[test_case("UX" => "ю икс"; "ux")]
    #[test_case("CI" => "си ай"; "ci")]
    #[test_case("CD" => "си ди"; "cd")]
    #[test_case("AI" => "эй ай"; "ai")]
    #[test_case("ML" => "эм эл"; "ml")]
    #[test_case("NLP" => "эн эл пи"; "nlp")]
    #[test_case("CV" => "си ви"; "cv")]
    #[test_case("SQL" => "эс кью эл"; "sql")]
    #[test_case("ORM" => "о ар эм"; "orm")]
    #[test_case("MVC" => "эм ви си"; "mvc")]
    #[test_case("MVP" => "эм ви пи"; "mvp")]
    #[test_case("IoT" => "ай о ти"; "iot_special_case")]
    #[test_case("SSR" => "эс эс ар"; "ssr")]
    #[test_case("SSG" => "эс эс джи"; "ssg")]
    #[test_case("CSR" => "си эс ар"; "csr")]
    #[test_case("PWA" => "пи дабл ю эй"; "pwa")]
    #[test_case("SVG" => "эс ви джи"; "svg")]
    fn spelled_out(input: &str) -> String {
        normalizer().normalize(input)
    }

    #[test_case("A" => "эй"; "a")]
    #[test_case("B" => "би"; "b")]
    #[test_case("C" => "си"; "c")]
    #[test_case("D" => "ди"; "d")]
    #[test_case("E" => "и"; "e")]
    #[test_case("F" => "эф"; "f")]
    #[test_case("G" => "джи"; "g")]
    #[test_case("H" => "эйч"; "h")]
    #[test_case("I" => "ай"; "i")]
    #[test_case("J" => "джей"; "j")]
    #[test_case("K" => "кей"; "k")]
    #[test_case("L" => "эл"; "l")]
    #[test_case("M" => "эм"; "m")]
    #[test_case("N" => "эн"; "n")]
    #[test_case("O" => "о"; "o")]
    #[test_case("P" => "пи"; "p")]
    #[test_case("Q" => "кью"; "q")]
    #[test_case("R" => "ар"; "r")]
    #[test_case("S" => "эс"; "s")]
    #[test_case("T" => "ти"; "t")]
    #[test_case("U" => "ю"; "u")]
    #[test_case("V" => "ви"; "v")]
    #[test_case("W" => "дабл ю"; "w")]
    #[test_case("X" => "икс"; "x")]
    #[test_case("Y" => "вай"; "y")]
    #[test_case("Z" => "зет"; "z")]
    fn letter(input: &str) -> String {
        normalizer().normalize(input)
    }

    #[test_case("json" => "джейсон"; "json_lowercase")]
    #[test_case("Json" => "джейсон"; "json_mixed_case")]
    #[test_case("api" => "эй пи ай"; "api_lowercase")]
    #[test_case("Api" => "эй пи ай"; "api_mixed_case")]
    fn case_insensitive(input: &str) -> String {
        normalizer().normalize(input)
    }

    #[test_case("XYZ" => "икс вай зет"; "xyz")]
    #[test_case("ABC" => "эй би си"; "abc")]
    #[test_case("QRS" => "кью ар эс"; "qrs")]
    #[test_case("WXYZ" => "дабл ю икс вай зет"; "wxyz")]
    fn unknown_abbreviation(input: &str) -> String {
        normalizer().normalize(input)
    }

    #[test_case("iOS" => "ай оу эс"; "ios")]
    #[test_case("macOS" => "мак оу эс"; "macos")]
    #[test_case("DevOps" => "девопс"; "devops")]
    #[test_case("GraphQL" => "граф кью эл"; "graphql")]
    fn special_case(input: &str) -> String {
        normalizer().normalize(input)
    }

    #[test_case("" => ""; "empty_string")]
    fn edge_case(input: &str) -> String {
        normalizer().normalize(input)
    }

    // --- Shared letter-name table (#120) ---

    #[test]
    fn letter_names_match_code_spelling() {
        // One shared table: abbreviations and code identifiers read the
        // same letter identically ("x" and "X" both → "икс").
        for c in 'a'..='z' {
            let s = c.to_string();
            assert_eq!(
                normalizer().normalize(&s),
                super::super::code::CodeIdentifierNormalizer::spell_abbreviation(&s),
                "letter {c} differs between abbreviation and code spelling"
            );
        }
    }

    #[test]
    fn test_as_word_accessible() {
        let map = as_word();
        assert_eq!(map.get("json"), Some(&"джейсон"));
        assert_eq!(map.get("api"), None); // api is spelled out, not in AS_WORD
    }

    #[test]
    fn head_reads_as_a_word() {
        // Git's `HEAD` is a word in jargon; spelling the four letters would
        // skip the reading the curated English table already knows.
        assert_eq!(normalizer().normalize("HEAD"), "хээд");
    }
    // --- Word-like all-caps calibration (#290) ---

    #[test_case("DEVELOPER"; "developer")]
    #[test_case("LINUX"; "linux")]
    #[test_case("UBUNTU"; "ubuntu")]
    #[test_case("WINDOWS"; "windows")]
    #[test_case("JAVASCRIPT"; "javascript")]
    #[test_case("SYSTEM"; "y counts as a vowel")]
    #[test_case("BROWSER"; "browser")]
    fn word_like_tokens_read_as_words(token: &str) {
        assert!(is_word_like(token), "{token} should be read as a word");
    }

    #[test_case("API"; "api too short")]
    #[test_case("HTML"; "no vowels")]
    #[test_case("SQL"; "no vowels, short")]
    #[test_case("JSON"; "four letters")]
    #[test_case("GPU"; "gpu too short")]
    #[test_case("JWT"; "jwt too short, no vowels")]
    #[test_case("NGINX"; "nginx one vowel in five")]
    #[test_case("SPARK"; "spark one vowel in five")]
    fn vowel_poor_or_short_tokens_stay_spelled(token: &str) {
        assert!(
            !is_word_like(token),
            "{token} should keep the letter-by-letter reading"
        );
    }

    #[test]
    fn word_like_threshold_is_one_vowel_per_four_letters() {
        // TERRAFORM is 3 vowels in 9 letters (above the line); SHRUB is 1 in
        // 5 and TMUX is four letters, so both stay below it.
        assert!(is_word_like("TERRAFORM"));
        assert!(!is_word_like("SHRUB"));
        assert!(!is_word_like("TMUX"));
    }

    #[test]
    fn reads_as_word_keeps_curated_abbreviation_tables() {
        let n = normalizer();
        // MACOS and DEVOPS are word-like by the letter counts but curated, so
        // they must be spelled/served from the tables, not transliterated.
        assert!(is_word_like("MACOS"));
        assert!(!n.reads_as_word("MACOS"));
        assert!(is_word_like("DEVOPS"));
        assert!(!n.reads_as_word("DEVOPS"));
    }
}
