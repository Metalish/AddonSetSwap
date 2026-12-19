use chrono::Utc;
use eframe::egui::{self, Color32, ColorImage, RichText, Rounding, Stroke, TextureHandle, Vec2};
use std::path::PathBuf;

use crate::config::{detect_wow_install_root, AddonSet, AppConfig, FlavorKey};
use crate::swap::{
    capture_live_into_set, detect_swap_mode, dir_size, ensure_set_layout, execute_atomic_swap,
    is_wow_running, recover_unfinished_swap, restore_backup, SwapMode,
};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Sets,
    Backups,
    Paths,
    CheatSheet,
}

pub struct AddonSetSwapApp {
    config: AppConfig,
    installed_variants: Vec<FlavorKey>,
    selected_flavor: Option<FlavorKey>,
    active_tab: Tab,
    icon_texture: Option<TextureHandle>,
    new_set_name: String,
    new_set_dir: String,
    new_set_clean_slate: bool,
    capture_current_live: bool,
    status_banner: Option<(String, bool)>,
}

impl AddonSetSwapApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = Color32::from_rgb(11, 15, 20);
        visuals.panel_fill = Color32::from_rgb(14, 19, 25);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(19, 26, 34);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 33, 43);
        cc.egui_ctx.set_visuals(visuals);

        let icon_texture = Self::load_icon_texture(&cc.egui_ctx);
        let config = AppConfig::load_or_create().unwrap_or_default();
        let installed_variants = config.installed_variants();
        let selected_flavor = installed_variants.first().copied();

        let mut status_banner = None;
        if let Ok(Some(msg)) = recover_unfinished_swap() {
            status_banner = Some((msg, false));
        }

        Self {
            config,
            installed_variants,
            selected_flavor,
            active_tab: if selected_flavor.is_some() {
                Tab::Sets
            } else {
                Tab::Paths
            },
            icon_texture,
            new_set_name: String::new(),
            new_set_dir: String::new(),
            new_set_clean_slate: false,
            capture_current_live: true,
            status_banner,
        }
    }

    fn load_icon_texture(ctx: &egui::Context) -> Option<TextureHandle> {
        let bytes = include_bytes!("../assets/icon.png");
        let img = image::load_from_memory(bytes).ok()?.into_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color_image = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        Some(ctx.load_texture("app_icon", color_image, egui::TextureOptions::LINEAR))
    }

    fn rescan_variants(&mut self) {
        self.installed_variants = self.config.installed_variants();
        if self
            .selected_flavor
            .map(|f| !self.installed_variants.contains(&f))
            .unwrap_or(true)
        {
            self.selected_flavor = self.installed_variants.first().copied();
        }
    }

    fn push_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_banner = Some((msg.into(), is_error));
    }

    fn create_set(&mut self, flavor: FlavorKey) {
        let name = self.new_set_name.trim().to_string();
        if name.is_empty() {
            self.push_status("Enter a folder/set name first (e.g. ElvUI_default_start).", true);
            return;
        }
        let slug = name.replace(' ', "_");
        // Lazily creates <MasterDir>/<Variant>/<SetName> only when the user engages!
        let dir = if self.new_set_dir.trim().is_empty() {
            self.config.variant_library_dir(flavor).join(&slug)
        } else {
            PathBuf::from(self.new_set_dir.trim())
        };

        if let Err(err) = ensure_set_layout(&dir) {
            self.push_status(format!("Could not create set directory: {}", err), true);
            return;
        }

        if !self.new_set_clean_slate && self.capture_current_live {
            let wow_variant_dir = self.config.variant_install_path(flavor);
            if let Err(err) = capture_live_into_set(&wow_variant_dir, &dir) {
                self.push_status(format!("Created folder, but failed copying live AddOns/WTF: {}", err), true);
                return;
            }
        }

        let set = AddonSet {
            id: format!("set_{}", Utc::now().timestamp_millis()),
            name: name.clone(),
            flavor,
            custom_directory: dir.clone(),
            is_clean_slate: self.new_set_clean_slate,
            description: if self.new_set_clean_slate {
                "Clean slate setup (empty AddOns & WTF).".into()
            } else if self.capture_current_live {
                "Captured from live AddOns & WTF folders.".into()
            } else {
                "Custom isolated AddOns + WTF set.".into()
            },
            last_swapped_at: None,
        };

        self.config.sets.push(set);
        let _ = self.config.save();
        self.new_set_name.clear();
        self.new_set_dir.clear();
        self.new_set_clean_slate = false;
        self.push_status(format!("Created '{}' at {}", name, dir.display()), false);
    }

    fn switch_to_set(&mut self, flavor: FlavorKey, target_id: &str) {
        let wow_variant_dir = self.config.variant_install_path(flavor);
        let variant_library_dir = self.config.variant_library_dir(flavor);

        let outgoing = self
            .config
            .active_set_id(flavor)
            .and_then(|id| self.config.sets.iter().find(|s| s.id == id))
            .cloned();
        let Some(target) = self.config.sets.iter().find(|s| s.id == target_id).cloned() else {
            return;
        };

        match execute_atomic_swap(
            flavor,
            &wow_variant_dir,
            &variant_library_dir,
            outgoing.as_ref(),
            &target,
        ) {
            Ok(outcome) => {
                self.config.backups.insert(0, outcome.backup);
                self.config.set_active_set(flavor, target.id.clone());
                if let Some(s) = self.config.sets.iter_mut().find(|s| s.id == target.id) {
                    s.last_swapped_at = Some(Utc::now());
                }
                let _ = self.config.save();
                let mode_label = match outcome.mode {
                    SwapMode::AtomicRename => "atomic rename",
                    SwapMode::CrossDriveCopySwap => "cross-drive copy-verify-swap",
                };
                self.push_status(
                    format!(
                        "Switched to '{}' in {} ms via {} (rollback backup saved).",
                        target.name, outcome.elapsed_ms, mode_label
                    ),
                    false,
                );
            }
            Err(err) => {
                self.push_status(format!("Swap aborted: {}", err), true);
            }
        }
    }
}

