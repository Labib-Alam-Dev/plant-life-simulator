# Builds the game and puts everything it needs in dist\PlantLifeSimulator, ready to double-click or to copy.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build --locked --release -p plant-life-simulator
if ($LASTEXITCODE -ne 0) { throw "The build failed." }
$library = Get-ChildItem target\release\build -Recurse -Filter plantsim.dll | Sort-Object LastWriteTime | Select-Object -Last 1
if (-not $library) { throw "The simulation library is missing." }
$folder = "dist\PlantLifeSimulator"
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item target\release\plant-life-simulator.exe, $library.FullName $folder -Force
Write-Host "Ready: $folder\plant-life-simulator.exe"
