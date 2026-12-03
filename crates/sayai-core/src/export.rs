//! Transcript exporters: TXT, Markdown, JSON, SRT and WebVTT.

use crate::domain::{TranscriptDocument, TranscriptSegment};
use crate::error::{ErrorCode, SayAIError};

/// Metadata shown at the top of a Markdown export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportMeta {
    pub created_at: String,
    pub language: Option<String>,
    pub provider_id: String,
    pub model_id: Option<String>,
}

fn invalid(msg: impl Into<String>) -> SayAIError {
    SayAIError::new(ErrorCode::InvalidExport, msg)
}

/// Plain text: the display text plus a trailing newline.
pub fn to_txt(doc: &TranscriptDocument) -> String {
    format!("{}\n", doc.display_text())
}

/// Format milliseconds as `HH:MM:SS<sep>mmm` (hours unbounded).
fn format_timestamp(ms: u64, sep: char) -> String {
    let millis = ms % 1000;
    let total_secs = ms / 1000;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = total_secs / 3600;
    format!("{hours:02}:{mins:02}:{secs:02}{sep}{millis:03}")
}

/// Short marker for Markdown: `MM:SS`, or `HH:MM:SS` from one hour.
fn short_marker(ms: u64) -> String {
    let total_secs = ms / 1000;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = total_secs / 3600;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Markdown: title, metadata bullets, then one paragraph per segment.
pub fn to_markdown(title: &str, meta: &ExportMeta, segments: &[TranscriptSegment]) -> String {
    let mut out = format!("# {title}\n\n");
    out.push_str(&format!("- Created: {}\n", meta.created_at));
    if let Some(lang) = &meta.language {
        out.push_str(&format!("- Language: {lang}\n"));
    }
    out.push_str(&format!("- Provider: {}\n", meta.provider_id));
    if let Some(model) = &meta.model_id {
        out.push_str(&format!("- Model: {model}\n"));
    }
    out.push('\n');
    for seg in segments {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        match seg.start_ms {
            Some(ms) => out.push_str(&format!("**[{}]** {text}\n\n", short_marker(ms))),
            None => out.push_str(&format!("{text}\n\n")),
        }
    }
    out
}

/// Pretty JSON of the whole document (camelCase).
pub fn to_json(doc: &TranscriptDocument) -> Result<String, SayAIError> {
    serde_json::to_string_pretty(doc).map_err(|e| invalid(format!("JSON export failed: {e}")))
}

/// Cue text safe for SRT/VTT: a blank line ends a cue and `-->` marks a timing
/// line, so drop empty lines and break up arrows.
fn cue_text(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .replace("-->", "->")
}

/// Validated cues: (start_ms, end_ms, cue text), empty-text segments skipped.
fn cues(segments: &[TranscriptSegment]) -> Result<Vec<(u64, u64, String)>, SayAIError> {
    let mut out = Vec::new();
    for seg in segments {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        let (Some(start), Some(end)) = (seg.start_ms, seg.end_ms) else {
            return Err(invalid(
                "segment has no timestamps; cannot export subtitles",
            ));
        };
        if end < start {
            return Err(invalid("segment end time is before its start time"));
        }
        out.push((start, end, cue_text(text)));
    }
    Ok(out)
}

/// SubRip (`.srt`) export. Requires start and end times on every non-empty segment.
pub fn to_srt(segments: &[TranscriptSegment]) -> Result<String, SayAIError> {
    let mut out = String::new();
    for (i, (start, end, text)) in cues(segments)?.into_iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            format_timestamp(start, ','),
            format_timestamp(end, ','),
            text
        ));
    }
    Ok(out)
}

