# Free Code Signing & OS Trust Guide — AddonSetSwap

This project is pre-configured with the strongest completely **free** trust setup available across Windows, macOS, and Linux.

## 1. Windows — Eliminate SmartScreen Warnings (Free for Open Source)
The best free option on Windows is **SignPath Foundation** (https://signpath.org/).
- **Eligibility:** Public repository with an OSI-approved license (currently set to `MIT`), no proprietary blobs, actively maintained.
- **How to activate:**
  1. Push this repo to GitHub at `https://github.com/Metalish/AddonSetSwap`.
  2. Apply at https://signpath.org/ for your open-source project.
  3. Add `SIGNPATH_API_TOKEN` as a GitHub Repository Secret, set `SIGNPATH_ORGANIZATION_ID` and `SIGNPATH_ENABLED = true` in Repository Variables.
  4. Tag a release (`git tag v0.1.0 && git push --tags`). The workflow automatically submits `addonsetswap.exe` for hardware-backed signing and uploads the signed portable executable.

## 2. All Platforms — Free Verification (Already Enabled)
- **Sigstore Cosign (Keyless OIDC):** Signs `SHA256SUMS.txt` tied directly to your GitHub Actions workflow identity without storing private keys.
- **GitHub Build Provenance Attestations:** Proves each binary was compiled directly from your public source code.
- **SHA-256 Checksums:** Users can verify downloads instantly with `sha256sum -c SHA256SUMS.txt` or `Get-FileHash`.

## 3. Linux — No Gatekeeper Warnings
Linux desktops do not show SmartScreen/Gatekeeper warnings on user-run portable binaries or AppImages. Users simply make it executable:
```bash
chmod +x addonsetswap-linux-x64-portable
./addonsetswap-linux-x64-portable
```

## 4. macOS — Honest Note About Apple Notarization
Apple does **not** offer a free certificate that completely eliminates Gatekeeper warnings for downloaded apps.
- Our workflow applies **ad-hoc signing** (`codesign --sign -`) so Apple Silicon Macs will execute the binary cleanly.
- On first launch of an ad-hoc build, users run:
  ```bash
  xattr -dr com.apple.quarantine ./addonsetswap-macos-arm64-portable
  ```
- To remove that step entirely, you would need a paid Apple Developer Program account ($99/year) and add Apple Notarytool credentials to `.github/workflows/release.yml`.

## 5. Recommended Bonus: Scoop (Windows Portable Package Manager)
Submit `packaging/scoop-manifest.json` to a Scoop bucket so users can install/update the portable exe in one command with automatic SHA-256 verification.
