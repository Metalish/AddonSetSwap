use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::System;
use walkdir::WalkDir;

use crate::config::{journal_path, AddonSet, BackupEntry, FlavorKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwapMode {
    /// Instant rename when the set lives on the same drive/filesystem as WoW.
    AtomicRename,
    /// Safe copy -> size verify -> atomic rename when set and WoW live on different drives.
    CrossDriveCopySwap,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapJournal {
    pub phase: SwapPhase,
    pub wow_addons: PathBuf,
    pub wow_wtf: PathBuf,
    pub staging_addons: PathBuf,
    pub staging_wtf: PathBuf,
    pub target_addons: PathBuf,
    pub target_wtf: PathBuf,
    pub outgoing_set_addons: Option<PathBuf>,
    pub outgoing_set_wtf: Option<PathBuf>,
    pub started_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwapPhase {
    Preparing,
    ActiveStaged,
    TargetPromoted,
    Committed,
}

#[derive(Debug, Clone)]
pub struct SwapOutcome {
    pub mode: SwapMode,
    pub backup: BackupEntry,
    pub elapsed_ms: u128,
}

/// Returns true if any World of Warcraft client executable is currently running.
pub fn is_wow_running() -> bool {
    let mut sys = System::new_all();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All);
    let targets = [
        "wow.exe",
        "wowclassic.exe",
        "wowforever.exe",
        "wowt.exe",
        "wowb.exe",
        "world of warcraft",
    ];
    sys.processes().values().any(|p| {
        let name = p.name().to_string_lossy().to_lowercase();
        targets.iter().any(|t| name == *t || name.contains("world of warcraft"))
    })
}

/// Heuristic same-volume detection for Windows drive letters and Unix mount points.
pub fn detect_swap_mode(wow_install: &Path, set_dir: &Path) -> SwapMode {
    let v1 = volume_key(wow_install);
    let v2 = volume_key(set_dir);
    if !v1.is_empty() && v1 == v2 {
        SwapMode::AtomicRename
    } else {
        SwapMode::CrossDriveCopySwap
    }
}

fn volume_key(path: &Path) -> String {
    let s = path.to_string_lossy();
    if cfg!(target_os = "windows") {
        if let Some(colon) = s.find(':') {
            return s[..=colon].to_uppercase();
        }
    }
    if s.starts_with("/Volumes/") {
        return s.split('/').take(3).collect::<Vec<_>>().join("/");
    }
    if s.starts_with("/mnt/") || s.starts_with("/media/") {
        return s.split('/').take(4).collect::<Vec<_>>().join("/");
    }
    if s.starts_with('/') {
        return "/".to_string();
    }
    String::new()
}

/// Compute total size (bytes) of a directory recursively.
pub fn dir_size(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// Recursively copy a directory tree.
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
        let rel = entry.path().strip_prefix(src)?;
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Ensure a set directory contains Interface/AddOns and WTF subfolders.
pub fn ensure_set_layout(set_dir: &Path) -> Result<(PathBuf, PathBuf)> {
    let addons = set_dir.join("Interface").join("AddOns");
    let wtf = set_dir.join("WTF");
    fs::create_dir_all(&addons)?;
    fs::create_dir_all(&wtf)?;
    Ok((addons, wtf))
}

/// Snapshot the currently active WoW AddOns & WTF into a user-named set directory.
pub fn capture_live_into_set(wow_variant_dir: &Path, set_dir: &Path) -> Result<u64> {
    let wow_addons = wow_variant_dir.join("Interface").join("AddOns");
    let wow_wtf = wow_variant_dir.join("WTF");
    let (dst_addons, dst_wtf) = ensure_set_layout(set_dir)?;

    if wow_addons.exists() {
        copy_dir_recursive(&wow_addons, &dst_addons)
            .context("Failed copying active AddOns folder")?;
    }
    if wow_wtf.exists() {
        copy_dir_recursive(&wow_wtf, &dst_wtf)
            .context("Failed copying active WTF folder")?;
    }
    Ok(dir_size(set_dir))
}

fn write_journal(j: &SwapJournal) -> Result<()> {
    let path = journal_path();
    let json = serde_json::to_string_pretty(j)?;
    fs::write(path, json)?;
    Ok(())
}

fn clear_journal() {
    let _ = fs::remove_file(journal_path());
}

/// Recover automatically if a previous swap was interrupted by a crash or power loss.
pub fn recover_unfinished_swap() -> Result<Option<String>> {
    let path = journal_path();
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)?;
    let j: SwapJournal = serde_json::from_str(&raw)?;
    match j.phase {
        SwapPhase::ActiveStaged => {
            if j.staging_addons.exists() && !j.wow_addons.exists() {
                fs::rename(&j.staging_addons, &j.wow_addons)?;
            }
            if j.staging_wtf.exists() && !j.wow_wtf.exists() {
                fs::rename(&j.staging_wtf, &j.wow_wtf)?;
            }
            clear_journal();
            Ok(Some("Recovered interrupted swap and restored previous AddOns/WTF.".into()))
        }
        SwapPhase::TargetPromoted | SwapPhase::Committed | SwapPhase::Preparing => {
            clear_journal();
            Ok(Some("Cleared stale swap journal from previous session.".into()))
        }
    }
}

/// Performs an atomic folder rename swap with an automatic rollback snapshot.
/// Lazily creates the variant backup directory only when invoked.
pub fn execute_atomic_swap(
    flavor_key: FlavorKey,
    wow_variant_dir: &Path,
    variant_library_dir: &Path,
    outgoing_set: Option<&AddonSet>,
    target_set: &AddonSet,
) -> Result<SwapOutcome> {
    let start = std::time::Instant::now();

    if is_wow_running() {
        bail!("World of Warcraft appears to be running. Close the game before swapping addon sets.");
    }

    let wow_addons = wow_variant_dir.join("Interface").join("AddOns");
    let wow_wtf = wow_variant_dir.join("WTF");
    let (target_addons, target_wtf) = ensure_set_layout(&target_set.custom_directory)?;

    let mode = detect_swap_mode(wow_variant_dir, &target_set.custom_directory);

    // 1. Always capture a timestamped rollback backup inside <MasterDir>/<Variant>/.backups/
    let ts = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let outgoing_name = outgoing_set
        .map(|s| s.name.replace(' ', "_"))
        .unwrap_or_else(|| "Unsaved_Live".into());
    let backup_dir = variant_library_dir
        .join(".backups")
        .join(format!("{}_{}", ts, outgoing_name));
    let (backup_addons, backup_wtf) = ensure_set_layout(&backup_dir)?;

    if wow_addons.exists() {
        copy_dir_recursive(&wow_addons, &backup_addons)
            .context("Failed creating AddOns rollback backup")?;
    }
    if wow_wtf.exists() {
        copy_dir_recursive(&wow_wtf, &backup_wtf)
            .context("Failed creating WTF rollback backup")?;
    }

    // 2. Write-ahead journal for crash safety.
    let staging_addons = wow_variant_dir.join("Interface").join(".addonsetswap_staging_AddOns");
    let staging_wtf = wow_variant_dir.join(".addonsetswap_staging_WTF");
    let (outgoing_addons, outgoing_wtf) = if let Some(out) = outgoing_set {
        let (a, w) = ensure_set_layout(&out.custom_directory)?;
        (Some(a), Some(w))
    } else {
        (None, None)
    };

    let mut journal = SwapJournal {
        phase: SwapPhase::Preparing,
        wow_addons: wow_addons.clone(),
        wow_wtf: wow_wtf.clone(),
        staging_addons: staging_addons.clone(),
        staging_wtf: staging_wtf.clone(),
        target_addons: target_addons.clone(),
        target_wtf: target_wtf.clone(),
        outgoing_set_addons: outgoing_addons.clone(),
        outgoing_set_wtf: outgoing_wtf.clone(),
        started_at: Utc::now().to_rfc3339(),
    };
    write_journal(&journal)?;

    if let Some(parent) = wow_addons.parent() {
        fs::create_dir_all(parent)?;
    }

    // 3. Stage live folders out of the way.
    let _ = fs::remove_dir_all(&staging_addons);
    let _ = fs::remove_dir_all(&staging_wtf);
    if wow_addons.exists() {
        fs::rename(&wow_addons, &staging_addons)
            .context("Failed staging active AddOns folder")?;
    }
    if wow_wtf.exists() {
        fs::rename(&wow_wtf, &staging_wtf)
            .context("Failed staging active WTF folder")?;
    }

    journal.phase = SwapPhase::ActiveStaged;
    write_journal(&journal)?;

    // 4. Promote target set into WoW install path (with automatic rollback on failure).
    let promote_result: Result<()> = (|| {
        match mode {
            SwapMode::AtomicRename => {
                fs::rename(&target_addons, &wow_addons)?;
                fs::rename(&target_wtf, &wow_wtf)?;
            }
            SwapMode::CrossDriveCopySwap => {
                let staged_in_addons = wow_variant_dir.join("Interface").join(".addonsetswap_in_AddOns");
                let staged_in_wtf = wow_variant_dir.join(".addonsetswap_in_WTF");
                let _ = fs::remove_dir_all(&staged_in_addons);
                let _ = fs::remove_dir_all(&staged_in_wtf);
                copy_dir_recursive(&target_addons, &staged_in_addons)?;
                copy_dir_recursive(&target_wtf, &staged_in_wtf)?;

                if dir_size(&staged_in_addons) != dir_size(&target_addons) {
                    bail!("Verification mismatch copying AddOns from secondary drive");
                }
                fs::rename(&staged_in_addons, &wow_addons)?;
                fs::rename(&staged_in_wtf, &wow_wtf)?;
            }
        }
        Ok(())
    })();

    if let Err(err) = promote_result {
        let _ = fs::remove_dir_all(&wow_addons);
        let _ = fs::remove_dir_all(&wow_wtf);
        if staging_addons.exists() {
            let _ = fs::rename(&staging_addons, &wow_addons);
        }
        if staging_wtf.exists() {
            let _ = fs::rename(&staging_wtf, &wow_wtf);
        }
        clear_journal();
        return Err(err).context("Swap failed and was automatically rolled back");
    }

    journal.phase = SwapPhase::TargetPromoted;
    write_journal(&journal)?;

    // 5. Persist outgoing live folders into their custom set directory.
    if let (Some(out_a), Some(out_w)) = (outgoing_addons, outgoing_wtf) {
        if staging_addons.exists() {
            let _ = fs::remove_dir_all(&out_a);
            if mode == SwapMode::AtomicRename {
                let _ = fs::rename(&staging_addons, &out_a);
            } else {
                let _ = copy_dir_recursive(&staging_addons, &out_a);
                let _ = fs::remove_dir_all(&staging_addons);
            }
        }
        if staging_wtf.exists() {
            let _ = fs::remove_dir_all(&out_w);
            if mode == SwapMode::AtomicRename {
                let _ = fs::rename(&staging_wtf, &out_w);
            } else {
                let _ = copy_dir_recursive(&staging_wtf, &out_w);
                let _ = fs::remove_dir_all(&staging_wtf);
            }
        }
    }

    journal.phase = SwapPhase::Committed;
    clear_journal();

    let backup = BackupEntry {
        id: format!("bkp_{}", ts),
        flavor: flavor_key,
        source_set_name: outgoing_name,
        snapshot_path: backup_dir.clone(),
        created_at: Utc::now(),
        size_bytes: dir_size(&backup_dir),
        note: format!("Auto-backup before switching to {}", target_set.name),
    };

    Ok(SwapOutcome {
        mode,
        backup,
        elapsed_ms: start.elapsed().as_millis(),
    })
}

/// Restores a previously saved rollback snapshot into the active WoW variant directory.
pub fn restore_backup(wow_variant_dir: &Path, backup: &BackupEntry) -> Result<()> {
    if is_wow_running() {
        bail!("Close World of Warcraft before restoring a backup.");
    }
    let wow_addons = wow_variant_dir.join("Interface").join("AddOns");
    let wow_wtf = wow_variant_dir.join("WTF");
    let src_addons = backup.snapshot_path.join("Interface").join("AddOns");
    let src_wtf = backup.snapshot_path.join("WTF");

    if !src_addons.exists() && !src_wtf.exists() {
        bail!("Backup folder is missing expected Interface/AddOns or WTF directories.");
    }

    if let Some(parent) = wow_addons.parent() {
        fs::create_dir_all(parent)?;
    }

    let _ = fs::remove_dir_all(&wow_addons);
    let _ = fs::remove_dir_all(&wow_wtf);
    if src_addons.exists() {
        copy_dir_recursive(&src_addons, &wow_addons)?;
    }
    if src_wtf.exists() {
        copy_dir_recursive(&src_wtf, &wow_wtf)?;
    }
    Ok(())
}
