#Requires -Version 7.0
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\dev.ps1"

Push-Location -LiteralPath $studioRoot
try {
    cargo fmt --all --check
    if ($LASTEXITCODE) { throw 'Formatting check failed.' }

    cargo clippy --locked --offline --release --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'Clippy reported an issue.' }

    cargo test --locked --offline --release
    if ($LASTEXITCODE) { throw 'Test suite failed.' }
} finally {
    Pop-Location
}
