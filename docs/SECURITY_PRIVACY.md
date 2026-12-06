# Security, Privacy & Trust Requirements

**Version:** 1.1 · 2026-12-03

## 1. Objectives

- Prevent accidental disclosure of microphone audio and transcripts.
- Protect provider credentials.
- Prevent untrusted catalogue data from executing code or escaping the chosen folder.
- Make recording and cloud processing visible and user-controlled.
- Keep as little data as possible.

## 2. Data classification

| Data | Sensitivity | Default handling |
|---|---|---|
| Raw microphone audio | High | In memory only; never persisted for dictation unless audio retention is on |
| Transcript text, notes, AI results | High | Local SQLite; user-controlled retention |
| API keys | Critical | OS credential vault only |
| Hardware profile, benchmarks | Low/medium | Local only; no telemetry |
| Model weights | Public, licensed | User-chosen folder; source + license recorded |
| Logs | Medium | Redacted; no transcripts, audio, prompts or keys |
| Focused-app process name | Medium | Stored with dictation sessions; can be disabled |

## 3. Local-only enforcement

Local-only is a **policy in the Rust service layer** (`PolicyGate`, see `ARCHITECTURE.md` §6.3), not a UI toggle.

When on:
- Cloud STT providers cannot be selected or invoked (`LOCAL_ONLY_POLICY_BLOCKED`).
- Cloud AI providers cannot be invoked; Auto-polish with a cloud provider is skipped with a visible notice.
- Endpoints on `localhost`, `127.0.0.1` or `::1` (e.g. Ollama) count as local and stay allowed. Any other host, including LAN IPs, counts as cloud.
- No telemetry exists at all in the MVP. Model downloads remain possible only by explicit user action (they carry no user data); a future "Strict offline" setting blocks them too.
- Model download hosts: Hugging Face for the catalogue models, and Boop's own GitHub releases (github.com, redirecting to release-assets.githubusercontent.com) for the Hinglish model. Every file is checked against the SHA-256 pinned in the catalogue; redirects must stay HTTPS.
- Blocked features explain why and offer a local alternative.

Host classification uses the parsed URL host after DNS-independent checks (literal loopback names/IPs only). `localhost.example.com` is **not** local.

## 4. Secrets

- Stored with the `keyring` crate: Windows Credential Manager (service `Boop`, account = `secret_ref`, e.g. `provider/claude`). macOS Keychain and Linux Secret Service later.
- SQLite stores only `secret_ref`.
- The UI sends a key once (`set_secret`) and can afterwards only see whether one exists (`has_secret`) and a mask like `sk-ant-…a1b2` (last 4 characters computed in Rust at save time and stored as non-secret display metadata).
- Keys never appear in logs, crash reports, frontend persisted state, exports or error details. A `tracing` redaction layer masks patterns like `sk-…`, `gsk_…`, `Bearer …` as defence in depth.
- Keys are only sent to the configured provider's host over HTTPS (HTTP allowed only for loopback endpoints).
- If the credential vault is unavailable, Boop refuses to save keys (`SECRET_STORE_UNAVAILABLE`) rather than falling back to plaintext.

## 5. Audio and recording consent

- Recording indicator (overlay + tray icon) visible during every capture mode; it cannot be disabled while capturing.
- Cancel shortcut (Esc while overlay active, or click ✕) is always shown.
- No recording at launch, ever. No background capture outside a session.
- Notes and long captures require an explicit start and show elapsed time.
- Audio retention requires explicit opt-in and shows the storage folder.
- Command mode reads the selected text by copying it (Ctrl+C / Cmd+C) and then restores the user's clipboard. Windows clipboard history (Win+V) and cloud clipboard sync, when the user has them on, may still record that copy and the probe text, because the OS records every clipboard change. Paste-based insertion has the same property.
- Voice control (ADR-020): actions come from a fixed list. Apps open only from the OS app list. Win+R (Run) and Win+X (power menu) are refused, so a spoken phrase can't start an arbitrary program.

## 6. Network disclosure

Before first use of a cloud provider, a disclosure dialog shows: provider name and host, what is sent (audio clips for STT; transcript text for AI), why, and a link to the provider's privacy policy. The user must confirm once per provider. Each session/result records provider identity and processing location. Boop never fails over between local and cloud silently.

## 7. Model catalogue and downloads

- The catalogue is data, never instructions. Unknown fields are ignored; executable-looking fields are rejected by schema validation.
- HTTPS only. SHA-256 verification required; artifacts without a hash cannot be downloaded.
- File names validated against `^[A-Za-z0-9._-]{1,128}$`; final paths canonicalized and checked to be inside the model root; Windows reserved names (`CON`, `NUL`, …) rejected.
- Downloaded files are only ever opened as model data by whisper.cpp; never executed.
- License and source shown before download.
- Remote catalogue updates (P1) require an Ed25519 signature checked against a public key compiled into the app.

## 8. AI prompt safety

- AI actions only transform user-selected text. The MVP never executes generated commands or calls tools.
- Transcript text is wrapped in delimiters and the system prompt instructs the model to treat it as content. Output is displayed as text (Markdown rendered without raw HTML).
- Future agent features require per-tool permission scopes, previews, confirmation for consequential actions and an audit log.

## 9. Threat model

| Threat | Mitigation |
|---|---|
| API key exposed in logs/DB/exports | Vault-only storage, redaction layer, DB-dump test, export test |
| Audio sent to cloud unexpectedly | PolicyGate, provider badge, no silent failover, mock-provider zero-call tests |
| Malicious catalogue URL/path | Bundled catalogue, signature for updates, schema validation, path canonicalization |
| Transcript leakage in crash reports | No crash upload in MVP; local logs redacted |
| Clipboard contents overwritten | Snapshot + conditional restore; setting to use typing instead |
| Recording without awareness | Mandatory overlay + tray state; explicit start only |
| Compromised/misconfigured endpoint | HTTPS required for non-loopback; host shown in disclosure; test-connection step |
| Keystroke injection into the wrong window | Insert only at finalization; skip Boop's own windows; insertion result shown |
| Prompt injection inside transcripts | Delimited content, no tool use, text-only output |
| Malicious local process reading the DB | Out of scope for MVP (same-user access); documented honestly |

## 10. Development-time rules (for humans and AI agents)

- Never commit real keys. `.env` is git-ignored and in `.aiderignore`; only `.env.example` is committed.
- Test fixtures use obviously fake keys like `sk-test-NOT-A-REAL-KEY`.
- AI agents must not add telemetry, analytics or new network calls without a task that says so.
- New dependencies require a note in `progress.log` with the reason; prefer well-maintained crates/npm packages.

## 11. Privacy acceptance tests

| ID | Test |
|---|---|
| PRIV-01 | Local-only on → mock cloud STT and AI providers receive zero calls across dictation, notes and AI actions; loopback mock AI still works |
| PRIV-02 | Audio retention off → no audio file exists after dictation or note sessions |
| PRIV-03 | Delete history → rows, FTS entries, AI results and retained audio removed |
| PRIV-04 | Test key string absent from SQLite dump, log files and settings export |
| PRIV-05 | Download rejects path traversal names and checksum mismatches |
| PRIV-06 | Recording indicator present in every capture mode (UI test + manual check) |
| PRIV-07 | `localhost.example.com` and `192.168.x.x` endpoints are classified as cloud |
