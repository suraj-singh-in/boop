<#
.SYNOPSIS
  One-time developer setup for SayAI on Windows 10/11.

.DESCRIPTION
  Checks every prerequisite, offers to install what's missing with winget, sets the
  environment variables the agent workflow needs, downloads two small whisper test
  models, pulls the local worker model, and initialises the git repository.
  Safe to re-run: it skips anything already in place.

.PARAMETER Yes
  Install/do everything without asking each time.

.PARAMETER ModelRoot
  Where SayAI's whisper models go during development (default D:\models\sayai).

.PARAMETER WorkerModel
  Ollama model used as the local worker (default gpt-oss:20b).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
  powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1 -Yes
#>
param(
  [switch]$Yes,
  [string]$ModelRoot = "D:\models\sayai",
  [string]$WorkerModel = "gpt-oss:20b"
)

$ErrorActionPreference = "Stop"
$script:Problems = @()

function Write-Step($msg) { Write-Host "`n==> $msg" -ForegroundColor Cyan }
function Write-Ok($msg)   { Write-Host "  OK   $msg" -ForegroundColor Green }
function Write-Miss($msg) { Write-Host "  MISS $msg" -ForegroundColor Yellow }

function Confirm-Action($question) {
  if ($Yes) { return $true }
  $answer = Read-Host "$question [y/N]"
  return ($answer -match '^(y|yes)$')
}

function Test-Command($name) {
  return [bool](Get-Command $name -ErrorAction SilentlyContinue)
}

function Update-SessionPath {
  $machine = [Environment]::GetEnvironmentVariable("Path", "Machine")
  $user    = [Environment]::GetEnvironmentVariable("Path", "User")
  $env:Path = "$machine;$user"
}

function Install-WithWinget($id, $label, $extraArgs = @()) {
  if (-not (Test-Command "winget")) {
    Write-Miss "winget not available; install '$label' manually."
    $script:Problems += $label
    return
  }
  if (Confirm-Action "Install $label with winget?") {
    $wingetArgs = @("install", "--id", $id, "-e", "--accept-package-agreements", "--accept-source-agreements") + $extraArgs
    & winget @wingetArgs
    Update-SessionPath
  } else {
    $script:Problems += $label
  }
}

function Set-UserEnv($name, $value) {
  $current = [Environment]::GetEnvironmentVariable($name, "User")
  if ($current -ne $value) {
    [Environment]::SetEnvironmentVariable($name, $value, "User")
    Set-Item -Path "Env:$name" -Value $value
    Write-Ok "$name = $value (user environment)"
  } else {
    Write-Ok "$name already set"
  }
}

# ---------------------------------------------------------------------------
Write-Step "Build tools"

$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
$hasVc = $false
if (Test-Path $vswhere) {
  $vcPath = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  $hasVc = [bool]$vcPath
}
if ($hasVc) { Write-Ok "Visual Studio C++ build tools" }
else {
  Write-Miss "Visual Studio C++ build tools (needed by Rust, Tauri and whisper.cpp)"
  Install-WithWinget "Microsoft.VisualStudio.2022.BuildTools" "VS 2022 Build Tools (C++)" @(
    "--override", "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --passive --wait")
}

if (Test-Command "git")   { Write-Ok "Git $(git --version)" }   else { Write-Miss "Git";   Install-WithWinget "Git.Git" "Git for Windows" }
if (Test-Command "cmake") { Write-Ok "CMake" }                  else { Write-Miss "CMake"; Install-WithWinget "Kitware.CMake" "CMake" }

if (Test-Command "clang") { Write-Ok "LLVM/clang" } else { Write-Miss "LLVM (libclang for bindgen)"; Install-WithWinget "LLVM.LLVM" "LLVM" }
$llvmBin = "C:\Program Files\LLVM\bin"
if (Test-Path (Join-Path $llvmBin "libclang.dll")) { Set-UserEnv "LIBCLANG_PATH" $llvmBin }

if ($env:VULKAN_SDK) { Write-Ok "Vulkan SDK ($env:VULKAN_SDK)" }
else {
  Write-Miss "Vulkan SDK (optional now; needed for GPU builds of whisper.cpp)"
  Install-WithWinget "KhronosGroup.VulkanSDK" "Vulkan SDK (optional)"
}

# ---------------------------------------------------------------------------
Write-Step "Rust and Node"

if (Test-Command "rustup") { Write-Ok "rustup" } else { Write-Miss "Rust"; Install-WithWinget "Rustlang.Rustup" "Rust (rustup)" }
if (Test-Command "rustup") {
  & rustup default stable | Out-Null
  & rustup component add rustfmt clippy | Out-Null
  Write-Ok "Rust $(rustc --version)"
}

