//! Preset browser: searchable, categorized tree view of factory and user presets.

use std::sync::Arc;

use egui::{RichText, Ui};
use encodercraft_core::CraftJobSpec;
use encodercraft_engine::{QueueManager, cmd::CommandRegistry};
use encodercraft_presets::catalog::{self, PresetRow, SortColumn};
use encodercraft_presets::{EncodingPreset, PresetCategory};

use crate::i18n::tl;
use crate::icons;
use crate::theme::Tokens;

/// Returns a user-friendly human readable name for video codecs.
pub fn human_video_codec_name(codec: Option<&str>) -> &'static str {
    match codec.map(str::to_ascii_lowercase).as_deref() {
        Some("h264" | "avc" | "x264") => "H.264 / AVC",
        Some("hevc" | "h265" | "x265") => "H.265 / HEVC",
        Some("av1" | "rav1e" | "svt-av1") => "AV1",
        Some("vp9") => "VP9",
        Some("vp8") => "VP8",
        Some("prores") => "Apple ProRes",
        Some("dnxhd" | "dnxhr") => "Avid DNxHD / DNxHR",
        Some("mjpeg") => "Motion JPEG",
        Some("rawvideo" | "uncompressed") => "Uncompressed",
        Some(_) => tl!("Custom Codec"),
        None => tl!("Match Source"),
    }
}

/// Returns a user-friendly human readable name for audio codecs.
pub fn human_audio_codec_name(codec: Option<&str>) -> &'static str {
    match codec.map(str::to_ascii_lowercase).as_deref() {
        Some("aac") => "AAC",
        Some("pcm" | "pcm_s16le" | "pcm_s24le" | "pcm_f32le") => "Uncompressed PCM",
        Some("mp3") => "MP3",
        Some("flac") => "FLAC Lossless",
        Some("vorbis" | "ogg") => "Ogg Vorbis",
        Some("opus") => "Opus",
        Some("ac3") => "Dolby Digital (AC-3)",
        Some(_) => tl!("Custom Audio"),
        None => tl!("Match Source"),
    }
}

/// State for the preset browser panel.
pub struct PresetBrowserState {
    pub search_query: String,
    pub selected_category: Option<PresetCategory>,
    pub selected_preset: Option<EncodingPreset>,
    pub editor: crate::preset_editor::PresetEditorState,
    pub sort_column: Option<SortColumn>,
    pub sort_descending: bool,
    pub status: Option<String>,
    pub pending_updates: Vec<(String, CraftJobSpec)>,
    pub expanded_groups: std::collections::HashSet<String>,
    pub column_settings: PresetColumnSettings,
}

/// User-adjustable column width settings for Preset Browser table (AME Parity).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PresetColumnSettings {
    pub name: Option<f32>,
    pub format: f32,
    pub frame_size: f32,
    pub frame_rate: f32,
    pub target_rate: f32,
}

impl Default for PresetColumnSettings {
    fn default() -> Self {
        Self {
            name: None,
            format: PresetColumnWidths::FORMAT,
            frame_size: PresetColumnWidths::FRAME_SIZE,
            frame_rate: PresetColumnWidths::FRAME_RATE,
            target_rate: PresetColumnWidths::TARGET_RATE,
        }
    }
}

impl Default for PresetBrowserState {
    fn default() -> Self {
        let mut expanded_groups = std::collections::HashSet::new();
        expanded_groups.insert("User Presets & Groups".to_string());
        expanded_groups.insert("System Presets".to_string());
        expanded_groups.insert("Broadcast & Production".to_string());
        expanded_groups.insert("Web Video & Streaming".to_string());
        Self {
            search_query: String::new(),
            selected_category: None,
            selected_preset: None,
            editor: crate::preset_editor::PresetEditorState::default(),
            sort_column: None,
            sort_descending: false,
            status: None,
            pending_updates: Vec::new(),
            expanded_groups,
            column_settings: PresetColumnSettings::default(),
        }
    }
}

