use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlavorKey {
    Retail,
    Classic,
    ClassicEra,
    Ptr,
    Beta,
}

impl FlavorKey {
    pub fn all() -> &'static [FlavorKey] {
        &[
            FlavorKey::Retail,
            FlavorKey::Classic,
            FlavorKey::ClassicEra,
            FlavorKey::Ptr,
            FlavorKey::Beta,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            FlavorKey::Retail => "Retail",
            FlavorKey::Classic => "Classic",
            FlavorKey::ClassicEra => "Classic Era",
            FlavorKey::Ptr => "PTR",
            FlavorKey::Beta => "Beta",
        }
    }

    pub fn folder_name(&self) -> &'static str {
        match self {
            FlavorKey::Retail => "_retail_",
            FlavorKey::Classic => "_classic_",
            FlavorKey::ClassicEra => "_classic_era_",
            FlavorKey::Ptr => "_ptr_",
            FlavorKey::Beta => "_beta_",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlavorConfig {
    pub key: FlavorKey,
    pub display_name: String,
    pub folder_name: String,
    pub wow_install_path: PathBuf,
    pub default_library_path: PathBuf,
    pub active_set_id: Option<String>,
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
    pub flavors: Vec<FlavorConfig>,
    pub sets: Vec<AddonSet>,
    pub backups: Vec<BackupEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            flavors: vec![
            FlavorConfig {
                key: FlavorKey::Retail,
                display_name: "Retail".into(),
                folder_name: "_retail_".into(),
                wow_install_path: PathBuf::from("C:\\Program Files (x86)\\World of Warcraft\\_retail_"),
                default_library_path: PathBuf::from("C:\\WoWSetLibrary\\Retail"),
                active_set_id: Some("set_retail_elvui".into()),
            },
            FlavorConfig {
                key: FlavorKey::Classic,
                display_name: "Classic Progression".into(),
                folder_name: "_classic_".into(),
                wow_install_path: PathBuf::from("C:\\Program Files (x86)\\World of Warcraft\\_classic_"),
                default_library_path: PathBuf::from("C:\\WoWSetLibrary\\Classic"),
                active_set_id: Some("set_classic_raid".into()),
            },
            FlavorConfig {
                key: FlavorKey::ClassicEra,
                display_name: "Classic Era".into(),
                folder_name: "_classic_era_".into(),
                wow_install_path: PathBuf::from("C:\\Program Files (x86)\\World of Warcraft\\_classic_era_"),
                default_library_path: PathBuf::from("C:\\WoWSetLibrary\\ClassicEra"),
                active_set_id: None,
            },
            FlavorConfig {
                key: FlavorKey::Ptr,
                display_name: "Public Test Realm".into(),
                folder_name: "_ptr_".into(),
                wow_install_path: PathBuf::from("C:\\Program Files (x86)\\World of Warcraft\\_ptr_"),
                default_library_path: PathBuf::from("C:\\WoWSetLibrary\\PTR"),
                active_set_id: Some("set_ptr_clean".into()),
            },
            FlavorConfig {
                key: FlavorKey::Beta,
                display_name: "Beta".into(),
                folder_name: "_beta_".into(),
                wow_install_path: PathBuf::from("C:\\Program Files (x86)\\World of Warcraft\\_beta_"),
                default_library_path: PathBuf::from("C:\\WoWSetLibrary\\Beta"),
                active_set_id: None,
            },
            ],
            sets: vec![
        AddonSet {
            id: "set_retail_elvui".into(),
            name: "ElvUI Main".into(),
            flavor: FlavorKey::Retail,
            custom_directory: PathBuf::from("C:\\WoWSetLibrary\\Retail\\ElvUI-Main"),
            is_clean_slate: false,
            description: "Primary raid & Mythic+ interface built around ElvUI, Details!, and WeakAuras.".into(),
            last_swapped_at: None,
        },
        AddonSet {
            id: "set_retail_ellesmere".into(),
            name: "EllesmereUI Test".into(),
            flavor: FlavorKey::Retail,
            custom_directory: PathBuf::from("C:\\WoWSetLibrary\\Retail\\EllesmereUI-Test"),
            is_clean_slate: false,
            description: "Isolated EllesmereUI trial setup with zero ElvUI SavedVariables overlap.".into(),
            last_swapped_at: None,
        },
        AddonSet {
            id: "set_retail_clean".into(),
            name: "Clean Slate".into(),
            flavor: FlavorKey::Retail,
            custom_directory: PathBuf::from("C:\\WoWSetLibrary\\Retail\\Clean-Slate"),
            is_clean_slate: true,
            description: "Zero addons with default Blizzard UI for testing new packs or troubleshooting crashes.".into(),
            last_swapped_at: None,
        },
        AddonSet {
            id: "set_retail_archive".into(),
            name: "Season 1 Archive".into(),
            flavor: FlavorKey::Retail,
            custom_directory: PathBuf::from("D:\\WoWBackups\\SetLibrary\\Retail\\Season-1-Archive"),
            is_clean_slate: false,
            description: "Stored on secondary archive drive D: to demonstrate cross-drive safe copy-verify-swap.".into(),
            last_swapped_at: None,
        },
        AddonSet {
            id: "set_classic_raid".into(),
            name: "Classic Raid Suite".into(),
            flavor: FlavorKey::Classic,
            custom_directory: PathBuf::from("C:\\WoWSetLibrary\\Classic\\Raid-Suite"),
            is_clean_slate: false,
            description: "Lightweight Classic Progression raid setup with threat meter and swing timers.".into(),
            last_swapped_at: None,
        },
        AddonSet {
            id: "set_classic_era_hc".into(),
            name: "Hardcore Minimal".into(),
            flavor: FlavorKey::ClassicEra,
            custom_directory: PathBuf::from("C:\\WoWSetLibrary\\ClassicEra\\Hardcore-Minimal"),
            is_clean_slate: false,
            description: "Clean Classic Era leveling profile focused on Questie and survivability.".into(),
            last_swapped_at: None,
        },
            ],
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
            let cfg: AppConfig = serde_json::from_str(&content)
                .with_context(|| "Config file contains invalid JSON")?;
            return Ok(cfg);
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
        // Atomic config replace so a crash never truncates user data.
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn flavor_mut(&mut self, key: FlavorKey) -> &mut FlavorConfig {
        self.flavors
            .iter_mut()
            .find(|f| f.key == key)
            .expect("All WoW flavors exist in config")
    }

    pub fn flavor(&self, key: FlavorKey) -> &FlavorConfig {
        self.flavors
            .iter()
            .find(|f| f.key == key)
            .expect("All WoW flavors exist in config")
    }
}

pub fn config_path() -> PathBuf {
    // Portable mode: store config right beside the executable (like Arke).
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let candidate = dir.join("addonsetswap.json");
            // Fall back to OS config dir only if the binary folder is read-only.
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

/// Auto-detect common World of Warcraft install folders across Windows, macOS, and Linux (Wine/Lutris).
pub fn detect_wow_install_root() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = if cfg!(target_os = "windows") {
        vec![
            PathBuf::from(r"C:\Program Files (x86)\World of Warcraft"),
            PathBuf::from(r"C:\Program Files\World of Warcraft"),
            PathBuf::from(r"D:\Games\World of Warcraft"),
            PathBuf::from(r"E:\Games\World of Warcraft"),
        ]
    } else if cfg!(target_os = "macos") {
        vec![PathBuf::from("/Applications/World of Warcraft")]
    } else {
        let home = std::env::var("HOME").unwrap_or_default();
        vec![
            PathBuf::from(format!("{}/Games/world-of-warcraft/drive_c/Program Files (x86)/World of Warcraft", home)),
            PathBuf::from(format!("{}/.wine/drive_c/Program Files (x86)/World of Warcraft", home)),
        ]
    };

    candidates.into_iter().find(|p| p.exists())
}
