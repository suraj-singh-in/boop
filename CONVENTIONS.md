# Coding conventions (SayAI)

Keep this file short: it is sent to the local model with every task.

## General
- Change only the files the task lists. Output complete files.
- Small files (aim < 200 lines). One concept per file.
- No new dependencies unless the task says they are available.
- No network calls, telemetry, or logging of user text, audio or API keys.
- Comments explain *why*, not *what*. No commented-out code.

## Rust
- Edition 2021, `cargo fmt` style, `clippy` clean.
- Errors: return `Result<T, SayAIError>` (from `sayai_core::error`). Never `unwrap()`/`expect()` outside tests.
- Public types derive `Debug, Clone, Serialize, Deserialize`; types sent to the UI also derive `ts_rs::TS` with `#[ts(export)]` and use `#[serde(rename_all = "camelCase")]`.
- Enums sent to the UI use `#[serde(rename_all = "snake_case")]` (error codes: `SCREAMING_SNAKE_CASE`).
- Unknown values are `Option`/`Fact::Unknown`, never `0`.
- Tests live in the same file: `#[cfg(test)] mod tests { use super::*; ... }`. Name tests after behaviour: `rejects_path_traversal`, `drops_oldest_on_overflow`.
- Pure logic goes in `crates/sayai-core` and must not do I/O.

## TypeScript / React
- `strict` TypeScript. No `any`; use generated types from `@/lib/ipc/generated`.
- Function components + hooks. Props typed with an `interface`.
- Styling: Tailwind classes using design tokens (`bg-[var(--color-surface)]` or the token-mapped Tailwind names). No hard-coded hex colours.
- Every interactive element is keyboard reachable and has an accessible name.
- Call the backend only through `@/lib/ipc/commands` and `@/lib/ipc/events`.
- Tests: Vitest + Testing Library, file next to the component: `Thing.test.tsx`. Query by role/label, not class names.
- User-facing text: plain, short, second person ("Your microphone…").

## SQL
- Lower-case `snake_case` names, explicit `NOT NULL`, `CHECK` constraints for enums, foreign keys with `ON DELETE` behaviour.
- One migration per file, never edit an applied migration.

## Naming
- Rust: `snake_case` functions/modules, `PascalCase` types.
- TS: `camelCase` functions/vars, `PascalCase` components/types, files `PascalCase.tsx` for components, `camelCase.ts` otherwise.
- Tauri commands: `snake_case` verbs (`get_settings`, `start_capture`).
