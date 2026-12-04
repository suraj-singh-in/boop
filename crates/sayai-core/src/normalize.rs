//! Local transcript normalization (P0-13). Pure text clean-up; never changes words.

/// Non-speech tags whisper emits inside `[]` or `()`. Anything else in
/// brackets is the speaker's own words and is kept.
const ARTEFACT_TAGS: &[&str] = &[
    "blank_audio",
    "silence",
    "music",
    "applause",
    "laughter",
    "noise",
    "inaudible",
    "typing",
    "sound",
];

/// Words that mark a bracketed sound description, e.g. "(speaking in foreign language)",
/// "[upbeat music]", "(coughs)". Whisper writes these; people don't dictate them.
const ARTEFACT_WORDS: &[&str] = &[
    "foreign language",
    "music",
    "noise",
    "silence",
    "inaudible",
    "indistinct",
    "applause",
    "laugh",
    "cough",
    "sigh",
    "chatter",
    "no audio",
    "clears throat",
    "beep",
    "static",
];

fn is_artefact(inner: &str) -> bool {
    let trimmed = inner.trim();
    // [BLANK_AUDIO], [MUSIC], [NO SPEECH]: whisper's all-caps tags.
    if !trimmed.is_empty()
        && trimmed.chars().any(|c| c.is_ascii_uppercase())
        && trimmed
            .chars()
            .all(|c| c.is_ascii_uppercase() || c == '_' || c == ' ')
    {
        return true;
    }
    let lower = trimmed.to_lowercase();
    ARTEFACT_TAGS.contains(&lower.as_str()) || ARTEFACT_WORDS.iter().any(|w| lower.contains(w))
}

