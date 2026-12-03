CREATE TABLE capture_sessions (
    id TEXT PRIMARY KEY,
    mode TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT,
    input_device_name TEXT,
    provider_id TEXT NOT NULL,
    model_id TEXT,
    processing_location TEXT NOT NULL CHECK (processing_location IN ('local','cloud')),
    language TEXT,
    duration_ms INTEGER,
    insertion_outcome TEXT,
    target_app TEXT,
    audio_file_path TEXT
);

CREATE TABLE transcripts (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES capture_sessions(id) ON DELETE CASCADE,
    raw_text TEXT NOT NULL,
    normalized_text TEXT NOT NULL,
    polished_text TEXT,
    edited_text TEXT,
    word_count INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE transcript_segments (
    id TEXT PRIMARY KEY,
    transcript_id TEXT NOT NULL REFERENCES transcripts(id) ON DELETE CASCADE,
    sequence INTEGER NOT NULL,
    text TEXT NOT NULL,
    start_ms INTEGER,
    end_ms INTEGER,
    speaker_id TEXT,
    is_final INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX idx_capture_sessions_started ON capture_sessions(started_at DESC);
CREATE INDEX idx_capture_sessions_mode_started ON capture_sessions(mode, started_at DESC);
CREATE INDEX idx_transcripts_session ON transcripts(session_id);
CREATE INDEX idx_transcript_segments_transcript_seq ON transcript_segments(transcript_id, sequence);
