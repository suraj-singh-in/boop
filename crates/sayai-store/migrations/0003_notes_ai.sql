CREATE TABLE notes (
    id TEXT PRIMARY KEY,
    session_id TEXT REFERENCES capture_sessions(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    body_markdown TEXT NOT NULL DEFAULT '',
    transcript_id TEXT REFERENCES transcripts(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE ai_results (
    id TEXT PRIMARY KEY,
    source_type TEXT NOT NULL CHECK (source_type IN ('transcript','note')),
    source_id TEXT NOT NULL,
    action TEXT NOT NULL,
    prompt_template TEXT NOT NULL,
    instructions TEXT,
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    processing_location TEXT NOT NULL,
    output_text TEXT NOT NULL,
    input_tokens INTEGER,
    output_tokens INTEGER,
    created_at TEXT NOT NULL
);

CREATE INDEX idx_notes_updated ON notes(updated_at DESC);
CREATE INDEX idx_ai_results_source ON ai_results(source_type, source_id, created_at DESC);
