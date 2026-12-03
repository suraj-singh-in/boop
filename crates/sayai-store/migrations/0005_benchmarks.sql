CREATE TABLE model_benchmarks (
    id TEXT PRIMARY KEY,
    artifact_id TEXT NOT NULL REFERENCES model_installs(artifact_id) ON DELETE CASCADE,
    backend TEXT NOT NULL,
    audio_ms INTEGER NOT NULL,
    load_ms INTEGER NOT NULL,
    process_ms INTEGER NOT NULL,
    rtf REAL NOT NULL,
    peak_rss_bytes INTEGER,
    measured_at TEXT NOT NULL
);
