@echo off
rem Builds the Windows installers (NSIS .exe and .msi) with GPU (Vulkan) support (T-095).
rem Output: %SAYAI_INSTALLER_TARGET% (default D:\sxi)\release\bundle\nsis\ and ...\bundle\msi\
rem
rem The exe needs the Visual C++ runtime and the Vulkan loader. A clean Windows may have
rem neither, so both are installed next to the exe (app-local deployment, allowed by the
rem VC++ redistributable licence and the Khronos loader's Apache-2.0 licence). Without a
rem Vulkan driver the loader finds no GPU and transcription runs on the CPU.
setlocal
cd /d "%~dp0.."

rem Installers run on other people's PCs: build whisper.cpp for a portable x86-64 baseline
rem (AVX2 + FMA + F16C, no AVX-512), not for this machine's CPU (GGML_NATIVE). A native
rem build crashed with 0xc000001d on a Ryzen without AVX-512. whisper-rs-sys doesn't rebuild
rem when these change, so installers get their own build folder, apart from D:\sxv.
set "GGML_NATIVE=OFF"
set "GGML_AVX=ON"
set "GGML_AVX2=ON"
set "GGML_FMA=ON"
set "GGML_F16C=ON"
set "GGML_AVX512=OFF"
if "%SAYAI_INSTALLER_TARGET%"=="" (
  if exist D:\ (set "SAYAI_INSTALLER_TARGET=D:\sxi") else (set "SAYAI_INSTALLER_TARGET=C:\sxi")
)
set "SAYAI_VULKAN_TARGET=%SAYAI_INSTALLER_TARGET%"

set "REDIST=apps\desktop\src-tauri\redist"
if not exist "%REDIST%" mkdir "%REDIST%"

set "CRT="
for /d %%V in ("C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Redist\MSVC\14.*") do (
  if exist "%%V\x64\Microsoft.VC143.CRT\msvcp140.dll" set "CRT=%%V\x64\Microsoft.VC143.CRT"
)
for /d %%V in ("C:\Program Files\Microsoft Visual Studio\2022\*\VC\Redist\MSVC\14.*") do (
  if exist "%%V\x64\Microsoft.VC143.CRT\msvcp140.dll" set "CRT=%%V\x64\Microsoft.VC143.CRT"
)
if "%CRT%"=="" (echo Visual C++ redistributable folder not found. Install VS 2022 Build Tools. & exit /b 1)

for %%F in (msvcp140.dll msvcp140_1.dll msvcp140_2.dll vcruntime140.dll vcruntime140_1.dll) do (
  copy /y "%CRT%\%%F" "%REDIST%\" >nul || (echo Missing %%F & exit /b 1)
)
copy /y "%SystemRoot%\System32\vulkan-1.dll" "%REDIST%\" >nul || (echo vulkan-1.dll not found & exit /b 1)

rem Parakeet (sherpa-onnx, T-108): its build script downloads the prebuilt engine DLLs into
rem the target folder, and the build needs the deps folder to exist. Build the engine crate
rem first, then ship the DLLs next to the exe (the exe fails to start without them).
rem (This first call only sets SAYAI_VULKAN_TARGET to its default.)
call scripts\vulkan-env.bat echo. >nul
if not exist "%SAYAI_VULKAN_TARGET%\release\deps" mkdir "%SAYAI_VULKAN_TARGET%\release\deps"
call scripts\vulkan-env.bat cargo build --release -p sayai-stt --features parakeet || (echo Parakeet engine build failed & exit /b 1)
for %%F in (onnxruntime.dll onnxruntime_providers_shared.dll sherpa-onnx-c-api.dll sherpa-onnx-cxx-api.dll cargs.dll) do (
  copy /y "%SAYAI_VULKAN_TARGET%\release\%%F" "%REDIST%\" >nul || (echo Missing %%F in the build folder & exit /b 1)
)

call scripts\vulkan-env.bat pnpm -C apps/desktop tauri build --features vulkan --config src-tauri/tauri.release.conf.json
exit /b %ERRORLEVEL%