/// Renders the preset browser pane.
pub fn render_preset_browser(
    ui: &mut Ui,
    state: &mut PresetBrowserState,
    queue_mgr: &Arc<QueueManager>,
    commands: &CommandRegistry,
    selected_job_ids: &[String],
    tokens: &Tokens,
) -> Option<crate::commands::AppCommand> {
    let mut chosen_command = None;
    crate::theme::vertical(ui, |ui| {
        // --- 1. Top Search & Action Bar (Full Width Search with Apply and New buttons) ---
        ui.horizontal(|ui| {
            icons::icon_label(ui, icons::Icon::Search, 14.0, tokens.text_dim);
            let search_width = (ui.available_width() - 170.0).max(120.0);
            ui.add(egui::TextEdit::singleline(&mut state.search_query).desired_width(search_width).hint_text(tl!("Search presets…")));

            let can_apply = state.selected_preset.is_some() && !selected_job_ids.is_empty();
            ui.add_enabled_ui(can_apply, |ui| {
                if icons::button_with_label(ui, icons::Icon::Check, tl!("Apply"), false, tokens, tl!("Apply selected preset to queue (double-click)"))
                    .clicked()
                {
                    chosen_command = Some(crate::commands::AppCommand::ApplyPreset);
                }
            });

            if icons::button_with_label(ui, icons::Icon::Plus, tl!("New"), false, tokens, tl!("Create custom encoding preset")).clicked() {
                chosen_command = Some(crate::commands::AppCommand::CreatePreset);
            }
        });

        ui.add_space(tokens.section_gap);

        // --- 2. Secondary Action Bar (Import / Export / Delete) ---
        ui.horizontal(|ui| {
            if ui.button(tl!("Import…")).on_hover_text(tl!("Import an encoderCraft preset bundle (.json)")).clicked() {
                chosen_command = Some(crate::commands::AppCommand::ImportPresets);
            }
            if ui.button(tl!("Export…")).on_hover_text(tl!("Export user presets as an encoderCraft preset bundle")).clicked() {
                chosen_command = Some(crate::commands::AppCommand::ExportPresets);
            }
            let deletable = state.selected_preset.as_ref().is_some_and(|preset| preset.category == PresetCategory::Custom);
            let delete_label = crate::commands::AppCommand::DeletePreset
                .info()
                .map_or_else(|| tl!("Delete Preset").to_owned(), |info| crate::i18n::command_label(info.id, info.label));
            if ui.add_enabled(deletable, egui::Button::new(delete_label)).on_hover_text(tl!("Delete the selected user preset")).clicked() {
                chosen_command = Some(crate::commands::AppCommand::DeletePreset);
            }
        });

        if let Some(msg) = &state.status {
            ui.label(RichText::new(msg).small().color(tokens.text_dim));
        }

        ui.add_space(2.0);

        // --- 3. Presets Query & Table Header ---
        let presets: Vec<EncodingPreset> = match commands.dispatch(queue_mgr, "preset.list", serde_json::json!({})) {
            Ok(value) => match serde_json::from_value(value) {
                Ok(presets) => presets,
                Err(error) => {
                    state.status = Some(crate::i18n::fill("Preset list returned invalid data: {error}", &[("error", &error.to_string())]));
                    Vec::new()
                }
            },
            Err(error) => {
                state.status = Some(crate::i18n::fill("Could not list presets: {error}", &[("error", &error.to_string())]));
                Vec::new()
            }
        };

        let cols = PresetColumnWidths::compute_with_settings(ui.available_width(), &state.column_settings);

        // Fixed Table Header (AME Parity: stays visible when scrolling presets)
        render_preset_table_header(ui, state, tokens, cols);
        ui.separator();

        // --- 4. Hierarchical Tree Scroll Area strictly bounded to pane height ---
        egui::ScrollArea::both().id_salt("preset_browser_scroll").max_height(ui.available_height().max(60.0)).auto_shrink([false, false]).show(
            ui,
            |ui| {
                ui.set_clip_rect(ui.clip_rect());
                let is_searching = !state.search_query.trim().is_empty();

                if is_searching {
                    // Flat search results list
                    let mut table = catalog::filter_rows(catalog::rows(&presets), &state.search_query, state.selected_category);
                    if let Some(col) = state.sort_column {
                        catalog::sort_rows(&mut table, col, state.sort_descending);
                    }

                    if table.is_empty() {
                        ui.add_space(16.0);
                        ui.label(RichText::new(tl!("No matching presets found.")).color(tokens.text_dim));
                    } else {
                        for row in &table {
                            let Some(preset) = presets.iter().find(|p| p.name == row.name) else { continue };
                            let mut ctx = PresetRowContext { state, selected_job_ids, queue_mgr, tokens, cols, indent: 0.0 };
                            if let Some(cmd) = render_preset_row(ui, row, preset, &mut ctx) {
                                chosen_command = Some(cmd);
                            }
                        }
                    }
                } else {
                    // Tree Group 1: User Presets & Groups
                    let user_group_name = "User Presets & Groups";
                    let is_user_expanded = state.expanded_groups.contains(user_group_name);
                    let user_presets: Vec<EncodingPreset> = presets.iter().filter(|p| p.category == PresetCategory::Custom).cloned().collect();

                    ui.horizontal(|ui| {
                        let chevron = if is_user_expanded { icons::Icon::ChevronDown } else { icons::Icon::ChevronRight };
                        if icons::button(ui, chevron, 16.0, false, tokens, tl!("Toggle User Presets")).clicked() {
                            if is_user_expanded {
                                state.expanded_groups.remove(user_group_name);
                            } else {
                                state.expanded_groups.insert(user_group_name.to_string());
                            }
                        }
                        icons::icon_label(ui, icons::Icon::Folder, 14.0, tokens.accent_primary);
                        ui.label(RichText::new(format!("{} ({})", tl!(user_group_name), user_presets.len())).strong());
                    });

                    if is_user_expanded {
                        if user_presets.is_empty() {
                            ui.horizontal(|ui| {
                                ui.add_space(24.0);
                                ui.label(
                                    RichText::new(tl!("(No user presets created yet. Click 'New' above to create one.)"))
                                        .small()
                                        .color(tokens.text_dim),
                                );
                            });
                        } else {
                            let user_rows = catalog::rows(&user_presets);
                            for row in &user_rows {
                                let Some(preset) = user_presets.iter().find(|p| p.name == row.name) else { continue };
                                let mut ctx = PresetRowContext { state, selected_job_ids, queue_mgr, tokens, cols, indent: 16.0 };
                                if let Some(cmd) = render_preset_row(ui, row, preset, &mut ctx) {
                                    chosen_command = Some(cmd);
                                }
                            }
                        }
                    }

                    ui.add_space(2.0);

                    // Tree Group 2: System Presets
                    let sys_group_name = "System Presets";
                    let is_sys_expanded = state.expanded_groups.contains(sys_group_name);
                    let system_presets: Vec<EncodingPreset> = presets.iter().filter(|p| p.category != PresetCategory::Custom).cloned().collect();

                    ui.horizontal(|ui| {
                        let chevron = if is_sys_expanded { icons::Icon::ChevronDown } else { icons::Icon::ChevronRight };
                        if icons::button(ui, chevron, 16.0, false, tokens, tl!("Toggle System Presets")).clicked() {
                            if is_sys_expanded {
                                state.expanded_groups.remove(sys_group_name);
                            } else {
                                state.expanded_groups.insert(sys_group_name.to_string());
                            }
                        }
                        icons::icon_label(ui, icons::Icon::Folder, 14.0, tokens.text_dim);
                        ui.label(RichText::new(format!("{} ({})", tl!(sys_group_name), system_presets.len())).strong());
                    });

                    if is_sys_expanded {
                        for cat in PresetCategory::ALL_SYSTEM {
                            let cat_presets: Vec<EncodingPreset> = system_presets.iter().filter(|p| p.category == *cat).cloned().collect();
                            if cat_presets.is_empty() {
                                continue;
                            }
                            let cat_name = cat.label();
                            let is_cat_expanded = state.expanded_groups.contains(cat_name);

                            ui.horizontal(|ui| {
                                ui.add_space(18.0);
                                let chevron = if is_cat_expanded { icons::Icon::ChevronDown } else { icons::Icon::ChevronRight };
                                if icons::button(ui, chevron, 14.0, false, tokens, tl!("Toggle category")).clicked() {
                                    if is_cat_expanded {
                                        state.expanded_groups.remove(cat_name);
                                    } else {
                                        state.expanded_groups.insert(cat_name.to_string());
                                    }
                                }
                                icons::icon_label(ui, icons::Icon::Preset, 13.0, tokens.text_dim);
                                ui.label(RichText::new(format!("{} ({})", tl!(cat_name), cat_presets.len())).small().color(tokens.text_secondary));
                            });

                            if is_cat_expanded {
                                let cat_rows = catalog::rows(&cat_presets);
                                for row in &cat_rows {
                                    let Some(preset) = cat_presets.iter().find(|p| p.name == row.name) else { continue };
                                    let mut ctx = PresetRowContext { state, selected_job_ids, queue_mgr, tokens, cols, indent: 28.0 };
                                    if let Some(cmd) = render_preset_row(ui, row, preset, &mut ctx) {
                                        chosen_command = Some(cmd);
                                    }
                                }
                            }
                        }
                    }
                }
            },
        );

        // --- 5. Detail Card & Actions for Selected Preset ---
        if let Some(ref preset) = state.selected_preset {
            ui.separator();
            egui::Frame::new()
                .fill(tokens.bg_panel_darker)
                .stroke(egui::Stroke::new(1.0, tokens.border_subtle))
                .corner_radius(tokens.radius_sm)
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.label(RichText::new(&preset.name).strong().color(tokens.accent_primary));
                    ui.label(RichText::new(&preset.description).small().color(tokens.text_dim));

                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tl!("Container:")).small().color(tokens.text_dim));
                        ui.label(RichText::new(preset.container.display_name()).small());
                    });

                    if let Some(ref v) = preset.video {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tl!("Video:")).small().color(tokens.text_dim));
                            ui.label(RichText::new(human_video_codec_name(Some(&v.codec))).small());
                        });
                    }

                    if let Some(ref a) = preset.audio {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tl!("Audio:")).small().color(tokens.text_dim));
                            ui.label(RichText::new(human_audio_codec_name(Some(&a.codec))).small());
                        });
                    }

                    ui.add_space(4.0);

                    // AME Format Guardrail: Incompatible source-to-preset format guards
                    let has_jobs = !selected_job_ids.is_empty();
                    let incompatible_warning: Option<&'static str> = if has_jobs {
                        let any_audio = selected_job_ids.iter().any(|id| is_job_audio_only(id, queue_mgr));
                        let any_doc =
                            selected_job_ids.iter().any(|id| get_job_stream_kind(id, queue_mgr).is_some_and(|k| k.is_document() || k.is_vector()));
                        if any_audio && preset.video.is_some() {
                            Some(tl!("Cannot apply video presets to audio-only files (MP3/WAV/FLAC)"))
                        } else if any_doc && preset.video.is_some() {
                            Some(tl!("Cannot apply video presets to Document / Vector files without rasterization"))
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let is_incompatible = incompatible_warning.is_some();

                    if let Some(warn_text) = incompatible_warning {
                        ui.horizontal(|ui| {
                            icons::icon_label(ui, icons::Icon::Info, 13.0, tokens.status_failed);
                            ui.label(
                                RichText::new(crate::i18n::fill("Format Guard: {warning}", &[("warning", warn_text)]))
                                    .small()
                                    .color(tokens.status_failed),
                            );
                        });
                        ui.add_space(2.0);
                    }

                    // Apply to selected job buttons (batch support)
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(has_jobs && !is_incompatible, |ui| {
                            let apply_btn = icons::button_with_label(
                                ui,
                                icons::Icon::Check,
                                crate::commands::AppCommand::ApplyPreset.info().map_or(tl!("Apply Preset"), |info| info.label),
                                false,
                                tokens,
                                if is_incompatible {
                                    tl!("Disabled: Preset is incompatible with source media stream type")
                                } else {
                                    tl!("Replace target preset on selected job(s)")
                                },
                            );
                            if apply_btn.clicked() {
                                chosen_command = Some(crate::commands::AppCommand::ApplyPreset);
                            }

                            let add_target_btn = icons::button_with_label(
                                ui,
                                icons::Icon::Plus,
                                crate::commands::AppCommand::AddPresetTarget.info().map_or(tl!("Add Preset as Output"), |info| info.label),
                                false,
                                tokens,
                                if is_incompatible {
                                    tl!("Disabled: Preset is incompatible with source media stream type")
                                } else {
                                    tl!("Add this preset as an additional output target on selected job(s)")
                                },
                            );
                            if add_target_btn.clicked() {
                                chosen_command = Some(crate::commands::AppCommand::AddPresetTarget);
                            }
                        });
                    });
                });
        }
    });

    // Render preset editor modal dialog if active
    crate::preset_editor::render_preset_editor(ui.ctx(), &mut state.editor, commands, queue_mgr, tokens);
    chosen_command
}

