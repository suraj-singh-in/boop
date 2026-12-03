//! Secret redaction for log output (defence in depth; see SECURITY_PRIVACY.md).
//!
//! Masks `sk-ant-…`, `sk-…`, `gsk_…`, `Bearer …` and `x-api-key: …` values,
//! keeping the recognisable prefix and the last 4 characters of the secret.

use std::borrow::Cow;

const MASK: &str = "****";
const MIN_PREFIX_SECRET: usize = 16;
const MIN_HEADER_SECRET: usize = 8;

fn is_token(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn is_bearer_token(b: u8) -> bool {
    is_token(b) || b == b'.'
}

fn starts_with_ci(hay: &[u8], needle: &[u8]) -> bool {
    hay.len() >= needle.len() && hay[..needle.len()].eq_ignore_ascii_case(needle)
}

/// Length of the run of bytes at the start of `s` satisfying `pred`.
fn run_len(s: &[u8], pred: fn(u8) -> bool) -> usize {
    s.iter().take_while(|b| pred(**b)).count()
}

/// Appends `****` plus the last 4 bytes of `secret` (all ASCII) to `out`.
fn push_mask(out: &mut String, secret: &str) {
    out.push_str(MASK);
    if secret.len() >= 8 {
        out.push_str(&secret[secret.len() - 4..]);
    }
}

/// Tries to match a secret at byte `i`. Returns `(end, replacement)`.
fn match_at(input: &str, i: usize) -> Option<(usize, String)> {
    let bytes = input.as_bytes();
    let rest = &bytes[i..];
    let boundary = i == 0 || !is_token(bytes[i - 1]);

    if boundary {
        for prefix in ["sk-ant-", "sk-", "gsk_"] {
            if rest.starts_with(prefix.as_bytes()) {
                let n = run_len(rest, is_token);
                let secret = &input[i + prefix.len()..i + n];
                if secret.len() >= MIN_PREFIX_SECRET {
                    let mut out = String::from(prefix);
                    push_mask(&mut out, secret);
                    return Some((i + n, out));
                }
            }
        }
    }

    let word_boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
    if word_boundary && starts_with_ci(rest, b"bearer") {
        let mut j = 6;
        let spaces = run_len(&rest[j..], |b| b == b' ');
        if spaces > 0 {
            j += spaces;
            let mut n = run_len(&rest[j..], is_bearer_token);
            while n > 0 && rest[j + n - 1] == b'.' {
                n -= 1;
            }
            if n >= MIN_HEADER_SECRET {
                let mut out = input[i..i + j].to_string();
                push_mask(&mut out, &input[i + j..i + j + n]);
                return Some((i + j + n, out));
            }
        }
    }

    if boundary && starts_with_ci(rest, b"x-api-key") {
        let mut j = 9;
        if rest.get(j) == Some(&b'"') {
            j += 1;
        }
        j += run_len(&rest[j..], |b| b == b' ');
        if matches!(rest.get(j), Some(b':') | Some(b'=')) {
            j += 1;
            j += run_len(&rest[j..], |b| b == b' ');
            if rest.get(j) == Some(&b'"') {
                j += 1;
            }
            let n = run_len(&rest[j..], is_token);
            if n >= MIN_HEADER_SECRET {
                let mut out = input[i..i + j].to_string();
                push_mask(&mut out, &input[i + j..i + j + n]);
                return Some((i + j + n, out));
            }
        }
    }
    None
}

/// Masks API keys and bearer tokens in `input`.
///
/// Returns `Cow::Borrowed` when nothing was redacted.
pub fn redact(input: &str) -> Cow<'_, str> {
    let bytes = input.as_bytes();
    let mut out: Option<String> = None;
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        // Matches always start on an ASCII byte, so `i` is a char boundary.
        if bytes[i].is_ascii() {
            if let Some((end, rep)) = match_at(input, i) {
                let buf = out.get_or_insert_with(|| String::with_capacity(input.len()));
                buf.push_str(&input[last..i]);
                buf.push_str(&rep);
                last = end;
                i = end;
                continue;
            }
        }
        i += 1;
    }
    match out {
        Some(mut buf) => {
            buf.push_str(&input[last..]);
            Cow::Owned(buf)
        }
        None => Cow::Borrowed(input),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANT: &str = "sk-ant-api03-AbCdEfGhIjKlMnOpQrStwxyz";

    #[test]
    fn masks_anthropic_key() {
        assert_eq!(redact(ANT), "sk-ant-****wxyz");
    }

    #[test]
    fn masks_openai_key() {
        assert_eq!(
            redact("key sk-proj1234567890abcdefWXYZ ok"),
            "key sk-****WXYZ ok"
        );
    }

    #[test]
    fn masks_groq_key() {
        assert_eq!(redact("gsk_abcdefghijklmnop1234"), "gsk_****1234");
    }

    #[test]
    fn masks_bearer_token() {
        assert_eq!(
            redact("Authorization: Bearer abc123def456ghi789"),
            "Authorization: Bearer ****i789"
        );
        assert_eq!(
            redact("bearer   eyJhbGci.eyJzdWIi.sig12345"),
            "bearer   ****2345"
        );
    }

    #[test]
    fn masks_x_api_key_header() {
        assert_eq!(redact("x-api-key: abcdefgh12345678"), "x-api-key: ****5678");
        assert_eq!(redact("X-API-Key=abcdefgh12345678"), "X-API-Key=****5678");
    }

    #[test]
    fn masks_multiple_keys_on_one_line() {
        let line = format!("a={ANT} b=gsk_abcdefghijklmnop1234 c=Bearer tok12345678");
        assert_eq!(
            redact(&line),
            "a=sk-ant-****wxyz b=gsk_****1234 c=Bearer ****5678"
        );
    }

    #[test]
    fn masks_key_inside_json() {
        assert_eq!(
            redact(r#"{"apiKey":"sk-abcdefghijklmnopqrst1234","n":1}"#),
            r#"{"apiKey":"sk-****1234","n":1}"#
        );
    }

    #[test]
    fn masks_key_in_url_query() {
        assert_eq!(
            redact("https://x.test/v1?key=gsk_abcdefghijklmnop1234&a=b"),
            "https://x.test/v1?key=gsk_****1234&a=b"
        );
    }

    #[test]
    fn no_false_positives() {
        for s in [
            "task-list",
            "sk-ate",
            "Bearer of bad news",
            "risk-free",
            "sk-abc",
            "gsk_x",
            "the disk-based cache",
            "x-api-key is required",
        ] {
            let r = redact(s);
            assert!(matches!(r, Cow::Borrowed(_)), "{s}");
            assert_eq!(r, s);
        }
    }

    #[test]
    fn handles_non_ascii_around_key() {
        assert_eq!(
            redact("héllo ключ→gsk_abcdefghijklmnop1234 日本語"),
            "héllo ключ→gsk_****1234 日本語"
        );
    }

    #[test]
    fn is_idempotent() {
        let input = format!("{ANT} Bearer abcdefgh12345678 gsk_abcdefghijklmnop1234");
        let once = redact(&input);
        let twice = redact(&once);
        assert_eq!(once, twice);
        assert!(matches!(twice, Cow::Borrowed(_)));
    }

    #[test]
    fn borrowed_when_no_match() {
        assert!(matches!(redact("plain text"), Cow::Borrowed("plain text")));
        assert!(matches!(redact(""), Cow::Borrowed("")));
    }

    #[test]
    fn trailing_period_not_part_of_bearer_token() {
        assert_eq!(redact("Bearer abcdefgh12345678."), "Bearer ****5678.");
    }
}
