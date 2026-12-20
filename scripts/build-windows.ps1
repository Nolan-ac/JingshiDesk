$ErrorActionPreference = "Stop"
$env:Path = "$env:USERPROFILE\.cargo\bin;" + $env:Path
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host "[1/2] Building frontend..."
pnpm build

Write-Host "[2/2] Building Windows Tauri bundle..."
pnpm tauri build

Write-Host "Done! Artifacts in src-tauri\target\release\"