/// Calculated column widths for Preset Browser table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresetColumnWidths {
    pub name: f32,
    pub format: f32,
    pub frame_size: f32,
    pub frame_rate: f32,
    pub target_rate: f32,
}

impl PresetColumnWidths {
    pub const FORMAT: f32 = 90.0;
    pub const FRAME_SIZE: f32 = 75.0;
    pub const FRAME_RATE: f32 = 65.0;
    pub const TARGET_RATE: f32 = 65.0;

    pub fn compute(available_width: f32) -> Self {
        Self::compute_with_settings(available_width, &PresetColumnSettings::default())
    }

    pub fn compute_with_settings(available_width: f32, settings: &PresetColumnSettings) -> Self {
        let fixed = settings.format + settings.frame_size + settings.frame_rate + settings.target_rate + 24.0;
        let default_name = (available_width - fixed).max(110.0);
        let name = settings.name.unwrap_or(default_name).max(80.0);
        Self { name, format: settings.format, frame_size: settings.frame_size, frame_rate: settings.frame_rate, target_rate: settings.target_rate }
    }

    pub fn total_width(&self) -> f32 {
        self.name + self.format + self.frame_size + self.frame_rate + self.target_rate
    }
}

fn render_resizable_preset_header<R>(ui: &mut Ui, col_id: &str, width: &mut f32, tokens: &Tokens, add_contents: impl FnOnce(&mut Ui, f32) -> R) -> R {
    let w = *width;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 18.0), egui::Sense::hover());
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    cell_ui.set_clip_rect(rect);
    let result = add_contents(&mut cell_ui, w);

    let handle_rect = egui::Rect::from_min_max(egui::pos2(rect.max.x - 4.0, rect.min.y - 2.0), egui::pos2(rect.max.x + 4.0, rect.max.y + 2.0));
    let handle_id = ui.scope_id().with("preset_col_divider").with(col_id);
    let handle_resp = ui.interact(handle_rect, handle_id, egui::Sense::click_and_drag());
    if handle_resp.dragged() {
        *width = (*width + handle_resp.drag_delta().x).clamp(40.0, 600.0);
        ui.ctx().request_repaint();
    }
    if handle_resp.hovered() || handle_resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
        ui.painter().vline(rect.max.x, rect.min.y..=rect.max.y, egui::Stroke::new(1.5, tokens.accent_primary));
    } else {
        ui.painter().vline(rect.max.x, rect.min.y + 2.0..=rect.max.y - 2.0, egui::Stroke::new(1.0, tokens.border_subtle));
    }
    result
}

