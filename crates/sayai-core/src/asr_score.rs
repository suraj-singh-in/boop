//! Scoring speech-to-text output against a reference (T-171).
//!
//! Hinglish has no single spelling, so Roman comparisons fold common variants
//! (`nahin`/`nahi`, `theek`/`thik`) while real word errors still count.

/// Which script the comparison is in; Roman applies the spelling-variant folding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Devanagari,
    Roman,
    /// Roman compared by consonant skeleton ([`roman_skeleton`]): also forgives
    /// romanisation styles (ham/hum, karen/karein, lie/liye). A lower bound on the
    /// real error rate (it also merges words that differ only in vowels, file = fill);
    /// [`Script::Roman`] is the upper bound.
    RomanLoose,
}

/// Word-level error count against a reference of a given length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WordErrors {
    pub errors: usize,
    pub reference_words: usize,
}

impl WordErrors {
    /// errors / reference_words. An empty reference gives 0.0 for an empty
    /// hypothesis and 1.0 otherwise, so extra output is never scored as perfect.
    pub fn rate(&self) -> f64 {
        if self.reference_words == 0 {
            return if self.errors == 0 { 0.0 } else { 1.0 };
        }
        self.errors as f64 / self.reference_words as f64
    }

    /// Sum of two scores, for corpus-level WER (total errors / total words).
    /// A named method (not `std::ops::Add`) is the interface the benchmark uses.
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, other: WordErrors) -> WordErrors {
        WordErrors {
            errors: self.errors + other.errors,
            reference_words: self.reference_words + other.reference_words,
        }
    }
}

/// Removes tags and punctuation, lowercases, folds Devanagari nukta and
/// chandrabindu, and splits on whitespace. Digits are kept.
pub fn normalize_words(text: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        if in_tag {
            if c == '>' {
                in_tag = false;
            }
            continue;
        }
        match c {
            '<' => in_tag = true,
            // En/em dashes separate words even when written without spaces.
            '\u{2013}' | '\u{2014}' => cleaned.push(' '),
            // Apostrophes and the nukta join: "don't" stays one word.
            '\'' | '\u{2018}' | '\u{2019}' | '\u{093C}' => {}
            // Other punctuation separates words ("file/save", "4.5", "हैं।अब").
            '\u{0964}' | '\u{0965}' | '\u{2026}' | '\u{201C}' | '\u{201D}' => cleaned.push(' '),
            c if c.is_ascii_punctuation() => cleaned.push(' '),
            '\u{0901}' => cleaned.push('\u{0902}'),
            // Precomposed nukta letters fold to their base letter.
            '\u{0958}' => cleaned.push('\u{0915}'),
            '\u{0959}' => cleaned.push('\u{0916}'),
            '\u{095A}' => cleaned.push('\u{0917}'),
            '\u{095B}' => cleaned.push('\u{091C}'),
            '\u{095C}' => cleaned.push('\u{0921}'),
            '\u{095D}' => cleaned.push('\u{0922}'),
            '\u{095E}' => cleaned.push('\u{092B}'),
            '\u{095F}' => cleaned.push('\u{092F}'),
            c => cleaned.extend(c.to_lowercase()),
        }
    }
    cleaned.split_whitespace().map(str::to_owned).collect()
}

fn is_vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u')
}

/// Folds one lowercase Roman word so common Hinglish spelling variants match.
/// Words with digits or non-Latin letters are returned unchanged.
pub fn roman_key(word: &str) -> String {
    if word.is_empty() || !word.chars().all(|c| c.is_ascii_lowercase()) {
        return word.to_owned();
    }
    let folded = word
        .replace("ee", "i")
        .replace("oo", "u")
        .replace('w', "v")
        .replace('q', "k")
        .replace('z', "j")
        .replace("ph", "f");

    let mut chars: Vec<char> = Vec::with_capacity(folded.len());
    for c in folded.chars() {
        if chars.last() != Some(&c) {
            chars.push(c);
        }
    }

    // Nasal endings (nahin/nahi, hain/hai) are written inconsistently; two-letter
    // words like "in" keep their n.
    let n = chars.len();
    if n > 2 && chars[n - 1] == 'n' && is_vowel(chars[n - 2]) {
        chars.pop();
    }
    let n = chars.len();
    if n > 2 && chars[n - 2] == 'y' && chars[n - 1] == 'e' {
        chars.truncate(n - 2);
        chars.push('e');
    }
    chars.into_iter().collect()
}

