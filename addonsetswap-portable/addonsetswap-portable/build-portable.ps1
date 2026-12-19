$ErrorActionPreference = "Stop"
cargo build --release
Write-Host "Portable executable built at: target\release\addonsetswap.exe"
