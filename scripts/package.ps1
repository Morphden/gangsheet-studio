#Requires -Version 7.0
# Assemble both ZIPs from a new staging area. Never archive an installed app folder.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\dev.ps1"

# Explicit inputs keep shop jobs, presets and credentials out of published files.
$sourceFiles = @(
    '.cargo/config.toml', '.editorconfig', '.gitattributes', '.gitignore',
    'Cargo.toml', 'Cargo.lock', 'build.rs',
    'LICENSE', 'README.md', 'CONTRIBUTING.md', 'SECURITY.md',
    'docs/operator-guide.txt', 'docs/validation.txt', 'docs/hero.jpg',
    'docs/sheet.png', 'docs/placement.png', 'docs/studio.png', 'docs/pricing.png', 'docs/export.png',
    'sample/Bloom.svg', 'sample/Ridge.svg',
    'scripts/bootstrap.ps1', 'scripts/check.ps1', 'scripts/dev.ps1', 'scripts/package.ps1',
    'src/app.rs', 'src/art.rs', 'src/canvas.rs', 'src/dialogs.rs', 'src/export.rs',
    'src/icon.rs', 'src/layout.rs', 'src/main.rs', 'src/model.rs', 'src/panels.rs',
    'src/project.rs', 'src/proof.rs', 'src/style.rs', 'src/tests.rs'
)

function Copy-StudioSource([string]$Destination) {
    foreach ($item in $sourceFiles) {
        $file = Get-Item -LiteralPath $item -Force
        if ($file.LinkType -or $file.PSIsContainer) { throw "Expected a regular file at $item" }
        $target = Join-Path $Destination $item
        [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $target))
        Copy-Item -LiteralPath $file.FullName -Destination $target
    }
}

function Write-StudioNotices([string]$Destination) {
    $target = 'x86_64-pc-windows-gnu'
    $info = cargo metadata --locked --offline --filter-platform $target --format-version 1
    if ($LASTEXITCODE) { throw 'Could not read dependency metadata.' }
    $metadata = $info | ConvertFrom-Json -AsHashtable -Depth 100
    $tree = cargo tree --locked --offline --target $target --edges normal --prefix none
    if ($LASTEXITCODE) { throw 'Could not resolve runtime dependencies.' }

    $used = @{}
    foreach ($line in $tree) {
        if ($line -match '^([\w-]+) v(\S+)') { $used["$($Matches[1])-$($Matches[2])"] = $true }
    }
    $writer = [IO.StreamWriter]::new($Destination, $false, [Text.Encoding]::UTF8)
    try {
        $writer.WriteLine('Third-party software and fonts in Gangsheet Studio')
        $writer.WriteLine('The Apache License 2.0 text is included in LICENSE.')
        foreach ($pkg in ($metadata.packages | Sort-Object { $_.name }, { $_.version })) {
            $key = "$($pkg.name)-$($pkg.version)"
            if (!$pkg.source -or !$used.ContainsKey($key)) { continue }
            $dir = Split-Path -Parent $pkg.manifest_path
            $writer.WriteLine()
            $writer.WriteLine("----- $key -----")
            $writer.WriteLine($pkg.license)
            $writer.WriteLine($pkg.repository)
            $notices = @(Get-ChildItem -LiteralPath $dir -File |
                Where-Object Name -Match '^(licen[cs]e|notice|copyright|copying)')
            if ($pkg.name -eq 'epaint_default_fonts') {
                $notices += Get-ChildItem -LiteralPath "$dir\fonts" -File -Filter '*.txt'
            }
            if ($pkg.license -eq 'BSL-1.0' -and !$notices) {
                # clipboard-win declares the same Boost license as its error-code dependency.
                $boost = $metadata.packages | Where-Object { $_.name -eq 'error-code' -and $_.license -eq 'BSL-1.0' } |
                    Select-Object -First 1
                $notices = @(Get-Item -LiteralPath (Join-Path (Split-Path -Parent $boost.manifest_path) 'LICENSE'))
            }
            if (!$notices -and $pkg.license -notmatch 'Apache-2.0|CC0-1.0') {
                throw "Review missing license files for $key."
            }
            foreach ($file in ($notices | Sort-Object Name)) {
                $writer.WriteLine($file.Name)
                $writer.WriteLine([IO.File]::ReadAllText($file.FullName))
            }
        }
    } finally {
        $writer.Dispose()
    }
}