/// Replaces known artefact tags with a space so neighbouring words never fuse.
fn strip_artefacts(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < chars.len() {
        let close = match chars[i] {
            '[' => Some(']'),
            '(' => Some(')'),
            _ => None,
        };
        if let Some(close) = close {
            let end = chars[i + 1..]
                .iter()
                .position(|&c| c == close || c == '[' || c == '(')
                .filter(|&p| chars[i + 1 + p] == close);
            if let Some(p) = end {
                let inner: String = chars[i + 1..i + 1 + p].iter().collect();
                if is_artefact(&inner) {
                    out.push(' ');
                    i += p + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Removes a speaker-turn dash (`- ` or a lone `-`) at the start of a line.
fn strip_leading_dash(line: &str) -> &str {
    let line = line.trim_start();
    match line.strip_prefix('-') {
        Some(rest) if rest.is_empty() || rest.starts_with(char::is_whitespace) => rest,
        _ => line,
    }
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Drops a space that an artefact removal left before closing punctuation.
fn remove_space_before_punct(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let next_is_punct = matches!(chars.get(i + 1), Some('.' | ',' | '?' | '!' | ';' | ':'));
        if c == ' ' && next_is_punct && !out.is_empty() {
            continue;
        }
        out.push(c);
    }
    out
}

/// Inserts a space after `.?!` when a new capitalised word is glued on
/// ("done.Next"). Lowercase continuations ("example.com", "e.g.x"), digits
/// ("3.14") and ellipses are left alone.
fn space_after_sentence_end(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        out.push(c);
        if !matches!(c, '.' | '?' | '!') {
            continue;
        }
        let next_upper = chars.get(i + 1).is_some_and(|n| n.is_uppercase());
        let prev_ok = c != '.'
            || i.checked_sub(1)
                .and_then(|p| chars.get(p))
                .is_some_and(|p| p.is_lowercase() || p.is_ascii_digit());
        if next_upper && prev_ok {
            out.push(' ');
        }
    }
    out
}

/// Uppercases the first alphabetic character, unless the text starts with a
/// digit (e.g. "3 apples").
fn capitalize_first(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = false;
    for c in text.chars() {
        if !done && c.is_alphanumeric() {
            done = true;
            if c.is_alphabetic() {
                out.extend(c.to_uppercase());
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Cleans a raw whisper transcript. Words are never added, removed or reordered.
pub fn normalize_transcript(raw: &str) -> String {
    let without_tags = strip_artefacts(raw);
    let joined = without_tags
        .lines()
        .map(strip_leading_dash)
        .collect::<Vec<_>>()
        .join(" ");
    let collapsed = collapse_whitespace(&joined);
    let tight = remove_space_before_punct(&collapsed);
    capitalize_first(&space_after_sentence_end(&tight))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_gives_empty() {
        assert_eq!(normalize_transcript(""), "");
    }

    #[test]
    fn whitespace_only_gives_empty() {
        assert_eq!(normalize_transcript(" \t\n  "), "");
    }

    #[test]
    fn trims_edges() {
        assert_eq!(normalize_transcript("   hello world  "), "Hello world");
    }

    #[test]
    fn collapses_inner_whitespace() {
        assert_eq!(normalize_transcript("hello   \t world"), "Hello world");
    }

    #[test]
    fn newlines_become_spaces() {
        assert_eq!(
            normalize_transcript("hello\nworld\r\nagain"),
            "Hello world again"
        );
    }

    #[test]
    fn removes_blank_audio() {
        assert_eq!(normalize_transcript("[BLANK_AUDIO]"), "");
        assert_eq!(normalize_transcript("(speaking in foreign language)"), "");
        assert_eq!(
            normalize_transcript("[NO SPEECH] hi (coughs) there [upbeat music]"),
            "Hi there"
        );
        // The speaker's own bracketed words stay.
        assert_eq!(
            normalize_transcript("call me (after lunch)"),
            "Call me (after lunch)"
        );
        assert_eq!(normalize_transcript("see [section A]"), "See [section A]");
    }

    #[test]
    fn removes_parenthesised_music() {
        assert_eq!(normalize_transcript("(music) hello"), "Hello");
    }

    #[test]
    fn removes_spaced_silence_tag() {
        assert_eq!(normalize_transcript("[ Silence ] okay then"), "Okay then");
    }

    #[test]
    fn removes_tags_case_insensitively() {
        assert_eq!(
            normalize_transcript("hi (Applause) there [LAUGHTER]"),
            "Hi there"
        );
    }

    #[test]
    fn tag_in_middle_does_not_fuse_words() {
        assert_eq!(normalize_transcript("one[noise]two"), "One two");
    }

    #[test]
    fn tag_before_punctuation_leaves_no_gap() {
        assert_eq!(normalize_transcript("well (inaudible)."), "Well.");
    }

    #[test]
    fn keeps_other_parenthesised_text() {
        assert_eq!(
            normalize_transcript("see (see above) now"),
            "See (see above) now"
        );
    }

    #[test]
    fn keeps_other_bracketed_text() {
        assert_eq!(normalize_transcript("use [x] here"), "Use [x] here");
    }

    #[test]
    fn unclosed_bracket_is_kept() {
        assert_eq!(normalize_transcript("a (music b"), "A (music b");
    }

    #[test]
    fn removes_leading_dash() {
        assert_eq!(normalize_transcript("- hello there"), "Hello there");
    }

    #[test]
    fn removes_leading_dash_on_each_line() {
        assert_eq!(normalize_transcript("- hi\n- there"), "Hi there");
    }

    #[test]
    fn dash_after_removed_tag_is_stripped() {
        assert_eq!(normalize_transcript("[BLANK_AUDIO]\n- yes"), "Yes");
    }

    #[test]
    fn keeps_negative_numbers() {
        assert_eq!(normalize_transcript("-5 degrees"), "-5 degrees");
    }

    #[test]
    fn keeps_inner_hyphens() {
        assert_eq!(normalize_transcript("well-known fact"), "Well-known fact");
    }

    #[test]
    fn capitalizes_first_letter_only() {
        assert_eq!(
            normalize_transcript("hello iPhone world"),
            "Hello iPhone world"
        );
    }

    #[test]
    fn capitalizes_after_leading_quote() {
        assert_eq!(
            normalize_transcript("\"hello\" she said"),
            "\"Hello\" she said"
        );
    }

    #[test]
    fn leaves_leading_digit_alone() {
        assert_eq!(normalize_transcript("3 apples"), "3 apples");
    }

    #[test]
    fn adds_space_after_sentence_end() {
        assert_eq!(
            normalize_transcript("done.Next one?Yes!Go"),
            "Done. Next one? Yes! Go"
        );
    }

    #[test]
    fn keeps_decimals_and_domains() {
        assert_eq!(
            normalize_transcript("pi is 3.14 at example.com"),
            "Pi is 3.14 at example.com"
        );
    }

    #[test]
    fn keeps_abbreviations_and_ellipses() {
        assert_eq!(
            normalize_transcript("the U.S.A is big...Wait"),
            "The U.S.A is big...Wait"
        );
    }

    #[test]
    fn no_space_inserted_before_closing_quote() {
        assert_eq!(
            normalize_transcript("he said \"go.\" ok"),
            "He said \"go.\" ok"
        );
    }

    #[test]
    fn is_idempotent() {
        let once = normalize_transcript(" [BLANK_AUDIO] - hi.There  (music) ");
        assert_eq!(normalize_transcript(&once), once);
    }

    #[test]
    fn preserves_unicode_words() {
        assert_eq!(normalize_transcript("élan vital"), "Élan vital");
    }
}
