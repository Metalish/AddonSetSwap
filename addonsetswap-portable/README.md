# AddonSetSwap

Fast, OS-agnostic World of Warcraft addon-set manager written in pure Rust (`eframe`/`egui`).
Compiles to a **single standalone portable executable** — no installer required, just like Arke.

## Features
- **Atomic folder rename swaps** (`Interface/AddOns` and `WTF`) on the same drive, with safe copy-verify-swap fallback across drives.
- **Automatic rollback backup** before every swap + crash recovery journal (`swap_journal.json`).
- **All WoW flavors**: Retail, Classic, Classic Era, PTR, and Beta.
- **Custom directory per set**: Store isolated setups (ElvUI, EllesmereUI, Clean Slate, or any custom pack) anywhere you want.
- **WoW process lock guard**: Prevents swapping while World of Warcraft is running.
- **Portable mode**: Config (`addonsetswap.json`) lives right next to the executable.

## Quick Build (Local)
```bash
cargo build --release
```
Your portable executable will be in `target/release/addonsetswap` (or `.exe` on Windows).

## Automated Portable Releases + Free Code Signing
Push this folder to GitHub and push a version tag:
```bash
git tag v0.1.0
git push origin v0.1.0
```
See [SIGNING_AND_TRUST.md](SIGNING_AND_TRUST.md) for activating free Windows signing with SignPath Foundation.