fn render_preset_table_header(ui: &mut Ui, state: &mut PresetBrowserState, tokens: &Tokens, cols: PresetColumnWidths) {
    let mut sort_toggle: Option<SortColumn> = None;
    egui::Frame::new().fill(tokens.bg_panel_darker).inner_margin(egui::vec2(tokens.panel_inset, 3.0)).show(ui, |ui| {
        ui.horizontal(|ui| {
            // Preset Name
            let mut name_w = cols.name;
            let arrow_name = match (state.sort_column == Some(SortColumn::Name), state.sort_descending) {
                (true, true) => " ▼",
                (true, false) => " ▲",
                _ => "",
            };
            let name_label = format!("{}{arrow_name}", tl!("Preset Name"));
            let name_clicked = render_resizable_preset_header(ui, "name", &mut name_w, tokens, |ui, _| {
                ui.add(egui::Button::new(RichText::new(&name_label).small().strong()).frame(false)).clicked()
            });
            if name_clicked {
                sort_toggle = Some(SortColumn::Name);
            }
            if (name_w - cols.name).abs() > 0.5 {
                state.column_settings.name = Some(name_w);
            }

            // Format
            let arrow_fmt = match (state.sort_column == Some(SortColumn::Format), state.sort_descending) {
                (true, true) => " ▼",
                (true, false) => " ▲",
                _ => "",
            };
            let fmt_label = format!("{}{arrow_fmt}", tl!("Format"));
            let fmt_clicked = render_resizable_preset_header(ui, "format", &mut state.column_settings.format, tokens, |ui, _| {
                ui.add(egui::Button::new(RichText::new(&fmt_label).small().strong()).frame(false)).clicked()
            });
            if fmt_clicked {
                sort_toggle = Some(SortColumn::Format);
            }

            // Frame Size
            let arrow_size = match (state.sort_column == Some(SortColumn::FrameSize), state.sort_descending) {
                (true, true) => " ▼",
                (true, false) => " ▲",
                _ => "",
            };
            let size_label = format!("{}{arrow_size}", tl!("Frame Size"));
            let size_clicked = render_resizable_preset_header(ui, "size", &mut state.column_settings.frame_size, tokens, |ui, _| {
                ui.add(egui::Button::new(RichText::new(&size_label).small().strong()).frame(false)).clicked()
            });
            if size_clicked {
                sort_toggle = Some(SortColumn::FrameSize);
            }

            // Frame Rate
            let arrow_rate = match (state.sort_column == Some(SortColumn::FrameRate), state.sort_descending) {
                (true, true) => " ▼",
                (true, false) => " ▲",
                _ => "",
            };
            let rate_label = format!("{}{arrow_rate}", tl!("Frame Rate"));
            let rate_clicked = render_resizable_preset_header(ui, "rate", &mut state.column_settings.frame_rate, tokens, |ui, _| {
                ui.add(egui::Button::new(RichText::new(&rate_label).small().strong()).frame(false)).clicked()
            });
            if rate_clicked {
                sort_toggle = Some(SortColumn::FrameRate);
            }

            // Target Rate
            let arrow_target = match (state.sort_column == Some(SortColumn::TargetRate), state.sort_descending) {
                (true, true) => " ▼",
                (true, false) => " ▲",
                _ => "",
            };
            let target_label = format!("{}{arrow_target}", tl!("Target Rate"));
            let target_clicked = render_resizable_preset_header(ui, "target", &mut state.column_settings.target_rate, tokens, |ui, _| {
                ui.add(egui::Button::new(RichText::new(&target_label).small().strong()).frame(false)).clicked()
            });
            if target_clicked {
                sort_toggle = Some(SortColumn::TargetRate);
            }
        });
    });

    if let Some(col) = sort_toggle {
        state.sort_descending = state.sort_column == Some(col) && !state.sort_descending;
        state.sort_column = Some(col);
    }
}

