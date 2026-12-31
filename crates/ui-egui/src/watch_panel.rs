//! Watch Folders Panel: automated directory monitoring and ingest management (AME Parity).

use std::sync::{Arc, Mutex};

use egui::{RichText, Ui};
use encodercraft_engine::{QueueManager, cmd::CommandRegistry};
use encodercraft_presets::PresetRegistry;
use encodercraft_watch::{PostProcessAction, WatchFolderConfig, WatchFolderService, WatchIngestLedger};

use crate::file_dialogs::{self, FileDialog, first};
use crate::i18n::tl;
use crate::icons;
use crate::theme::Tokens;

/// State for the watch folders panel.
pub struct WatchPanelState {
    pub configs: Vec<WatchFolderConfig>,
    pub selected_config_idx: Option<usize>,
    pub auto_encode_enabled: bool,
    pub last_scan_time: Option<std::time::Instant>,
    pub last_detected_count: usize,
    pub status_message: Option<String>,
    pub ledger: WatchIngestLedger,
}

impl Default for WatchPanelState {
    fn default() -> Self {
        Self {
            configs: Vec::new(),
            selected_config_idx: None,
            auto_encode_enabled: true,
            last_scan_time: None,
            last_detected_count: 0,
            status_message: None,
            ledger: WatchIngestLedger::new(),
        }
    }
}

/// Asks for a folder to watch; the answer adds it, encoding into `_encoded` inside it, and selects it.
fn ask_watch_folder() {
    file_dialogs::ask(FileDialog::folder().title(tl!("Select Watch Folder to Monitor")), |app, paths| {
        let Some(watch_dir) = first(paths) else {
            return;
        };
        let state = &mut app.watch_state;
        let out_dir = watch_dir.join("_encoded");
        let id = format!("watch-{}", state.configs.len() + 1);
        state.configs.push(WatchFolderConfig::new(id, watch_dir, out_dir, "Match Source - High Bitrate"));
        state.selected_config_idx = Some(state.configs.len() - 1);
        state.status_message = Some(tl!("Watch folder added. Files dropped here will be automatically encoded.").into());
    });
}

