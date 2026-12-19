# Free Code Signing & OS Trust Guide — AddonSetSwap

This project is pre-configured with the strongest completely **free** trust setup available across Windows, macOS, and Linux.

## 1. Windows — Eliminate SmartScreen Warnings (Free for Open Source)
The best free option on Windows is **SignPath Foundation** (https://signpath.org/).
- **Eligibility:** Public repository with an OSI-approved license (`MIT`), no proprietary blobs, actively maintained.
- **How to activate:**
  1. Push this repo to GitHub at `https://github.com/your-username/AddonSetSwap`.
  2. Apply at https://signpath.org/ for your open-source project.
  3. Add `SIGNPATH_API_TOKEN` as a GitHub Repository Secret, set `SIGNPATH_ORGANIZATION_ID` and `SIGNPATH_ENABLED = true` in Repository Variables.
  4. Tag a release (`git tag v0.2.0 && git push --tags`).

## 2. All Platforms — Free Verification (Already Enabled)
- **Sigstore Cosign (Keyless OIDC):** Signs `SHA256SUMS.txt` tied directly to your GitHub Actions workflow identity.
- **GitHub Build Provenance Attestations:** Proves each binary was compiled directly from your public source code.
- **SHA-256 Checksums:** Users can verify downloads with `sha256sum -c SHA256SUMS.txt` or `Get-FileHash`.

## 3. Linux — No Gatekeeper Warnings
Make the downloaded file executable and run it:
```bash
chmod +x addonsetswap-linux-x64-portable
./addonsetswap-linux-x64-portable
```

## 4. macOS — Honest Note About Apple Notarization
Apple does **not** offer a free certificate that completely eliminates Gatekeeper warnings for downloaded apps.
- Our workflow applies **ad-hoc signing** (`codesign --sign -`).
- First launch command for users:
  ```bash
  xattr -dr com.apple.quarantine ./addonsetswap-macos-arm64-portable
  ```
- Removing that step completely requires a paid Apple Developer Program account ($99/year).
