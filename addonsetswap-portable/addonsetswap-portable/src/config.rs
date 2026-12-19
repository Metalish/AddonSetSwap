use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlavorKey {
    Retail,
    Forever,
    Classic,
}

impl FlavorKey {
    pub fn all() -> &'static [FlavorKey] {
        &[
            FlavorKey::Retail,
            FlavorKey::Forever,
            FlavorKey::Classic,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            FlavorKey::Retail => "Retail",
            FlavorKey::Forever => "Forever",
            FlavorKey::Classic => "Classic",
        }
    }

    pub fn folder_name(&self) -> &'static str {
        match self {
            FlavorKey::Retail => "_retail_",
            FlavorKey::Forever => "_forever_",
            FlavorKey::Classic => "_classic_",
        }
    }

    pub fn master_subdir_name(&self) -> &'static str {
        self.label()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddonSet {
    pub id: String,
    pub name: String,
    pub flavor: FlavorKey,
    pub custom_directory: PathBuf,
    pub is_clean_slate: bool,
    pub description: String,
    pub last_swapped_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupEntry {
    pub id: String,
    pub flavor: FlavorKey,
    pub source_set_name: String,
    pub snapshot_path: PathBuf,
    pub created_at: DateTime<Utc>,
    pub size_bytes: u64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub version: u32,
    /// Root World of Warcraft installation folder containing _retail_, _forever_, and/or _classic_.
    pub wow_install_root: PathBuf,
    /// Master backup directory (defaults to Desktop/AddonSetSwap).
    /// Variant subfolders (e.g. Retail/, Forever/, Classic/) are created lazily
    /// ONLY when the user engages with that variant.
    pub master_backup_dir: PathBuf,
    /// Active set ID tracked per variant.
    pub active_sets: std::collections::HashMap<FlavorKey, String>,
    /// User-created addon sets (starts empty—no dummy examples).
    pub sets: Vec<AddonSet>,
    /// Automatic & manual rollback snapshots.
    pub backups: Vec<BackupEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let wow_root = detect_wow_install_root()
            .unwrap_or_else(|| default_wow_install_root_placeholder());
        let master_dir = default_master_backup_dir();

        Self {
            version: 2,
            wow_install_root: wow_root,
            master_backup_dir: master_dir,
            active_sets: std::collections::HashMap::new(),
            sets: Vec::new(),
            backups: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn load_or_create() -> Result<Self> {
        let path = config_path();
        if path.exists() {
            let content = fs::read_to_string(&path)
                .with_context(|| format!("Failed to read config at {}", path.display()))?;
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
                return Ok(cfg);
            }
        }
        let cfg = Self::default();
        cfg.save()?;
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let data = serde_json::to_string_pretty(self)?;
        fs::write(&tmp, data)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Full path to a variant's game folder (e.g. C:\...\World of Warcraft\_retail_).
    pub fn variant_install_path(&self, key: FlavorKey) -> PathBuf {
        self.wow_install_root.join(key.folder_name())
    }

    /// Path to a variant's folder under the Master Directory (e.g. Desktop/AddonSetSwap/Retail).
    /// NOTE: This does NOT create the directory on disk—only create it lazily when the user engages!
    pub fn variant_library_dir(&self, key: FlavorKey) -> PathBuf {
        self.master_backup_dir.join(key.master_subdir_name())
    }

    /// Returns only the WoW variants that are actually installed on disk.
    pub fn installed_variants(&self) -> Vec<FlavorKey> {
        FlavorKey::all()
            .iter()
            .copied()
            .filter(|k| self.variant_install_path(*k).is_dir())
            .collect()
    }

    pub fn active_set_id(&self, key: FlavorKey) -> Option<&str> {
        self.active_sets.get(&key).map(|s| s.as_str())
    }

    pub fn set_active_set(&mut self, key: FlavorKey, id: String) {
        self.active_sets.insert(key, id);
    }
}

pub fn config_path() -> PathBuf {
    // Portable mode: store config right beside the executable.
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let candidate = dir.join("addonsetswap.json");
            if std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&candidate)
                .is_ok()
            {
                return candidate;
            }
        }
    }
    fallback_os_config_path()
}

fn fallback_os_config_path() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("com", "addonsetswap", "AddonSetSwap") {
        return proj.config_dir().join("addonsetswap.json");
    }
    PathBuf::from("addonsetswap.json")
}

pub fn journal_path() -> PathBuf {
    config_path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("swap_journal.json")
}

/// Default Master Backup Directory on the user's Desktop.
pub fn default_master_backup_dir() -> PathBuf {
    if let Some(user_dirs) = directories::UserDirs::new() {
        if let Some(desktop) = user_dirs.desktop_dir() {
            return desktop.join("AddonSetSwap");
        }
        return user_dirs.home_dir().join("Desktop").join("AddonSetSwap");
    }
    PathBuf::from("AddonSetSwap")
}

fn default_wow_install_root_placeholder() -> PathBuf {
    if cfg!(target_os = "windows") {
        PathBuf::from(r"C:\Program Files (x86)\World of Warcraft")
    } else if cfg!(target_os = "macos") {
        PathBuf::from("/Applications/World of Warcraft")
    } else {
        let home = std::env::var("HOME").unwrap_or_default();
        PathBuf::from(format!("{}/Games/world-of-warcraft/drive_c/Program Files (x86)/World of Warcraft", home))
    }
}

/// Auto-detect common World of Warcraft install folders across Windows drives, macOS, and Linux.
pub fn detect_wow_install_root() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if cfg!(target_os = "windows") {
        for letter in 'C'..='Z' {
            candidates.push(PathBuf::from(format!("{letter}:\\Program Files (x86)\\World of Warcraft")));
            candidates.push(PathBuf::from(format!("{letter}:\\Program Files\\World of Warcraft")));
            candidates.push(PathBuf::from(format!("{letter}:\\Games\\World of Warcraft")));
            candidates.push(PathBuf::from(format!("{letter}:\\World of Warcraft")));
        }
    } else if cfg!(target_os = "macos") {
        candidates.push(PathBuf::from("/Applications/World of Warcraft"));
    } else {
        let home = std::env::var("HOME").unwrap_or_default();
        candidates.push(PathBuf::from(format!(
            "{}/Games/world-of-warcraft/drive_c/Program Files (x86)/World of Warcraft",
            home
        )));
        candidates.push(PathBuf::from(format!(
            "{}/.wine/drive_c/Program Files (x86)/World of Warcraft",
            home
        )));
    }

    // Prefer a folder that actually contains at least one supported WoW variant subfolder.
    candidates.into_iter().find(|root| {
        root.is_dir()
            && FlavorKey::all()
                .iter()
                .any(|k| root.join(k.folder_name()).is_dir())
    })
}
