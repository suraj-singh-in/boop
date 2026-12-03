@echo off
rem T-005: whisper.cpp's Vulkan shader generator is a nested CMake project that cannot find
rem MSVC under the default Visual Studio generator. Building with Ninja inside vcvars64 works.
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "PATH=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;%PATH%"
set CMAKE_GENERATOR=Ninja
set CARGO_BUILD_JOBS=4
cargo build --release --features vulkan --target-dir %SPIKE_TARGET%
