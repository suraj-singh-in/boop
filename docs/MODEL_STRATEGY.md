# Speech Model & Hardware Recommendation Strategy

**Version:** 1.1 · 2026-12-03

## 1. Strategy

SayAI never promises that a model will run well based only on RAM or a GPU name. Real performance depends on memory bandwidth, drivers, thermals, runtime build, quantization and language. SayAI therefore:

1. Uses **conservative feasibility rules** with explicit unknowns.
2. **Explains** every recommendation and states its confidence.
3. Offers a **short local benchmark** after install and uses the measured result for future suggestions.
4. Always offers an **online provider** as an alternative when local performance is likely to be poor.

## 2. Runtime choice

**MVP runtime: whisper.cpp** (compiled into the app through `whisper-rs`).

| Backend | MVP? | Why |
|---|---|---|
| CPU (AVX2) | Yes, always shipped | Works everywhere; good enough for tiny/base/small |
| Vulkan | Yes, default GPU path on Windows | Vendor-neutral (NVIDIA/AMD/Intel); no CUDA runtime to redistribute |
| CUDA | Later, optional build | Faster on NVIDIA but adds a large runtime dependency |
| Metal | macOS phase | Apple Silicon |

If Vulkan initialization fails at runtime, the provider falls back to CPU and reports the capability as unavailable (the user sees it in the hardware panel).

Future runtimes stay behind the `SpeechProvider` trait: faster-whisper/CTranslate2 (NVIDIA), MLX Whisper (Apple Silicon), sherpa-onnx/Moonshine/Parakeet-style models (streaming). Prove one stable local path first.

## 3. Hardware profile schema

Generated from Rust (`sayai-core::hardware`) to TypeScript via ts-rs.

```ts
type Fact<T> = { status: 'known'; value: T; source: string } | { status: 'unknown'; reason: string };

interface HardwareProfile {
  scannedAt: string;                       // ISO 8601
  os: { family: 'windows' | 'macos' | 'linux'; version: Fact<string>; arch: 'x86_64' | 'aarch64' };
  cpu: { brand: Fact<string>; logicalCores: Fact<number>; physicalCores: Fact<number>; features: string[] }; // e.g. ["avx2","fma"]
  memory: { totalBytes: Fact<number>; availableBytes: Fact<number> };
  gpus: Array<{
    name: string;
    vendor: 'nvidia' | 'amd' | 'intel' | 'apple' | 'other';
    dedicatedMemoryBytes: Fact<number>;
    integrated: boolean;
    backends: Array<'vulkan' | 'cuda' | 'metal'>;   // backends this build can use on this GPU
  }>;
  disk: { modelRoot: string; freeBytes: Fact<number> };
  runtimeCapabilities: Array<'cpu' | 'vulkan' | 'cuda' | 'metal'>;
  confidence: 'high' | 'medium' | 'low';   // low when RAM or GPU memory is unknown
}
```

## 4. Catalogue

### 4.1 Seed catalogue (MVP)

All artifacts come from the whisper.cpp model repository on Hugging Face (`ggerganov/whisper.cpp`). Sizes are upstream figures; **exact `size_bytes` and `sha256` are filled by `scripts/fill-catalogue-hashes.mjs` (task T-031) from the Hugging Face API and committed.** The upstream README publishes SHA-1 values; those are kept as `sha1_upstream` for cross-checking.

