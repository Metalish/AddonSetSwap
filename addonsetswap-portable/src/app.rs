use chrono::Utc;
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use std::path::PathBuf;

use crate::config::{detect_wow_install_root, AddonSet, AppConfig, FlavorKey};
use crate::swap::{detect_swap_mode, dir_size, ensure_set_layout, execute_atomic_swap, is_wow_running, restore_backup, SwapMode};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Sets,
    Backups,
    Paths,
}

pub struct SetSwapApp {
    config: AppConfig,
    selected_flavor: FlavorKey,
    active_tab: Tab,
    new_set_name: String,
    new_set_dir: String,
    new_set_clean_slate: bool,
    status_banner: Option<(String, bool)>, // (message, is_error)
}

impl SetSwapApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = Color32::from_rgb(11, 15, 20);
        visuals.panel_fill = Color32::from_rgb(14, 19, 25);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(19, 26, 34);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 33, 43);
        cc.egui_ctx.set_visuals(visuals);

        let config = AppConfig::load_or_create().unwrap_or_default();
        let mut status_banner = None;

        if let Ok(Some(msg)) = crate::swap::recover_unfinished_swap() {
            status_banner = Some((msg, false));
        }

        Self {
            config,
            selected_flavor: FlavorKey::Retail,
            active_tab: Tab::Sets,
            new_set_name: String::new(),
            new_set_dir: String::new(),
            new_set_clean_slate: false,
            status_banner,
        }
    }

    fn push_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_banner = Some((msg.into(), is_error));
    }

    fn create_set(&mut self) {
        let name = self.new_set_name.trim().to_string();
        if name.is_empty() {
            self.push_status("Enter a set name first.", true);
            return;
        }
        let flavor = self.config.flavor(self.selected_flavor).clone();
        let slug = name.replace(' ', "-");
        let dir = if self.new_set_dir.trim().is_empty() {
            flavor.default_library_path.join(&slug)
        } else {
            PathBuf::from(self.new_set_dir.trim())
        };

        if let Err(err) = ensure_set_layout(&dir) {
            self.push_status(format!("Could not create set folders: {}", err), true);
            return;
        }

        let set = AddonSet {
            id: format!("set_{}", Utc::now().timestamp_millis()),
            name: name.clone(),
            flavor: self.selected_flavor,
            custom_directory: dir,
            is_clean_slate: self.new_set_clean_slate,
            description: if self.new_set_clean_slate {
                "Clean slate setup for testing new UI packs.".into()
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
        self.push_status(format!("Created set '{}'.", name), false);
    }

    fn switch_to_set(&mut self, target_id: &str) {
        let flavor = self.config.flavor(self.selected_flavor).clone();
        let outgoing = flavor
            .active_set_id
            .as_ref()
            .and_then(|id| self.config.sets.iter().find(|s| &s.id == id))
            .cloned();
        let Some(target) = self.config.sets.iter().find(|s| s.id == target_id).cloned() else {
            return;
        };

        match execute_atomic_swap(&flavor, outgoing.as_ref(), &target) {
            Ok(outcome) => {
                self.config.backups.insert(0, outcome.backup);
                self.config.flavor_mut(self.selected_flavor).active_set_id = Some(target.id.clone());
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

impl eframe::App for SetSwapApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("sidebar")
            .exact_width(220.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                ui.label(RichText::new("AddonSetSwap").size(18.0).strong());
                ui.label(
                    RichText::new("Portable WoW Addon Manager")
                        .size(11.0)
                        .color(Color32::from_rgb(128, 144, 162)),
                );
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label(RichText::new("WoW Flavor").size(11.0).color(Color32::from_rgb(128, 144, 162)));
                for flavor in FlavorKey::all() {
                    if ui
                        .selectable_label(self.selected_flavor == *flavor, flavor.label())
                        .clicked()
                    {
                        self.selected_flavor = *flavor;
                    }
                }

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label(RichText::new("Workspace").size(11.0).color(Color32::from_rgb(128, 144, 162)));
                ui.selectable_value(&mut self.active_tab, Tab::Sets, "Addon Sets");
                ui.selectable_value(&mut self.active_tab, Tab::Backups, "Backups & Rollback");
                ui.selectable_value(&mut self.active_tab, Tab::Paths, "Custom Paths");
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let wow_running = is_wow_running();
            let flavor_cfg = self.config.flavor(self.selected_flavor).clone();

            ui.horizontal(|ui| {
                ui.heading(format!("{} — Addon Sets", flavor_cfg.display_name));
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
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let visible_sets: Vec<AddonSet> = self
                            .config
                            .sets
                            .iter()
                            .filter(|s| s.flavor == self.selected_flavor)
                            .cloned()
                            .collect();

                        for set in &visible_sets {
                            let is_active = flavor_cfg.active_set_id.as_deref() == Some(set.id.as_str());
                            let swap_mode = detect_swap_mode(&flavor_cfg.wow_install_path, &set.custom_directory);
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
                                                self.switch_to_set(&set.id);
                                            }
                                        });
                                    });
                                });
                            ui.add_space(6.0);
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label(RichText::new("Create New Set or Clean Slate").strong());
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut self.new_set_name);
                            ui.checkbox(&mut self.new_set_clean_slate, "Clean Slate");
                            if ui.button("Pick Folder").clicked() {
                                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                    self.new_set_dir = dir.display().to_string();
                                }
                            }
                            if ui.button("Create Set").clicked() {
                                self.create_set();
                            }
                        });
                    });
                }
                Tab::Backups => {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let backups = self
                            .config
                            .backups
                            .iter()
                            .filter(|b| b.flavor == self.selected_flavor)
                            .cloned()
                            .collect::<Vec<_>>();
                        if backups.is_empty() {
                            ui.label("No rollback snapshots saved yet for this flavor.");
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
                                                match restore_backup(&flavor_cfg, &b) {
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
                    let fc = self.config.flavor_mut(self.selected_flavor);
                    let mut wow_path = fc.wow_install_path.display().to_string();
                    let mut lib_path = fc.default_library_path.display().to_string();

                    ui.label("WoW Flavor Install Directory");
                    ui.horizontal(|ui| {
                        if ui.text_edit_singleline(&mut wow_path).changed() {
                            fc.wow_install_path = PathBuf::from(&wow_path);
                            changed = true;
                        }
                        if ui.button("Browse").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                fc.wow_install_path = p;
                                changed = true;
                            }
                        }
                        if ui.button("Auto-Detect").clicked() {
                            if let Some(root) = detect_wow_install_root() {
                                fc.wow_install_path = root.join(&fc.folder_name);
                                changed = true;
                            }
                        }
                    });

                    ui.add_space(10.0);
                    ui.label("Default Custom Set Library Directory");
                    ui.horizontal(|ui| {
                        if ui.text_edit_singleline(&mut lib_path).changed() {
                            fc.default_library_path = PathBuf::from(&lib_path);
                            changed = true;
                        }
                        if ui.button("Browse").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                fc.default_library_path = p;
                                changed = true;
                            }
                        }
                    });

                    if changed {
                        let _ = self.config.save();
                    }
                }
            }
        });
    }
}
