# Local Data Model

**Version:** 1.1 · 2026-12-03

SQLite is the source of truth for settings metadata, provider configs, model installs and history. Model weights and optional audio live on disk. Credentials live only in the OS credential store.

- Database file: `%APPDATA%\SayAI\sayai.db` (Tauri `app_data_dir`).
- Pragmas on open: `journal_mode=WAL`, `foreign_keys=ON`, `synchronous=NORMAL`, `busy_timeout=5000`.
- Migrations: `crates/sayai-store/migrations/NNNN_name.sql`, forward-only, each run in a transaction and recorded in `schema_migrations`. The app refuses to start (with a clear error) if the DB is from a newer version.
- Times: ISO 8601 UTC text. IDs: UUID v7 text. Booleans: INTEGER 0/1.

## Tables

### `schema_migrations`
| Column | Type | Notes |
|---|---|---|
| version | INTEGER PRIMARY KEY | e.g. 1, 2, 3 |
| name | TEXT NOT NULL | file name |
| applied_at | TEXT NOT NULL | |

### `app_settings`
| Column | Type | Notes |
|---|---|---|
| key | TEXT PRIMARY KEY | MVP uses a single key `app` holding the full `AppSettings` JSON |
| value_json | TEXT NOT NULL | Non-secret preferences only |
| updated_at | TEXT NOT NULL | |

### `provider_configs`
| Column | Type | Notes |
|---|---|---|
| id | TEXT PRIMARY KEY | e.g. `whisper-local`, `groq-1`, `ollama`, `claude` |
| provider_type | TEXT NOT NULL CHECK (provider_type IN ('speech','ai')) | |
| kind | TEXT NOT NULL | `whisper_local`, `openai_compatible`, `anthropic`, `openai_compatible_chat` |
| display_name | TEXT NOT NULL | |
| config_json | TEXT NOT NULL | Non-secret fields only (base URL, model, preset) |
| secret_ref | TEXT | Name of the credential-vault entry, e.g. `sayai/provider/claude`. **Never the secret** |
| is_enabled | INTEGER NOT NULL DEFAULT 1 | |
| created_at / updated_at | TEXT NOT NULL | |

### `model_installs`
| Column | Type | Notes |
|---|---|---|
| artifact_id | TEXT PRIMARY KEY | catalogue ID |
| catalogue_version | TEXT NOT NULL | |
| runtime_id | TEXT NOT NULL | `whisper.cpp` |
| file_path | TEXT NOT NULL | absolute, canonicalized, inside a model root |
| size_bytes | INTEGER NOT NULL | |
| sha256 | TEXT NOT NULL | verified value |
| status | TEXT NOT NULL CHECK (status IN ('installed','missing','incompatible')) | |
| installed_at | TEXT NOT NULL | |
| last_verified_at | TEXT | |

### `model_benchmarks`
| Column | Type | Notes |
|---|---|---|
| id | TEXT PRIMARY KEY | |
| artifact_id | TEXT NOT NULL REFERENCES model_installs(artifact_id) ON DELETE CASCADE | |
| backend | TEXT NOT NULL | `cpu`/`vulkan`/`cuda` |
| audio_ms | INTEGER NOT NULL | |
| load_ms | INTEGER NOT NULL | |
| process_ms | INTEGER NOT NULL | |
| rtf | REAL NOT NULL | process_ms / audio_ms |
| peak_rss_bytes | INTEGER | nullable |
| measured_at | TEXT NOT NULL | |

### `download_jobs`
| Column | Type | Notes |
|---|---|---|
| id | TEXT PRIMARY KEY | |
| artifact_id | TEXT NOT NULL | |
| destination_root | TEXT NOT NULL | |
| state | TEXT NOT NULL | `ModelInstallState` |
| bytes_downloaded | INTEGER NOT NULL DEFAULT 0 | |
| total_bytes | INTEGER NOT NULL | |
| etag | TEXT | used for Range resume |
| error_code | TEXT | |
| created_at / updated_at | TEXT NOT NULL | |

On startup, jobs in non-terminal states become `failed` with `DOWNLOAD_INTERRUPTED` unless resumable (then the UI offers Resume).

### `capture_sessions`
| Column | Type | Notes |
|---|---|---|
| id | TEXT PRIMARY KEY | |
| mode | TEXT NOT NULL | `dictation`/`note`/`caption`/`command` |
| status | TEXT NOT NULL | final status |
| started_at | TEXT NOT NULL | |
| ended_at | TEXT | |
| input_device_name | TEXT | display name only |
| provider_id | TEXT NOT NULL | |
| model_id | TEXT | artifact ID or remote model name |
| processing_location | TEXT NOT NULL CHECK (processing_location IN ('local','cloud')) | |
| language | TEXT | |
| duration_ms | INTEGER | |
| insertion_outcome | TEXT | dictation only |
| target_app | TEXT | process name of the focused app (e.g. `notepad.exe`); setting to disable |
| audio_file_path | TEXT | only if audio retention is on |