| Artifact ID | File | Size | Languages | Tier | Resource class | Notes |
|---|---|---|---|---|---|---|
| `whisper-tiny-en` | `ggml-tiny.en.bin` | 75 MiB | English | fast | low | Weakest accuracy; very old/slow PCs |
| `whisper-base-en` | `ggml-base.en.bin` | 142 MiB | English | fast | low | Good quick-notes model on CPU |
| `whisper-base` | `ggml-base.bin` | 142 MiB | Multilingual | fast | low | |
| `whisper-small-en` | `ggml-small.en.bin` | 466 MiB | English | balanced | moderate | Best CPU-only English default for 8–16 GB machines |
| `whisper-small` | `ggml-small.bin` | 466 MiB | Multilingual | balanced | moderate | |
| `whisper-large-v3-turbo-q5_0` | `ggml-large-v3-turbo-q5_0.bin` | 547 MiB | Multilingual | quality | moderate (GPU) / high (CPU) | Best quality-per-byte; recommended with a working GPU backend |
| `whisper-large-v3-turbo` | `ggml-large-v3-turbo.bin` | 1.5 GiB | Multilingual | quality | high | |
| `whisper-large-v3-q5_0` | `ggml-large-v3-q5_0.bin` | 1.1 GiB | Multilingual | quality | high | Slowest; for accuracy-first users with strong GPUs |

Licenses: OpenAI Whisper weights are MIT-licensed; confirm the license field for every entry when filling the catalogue and display it before download.

### 4.2 Catalogue entry format

```jsonc
{
  "schema_version": 1,
  "catalogue_version": "2026.12.1",
  "artifacts": [
    {
      "id": "whisper-small-en",
      "model_family": "whisper",
      "display_name": "Whisper Small (English)",
      "runtime_id": "whisper.cpp",
      "format": "ggml",
      "quantization": null,
      "file_name": "ggml-small.en.bin",
      "download_url": "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin",
      "size_bytes": 0,                 // filled by script
      "sha256": null,                  // filled by script; null blocks download
      "sha1_upstream": "db8a495a91d927739e50b3fc1cc4c6b8f6c2d022",
      "license": "MIT",
      "source_name": "whisper.cpp (ggml-org) on Hugging Face",
      "source_url": "https://huggingface.co/ggerganov/whisper.cpp",
      "languages": ["en"],             // or ["multilingual"]
      "task": "transcription",
      "tier": "balanced",
      "quality_prior": 0.6,            // 0–1, internal ranking only
      "speed_prior": 0.7,              // 0–1, internal ranking only
      "est_working_memory_bytes": 900000000,   // conservative; refined by benchmarks
      "min_ram_bytes": 4000000000,
      "gpu_recommended": false,
      "supported_platforms": ["windows-x86_64", "macos-aarch64", "linux-x86_64"],
      "notes": ["English-only; use 'Whisper Small' for other languages."]
    }
  ]
}
```

Rules:
- An artifact with `sha256: null` is shown but **cannot be downloaded** ("Checksum not available").
- Download URLs live only in the catalogue, never in UI code.
- The catalogue is data. It can never specify commands, scripts or paths outside the model root.
- Remote catalogue updates (P1) must be signed (Ed25519, public key compiled into the app).

## 5. Recommendation algorithm (`sayai-core::recommend`)

Pure function: `recommend(profile, catalogue, request, benchmarks) -> Vec<ModelRecommendation>`. Fully unit-tested with fixture profiles.

### Stage A — feasibility

For each artifact, compute `Feasible | FeasibleWithWarning(reasons) | Infeasible(reason)`:

| Check | Rule |
|---|---|
| Platform | `supported_platforms` must include current OS-arch, else infeasible |
| Language | If user requires a non-English language, `.en` models are infeasible |
| Disk | `free_bytes ≥ size_bytes × 1.1 + 200 MB`, else infeasible. Unknown disk → warning |
| RAM budget | `budget = min(available_ram × 0.6, total_ram × 0.4)`. `est_working_memory > budget` → warning; `> total_ram × 0.6` → infeasible. Unknown RAM → warning + confidence low |
| GPU | If `gpu_recommended` and no usable GPU backend → warning "will run on CPU and may be slow" |
| VRAM | If using GPU: `size_bytes × 1.5 > dedicated_vram` → falls back to CPU estimate + warning |

### Stage B — ranking