/// Renders the Watch Folders panel with management toolbar and configured folders table.
pub fn render_watch_panel(
    ui: &mut Ui,
    state: &mut WatchPanelState,
    queue_mgr: &Arc<QueueManager>,
    preset_registry: &Arc<Mutex<PresetRegistry>>,
    commands: &CommandRegistry,
    tokens: &Tokens,
) {
    crate::theme::vertical(ui, |ui| {
        // --- 1. Watch Folder Toolbar ---
        ui.horizontal(|ui| {
            if icons::button_with_label(
                ui,
                icons::Icon::Plus,
                tl!("Add Watch Folder…"),
                false,
                tokens,
                tl!("Select an incoming directory to monitor"),
            )
            .clicked()
            {
                ask_watch_folder();
            }

            let can_remove = state.selected_config_idx.is_some_and(|idx| idx < state.configs.len());
            ui.add_enabled_ui(can_remove, |ui| {
                if icons::button_with_label(ui, icons::Icon::Minus, tl!("Remove"), false, tokens, tl!("Remove selected watch folder")).clicked()
                    && let Some(idx) = state.selected_config_idx
                    && idx < state.configs.len()
                {
                    state.configs.remove(idx);
                    state.selected_config_idx = None;
                    state.status_message = Some(tl!("Watch folder removed.").into());
                }
            });

            ui.separator();

            let auto_icon = if state.auto_encode_enabled { icons::Icon::Check } else { icons::Icon::Close };
            let auto_label = if state.auto_encode_enabled { tl!("Auto-Encode: Active") } else { tl!("Auto-Encode: Paused") };
            if icons::button_with_label(ui, auto_icon, auto_label, state.auto_encode_enabled, tokens, tl!("Toggle background auto-encode")).clicked()
            {
                state.auto_encode_enabled = !state.auto_encode_enabled;
            }

            if ui.button(tl!("Scan Now")).on_hover_text(tl!("Immediately scan watch folders for settled media files")).clicked() {
                trigger_watch_scan(state, queue_mgr, preset_registry, commands);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(ref msg) = state.status_message {
                    ui.label(RichText::new(msg).small().color(tokens.accent_primary));
                }
            });
        });

        ui.add_space(4.0);
        ui.separator();

        // --- 2. Watch Folders Table ---
        if state.configs.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                icons::icon_label(ui, icons::Icon::Folder, 32.0, tokens.text_dim);
                ui.add_space(8.0);
                ui.heading(RichText::new(tl!("No Watch Folders Configured")).color(tokens.text_dim));
                ui.label(
                    RichText::new(tl!("Watch folders automatically detect, settle, and encode files dropped into monitored directories."))
                        .color(tokens.text_dim),
                );
                ui.add_space(12.0);
                if ui.button(tl!("Add Your First Watch Folder…")).clicked() {
                    ask_watch_folder();
                }
            });
            return;
        }

        // Table Header
        egui::Frame::new().fill(tokens.bg_surface_active).corner_radius(4).inner_margin(6.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tl!("Active")).strong().color(tokens.text_primary));
                ui.separator();
                ui.label(RichText::new(tl!("Watched Folder")).strong().color(tokens.text_primary));
                ui.separator();
                ui.label(RichText::new(tl!("Output Destination")).strong().color(tokens.text_primary));
                ui.separator();
                ui.label(RichText::new(tl!("Assigned Preset")).strong().color(tokens.text_primary));
                ui.separator();
                ui.label(RichText::new(tl!("Post-Action")).strong().color(tokens.text_primary));
            });
        });

        ui.add_space(2.0);

        egui::ScrollArea::vertical().id_salt("watch_panel_configs_scroll_area").auto_shrink([false; 2]).show(ui, |ui| {
            let mut remove_idx = None;
            for (idx, cfg) in state.configs.iter_mut().enumerate() {
                let is_selected = state.selected_config_idx == Some(idx);
                let row_bg = if is_selected { tokens.bg_surface_active } else { tokens.bg_surface };

                egui::Frame::new().fill(row_bg).corner_radius(4).inner_margin(6.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // Enabled checkbox
                        ui.checkbox(&mut cfg.enabled, "");

                        // Watch Directory Display
                        let watch_name = cfg.watch_dir.display().to_string();
                        let select_label = ui.selectable_label(is_selected, RichText::new(watch_name).strong());
                        if select_label.clicked() {
                            state.selected_config_idx = Some(idx);
                        }

                        ui.label(RichText::new("->").color(tokens.text_dim));

                        // Output Directory Display
                        let out_name = cfg.output_dir.display().to_string();
                        ui.label(RichText::new(out_name).color(tokens.text_secondary));

                        // Preset Badge
                        ui.label(RichText::new(format!("[{}]", cfg.preset_name)).color(tokens.accent_primary));

                        // Post-process action label
                        let post_label = match &cfg.post_action {
                            PostProcessAction::LeaveInPlace => tl!("Leave in place"),
                            PostProcessAction::MoveToProcessed(_) => tl!("Move to _processed"),
                            PostProcessAction::DeleteSource => tl!("Delete source"),
                            PostProcessAction::MoveToErrors(_) => tl!("Move to _errors"),
                            PostProcessAction::MoveToArchive(_) => tl!("Archive (timestamped)"),
                        };
                        ui.label(RichText::new(post_label).small().color(tokens.text_dim));

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icons::button(ui, icons::Icon::Trash, 16.0, false, tokens, tl!("Delete watch folder")).clicked() {
                                remove_idx = Some(idx);
                            }
                            if icons::button_with_label(ui, icons::Icon::Folder, tl!("Change Output…"), false, tokens, tl!("Select Output Directory"))
                                .clicked()
                            {
                                let id = cfg.id.clone();
                                let owner = file_dialogs::Owner::of(("watch output", &id));
                                file_dialogs::ask_for(owner, FileDialog::folder().title(tl!("Select Output Directory")), move |app, paths| {
                                    if let Some(new_out) = first(paths)
                                        && let Some(cfg) = app.watch_state.configs.iter_mut().find(|cfg| cfg.id == id)
                                    {
                                        cfg.output_dir = new_out;
                                    }
                                });
                            }
                        });
                    });
                });
                ui.add_space(2.0);
            }

            if let Some(r_idx) = remove_idx
                && r_idx < state.configs.len()
            {
                state.configs.remove(r_idx);
                state.selected_config_idx = None;
            }

            // --- 3. Selected Watch Folder Details & Multi-Target Routing ---
            if let Some(idx) = state.selected_config_idx
                && idx < state.configs.len()
            {
                let cfg = &mut state.configs[idx];
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);

                egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(8.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tl!("Watch Folder Details:")).strong().color(tokens.text_primary));
                        ui.label(RichText::new(cfg.watch_dir.display().to_string()).color(tokens.accent_primary));
                    });

                    ui.add_space(4.0);

                    // Post-processing action selector
                    ui.horizontal(|ui| {
                        ui.label(tl!("Source Archiving / Post-Action:"));
                        let is_leave = matches!(cfg.post_action, PostProcessAction::LeaveInPlace);
                        let is_proc = matches!(cfg.post_action, PostProcessAction::MoveToProcessed(_));
                        let is_arch = matches!(cfg.post_action, PostProcessAction::MoveToArchive(_));
                        let is_del = matches!(cfg.post_action, PostProcessAction::DeleteSource);

                        if ui.selectable_label(is_leave, tl!("Leave in place")).clicked() {
                            cfg.post_action = PostProcessAction::LeaveInPlace;
                        }
                        if ui.selectable_label(is_proc, tl!("Move to /Source/")).clicked() {
                            cfg.post_action = PostProcessAction::MoveToProcessed(cfg.watch_dir.join("Source"));
                        }
                        if ui.selectable_label(is_arch, tl!("Archive (Timestamped)")).clicked() {
                            cfg.post_action = PostProcessAction::MoveToArchive(cfg.watch_dir.join("Archive"));
                        }
                        if ui.selectable_label(is_del, tl!("Delete Source")).clicked() {
                            cfg.post_action = PostProcessAction::DeleteSource;
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(RichText::new(tl!("Output Target Presets (1-to-N Routing):")).strong().color(tokens.text_primary));

                    let mut target_to_remove = None;
                    let targets_count = cfg.targets.len();
                    let cfg_id = cfg.id.clone();
                    for (t_idx, target) in cfg.targets.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("#{}:", t_idx + 1)).color(tokens.text_dim));
                            ui.label(RichText::new(&target.preset_name).strong().color(tokens.accent_primary));

                            let out_path = target.output_dir.as_ref().unwrap_or(&cfg.output_dir);
                            ui.label(RichText::new(format!("-> {}", out_path.display())).small().color(tokens.text_secondary));

                            if icons::button_with_label(ui, icons::Icon::Folder, tl!("Subfolder…"), false, tokens, tl!("Custom target directory"))
                                .clicked()
                            {
                                let id = cfg_id.clone();
                                let owner = file_dialogs::Owner::of(("watch target", &id, t_idx));
                                let dialog = FileDialog::folder().title(tl!("Select Target Output Subdirectory"));
                                file_dialogs::ask_for(owner, dialog, move |app, paths| {
                                    if let Some(picked) = first(paths)
                                        && let Some(target) =
                                            app.watch_state.configs.iter_mut().find(|cfg| cfg.id == id).and_then(|cfg| cfg.targets.get_mut(t_idx))
                                    {
                                        target.output_dir = Some(picked);
                                    }
                                });
                            }

                            if targets_count > 1 && icons::button(ui, icons::Icon::Trash, 14.0, false, tokens, tl!("Remove target")).clicked() {
                                target_to_remove = Some(t_idx);
                            }
                        });
                    }

                    if let Some(del_t) = target_to_remove
                        && del_t < cfg.targets.len()
                    {
                        cfg.targets.remove(del_t);
                    }

                    ui.add_space(4.0);
                    if ui.button(tl!("+ Add Output Preset Target…")).clicked() {
                        cfg.targets.push(encodercraft_watch::WatchTargetConfig::new("Match Source - High Bitrate", None));
                    }
                });
            }
        });
    });
}

