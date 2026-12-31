# Contributing to Gangsheet Studio

Use a short branch for each change. Describe the operator workflow, explain any change to layout or pricing, and include a repeatable check. Screenshots should use the bundled example or synthetic artwork. Keep customer files, prices, ICC profiles, local paths and access credentials out of issues and commits.

## Development

Follow the [Windows setup](README.md#build-from-source). In a new PowerShell 7 session, dot-source `. .\scripts\dev.ps1`. The settings apply to that shell. The local Windows GNU build uses Rust LLD and the LLVM-MinGW resource compiler. Keep `.cargo/config.toml` and `Cargo.lock` under version control.

Run `.\scripts\check.ps1` before submitting. It checks rustfmt, treats Clippy warnings as errors and runs the release tests. Add regression tests for changes to dimensions, quantities, transparent padding, placement constraints, saved projects, pricing or exported pixels. For a UI change, check light and dark modes at both the normal and minimum window sizes.

When adding a source file, update the explicit source list in `scripts/package.ps1`.

## Manual releases

1. Run `.\scripts\check.ps1` and `.\scripts\package.ps1` locally.
2. Extract `dist/Gangsheet-Studio-Windows-x64.zip` into a fresh folder. Launch the app and open both sample projects. Compare the source ZIP with the intended Git files.
3. Create a release for the version in `Cargo.toml`. Manually attach `Gangsheet-Studio-Windows-x64.zip`, `Gangsheet-Studio-source.zip` and `SHA256SUMS` from `dist/`. Keep the installed application folder private because it can contain operators' projects and settings.

## Code map

| File in `src/` | Responsibility |
| --- | --- |
| `model.rs` | Micrometer dimensions, material settings and decimal prices |
| `art.rs` | Import, profiles, previews and shape masks |
| `layout.rs` | Placement and validation on the output pixel grid |
| `project.rs` | Self-contained ZIP projects, originals and presets |
| `export.rs` | Raster strips, reusable PDF objects and staged output files |
| `app.rs`, `canvas.rs`, `dialogs.rs`, `panels.rs`, `style.rs` | Native editor, interaction and background tasks |
| `proof.rs`, `tests.rs` | Repeatable print trials and automated tests |

Preserve the distinction between view units and billing units. A change that affects saved jobs needs a compatibility test. Projects from 0.1 retain the original per-file trimming policy. Exact slices, trim-last jobs and inch pricing require version 2 of the manifest.

## Optional print trials

Choose fresh output folders with ample free space. Each proof writes three sheets in each output format. The TIFFs alone can use about 1 GiB per run.

```powershell
. .\scripts\dev.ps1
cargo build --locked --offline --release
$exe = Join-Path $env:CARGO_TARGET_DIR 'release\gangsheet.exe'
Start-Process -FilePath $exe -WindowStyle Hidden -Wait -ArgumentList '--proof','work\meter-proof','1m'
Start-Process -FilePath $exe -WindowStyle Hidden -Wait -ArgumentList '--proof','work\inch-proof','39in'
Start-Process -FilePath $exe -WindowStyle Hidden -Wait -ArgumentList '--proof','work\trim-proof','last'
```

Compare the results with [validation.txt](docs/validation.txt). For a larger timing run, use `--bench` with a fresh directory. It makes 100 generated originals and exports 2,000 copies. Use `--preview` followed by a PNG path and `home`, `studio`, `minimum` or `slice` to capture a sample window.

Contributions are covered by the project's [Apache License 2.0](LICENSE).