### `transcripts`
| Column | Type | Notes |
|---|---|---|
| id | TEXT PRIMARY KEY | |
| session_id | TEXT NOT NULL REFERENCES capture_sessions(id) ON DELETE CASCADE | |
| raw_text | TEXT NOT NULL | provider output |
| normalized_text | TEXT NOT NULL | |
| polished_text | TEXT | Auto-polish output |
| edited_text | TEXT | user edits |
| word_count | INTEGER NOT NULL | of display text |
| created_at / updated_at | TEXT NOT NULL | |

### `transcript_segments`
| Column | Type | Notes |
|---|---|---|
| id | TEXT PRIMARY KEY | |
| transcript_id | TEXT NOT NULL REFERENCES transcripts(id) ON DELETE CASCADE | |
| sequence | INTEGER NOT NULL | |
| text | TEXT NOT NULL | |
| start_ms / end_ms | INTEGER | |
| speaker_id | TEXT | |
| is_final | INTEGER NOT NULL DEFAULT 1 | |

### `notes`
| Column | Type | Notes |
|---|---|---|
| id | TEXT PRIMARY KEY | |
| session_id | TEXT REFERENCES capture_sessions(id) ON DELETE SET NULL | |
| title | TEXT NOT NULL | |
| body_markdown | TEXT NOT NULL DEFAULT '' | typed notes + inserted AI results |
| transcript_id | TEXT REFERENCES transcripts(id) ON DELETE SET NULL | the recorded transcript |
| created_at / updated_at | TEXT NOT NULL | |

### `ai_results`
| Column | Type | Notes |
|---|---|---|
| id | TEXT PRIMARY KEY | |
| source_type | TEXT NOT NULL CHECK (source_type IN ('transcript','note')) | |
| source_id | TEXT NOT NULL | |
| action | TEXT NOT NULL | `cleanup`/`summarize`/... |
| prompt_template | TEXT NOT NULL | `id@version` |
| instructions | TEXT | Rewrite/Custom |
| provider_id | TEXT NOT NULL | |
| model_id | TEXT NOT NULL | |
| processing_location | TEXT NOT NULL | |
| output_text | TEXT NOT NULL | |
| input_tokens / output_tokens | INTEGER | when returned |
| created_at | TEXT NOT NULL | |

Deleting a transcript or note deletes its `ai_results` (application-level cascade in the same transaction, because `source_id` is polymorphic).

### Full-text search
```sql
CREATE VIRTUAL TABLE search_index USING fts5(
  kind UNINDEXED,        -- 'transcript' | 'note'
  ref_id UNINDEXED,
  title,
  body,
  tokenize = 'unicode61 remove_diacritics 2'
);
```
Maintained by the repository layer on insert/update/delete (not triggers, to keep the logic testable). `search_history(query)` uses `MATCH` with prefix queries (`term*`) and `bm25()` ranking, paginated 50 per page.

## Indexes
- `capture_sessions(started_at DESC)`
- `capture_sessions(mode, started_at DESC)`
- `transcripts(session_id)`
- `transcript_segments(transcript_id, sequence)`
- `notes(updated_at DESC)`
- `ai_results(source_type, source_id, created_at DESC)`
- `download_jobs(state)`

## Retention rules
- `retention.history = 'none'`: dictation transcripts are not persisted (the session row is kept without text for diagnostics, or not at all — decide in T-041; default: not at all). Notes are always kept until the user deletes them.
- `'30d'` / `'7d'`: a cleanup task runs at startup and every 6 hours, deleting dictation sessions older than the limit (notes excluded).
- Audio retention is off by default. When on, files live under `%APPDATA%\SayAI\audio\` (or a user-approved folder) and are deleted with their session.
- Deleting a model never deletes transcripts.
- No table stores API keys, bearer tokens or other secrets. A test dumps the whole DB after configuring providers and asserts the test key string is absent.
- SQLite encryption at rest is **not** in the MVP; documentation must not claim it.

## Migration plan
| # | File | Content |
|---|---|---|
| 1 | `0001_init.sql` | `schema_migrations`, `app_settings`, `provider_configs`, `model_installs`, `download_jobs` |
| 2 | `0002_history.sql` | `capture_sessions`, `transcripts`, `transcript_segments`, indexes |
| 3 | `0003_notes_ai.sql` | `notes`, `ai_results`, indexes |
| 4 | `0004_search.sql` | `search_index` FTS5 |
| 5 | `0005_benchmarks.sql` | `model_benchmarks` |
