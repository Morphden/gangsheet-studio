# Dot-source from PowerShell 7 on Windows. All changes are local to this session.
$studioRoot = Split-Path -Parent $PSScriptRoot
$toolsRoot = Join-Path $studioRoot 'work\tooling'
$env:CARGO_HOME = Join-Path $toolsRoot 'cargo'
$env:RUSTUP_HOME = Join-Path $toolsRoot 'rustup'
$env:CARGO_TARGET_DIR = Join-Path $studioRoot 'work\target'
$env:TEMP = Join-Path $toolsRoot 'tmp'
$env:TMP = $env:TEMP
[void](New-Item -ItemType Directory -Force -Path $env:TEMP)

$toolchain = 'stable-x86_64-pc-windows-gnu'
$rustRoot = Join-Path $env:RUSTUP_HOME "toolchains\$toolchain"
$llvmVersion = '20261215'
$llvmName = "llvm-mingw-$llvmVersion-ucrt-x86_64"
$llvm = Join-Path $toolsRoot "$llvmName\bin"

# Expose dlltool without shadowing Rust's own linker or other Windows utilities.
foreach ($tool in 'dlltool.exe', 'libLLVM-23.dll', 'libc++.dll', 'libunwind.dll', 'libwinpthread-1.dll') {
    $source = Join-Path $llvm $tool
    $link = Join-Path $toolsRoot $tool
    if ((Test-Path -LiteralPath $source) -and !(Test-Path -LiteralPath $link)) {
        [void](New-Item -ItemType HardLink -Path $link -Target $source)
    }
}
if (Test-Path -LiteralPath "$llvm\windres.exe") {
    $env:GANGSHEET_WINDRES = "$llvm\windres.exe"
}
$entries = @($toolsRoot, "$rustRoot\bin") + ($env:PATH -split ';')
$env:PATH = ($entries | Select-Object -Unique) -join ';'
$env:CARGO_BUILD_JOBS = [Math]::Min([Environment]::ProcessorCount, 8)
$env:CARGO_NET_RETRY = '5'
$env:CARGO_HTTP_MULTIPLEXING = 'false'
$env:RUSTUP_NO_UPDATE_CHECK = '1'