impl eframe::App for AddonSetSwapApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("sidebar")
            .exact_width(236.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                // Top-left custom icon + app name
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon_texture {
                        ui.image((tex.id(), Vec2::splat(30.0)));
                        ui.add_space(4.0);
                    }
                    ui.vertical(|ui| {
                        ui.label(RichText::new("AddonSetSwap").size(16.5).strong());
                        ui.label(
                            RichText::new("Portable Addon Manager")
                                .size(11.0)
                                .color(Color32::from_rgb(128, 144, 162)),
                        );
                    });
                });

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);

                // Renamed: "World of Warcraft" — shows ONLY installed variants
                ui.label(
                    RichText::new("World of Warcraft")
                        .size(11.5)
                        .strong()
                        .color(Color32::from_rgb(128, 144, 162)),
                );
                ui.add_space(4.0);

                if self.installed_variants.is_empty() {
                    ui.label(
                        RichText::new("No installed variants found.
Set your WoW folder in Config -> Custom Paths.")
                            .size(11.5)
                            .color(Color32::from_rgb(245, 158, 11)),
                    );
                } else {
                    for flavor in self.installed_variants.clone() {
                        let is_selected = self.selected_flavor == Some(flavor);
                        if ui.selectable_label(is_selected, flavor.label()).clicked() {
                            self.selected_flavor = Some(flavor);
                        }
                    }
                }

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);

                // Renamed: "Config"
                ui.label(
                    RichText::new("Config")
                        .size(11.5)
                        .strong()
                        .color(Color32::from_rgb(128, 144, 162)),
                );
                ui.add_space(4.0);
                ui.selectable_value(&mut self.active_tab, Tab::Sets, "Addon Sets");
                ui.selectable_value(&mut self.active_tab, Tab::Backups, "Backups & Rollback");
                ui.selectable_value(&mut self.active_tab, Tab::Paths, "Custom Paths");

                // Cheat Sheet pinned neatly at bottom of sidebar
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(10.0);
                    ui.selectable_value(&mut self.active_tab, Tab::CheatSheet, "Cheat Sheet & Guide");
                    ui.separator();
                    ui.add_space(4.0);
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let wow_running = is_wow_running();

            ui.horizontal(|ui| {
                let heading = match self.active_tab {
                    Tab::CheatSheet => "Cheat Sheet & Setup Guide".to_string(),
                    Tab::Paths => "Config — Custom Paths".to_string(),
                    _ => match self.selected_flavor {
                        Some(f) => format!("{} — {}", f.label(), match self.active_tab {
                            Tab::Backups => "Backups & Rollback",
                            _ => "Addon Sets",
                        }),
                        None => "World of Warcraft".to_string(),
                    },
                };
                ui.heading(heading);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status_text = if wow_running {
                        RichText::new("WoW Running (Swap Locked)").color(Color32::from_rgb(239, 68, 68))
                    } else {
                        RichText::new("Ready to Swap").color(Color32::from_rgb(34, 197, 94))
                    };
                    ui.label(status_text);
                });
            });

            ui.add_space(8.0);

            if let Some((msg, is_err)) = &self.status_banner {
                let color = if *is_err {
                    Color32::from_rgb(239, 68, 68)
                } else {
                    Color32::from_rgb(34, 197, 94)
                };
                egui::Frame::none()
                    .stroke(Stroke::new(1.0_f32, color))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).color(color));
                    });
                ui.add_space(8.0);
            }

            match self.active_tab {
                Tab::Sets => {
                    let Some(flavor) = self.selected_flavor else {
                        ui.label("No World of Warcraft installation selected. Open Config -> Custom Paths to browse to your WoW folder.");
                        return;
                    };
                    let wow_variant_dir = self.config.variant_install_path(flavor);

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let visible_sets: Vec<AddonSet> = self
                            .config
                            .sets
                            .iter()
                            .filter(|s| s.flavor == flavor)
                            .cloned()
                            .collect();

                        if visible_sets.is_empty() {
                            egui::Frame::none()
                                .fill(Color32::from_rgb(19, 26, 34))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 54)))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(16.0)
                                .show(ui, |ui| {
                                    ui.label(RichText::new("No sets created yet for this variant.").strong().size(14.5));
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "Sets you create will be stored under: {}",
                                            self.config.variant_library_dir(flavor).display()
                                        ))
                                        .size(12.0)
                                        .color(Color32::from_rgb(128, 144, 162)),
                                    );
                                    ui.label(
                                        RichText::new("The variant folder is created automatically only when you create your first set or backup.")
                                            .size(12.0)
                                            .color(Color32::from_rgb(128, 144, 162)),
                                    );
                                });
                        } else {
                            for set in &visible_sets {
                                let is_active = self.config.active_set_id(flavor) == Some(set.id.as_str());
                                let swap_mode = detect_swap_mode(&wow_variant_dir, &set.custom_directory);
                                let mode_text = match swap_mode {
                                    SwapMode::AtomicRename => "Same-volume atomic rename",
                                    SwapMode::CrossDriveCopySwap => "Cross-drive copy-verify-swap",
                                };
                                let size_mb = dir_size(&set.custom_directory) as f64 / (1024.0 * 1024.0);

                                egui::Frame::none()
                                    .fill(Color32::from_rgb(19, 26, 34))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 54)))
                                    .rounding(Rounding::same(8.0))
                                    .inner_margin(12.0)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(RichText::new(&set.name).strong().size(15.0));
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} · {:.1} MB · {}",
                                                        set.custom_directory.display(),
                                                        size_mb,
                                                        mode_text
                                                    ))
                                                    .size(11.5)
                                                    .color(Color32::from_rgb(128, 144, 162)),
                                                );
                                            });

                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if is_active {
                                                    ui.label(
                                                        RichText::new("Active")
                                                            .color(Color32::from_rgb(34, 197, 94))
                                                            .strong(),
                                                    );
                                                } else if ui
                                                    .add_enabled(
                                                        !wow_running,
                                                        egui::Button::new("Switch to Set").min_size(Vec2::new(112.0, 28.0)),
                                                    )
                                                    .clicked()
                                                {
                                                    self.switch_to_set(flavor, &set.id);
                                                }
                                            });
                                        });
                                    });
                                ui.add_space(6.0);
                            }
                        }

                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(10.0);
                        ui.label(RichText::new("Create New Addon Set").strong());
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Name:");
                            ui.text_edit_singleline(&mut self.new_set_name);
                            ui.checkbox(&mut self.new_set_clean_slate, "Clean Slate (empty)");
                            if !self.new_set_clean_slate {
                                ui.checkbox(&mut self.capture_current_live, "Copy current live AddOns/WTF");
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Folder (optional override):");
                            ui.text_edit_singleline(&mut self.new_set_dir);
                            if ui.button("Pick Folder").clicked() {
                                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                    self.new_set_dir = dir.display().to_string();
                                }
                            }
                            if ui.button("Create Set").clicked() {
                                self.create_set(flavor);
                            }
                        });
                    });
                }
                Tab::Backups => {
                    let Some(flavor) = self.selected_flavor else {
                        ui.label("Select an installed WoW variant first.");
                        return;
                    };
                    let wow_variant_dir = self.config.variant_install_path(flavor);

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let backups = self
                            .config
                            .backups
                            .iter()
                            .filter(|b| b.flavor == flavor)
                            .cloned()
                            .collect::<Vec<_>>();
                        if backups.is_empty() {
                            ui.label("No rollback snapshots saved yet for this variant.");
                        }
                        for b in backups {
                            egui::Frame::none()
                                .fill(Color32::from_rgb(19, 26, 34))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 54)))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(12.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(&b.source_set_name).strong());
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} · {}",
                                                    b.created_at.format("%Y-%m-%d %H:%M"),
                                                    b.note
                                                ))
                                                .size(11.5)
                                                .color(Color32::from_rgb(128, 144, 162)),
                                            );
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.button("Restore").clicked() {
                                                match restore_backup(&wow_variant_dir, &b) {
                                                    Ok(()) => self.push_status("Restored snapshot into WoW folder.", false),
                                                    Err(err) => self.push_status(format!("Restore failed: {}", err), true),
                                                }
                                            }
                                        });
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    });
                }
                Tab::Paths => {
                    let mut changed = false;
                    let mut wow_root = self.config.wow_install_root.display().to_string();
                    let mut master_dir = self.config.master_backup_dir.display().to_string();

                    ui.label(RichText::new("World of Warcraft Install Root").strong());
                    ui.label(
                        RichText::new("Only installed variants (_retail_, _forever_, _classic_) will appear in the sidebar.")
                            .size(11.5)
                            .color(Color32::from_rgb(128, 144, 162)),
                    );
                    ui.horizontal(|ui| {
                        if ui.text_edit_singleline(&mut wow_root).changed() {
                            self.config.wow_install_root = PathBuf::from(&wow_root);
                            changed = true;
                        }
                        if ui.button("Browse").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                self.config.wow_install_root = p;
                                changed = true;
                            }
                        }
                        if ui.button("Auto-Detect").clicked() {
                            if let Some(root) = detect_wow_install_root() {
                                self.config.wow_install_root = root;
                                changed = true;
                            } else {
                                self.push_status("Could not auto-detect WoW. Use Browse to pick it manually.", true);
                            }
                        }
                    });

                    ui.add_space(16.0);
                    ui.label(RichText::new("Master Backup Directory (Defaults to Desktop)").strong());
                    ui.label(
                        RichText::new("Each variant gets its own subfolder (Retail/, Forever/, Classic/) ONLY when you create a set or backup for it.")
                            .size(11.5)
                            .color(Color32::from_rgb(128, 144, 162)),
                    );
                    ui.horizontal(|ui| {
                        if ui.text_edit_singleline(&mut master_dir).changed() {
                            self.config.master_backup_dir = PathBuf::from(&master_dir);
                            changed = true;
                        }
                        if ui.button("Browse").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                self.config.master_backup_dir = p;
                                changed = true;
                            }
                        }
                    });

                    if changed {
                        self.rescan_variants();
                        let _ = self.config.save();
                    }

                    ui.add_space(18.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label(RichText::new("Detected Variants:").strong());
                    for k in FlavorKey::all() {
                        let exists = self.config.variant_install_path(*k).is_dir();
                        let text = if exists {
                            format!("{} ({}) — Installed", k.label(), k.folder_name())
                        } else {
                            format!("{} ({}) — Not found (hidden in sidebar)", k.label(), k.folder_name())
                        };
                        let col = if exists {
                            Color32::from_rgb(34, 197, 94)
                        } else {
                            Color32::from_rgb(128, 144, 162)
                        };
                        ui.label(RichText::new(text).color(col));
                    }
                }
                Tab::CheatSheet => {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let entries = [
                            ("World of Warcraft (Sidebar)", "Lists only installed WoW variants found inside your WoW install root: Retail (_retail_), Forever (_forever_), and Classic (_classic_). If a variant is missing, open Config -> Custom Paths and click Browse or Auto-Detect."),
                            ("Master Backup Directory", "Defaults to Desktop/AddonSetSwap. Variant folders (Retail/, Forever/, Classic/) are created lazily ONLY when you actually create a set or run a backup for that variant—no empty folders are ever pre-created."),
                            ("Creating a Set (Copy Live)", "Leave 'Clean Slate' unchecked and keep 'Copy current live AddOns/WTF' enabled to save a complete copy of your current UI (e.g. ElvUI_default_start) before changing anything."),
                            ("Clean Slate Setup", "Check 'Clean Slate' to create an empty AddOns & WTF directory. Switch to it when trying a conflicting UI overhaul (like EllesmereUI) so old SavedVariables never clash."),
                            ("Atomic Rename vs Cross-Drive Swap", "If your set folder is on the same drive as WoW, switching is an instant rename. If on another drive, the app safely copies, verifies size, and then swaps."),
                            ("Automatic Rollback Backup", "Before every swap, your active AddOns and WTF are backed up automatically under <MasterDir>/<Variant>/.backups/. Use Backups & Rollback to restore any previous state in one click."),
                            ("WoW Running Safety Lock", "Swapping is automatically blocked while World of Warcraft is running so SavedVariables files cannot be corrupted mid-write."),
                            ("Portable Mode", "Config (addonsetswap.json) stays right next to the executable. No installer required—move the .exe anywhere you like."),
                        ];
                        for (title, body) in entries {
                            egui::Frame::none()
                                .fill(Color32::from_rgb(19, 26, 34))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 54)))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(12.0)
                                .show(ui, |ui| {
                                    ui.label(RichText::new(title).strong().size(14.0));
                                    ui.add_space(3.0);
                                    ui.label(RichText::new(body).size(12.5).color(Color32::from_rgb(176, 188, 203)));
                                });
                            ui.add_space(6.0);
                        }
                    });
                }
            }
        });
    }
}
