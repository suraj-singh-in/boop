@echo off
rem Runs a command with the environment the Vulkan whisper.cpp build needs (ADR-011):
rem MSVC (vcvars64) + Ninja as the CMake generator + a short target folder (C1083).
rem
rem   scripts\vulkan-env.bat cargo test -p sayai-stt --features vulkan -- --include-ignored
rem   scripts\vulkan-env.bat pnpm -C apps/desktop tauri build --features vulkan --no-bundle
rem
rem Target folder: %SAYAI_VULKAN_TARGET% or D:\sxv (C:\sxv when there is no D: drive).
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "PATH=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;%PATH%"
set CMAKE_GENERATOR=Ninja
if "%CARGO_BUILD_JOBS%"=="" set CARGO_BUILD_JOBS=4
if "%SAYAI_VULKAN_TARGET%"=="" (
  if exist D:\ (set "SAYAI_VULKAN_TARGET=D:\sxv") else (set "SAYAI_VULKAN_TARGET=C:\sxv")
)
set "CARGO_TARGET_DIR=%SAYAI_VULKAN_TARGET%"
%*
