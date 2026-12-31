#Requires -Version 7.0
# Download build tools into the checkout without changing the Windows installation.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\dev.ps1"

function Get-StudioTool([string]$Url, [string]$Destination, [string]$Digest) {
    if (!(Test-Path -LiteralPath $Destination)) {
        $partial = "$Destination.part"
        curl.exe --fail --silent --show-error --location --retry 3 $Url --output $partial
        if ($LASTEXITCODE) { throw "Download failed for $Url" }
        if ((Get-FileHash -LiteralPath $partial -Algorithm SHA256).Hash -ne $Digest) {
            throw "Unexpected download hash for $Url"
        }
        Move-Item -LiteralPath $partial -Destination $Destination
    } elseif ((Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash -ne $Digest) {
        throw "Unexpected cache hash at $Destination"
    }
}

Get-StudioTool 'https://static.rust-lang.org/rustup/archive/1.29.4/x86_64-pc-windows-gnu/rustup-init.exe' "$toolsRoot\rustup.exe" '3363f8d4543cb7fc4fccd01acfd3cab48d17d6c2243e4fd8e8cc82db71ad5def'
if (!(Test-Path -LiteralPath "$rustRoot\bin\cargo.exe")) {
    & "$toolsRoot\rustup.exe" toolchain install $toolchain --profile minimal --component rustfmt,clippy --no-self-update
    if ($LASTEXITCODE) { throw 'Rust toolchain installation failed.' }
} else {
    & "$toolsRoot\rustup.exe" component add rustfmt clippy --toolchain $toolchain
    if ($LASTEXITCODE) { throw 'Rust component installation failed.' }
}

if (!(Test-Path -LiteralPath "$llvm\windres.exe")) {
    $archive = Join-Path $toolsRoot "$llvmName.zip"
    Get-StudioTool "https://github.com/mstorsjo/llvm-mingw/releases/download/$llvmVersion/$llvmName.zip" $archive '3a8a99a53ba23f48e8f9c41214e3170a97aeb1b0b7d9dd2eb4e2c514669a2797'
    tar.exe -xf $archive -C $toolsRoot
    if ($LASTEXITCODE) { throw 'LLVM-MinGW extraction failed.' }
}

. "$PSScriptRoot\dev.ps1"
cargo fetch --locked --manifest-path "$studioRoot\Cargo.toml" --target x86_64-pc-windows-gnu
if ($LASTEXITCODE) { throw 'Could not fetch the locked crates.' }