function New-StudioArchive([string]$Directory, [string]$Name, [string[]]$Expected) {
    $archive = Join-Path $stage $Name
    [IO.Compression.ZipFile]::CreateFromDirectory(
        $Directory, $archive, [IO.Compression.CompressionLevel]::Optimal, $true
    )
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        $base = Split-Path -Leaf $Directory
        $required = $Expected | ForEach-Object { "$base/$_" }
        if (Compare-Object $required $zip.Entries.FullName -CaseSensitive) {
            throw "Unexpected archive contents in $Name"
        }
    } finally {
        $zip.Dispose()
    }
}

Push-Location -LiteralPath $studioRoot
try {
    $dist = Join-Path $studioRoot 'dist'
    $stage = Join-Path $studioRoot ("work\release-" + [guid]::NewGuid().ToString('N'))
    $kit = Join-Path $stage 'Gangsheet Studio'
    $src = Join-Path $stage 'Source'
    [void](New-Item -ItemType Directory -Force -Path $dist, "$kit\sample", $src)
    Copy-StudioSource $src

    # Remap compiler locations even when the checkout path contains spaces.
    $prefix = ConvertTo-Json -InputObject @("--remap-path-prefix=$studioRoot=.") -Compress
    $config = "target.x86_64-pc-windows-gnu.rustflags=$prefix"
    cargo --config $config build --locked --offline --release
    if ($LASTEXITCODE) { throw 'Release build failed.' }
    $exe = Join-Path $kit 'Gangsheet Studio.exe'
    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\release\gangsheet.exe" -Destination $exe
    $bytes = [IO.File]::ReadAllBytes($exe)
    if ([Text.Encoding]::UTF8.GetString($bytes).Contains($studioRoot)) {
        throw 'The executable contains the local workspace path.'
    }

    Copy-Item -LiteralPath 'LICENSE' -Destination $kit
    Copy-Item -LiteralPath 'docs/operator-guide.txt' -Destination "$kit\START HERE.txt"
    Copy-Item -LiteralPath 'docs/validation.txt' -Destination "$kit\TEST RESULTS.txt"
    Copy-Item -LiteralPath 'sample/Bloom.svg', 'sample/Ridge.svg' -Destination "$kit\sample"
    $proc = Start-Process -FilePath $exe -WindowStyle Hidden -ArgumentList '--samples', """$kit\sample""" -PassThru -Wait
    if ($proc.ExitCode) { throw 'Could not generate sample projects.' }
    Write-StudioNotices "$kit\Third-party notices.txt"

    $portableFiles = @(
        'Gangsheet Studio.exe', 'LICENSE', 'START HERE.txt', 'TEST RESULTS.txt', 'Third-party notices.txt',
        'sample/Bloom.svg', 'sample/Ridge.svg', 'sample/Ridge and Bloom.gang', 'sample/1 m roll - trim last.gang'
    )
    $windowsZip = 'Gangsheet-Studio-Windows-x64.zip'
    $sourceZip = 'Gangsheet-Studio-source.zip'
    New-StudioArchive $kit $windowsZip $portableFiles
    New-StudioArchive $src $sourceZip $sourceFiles

    # Keep any existing user files beside the local portable copy.
    Copy-Item -LiteralPath $kit -Destination $dist -Recurse -Force
    $hashes = foreach ($name in $windowsZip, $sourceZip) {
        $path = Join-Path $stage $name
        Copy-Item -LiteralPath $path -Destination $dist -Force
        "$((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant())  $name"
    }
    $hashes | Set-Content -LiteralPath "$dist\SHA256SUMS" -Encoding ascii
    $hashes
} finally {
    Pop-Location
}
