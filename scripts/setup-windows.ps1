# Checks what the game needs on Windows 10 or 11 (x86-64) and installs Blood.
# Rust, LLVM and the Visual Studio Build Tools are only reported, because they are large installs.
$ErrorActionPreference = "Stop"
$package = Get-Content -Raw (Join-Path $PSScriptRoot "..\sim\package.blood")
$version = [regex]::Match($package, 'toolchain: "([^"]+)"').Groups[1].Value

$missing = @()
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $missing += "Rust:  winget install Rustlang.Rustup" }
$llvm = Join-Path $env:ProgramFiles "LLVM\bin\lld-link.exe"
if (-not (Get-Command lld-link -ErrorAction SilentlyContinue) -and -not (Test-Path $llvm)) {
    $missing += "LLVM:  winget install LLVM.LLVM"
}
$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
$tools = if (Test-Path $vswhere) {
    & $vswhere -products * -latest -property installationPath -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64
}
if (-not $tools) {
    $missing += 'C++ build tools:  winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"'
}

$found = Get-Command blood -ErrorAction SilentlyContinue
if (-not $found -or (& blood --version) -notlike "blood $version *") {
    $installer = Join-Path ([IO.Path]::GetTempPath()) "blood-install-$version.ps1"
    # curl.exe ships with Windows 10 and 11, and retries when GitHub is briefly overloaded.
    curl.exe -fsSL --retry 5 -o $installer "https://raw.githubusercontent.com/anomalyco/blood/v$version/tools/install/install.ps1"
    if ($LASTEXITCODE -ne 0) { throw "Could not download the Blood installer." }
    & $installer -Version $version
    Remove-Item $installer
}

if ($missing) {
    Write-Host "`nStill missing. Run these, then open a new terminal:"
    $missing | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "`nReady. Open a new terminal and run: cargo test"