/// A Roman word's consonants after [`roman_key`] (vowels and y dropped after the first
/// letter). Words whose skeleton would be under two letters keep their key, so short
/// words stay apart (hai ≠ ho, ek ≠ ki).
pub fn roman_skeleton(word: &str) -> String {
    let key = roman_key(word);
    if !key.chars().all(|c| c.is_ascii_lowercase()) {
        return key;
    }
    let mut out = String::with_capacity(key.len());
    for (i, c) in key.chars().enumerate() {
        let keep = i == 0 || !matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
        if keep && !out.ends_with(c) {
            out.push(c);
        }
    }
    if out.chars().count() < 2 {
        key
    } else {
        out
    }
}

/// Word-level Levenshtein distance using two rows of memory.
fn edit_distance(a: &[String], b: &[String]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, wa) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, wb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(wa != wb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Word errors (substitutions + insertions + deletions) of `hypothesis`
/// against `reference`; Roman mode folds spelling variants first.
pub fn word_errors(reference: &str, hypothesis: &str, script: Script) -> WordErrors {
    let prepare = |text: &str| -> Vec<String> {
        let words = normalize_words(text);
        match script {
            Script::Roman => words.iter().map(|w| roman_key(w)).collect(),
            Script::RomanLoose => words.iter().map(|w| roman_skeleton(w)).collect(),
            Script::Devanagari => words,
        }
    };
    let reference = prepare(reference);
    let hypothesis = prepare(hypothesis);
    WordErrors {
        errors: edit_distance(&reference, &hypothesis),
        reference_words: reference.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roman(r: &str, h: &str) -> usize {
        word_errors(r, h, Script::Roman).errors
    }
    fn deva(r: &str, h: &str) -> usize {
        word_errors(r, h, Script::Devanagari).errors
    }

    #[test]
    fn identical_text_has_no_errors_and_counts_words() {
        let s = word_errors("one two three", "one two three", Script::Roman);
        assert_eq!(s.errors, 0);
        assert_eq!(s.reference_words, 3);
        assert_eq!(s.rate(), 0.0);
    }

    #[test]
    fn counts_substitution_insertion_deletion_once_each() {
        assert_eq!(deva("a b c", "a x c"), 1);
        assert_eq!(deva("a b c", "a b x c"), 1);
        assert_eq!(deva("a b c", "a c"), 1);
    }

    #[test]
    fn empty_reference_rates() {
        assert_eq!(word_errors("", "", Script::Roman).rate(), 0.0);
        assert_eq!(word_errors("", "a", Script::Roman).rate(), 1.0);
    }

    #[test]
    fn ignores_case_punctuation_and_tags() {
        assert_eq!(
            deva(
                "<hi-en> File और Save पर click करें।",
                "file और save पर click करें"
            ),
            0
        );
    }

    #[test]
    fn strips_star_danda_and_quotes() {
        assert_eq!(deva("*यह* है॥", "यह है"), 0);
        assert_eq!(deva("“hello”… ok", "hello ok"), 0);
        assert_eq!(normalize_words("a\u{2014}b"), vec!["a", "b"]);
    }

    #[test]
    fn folds_nukta_and_chandrabindu() {
        assert_eq!(deva("ज़रूर", "जरूर"), 0);
        assert_eq!(deva("हँ", "हं"), 0);
        assert_eq!(deva("\u{095B}रूर", "जरूर"), 0);
        assert_eq!(deva("जरूर", "ज़रूर नहीं"), 1);
    }

    #[test]
    fn roman_variants_match_only_in_roman_mode() {
        assert_eq!(roman("main nahin jaaunga", "mai nahi jaunga"), 0);
        assert!(deva("main nahin jaaunga", "mai nahi jaunga") > 0);
    }

    #[test]
    fn roman_sentence_variants_match() {
        assert_eq!(
            roman("theek hai, kal milte hain", "thik hai kal milte hai"),
            0
        );
    }

    #[test]
    fn real_error_stays_an_error() {
        assert_eq!(roman("kal milte hai", "aaj milte hai"), 1);
    }

    #[test]
    fn add_sums_and_rate_is_corpus_level() {
        let a = WordErrors {
            errors: 1,
            reference_words: 2,
        };
        let b = WordErrors {
            errors: 0,
            reference_words: 8,
        };
        let s = a.add(b);
        assert_eq!(
            s,
            WordErrors {
                errors: 1,
                reference_words: 10
            }
        );
        assert!((s.rate() - 0.1).abs() < 1e-12);
    }

    #[test]
    fn punctuation_separates_words_but_apostrophes_join() {
        assert_eq!(
            normalize_words("File/Save, 4.5"),
            ["file", "save", "4", "5"]
        );
        assert_eq!(normalize_words("don't हैं।अब"), ["dont", "हैं", "अब"]);
    }

    #[test]
    fn skeleton_forgives_romanisation_styles() {
        for (a, b) in [
            ("ham", "hum"),
            ("hamen", "humein"),
            ("karen", "karein"),
            ("chalie", "chaliye"),
            ("mukhy", "mukhya"),
            ("lie", "liye"),
            ("mainne", "maine"),
            ("dekhate", "dekhte"),
        ] {
            assert_eq!(roman_skeleton(a), roman_skeleton(b), "{a} vs {b}");
        }
    }

    #[test]
    fn skeleton_keeps_short_and_different_words_apart() {
        for (a, b) in [
            ("hai", "ho"),
            ("ek", "ki"),
            ("kal", "kab"),
            ("file", "save"),
            ("aaj", "kal"),
        ] {
            assert_ne!(roman_skeleton(a), roman_skeleton(b), "{a} vs {b}");
        }
    }

    #[test]
    fn loose_mode_scores_styles_as_equal_but_real_errors_count() {
        let r = "hum output dekhte hain";
        assert_eq!(
            word_errors(r, "ham output dekhate hain", Script::RomanLoose).errors,
            0
        );
        assert_eq!(
            word_errors(r, "ham output dekhate hain", Script::Roman).errors,
            2
        );
        assert_eq!(
            word_errors(r, "hum input dekhte hain", Script::RomanLoose).errors,
            1
        );
    }

    #[test]
    fn numbers_are_kept() {
        assert_eq!(roman("version 4", "version 5"), 1);
    }

    #[test]
    fn key_rule_ee_oo() {
        assert_eq!(roman_key("theek"), roman_key("thik"));
        assert_eq!(roman_key("bhool"), roman_key("bhul"));
    }

    #[test]
    fn key_rule_letter_swaps() {
        assert_eq!(roman_key("kawi"), roman_key("kavi"));
        assert_eq!(roman_key("zaroor"), roman_key("jarur"));
        assert_eq!(roman_key("qila"), roman_key("kila"));
        assert_eq!(roman_key("phir"), roman_key("fir"));
    }

    #[test]
    fn key_rule_collapse_runs() {
        assert_eq!(roman_key("accha"), roman_key("acha"));
        assert_eq!(roman_key("chhota"), roman_key("chota"));
        assert_eq!(roman_key("aap"), roman_key("ap"));
        assert_eq!(roman_key("kaam"), roman_key("kam"));
        assert_eq!(roman_key("bahut"), "bahut");
    }

    #[test]
    fn key_rule_final_n_after_vowel() {
        assert_eq!(roman_key("nahin"), roman_key("nahi"));
        assert_eq!(roman_key("hain"), roman_key("hai"));
        assert_eq!(roman_key("main"), roman_key("mai"));
        assert_eq!(roman_key("mein"), roman_key("mei"));
        assert_eq!(roman_key("in"), "in");
        assert_eq!(roman_key("on"), "on");
    }

    #[test]
    fn key_rule_final_ye() {
        assert_eq!(roman_key("gaye"), roman_key("gae"));
    }

    #[test]
    fn key_leaves_non_latin_and_digits_unchanged() {
        assert_eq!(roman_key("काम"), "काम");
        assert_eq!(roman_key("win10"), "win10");
    }

    #[test]
    fn key_keeps_different_words_different() {
        assert_ne!(roman_key("kam"), roman_key("kab"));
        assert_ne!(roman_key("hai"), roman_key("ho"));
        assert_ne!(roman_key("file"), roman_key("fill"));
    }
}