if (Test-Command "node") { Write-Ok "Node $(node --version)" } else { Write-Miss "Node.js"; Install-WithWinget "OpenJS.NodeJS.LTS" "Node.js LTS" }
if (-not (Test-Command "pnpm") -and (Test-Command "corepack")) {
  if (Confirm-Action "Enable pnpm through corepack?") {
    try { & corepack enable; & corepack prepare pnpm@latest --activate } catch { & npm install -g pnpm }
    Update-SessionPath
  }
}
if (Test-Command "pnpm") { Write-Ok "pnpm $(pnpm --version)" } else { $script:Problems += "pnpm" }

# ---------------------------------------------------------------------------
Write-Step "Ollama, worker model, aider, Claude Code"

if (Test-Command "ollama") { Write-Ok "Ollama" } else { Write-Miss "Ollama"; Install-WithWinget "Ollama.Ollama" "Ollama" }

Set-UserEnv "OLLAMA_CONTEXT_LENGTH" "8192"
Set-UserEnv "OLLAMA_KEEP_ALIVE" "2m"
Set-UserEnv "OLLAMA_API_BASE" "http://127.0.0.1:11434"
if ($env:OLLAMA_MODELS) { Write-Ok "OLLAMA_MODELS = $env:OLLAMA_MODELS" }
else { Write-Host "  NOTE OLLAMA_MODELS not set; Ollama stores models on C:. Set it (e.g. D:\models) and restart Ollama if C: is short on space." }

if (Test-Command "ollama") {
  $list = (& ollama list 2>$null) -join "`n"
  if ($list -match [regex]::Escape($WorkerModel)) { Write-Ok "Worker model $WorkerModel pulled" }
  elseif (Confirm-Action "Pull worker model $WorkerModel (about 13-14 GB)?") { & ollama pull $WorkerModel }
  else { $script:Problems += "worker model $WorkerModel" }
}

if (Test-Command "aider") { Write-Ok "aider" }
else {
  Write-Miss "aider"
  if (Confirm-Action "Install aider (official installer)?") {
    powershell -ExecutionPolicy ByPass -c "irm https://aider.chat/install.ps1 | iex"
    Update-SessionPath
  } else { $script:Problems += "aider" }
}

if (Test-Command "claude") { Write-Ok "Claude Code" }
else {
  Write-Miss "Claude Code - install it from https://claude.com/claude-code and sign in with your subscription."
  $script:Problems += "Claude Code"
}

# ---------------------------------------------------------------------------
Write-Step "Whisper test models in $ModelRoot\whisper"

$whisperDir = Join-Path $ModelRoot "whisper"
New-Item -ItemType Directory -Force -Path $whisperDir | Out-Null
$testModels = @("ggml-tiny.en.bin", "ggml-base.en.bin")
foreach ($m in $testModels) {
  $target = Join-Path $whisperDir $m
  if (Test-Path $target) { Write-Ok $m; continue }
  if (Confirm-Action "Download $m for development tests (75-142 MB)?") {
    $url = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/$m"
    Invoke-WebRequest -Uri $url -OutFile "$target.partial" -UseBasicParsing
    Move-Item "$target.partial" $target -Force
    Write-Ok "$m downloaded"
  }
}
Set-UserEnv "SAYAI_TEST_MODEL_DIR" $whisperDir

# ---------------------------------------------------------------------------
Write-Step "Git repository"

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot
try {
  if (-not (Test-Path ".git")) {
    if (Confirm-Action "Initialise git in $repoRoot and commit the spec pack?") {
      & git init -b main | Out-Null
      & git add -A
      & git commit -m "Spec pack v1.1 and agent kit" | Out-Null
      Write-Ok "Repository initialised"
    }
  } else { Write-Ok "Git repository present" }
} finally { Pop-Location }

# ---------------------------------------------------------------------------
Write-Step "Summary"
if ($script:Problems.Count -eq 0) {
  Write-Host "All checks passed." -ForegroundColor Green
} else {
  Write-Host "Still missing or skipped:" -ForegroundColor Yellow
  $script:Problems | ForEach-Object { Write-Host "  - $_" }
}
Write-Host @"

Next steps:
  1. Close and reopen your terminal (new environment variables).
  2. Restart the Ollama app so it picks up OLLAMA_CONTEXT_LENGTH / OLLAMA_KEEP_ALIVE.
  3. Connect Figma:   claude mcp add --transport http figma https://mcp.figma.com/mcp
     then in Claude Code: /mcp -> figma -> Authenticate.
  4. In this folder:  claude   then type   /autopilot
"@
