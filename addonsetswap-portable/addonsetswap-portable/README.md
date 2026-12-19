# AddonSetSwap

Fast, OS-agnostic World of Warcraft addon-set manager written in pure Rust (`eframe`/`egui`).
Compiles to a **single standalone portable executable** with your custom icon embedded for both the Windows desktop `.exe`, taskbar, and top-left window header.

## Features
- **Installed-only variant detection**: Shows **Retail** (`_retail_`), **Forever** (`_forever_`), and **Classic** (`_classic_`) only if installed on disk.
- **Master Backup Directory (Desktop default)**: Variant folders (`Retail/`, `Forever/`, `Classic/`) are created lazily only when you actually create a set or backup for that variant—no empty pre-created folders.
- **Atomic folder rename swaps** (`Interface/AddOns` and `WTF`) on the same drive, with safe copy-verify-swap fallback across drives.
- **Automatic rollback backup** before every swap + crash recovery journal.
- **Built-in Cheat Sheet** explaining every option and workflow.
- **Portable mode**: Config (`addonsetswap.json`) lives right next to the executable.

## Quick Build (Local)
```bash
cargo build --release
```
