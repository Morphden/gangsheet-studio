# ![Gangsheet Studio — DTF and sticker layouts](docs/hero.jpg)

**Gangsheet Studio** is an offline Windows app for direct-to-film (DTF) transfers and stickers. Enter sizes and quantities, arrange the artwork on sheets or rolls, and quote the order before you print.

<p align="center">
  <a href="#run-on-windows"><strong>Download</strong></a> ·
  <a href="#build-your-first-sheet">First sheet</a> ·
  <a href="#quote-a-roll">Pricing</a> ·
  <a href="#export-for-printing">Export</a> ·
  <a href="#build-from-source">Build</a>
</p>

## Run on Windows

1. Open **Releases** in this repository. Under **Assets**, download **`Gangsheet-Studio-Windows-x64.zip`**.
2. Extract the ZIP to a writable folder and run **`Gangsheet Studio.exe`**. No installer, account or Rust toolchain is required.
3. The app opens **Ridge & Bloom**, a 50-piece example. Click the thumbnails along the bottom to inspect the three sheets. Use **More → Open sample order** to return to it later.

The app requires Windows x64 and an OpenGL display driver. The current build is unsigned. See [download verification](SECURITY.md#verify-a-release) for checksum instructions.

## Build your first sheet

The sample uses **20 copies of Ridge at 4 × 6 in** and **30 copies of Bloom at 7 in diameter**. To follow along from scratch, choose **New**, then **Import artwork** and select both SVGs in the extracted `sample` folder. You can also drag your own PNG, JPEG, WebP, TIFF or SVG files into the window.

![Light editor with two artwork cards, 15 Bloom copies on the first sheet and thumbnails for all 50 pieces](docs/sheet.png)

1. **Size the artwork.** Enter **Width**, **Height** and **Qty** on each card. **Link size** preserves proportions. Turn off **Trim edges** if transparent padding is part of the design.
2. **Set up the film.** Choose **DTF Film → Fixed sheets**. For the sample, set the sheet to `22 × 39 in`, the design gap to `0.1 in` and all four margins to `0.25 in`. Reserve extra side space if your printer adds color bars.
3. **Arrange the copies.** Choose **Straight rows** for easier cutting or **Shape-aware** to fit designs around their outlines. Click **Auto-arrange** to rebuild the layout. With straight rows, the sample gives two sheets of 15 flowers and one sheet of 20 mountain designs.
4. **Check and save.** Compare each card's placed count with the order, then choose **Save**. The editable `.gang` file contains the original designs, layout and rates. Keep it private.

**Working in meters?** Switch between **in** and **m** in the toolbar, or type a unit directly into a field. For example, `4 in` and `0.1016 m` give the same print size. Changing the display unit leaves the billing unit unchanged.

<details>
<summary><strong>Move, rotate or lock an individual copy</strong></summary>

Click a design on the sheet and drag it, or use the arrow keys to nudge it. Hold **Shift** for a larger step. On wider windows, the **X** and **Y** fields set offsets from the top-left corner.

Choose **Rotate 90°** to turn the copy or **Lock** to hold it in place during the next arrangement. If a smaller sheet conflicts with a locked copy, unlock it and arrange again. Click blank space to return to the sheet thumbnails.

![Selected Ridge copy with a lock icon, X and Y offsets and an Unlock button in the bottom toolbar](docs/placement.png)

</details>

<details>
<summary><strong>Prepare stickers or inspect white artwork</strong></summary>

Choose **Sticker Vinyl** and set **Sticker border** to reserve space around each design. The **Design gap** separates the finished pieces. Create the printed border, cut paths and registration marks in your print-and-cut software.

Use **Dark film** above the canvas to check white artwork. It changes only the preview. The **Dark** or **Light** button in the top toolbar changes the whole editor theme.

</details>

## Quote a roll

Open `sample/1 m roll - trim last.gang` from the portable ZIP to see the same 50 pieces priced by length. The first two files use a meter each. The last file ends after the final row and bottom margin.

![Dark editor showing the 20 Ridge copies on a 0.62992 m final slice and the ₱657.48 order total](docs/studio.png)

1. In **Sheet setup**, select **Slice roll**. Set the roll width to `22 in`, choose **1 m** or **39 in**, or type a custom slice length.
2. Under **File length**, choose **Exact length** for equal files, **Trim last file** to shorten only the final file, or **Trim each file** to remove unused space at the end of every file. Each slice has its own margins. Copies stay whole.
3. Open **Edit rates** and set **Price by → Per meter**. To reproduce the example, enter `250` for the rate and `0` for both rounding and minimum charge. Replace the sample rate with your own before quoting a customer.

**39 inches is 0.9906 m.** At the example rate of ₱250 per meter, the same artwork produces three different quotes.

| Slice setting | Exported lengths | Material billed | Quote |
| --- | --- | ---: | ---: |
| 1 m · Exact length | 1 m + 1 m + 1 m | 3 m | ₱750.00 |
| 39 in · Exact length | 39 in + 39 in + 39 in | 2.9718 m | ₱742.95 |
| 1 m · Trim last file | 1 m + 1 m + 0.62992 m | 2.62992 m | **₱657.48** |

<details>
<summary><strong>Price by sheet, inch or area instead</strong></summary>

Under **Edit rates**, set the currency and choose the unit your shop sells. Rounding and the minimum charge apply once per order.

| Price by | What counts |
| --- | --- |
| Per sheet | Each fixed sheet or exported roll file |
| Per inch or per meter | Total exported length, including margins and blank film |
| Material area | Full material width × total exported length |
| Design area | Width × height × quantity for each design, including the corners around round artwork |

The fixed-sheet example below uses three sheets at ₱250 each. Choose **Save preset** in **Sheet setup** to reuse the material and rates.

![Pricing dialog showing three sheets billed at ₱250 each with no rounding or minimum charge](docs/pricing.png)

</details>

## Export for printing

Choose **Export files**. If you change the slice length here, select **Update layout** and review the new file count, dimensions and quote. Unlocked copies may move.

| Format | When to use it |
| --- | --- |
| **PNG** | Transparent raster artwork. Check the imported physical size in your print software. |
| **TIFF** | Uncompressed RGB with a separate alpha channel. Allow about 295 MiB per 22 × 39 in sheet at 300 PPI. |
| **PDF** | Separate artwork placements. Some SVG effects and custom color conversions require rasterization. |

![Export dialog showing 1 m slices, Trim last file, transparent PNG, 300 PPI and the first and last file dimensions](docs/export.png)

- **Resolution** — choose 150, 300 or 600 PPI, or enter a custom value. A 22 × 39 in sheet at 300 PPI is **6,600 × 11,700 pixels**. Increasing PPI cannot restore missing detail in the original artwork.
- **Color** — **Automatic** keeps a shared embedded RGB profile where possible and uses sRGB for mixed or untagged inputs. Use **Select ICC** for a custom RGB profile.
- **Output** — click **Choose folder and export**. The app creates a new folder with one numbered file per sheet or slice.

Before a production run, import one file at actual size into your print software. Check dimensions, margins, transparency, white ink and any cut lines on a physical proof. See [validation results](docs/validation.txt) for tested files and remaining compatibility checks.

<details>
<summary><strong>File preparation and job limits</strong></summary>

- Embed linked images in SVG files and convert lettering to paths to preserve the design across computers.
- PNG and TIFF exports use 8-bit RGB plus alpha. The GPU draws the preview. Layout, color conversion and export run on the CPU.
- A job can contain up to 2,000 designs and 50,000 copies, subject to available memory. A single prepared raster is limited to 110 megapixels.
- If one copy cannot fit inside the reserved margins, increase the sheet or slice length. If an exact slice exceeds the output format's limit, shorten it or change the format.

</details>

## Build from source

Use Windows x64 and PowerShell 7. Run these commands from the repository root. The first step downloads the Rust GNU toolchain, LLVM-MinGW and locked dependencies into `work/` on the checkout drive.

```powershell
.\scripts\bootstrap.ps1
. .\scripts\dev.ps1
cargo run --locked --offline --release
```

Run local checks and prepare the release files with the following commands.

```powershell
.\scripts\check.ps1
.\scripts\package.ps1
```

The package script writes the portable ZIP, source ZIP and `SHA256SUMS` to `dist/` for [manual upload](CONTRIBUTING.md#manual-releases). See [Contributing](CONTRIBUTING.md) for the code map and repeatable print trials.

## License

Gangsheet Studio is licensed under the [Apache License 2.0](LICENSE). The portable ZIP includes separate notices for third-party software and fonts.

[Operator guide](docs/operator-guide.txt) · [Security and privacy](SECURITY.md) · [Contributing](CONTRIBUTING.md)