```
score = 0.30 * language_fit
      + 0.25 * latency_fit       // speed_prior adjusted by backend (GPU ×1.0, CPU: quality tier penalized)
      + 0.20 * quality_prior
      + 0.15 * resource_headroom // 1 − est_memory / budget, clamped 0..1
      + 0.10 * preference_fit    // user's speed/balanced/quality/battery choice
```

If a benchmark exists for an installed artifact, replace `latency_fit` with a value derived from the measured real-time factor (RTF): `latency_fit = clamp(1 − RTF / 0.5, 0, 1)` (RTF 0.1 → 0.8; RTF ≥ 0.5 → 0).

Weights live in a versioned `RecommendationPolicy` struct, not scattered constants. Feasibility always overrides score. The score is never shown as an accuracy percentage.

### Stage C — presentation

Return the top feasible artifact as **Recommended**, plus, when available, the best **Faster**, **More accurate**, **Smaller** and **English-only/Multilingual** alternatives. Each `ModelRecommendation` carries:
- `reasons`: e.g. "Fits comfortably in your 16 GB of RAM", "Your RTX 3050 (4 GB) can run it with Vulkan", "Supports English and 98 other languages".
- `warnings`: e.g. "GPU memory could not be detected — estimate assumes CPU".
- `tier`, `estimated_resource_class`, `required_disk_bytes`, `backend`, `confidence`.
- An `online_suggestion` flag when no feasible local model reaches a latency_fit of 0.4 ("Your computer may be slow with local models. You can use an online provider instead.").

### Worked example — the developer's laptop

Ryzen 7 4800H (8C/16T, AVX2), 16 GB RAM (~9 GB available), RTX 3050 Laptop 4 GB, Vulkan available, model root on `D:` with 151 GB free, English, "balanced":

| Result | Artifact | Why |
|---|---|---|
| Recommended | `whisper-large-v3-turbo-q5_0` (Vulkan) | 547 MiB fits easily in 4 GB VRAM; best quality per byte |
| Faster | `whisper-small-en` (CPU or Vulkan) | Faster load, lower memory |
| Smaller | `whisper-base-en` | 142 MiB |
| More accurate | `whisper-large-v3-turbo` | 1.5 GiB; fits 4 GB VRAM but tighter |

These are expectations to confirm with the benchmark (task T-074), not guarantees.

## 6. Download manager requirements

See `ARCHITECTURE.md` §8. Summary: user-chosen root, preflight, `.partial` + Range resume with ETag check, streaming SHA-256, fail closed on mismatch, atomic rename, DB registration in a transaction, path canonicalization, never execute downloaded files, show host + license before download.

## 7. Benchmarking

After install (and from the Models page), an opt-in benchmark:
- Uses a bundled, license-clear ~10 s English clip (`tests/fixtures/bench_en_10s.wav`, recorded by the developer and released under CC0) or a user-recorded phrase.
- Measures: model load time, transcription time, RTF (processing ÷ audio duration), peak process memory (sampled), backend used.
- Stores results locally in `model_benchmarks`. Never uploaded.
- UI shows: "About 0.15× real time on Vulkan — a 10-second dictation takes about 1.5 s."

## 8. Online providers as part of the recommendation

When the local outlook is poor (no feasible model with acceptable latency), the recommendation screen leads with "Use an online provider" and keeps the best local option as the secondary choice. It never auto-configures a cloud provider.

## 9. References (re-check versions when implementing)

- whisper.cpp: https://github.com/ggml-org/whisper.cpp (models: `models/README.md`)
- Model files: https://huggingface.co/ggerganov/whisper.cpp
- whisper-rs crate: https://crates.io/crates/whisper-rs
- Tauri global shortcut: https://v2.tauri.app/plugin/global-shortcut/
- Hugging Face file metadata API: `https://huggingface.co/api/models/ggerganov/whisper.cpp/tree/main` (LFS `oid` is the SHA-256, `size` in bytes)