/// WebVTT (`.vtt`) export. Same rules as [`to_srt`].
pub fn to_vtt(segments: &[TranscriptSegment]) -> Result<String, SayAIError> {
    let mut out = String::from("WEBVTT\n\n");
    for (start, end, text) in cues(segments)? {
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            format_timestamp(start, '.'),
            format_timestamp(end, '.'),
            text
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ProcessingLocation;

    fn seg(seq: u32, text: &str, start: Option<u64>, end: Option<u64>) -> TranscriptSegment {
        TranscriptSegment {
            id: format!("g{seq}"),
            session_id: "s1".to_string(),
            sequence: seq,
            text: text.to_string(),
            start_ms: start,
            end_ms: end,
            speaker_id: None,
            confidence: None,
            is_final: true,
        }
    }

    fn two() -> Vec<TranscriptSegment> {
        vec![
            seg(0, "Hello world.", Some(0), Some(1500)),
            seg(1, "Second line.", Some(61_001), Some(3_600_000)),
        ]
    }

    fn doc() -> TranscriptDocument {
        TranscriptDocument {
            id: "d1".to_string(),
            session_id: "s1".to_string(),
            raw_text: "raw".to_string(),
            normalized_text: "Hello world.".to_string(),
            polished_text: None,
            edited_text: None,
            language: Some("en".to_string()),
            segments: two(),
            provider_id: "whisper".to_string(),
            model_id: Some("base".to_string()),
            processing_location: ProcessingLocation::Local,
            created_at: "2026-12-03T10:00:00Z".to_string(),
        }
    }

    fn meta() -> ExportMeta {
        ExportMeta {
            created_at: "2026-12-03T10:00:00Z".to_string(),
            language: Some("en".to_string()),
            provider_id: "whisper".to_string(),
            model_id: None,
        }
    }

    #[test]
    fn cue_text_cannot_break_cue_structure() {
        let segs = vec![seg(0, "a\n\n  b --> c", Some(0), Some(1000))];
        assert_eq!(
            to_srt(&segs).unwrap(),
            "1\n00:00:00,000 --> 00:00:01,000\na\nb -> c\n\n"
        );
        assert_eq!(
            to_vtt(&segs).unwrap(),
            "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\na\nb -> c\n\n"
        );
    }

    #[test]
    fn timestamp_edge_cases() {
        assert_eq!(format_timestamp(0, ','), "00:00:00,000");
        assert_eq!(format_timestamp(999, ','), "00:00:00,999");
        assert_eq!(format_timestamp(1000, '.'), "00:00:01.000");
        assert_eq!(format_timestamp(59_999, ','), "00:00:59,999");
        assert_eq!(format_timestamp(3_600_000, '.'), "01:00:00.000");
        assert_eq!(format_timestamp(360_000_000, ','), "100:00:00,000");
    }

    #[test]
    fn txt_uses_display_text_with_newline() {
        assert_eq!(to_txt(&doc()), "Hello world.\n");
    }

    #[test]
    fn srt_exact_output() {
        let expected = "1\n00:00:00,000 --> 00:00:01,500\nHello world.\n\n\
                        2\n00:01:01,001 --> 01:00:00,000\nSecond line.\n\n";
        assert_eq!(to_srt(&two()).unwrap(), expected);
    }

    #[test]
    fn vtt_exact_output() {
        let expected = "WEBVTT\n\n00:00:00.000 --> 00:00:01.500\nHello world.\n\n\
                        00:01:01.001 --> 01:00:00.000\nSecond line.\n\n";
        assert_eq!(to_vtt(&two()).unwrap(), expected);
    }

    #[test]
    fn missing_times_is_invalid_export() {
        let segs = vec![seg(0, "no times", None, None)];
        assert_eq!(to_srt(&segs).unwrap_err().code, ErrorCode::InvalidExport);
        assert_eq!(to_vtt(&segs).unwrap_err().code, ErrorCode::InvalidExport);
        let half = vec![seg(0, "half", Some(0), None)];
        assert_eq!(to_srt(&half).unwrap_err().code, ErrorCode::InvalidExport);
    }

    #[test]
    fn end_before_start_is_invalid_export() {
        let segs = vec![seg(0, "bad", Some(2000), Some(1000))];
        assert_eq!(to_srt(&segs).unwrap_err().code, ErrorCode::InvalidExport);
        assert_eq!(to_vtt(&segs).unwrap_err().code, ErrorCode::InvalidExport);
    }

    #[test]
    fn empty_text_segments_are_skipped() {
        let segs = vec![seg(0, "   ", None, None), seg(1, "kept", Some(0), Some(10))];
        assert_eq!(
            to_srt(&segs).unwrap(),
            "1\n00:00:00,000 --> 00:00:00,010\nkept\n\n"
        );
    }

    #[test]
    fn markdown_with_times() {
        let mut segs = two();
        segs[1].start_ms = Some(3_600_000);
        let md = to_markdown("My Note", &meta(), &segs);
        let expected = "# My Note\n\n- Created: 2026-12-03T10:00:00Z\n- Language: en\n\
                        - Provider: whisper\n\n\
                        **[00:00]** Hello world.\n\n**[01:00:00]** Second line.\n\n";
        assert_eq!(md, expected);
    }

    #[test]
    fn markdown_without_times() {
        let segs = vec![seg(0, "Plain text.", None, None)];
        let md = to_markdown("T", &meta(), &segs);
        assert!(md.ends_with("\n\nPlain text.\n\n"));
        assert!(!md.contains("**["));
    }

    #[test]
    fn json_round_trips() {
        let d = doc();
        let s = to_json(&d).unwrap();
        let back: TranscriptDocument = serde_json::from_str(&s).unwrap();
        assert_eq!(back, d);
        assert!(s.contains("\"providerId\""));
    }
}