/// Triggers a scan pass across all active watch folders and automatically queues settled jobs.
pub fn trigger_watch_scan(
    state: &mut WatchPanelState,
    queue_mgr: &Arc<QueueManager>,
    preset_registry: &Arc<Mutex<PresetRegistry>>,
    commands: &CommandRegistry,
) {
    if state.configs.is_empty() {
        return;
    }

    let registry = preset_registry.lock().map(|g| g.clone()).unwrap_or_default();
    let mut service = WatchFolderService::with_ledger(registry, state.ledger.clone());
    for cfg in &state.configs {
        service.add_config(cfg.clone());
    }

    match service.scan_once() {
        Ok(jobs) => {
            let count = jobs.len();
            state.last_detected_count = count;
            state.last_scan_time = Some(std::time::Instant::now());
            let mut queued = 0;
            let mut failures = Vec::new();

            for (_folder_id, spec) in jobs {
                let params = match serde_json::to_value(spec) {
                    Ok(params) => params,
                    Err(error) => {
                        failures.push(format!("could not serialize detected job: {error}"));
                        continue;
                    }
                };
                match commands.dispatch(queue_mgr, "queue.add", params) {
                    Ok(_) => queued += 1,
                    Err(error) => failures.push(error.to_string()),
                }
            }

            if failures.is_empty() && count > 0 {
                state.status_message = Some(crate::i18n::fill("Found & queued {count} settled media files.", &[("count", &queued.to_string())]));
            } else if let Some(first_error) = failures.first() {
                state.status_message = Some(crate::i18n::fill(
                    "Queued {queued} of {count} settled files; {failed} could not be queued. First error: {error}",
                    &[
                        ("queued", &queued.to_string()),
                        ("count", &count.to_string()),
                        ("failed", &failures.len().to_string()),
                        ("error", first_error),
                    ],
                ));
            } else {
                state.status_message = Some(tl!("Watch scan complete: no new settled files.").into());
            }
        }
        Err(err) => {
            state.status_message = Some(crate::i18n::fill("Scan error: {error}", &[("error", &err.to_string())]));
        }
    }
}
