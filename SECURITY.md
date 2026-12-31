# Security and privacy

## Report a sensitive issue

Use the repository's **Security → Report a vulnerability** option if it is available. Otherwise, ask the maintainers for a private contact channel in a public issue without including sensitive details. Include the app version, Windows version, affected operation, impact and a minimal synthetic example in the private report.

## Protect customer work

- A `.gang` project contains original designs, order details and pricing. The archive has no password protection.
- Treat imported artwork, profiles and projects as potentially sensitive. Keep the portable folder and exported files in a location with appropriate access controls.
- The app saves material presets and prices in `materials.json` and view preferences in `preferences.json` beside the executable. These files belong to the operator.
- Use the sample artwork for public reports. Review screenshots and logs for filenames, local paths or customer information before sharing them.

## Verify a release

Compare the ZIP's SHA-256 digest with the corresponding entry in `SHA256SUMS` from a trusted release. The Windows executable is unsigned. A checksum helps identify a changed download. It cannot establish who published the files.
