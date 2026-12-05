# Releasing Boop (Windows)

## Build the installers

```bat
scripts\build-installer.bat
```

Produces, under `D:\sxv\release\bundle\` (or `C:\sxv\...` without a D: drive):
- `nsis\SayAI_0.1.0_x64-setup.exe` — per-user install, no admin rights needed (recommended download).
- `msi\SayAI_0.1.0_x64_en-US.msi` — for IT-managed installs.

The script copies the Visual C++ runtime DLLs and the Vulkan loader into
`apps/desktop/src-tauri/redist/` (git-ignored); `tauri.release.conf.json` installs them next to
`sayai-desktop.exe`, so the app starts on a clean Windows without the VC++ redistributable or a
GPU driver (it then transcribes on the CPU). The WebView2 bootstrapper is embedded.

The Parakeet engine (ADR-019) needs five more DLLs next to the exe: `onnxruntime.dll`,
`onnxruntime_providers_shared.dll`, `sherpa-onnx-c-api.dll`, `sherpa-onnx-cxx-api.dll` and
`cargs.dll`. The script builds `sayai-stt --features parakeet` first (the build downloads them into
the target folder), copies them into `redist/`, and `tauri.release.conf.json` installs them.

On first run, Tauri downloads its packaging tools (NSIS 3.13, nsis_tauri_utils 0.6.1,
WiX 3.14) from GitHub into `%LOCALAPPDATA%\tauri`. If that download times out
(`failed to bundle project: timeout: global`), retry on another network.

## What install and uninstall do

- Installs to `%LOCALAPPDATA%\Programs\Boop` (NSIS) with Start-menu entry and uninstaller.
- "Launch at login" is a switch in Settings › General (off by default).
- Uninstall removes the program. Models stay in the model folder (default `D:\SayAI\models`,
  outside the install folder). The NSIS uninstaller offers "Delete the application data"
  (unticked by default), which removes settings and history from `%APPDATA%\app.sayai.desktop`.

## Code signing (HUMAN step)

Unsigned installers trigger a SmartScreen warning. To sign:
1. Buy an OV or EV code-signing certificate (or use Azure Trusted Signing).
2. Install it in the current user's certificate store and note its thumbprint.
3. Add to `apps/desktop/src-tauri/tauri.release.conf.json` under `bundle.windows`:
   `"certificateThumbprint": "<thumbprint>", "digestAlgorithm": "sha256", "timestampUrl": "http://timestamp.digicert.com"`
4. Run `scripts\build-installer.bat`; check with `signtool verify /pa <installer>`.

## Release checklist

1. `bash scripts/check.sh` passes.
2. Bump `version` in `apps/desktop/src-tauri/tauri.conf.json`, `Cargo.toml` and `package.json`; add a `CHANGELOG.md` entry.
3. Build, sign, install on a clean Windows user account, run the manual checks in `docs/perf-log.md`.

## Checksums and winget (T-119)

1. After building, write checksums next to the installers:
   `certutil -hashfile SayAI_0.1.0_x64-setup.exe SHA256` (and the .msi) → publish as `SHA256SUMS.txt` with the release.
2. In `packaging/winget/`, replace `REPLACE_WITH_RELEASE_URL` with the public download folder and
   `REPLACE_WITH_SHA256_UPPERCASE` with the setup.exe hash (uppercase). Bump `PackageVersion` in all three files.
3. `winget validate packaging/winget` then `winget install --manifest packaging/winget` on a test account.
4. Submit to https://github.com/microsoft/winget-pkgs (HUMAN: needs a GitHub account and the public URL).

## Automatic updates (T-117)

Boop's updater turns itself on only when `tauri.release.conf.json` has a real key and an
`https://` endpoint (placeholders keep it off; dev builds never check).

1. HUMAN (T-H08): `pnpm -C apps/desktop tauri signer generate -w %USERPROFILE%\.tauri\sayai.key`.
   Keep the private key and its password in a password manager — never in the repo.
2. Put the public key in `plugins.updater.pubkey` and the URL of `latest.json` in
   `plugins.updater.endpoints` (`tauri.release.conf.json`). Add `"createUpdaterArtifacts": true`
   under `bundle`.
3. Build with the key in the environment: `set TAURI_SIGNING_PRIVATE_KEY=...` and
   `set TAURI_SIGNING_PRIVATE_KEY_PASSWORD=...`, then `scripts\build-installer.bat`. The bundle
   folder gains `.sig` files.
4. Publish the installer, its `.sig` and a `latest.json`:
   `{ "version": "0.2.0", "notes": "…", "pub_date": "2026-12-20T00:00:00Z", "platforms": { "windows-x86_64": { "signature": "<contents of .sig>", "url": "https://…/SayAI_0.2.0_x64-setup.exe" } } }`.
5. Installed apps check 20 s after start and show "Boop 0.2.0 is available"; users install from
   Settings › General › Updates. The signature is verified before anything runs.

## CI installers (GitHub Actions `installers` workflow)

- **Windows:**
  - Built like `scripts/build-installer.bat`: MSVC environment + Ninja, so whisper.cpp gets `/O2`. The Visual Studio generator built it unoptimised, 8× slower; see docs/perf-log.md.
  - The Vulkan SDK provides GPU speech (`--features vulkan`, which includes Parakeet).
  - These go next to `Boop.exe` through `tauri.release.conf.json`: the Visual C++ runtime, `vulkan-1.dll`, and the five sherpa-onnx DLLs.
- **macOS:**
  - Whisper only: Metal on Apple Silicon, CPU on Intel.
  - Parakeet's dylibs aren't bundled into `Boop.app` yet; that needs a Mac to test, and static linking fails.
- **Static sherpa-onnx on Windows:** tried and rejected. The prebuilt static libraries use the static C runtime (LIBCMT) while Boop uses the dynamic one (msvcrt), and they need extra system libraries.