struct PresetRowContext<'a> {
    state: &'a mut PresetBrowserState,
    selected_job_ids: &'a [String],
    queue_mgr: &'a Arc<QueueManager>,
    tokens: &'a Tokens,
    cols: PresetColumnWidths,
    indent: f32,
}

fn render_preset_row(ui: &mut Ui, row: &PresetRow, preset: &EncodingPreset, ctx: &mut PresetRowContext<'_>) -> Option<crate::commands::AppCommand> {
    let row_height = ctx.tokens.row_height;
    let total_w = ctx.cols.total_width().max(ui.available_width());
    let row_rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(total_w, row_height));
    if !ui.is_rect_visible(row_rect) {
        ui.allocate_space(egui::vec2(total_w, row_height));
        return None;
    }

    let mut chosen = None;
    let is_sel = ctx.state.selected_preset.as_ref().map(|p| &p.name) == Some(&row.name);

    ui.push_id(&preset.name, |ui| {
        ui.horizontal(|ui| {
            // Preset Name column (with internal tree indent and left-aligned text)
            if ctx.indent > 0.0 {
                ui.add_space(ctx.indent);
            }
            let name_w = (ctx.cols.name - ctx.indent).max(40.0);
            let (name_rect, name_resp) = ui.allocate_exact_size(egui::vec2(name_w, ctx.tokens.row_height), egui::Sense::click());
            if is_sel {
                ui.painter().rect_filled(name_rect, 2.0, ctx.tokens.bg_surface_active);
            } else if name_resp.hovered() {
                ui.painter().rect_filled(name_rect, 2.0, ctx.tokens.bg_surface);
            }
            let mut name_ui = ui.new_child(egui::UiBuilder::new().max_rect(name_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            name_ui.set_clip_rect(name_rect);
            let text_color = if is_sel { ctx.tokens.accent_primary } else { ctx.tokens.text_primary };
            name_ui.add(egui::Label::new(RichText::new(&row.name).small().color(text_color)).selectable(false).truncate());

            if name_resp.clicked() {
                ctx.state.selected_preset = Some(preset.clone());
            }
            if name_resp.double_clicked() {
                ctx.state.selected_preset = Some(preset.clone());
                chosen = Some(crate::commands::AppCommand::ApplyPreset);
            }
            name_resp.context_menu(|ui| {
                ctx.state.selected_preset = Some(preset.clone());
                let preset_deletable = preset.category == PresetCategory::Custom;
                let applicable = !ctx.selected_job_ids.is_empty() && !preset_incompatible_with_jobs(preset, ctx.selected_job_ids, ctx.queue_mgr);
                for info in crate::commands::context_menu_commands(crate::commands::CommandContextMenu::Preset) {
                    let enabled = if info.command == crate::commands::AppCommand::DeletePreset { preset_deletable } else { applicable };
                    if ui.add_enabled(enabled, egui::Button::new(info.context_label(crate::commands::CommandContextMenu::Preset))).clicked() {
                        chosen = Some(info.command);
                        ui.close();
                    }
                }
            });

            // Format column (left-aligned)
            let format_label = RichText::new(&row.format).small().color(ctx.tokens.text_secondary);
            let (fmt_rect, _) = ui.allocate_exact_size(egui::vec2(ctx.cols.format, ctx.tokens.row_height), egui::Sense::hover());
            let mut fmt_ui = ui.new_child(egui::UiBuilder::new().max_rect(fmt_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            fmt_ui.set_clip_rect(fmt_rect);
            fmt_ui.add(egui::Label::new(format_label).selectable(false).truncate());

            // Frame Size column (left-aligned)
            let size_label = RichText::new(&row.frame_size).small().color(ctx.tokens.text_secondary);
            let (sz_rect, _) = ui.allocate_exact_size(egui::vec2(ctx.cols.frame_size, ctx.tokens.row_height), egui::Sense::hover());
            let mut sz_ui = ui.new_child(egui::UiBuilder::new().max_rect(sz_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            sz_ui.set_clip_rect(sz_rect);
            sz_ui.add(egui::Label::new(size_label).selectable(false).truncate());

            // Frame Rate column (left-aligned)
            let rate_label = RichText::new(&row.frame_rate).small().color(ctx.tokens.text_secondary);
            let (fps_rect, _) = ui.allocate_exact_size(egui::vec2(ctx.cols.frame_rate, ctx.tokens.row_height), egui::Sense::hover());
            let mut fps_ui = ui.new_child(egui::UiBuilder::new().max_rect(fps_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            fps_ui.set_clip_rect(fps_rect);
            fps_ui.add(egui::Label::new(rate_label).selectable(false).truncate());

            // Target Rate column (left-aligned)
            let target_label = RichText::new(&row.target_rate).small().color(ctx.tokens.text_secondary);
            let (bit_rect, _) = ui.allocate_exact_size(egui::vec2(ctx.cols.target_rate, ctx.tokens.row_height), egui::Sense::hover());
            let mut bit_ui = ui.new_child(egui::UiBuilder::new().max_rect(bit_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            bit_ui.set_clip_rect(bit_rect);
            bit_ui.add(egui::Label::new(target_label).selectable(false).truncate());
        });
    });

    chosen
}

fn get_job_stream_kind(job_id: &str, queue_mgr: &Arc<QueueManager>) -> Option<encodercraft_core::MediaStreamKind> {
    let jobs = queue_mgr.list_jobs();
    jobs.iter().find(|j| j.spec.job_id == job_id).map(|j| match &j.spec.source {
        encodercraft_core::SourceDescriptor::File { path, .. } => encodercraft_demux::classify_stream_kind(path),
        _ => encodercraft_core::MediaStreamKind::VideoWithAudio,
    })
}

fn is_job_audio_only(job_id: &str, queue_mgr: &Arc<QueueManager>) -> bool {
    get_job_stream_kind(job_id, queue_mgr).is_some_and(|k| k.is_audio_only())
}

pub(crate) fn preset_incompatible_with_jobs(preset: &EncodingPreset, job_ids: &[String], queue_mgr: &Arc<QueueManager>) -> bool {
    preset.video.is_some()
        && job_ids.iter().any(|id| {
            is_job_audio_only(id, queue_mgr) || get_job_stream_kind(id, queue_mgr).is_some_and(|kind| kind.is_document() || kind.is_vector())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_readable_codec_names() {
        assert_eq!(human_video_codec_name(Some("h264")), "H.264 / AVC");
        assert_eq!(human_video_codec_name(Some("hevc")), "H.265 / HEVC");
        assert_eq!(human_video_codec_name(Some("prores")), "Apple ProRes");
        assert_eq!(human_video_codec_name(None), "Match Source");

        assert_eq!(human_audio_codec_name(Some("aac")), "AAC");
        assert_eq!(human_audio_codec_name(Some("pcm")), "Uncompressed PCM");
        assert_eq!(human_audio_codec_name(None), "Match Source");
    }

    #[test]
    fn preset_browser_state_defaults_expand_system_and_user_groups() {
        let state = PresetBrowserState::default();
        assert!(state.expanded_groups.contains("User Presets & Groups"));
        assert!(state.expanded_groups.contains("System Presets"));
    }

    #[test]
    fn test_preset_column_widths_adaptive() {
        let narrow = PresetColumnWidths::compute(300.0);
        assert_eq!(narrow.format, PresetColumnWidths::FORMAT);
        assert_eq!(narrow.frame_size, PresetColumnWidths::FRAME_SIZE);
        assert_eq!(narrow.frame_rate, PresetColumnWidths::FRAME_RATE);
        assert_eq!(narrow.target_rate, PresetColumnWidths::TARGET_RATE);
        assert_eq!(narrow.name, 110.0);

        let wide = PresetColumnWidths::compute(800.0);
        assert!(wide.name > narrow.name);
    }
}
