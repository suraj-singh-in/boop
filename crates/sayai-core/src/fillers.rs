//! Filler-word removal (T-100). Pure text clean-up for dictation.

/// Filler words removed when they stand alone (case-insensitive).
pub const FILLERS: &[&str] = &[
    "um", "umm", "uh", "uhh", "uhm", "erm", "er", "hmm", "hm", "mm", "ah",
];

/// Punctuation that may trail a word inside a whitespace-delimited chunk.
fn is_trailing_punct(c: char) -> bool {
    matches!(c, ',' | '.' | '!' | '?' | '…' | ';' | ':')
}

/// Splits a chunk into (word core, trailing punctuation).
fn split_chunk(chunk: &str) -> (&str, &str) {
    let core = chunk.trim_end_matches(is_trailing_punct);
    (core, &chunk[core.len()..])
}

/// True when the chunk core is exactly a filler word (e.g. "Um" in "Um,").
fn is_filler_chunk(chunk: &str) -> bool {
    let (core, _) = split_chunk(chunk);
    if core.is_empty() {
        return false;
    }
    let lower = core.to_lowercase();
    FILLERS.contains(&lower.as_str())
}

/// Drops a leading comma and a following ellipsis from the punctuation that trailed a filler.
fn strip_filler_suffix(suffix: &str) -> &str {
    let mut rest = suffix;
    if let Some(r) = rest.strip_prefix(',') {
        rest = r;
    }
    if let Some(r) = rest.strip_prefix('…') {
        rest = r;
    } else if rest.starts_with("...") {
        rest = rest.trim_start_matches('.');
    }
    rest
}

fn capitalize_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn ends_sentence(chunk: &str) -> bool {
    matches!(chunk.chars().last(), Some('.' | '!' | '?'))
}

/// Appends punctuation left over after a filler to the previous chunk (dropping a dangling comma).
fn attach_suffix(out: &mut Vec<String>, suffix: &str) {
    match out.last_mut() {
        Some(last) => {
            if last.ends_with(',') {
                last.pop();
            }
            last.push_str(suffix);
        }
        None => out.push(suffix.to_string()),
    }
}

/// Removes standalone filler words and repairs spacing, commas and capitals.
pub fn remove_fillers(text: &str) -> String {
    if !text.split_whitespace().any(is_filler_chunk) {
        return text.to_string();
    }

    let mut out: Vec<String> = Vec::new();
    let mut at_sentence_start = true;
    let mut capitalize_pending = false;

    for chunk in text.split_whitespace() {
        if is_filler_chunk(chunk) {
            let (_, suffix) = split_chunk(chunk);
            let rest = strip_filler_suffix(suffix);
            if at_sentence_start {
                capitalize_pending = true;
            }
            if !rest.is_empty() {
                attach_suffix(&mut out, rest);
                if matches!(rest.chars().last(), Some('.' | '!' | '?')) {
                    at_sentence_start = true;
                }
            }
            continue;
        }
        let word = if capitalize_pending {
            capitalize_first(chunk)
        } else {
            chunk.to_string()
        };
        capitalize_pending = false;
        at_sentence_start = ends_sentence(&word);
        out.push(word);
    }

    let mut result = String::new();
    for chunk in &out {
        let attaches = chunk.starts_with([',', '.', '!', '?']);
        if !result.is_empty() && !attaches {
            result.push(' ');
        }
        result.push_str(chunk);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leading_filler_with_comma() {
        assert_eq!(remove_fillers("Um, so we start"), "So we start");
    }

    #[test]
    fn middle_filler() {
        assert_eq!(
            remove_fillers("I think uh we should go"),
            "I think we should go"
        );
    }

    #[test]
    fn uppercase() {
        assert_eq!(remove_fillers("UH what"), "What");
    }

    #[test]
    fn after_sentence() {
        assert_eq!(remove_fillers("Done. Uh, next item"), "Done. Next item");
    }

    #[test]
    fn before_period() {
        assert_eq!(remove_fillers("We start, um."), "We start.");
    }

    #[test]
    fn keeps_words_containing_fillers() {
        let s = "umbrella hummus error ahead";
        assert_eq!(remove_fillers(s), s);
        assert_eq!(remove_fillers("Uhura said Hmmm"), "Uhura said Hmmm");
    }

    #[test]
    fn keeps_uh_huh() {
        assert_eq!(remove_fillers("uh-huh, sure"), "uh-huh, sure");
        assert_eq!(remove_fillers("hmm-hmm"), "hmm-hmm");
    }

    #[test]
    fn only_fillers() {
        assert_eq!(remove_fillers("um uh hmm"), "");
        assert_eq!(remove_fillers("Um..."), "");
    }

    #[test]
    fn unchanged_when_clean() {
        assert_eq!(remove_fillers("Hello  world"), "Hello  world");
        assert_eq!(remove_fillers(""), "");
    }

    #[test]
    fn ellipsis() {
        assert_eq!(remove_fillers("So um... yes"), "So yes");
        assert_eq!(remove_fillers("So um… yes"), "So yes");
    }

    #[test]
    fn devanagari() {
        assert_eq!(remove_fillers("नमस्ते um दोस्त"), "नमस्ते दोस्त");
        assert_eq!(remove_fillers("नमस्ते 😀 दोस्त"), "नमस्ते 😀 दोस्त");
    }

    #[test]
    fn multiple() {
        assert_eq!(
            remove_fillers("Um, I uh think, er, it works"),
            "I think, it works"
        );
    }

    #[test]
    fn filler_before_end_punctuation() {
        assert_eq!(remove_fillers("Is it done, um?"), "Is it done?");
        assert_eq!(remove_fillers("Great uh!"), "Great!");
    }

    #[test]
    fn capitalizes_after_question_mark() {
        assert_eq!(remove_fillers("Really? Um, yes"), "Really? Yes");
    }

    #[test]
    fn mid_sentence_filler_keeps_case() {
        assert_eq!(remove_fillers("so Um the Plan"), "so the Plan");
    }
}
