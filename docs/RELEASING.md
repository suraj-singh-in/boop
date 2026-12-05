# Releasing SayAI (Windows)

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

On first run, Tauri downloads its packaging tools (NSIS 3.13, nsis_tauri_utils 0.6.1,
WiX 3.14) from GitHub into `%LOCALAPPDATA%\tauri`. If that download times out
(`failed to bundle project: timeout: global`), retry on another network.

## What install and uninstall do

- Installs to `%LOCALAPPDATA%\Programs\SayAI` (NSIS) with Start-menu entry and uninstaller.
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
