$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
Stop-Process -Name "velo-browser" -Force -ErrorAction SilentlyContinue
Write-Host "Running tests..."
cargo test
Write-Host "Building optimized release binary..."
cargo build --release
$exe = Get-Item ".\target\release\velo-browser.exe"
Write-Host ("Build complete: {0} ({1} MB)" -f $exe.FullName, [math]::Round($exe.Length / 1MB, 2))
