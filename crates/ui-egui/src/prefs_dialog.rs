//! Application Preferences dialog: general, media, appearance, performance, and audio configuration (AME Parity).

use egui::RichText;
use encodercraft_engine::AppPreferences;
use encodercraft_platform::{HardwareBackend, HardwareCapabilities};

use crate::file_dialogs::{self, FileDialog, first};
use crate::i18n::tl;
use crate::icons;
use crate::theme::Tokens;

/// Categories for preferences navigation (AME Parity).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrefsCategory {
    #[default]
    General,
    Appearance,
    Media,
    Performance,
    Audio,
    Shortcuts,
    CodecProviders,
}

impl PrefsCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Media => "Media & Storage",
            Self::Performance => "Memory & Performance",
            Self::Audio => "Audio",
            Self::Shortcuts => "Keyboard Shortcuts",
            Self::CodecProviders => "Codec Providers",
        }
    }
}

/// State for the Preferences modal dialog.
#[derive(Default)]
pub struct PrefsDialogState {
    pub is_open: bool,
    pub prefs: AppPreferences,
    pub shortcut_recording: Option<crate::commands::AppCommand>,
    pub shortcut_message: Option<String>,
    pub selected_category: PrefsCategory,
    hardware: Option<DetectedHardware>,
}

struct DetectedHardware {
    capabilities: HardwareCapabilities,
    renderers: Vec<&'static str>,
}

impl DetectedHardware {
    fn new(capabilities: HardwareCapabilities) -> Self {
        let renderers = renderer_options(capabilities.backend);
        Self { capabilities, renderers }
    }
}

fn cached_hardware(cache: &mut Option<DetectedHardware>, detect: impl FnOnce() -> HardwareCapabilities) -> &DetectedHardware {
    cache.get_or_insert_with(|| DetectedHardware::new(detect()))
}

fn renderer_options(backend: HardwareBackend) -> Vec<&'static str> {
    let mut options = vec!["Pure-Rust Software (CPU)"];
    let hardware = match backend {
        HardwareBackend::VideoToolbox => Some("Hardware: Apple VideoToolbox (Metal)"),
        HardwareBackend::Nvenc => Some("Hardware: NVIDIA NVENC (CUDA)"),
        HardwareBackend::Vaapi => Some("Hardware: Linux VA-API (VAAPI)"),
        HardwareBackend::Amf => Some("Hardware: AMD AMF"),
        HardwareBackend::MediaFoundation => Some("Hardware: Windows Media Foundation (MF)"),
        HardwareBackend::SoftwareOnly => None,
    };
    if let Some(label) = hardware {
        options.push(label);
    }
    options
}

/// The interface language: "Match System" (the `auto` preference, naming the language it resolves to) or one this build
/// offers, each by its name in itself. A build without craft-i18n catalogs offers English only and says so.
fn language_picker(ui: &mut egui::Ui, language: &mut String, tokens: &Tokens) {
    let languages = crate::i18n::languages();
    let system = craft_i18n::fmt(tl!("Match System ({language})"), &[("language", crate::i18n::name(crate::i18n::resolve(crate::i18n::SYSTEM)))]);
    let selected = languages.iter().find(|(code, _)| *code == language.as_str()).map_or(system.clone(), |(_, name)| (*name).to_owned());
    ui.horizontal(|ui| {
        ui.label(tl!("Language:"));
        egui::ComboBox::from_id_salt("prefs_language").selected_text(selected).show_ui(ui, |ui| {
            ui.selectable_value(language, crate::i18n::SYSTEM.to_owned(), system);
            for (code, name) in &languages {
                ui.selectable_value(language, (*code).to_owned(), *name);
            }
        });
    });
    if languages.len() < 2 {
        ui.label(RichText::new(tl!("This build includes English only.")).small().color(tokens.text_dim));
    }
}

/// Renders the Preferences modal window.
pub fn render_prefs_dialog(
    ctx: &egui::Context,
    state: &mut PrefsDialogState,
    shortcuts: &mut crate::settings::WorkspaceShortcuts,
    tokens: &Tokens,
    on_theme_change: &mut Option<String>,
) {
    if !state.is_open {
        state.hardware = None;
        return;
    }

    if let Some(command) = state.shortcut_recording
        && let Some((key, modifiers, event)) = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers, event.clone())),
                _ => None,
            })
        })
    {
        ctx.input_mut(|input| {
            let _ = input.consume_key(modifiers, key);
        });
        state.shortcut_recording = None;
        if key == egui::Key::Escape && !modifiers.any() {
            state.shortcut_message = Some(tl!("Shortcut recording cancelled.").into());
        } else if let Some(binding) = crate::settings::WorkspaceShortcuts::capture(&event) {
            match shortcuts.set_command_binding(command, binding) {
                Ok(()) => {
                    let label = command.info().map_or_else(|| tl!("Command").to_owned(), |info| crate::i18n::command_label(info.id, info.label));
                    let shortcut = shortcuts.command_display(command).unwrap_or_else(|| tl!("Not assigned").into());
                    state.shortcut_message = Some(craft_i18n::fmt(tl!("{label} set to {shortcut}."), &[("label", &label), ("shortcut", &shortcut)]));
                }
                Err(error) => state.shortcut_message = Some(error),
            }
        } else {
            state.shortcut_message = Some(tl!("That key cannot be used as a shortcut.").into());
        }
    }

    let mut is_open = state.is_open;
    let mut close_requested = false;

    egui::Window::new(tl!("Preferences"))
        .id(egui::Id::NULL.with("preferences_dialog"))
        .open(&mut is_open)
        .resizable(true)
        .default_size(egui::vec2(720.0, 520.0))
        .min_size(egui::vec2(600.0, 360.0))
        .collapsible(false)
        .show(ctx, |ui| {
            ui.heading(RichText::new(tl!("encoderCraft Preferences")).size(16.0));
            ui.add_space(8.0);

            // The actions take the bottom of the window and the categories and page the rest, so the page is sized
            // from the height it really has. Sized from the window's height minus a guess at the actions' height, it
            // outgrew the window by a little every frame, and the window grew with it (#407).
            egui::Panel::bottom("prefs_dialog_actions").frame(egui::Frame::NONE).show(ui, |ui| {
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(tl!("Reset to Defaults")).clicked() {
                    state.prefs = AppPreferences::default();
                    *on_theme_change = Some(state.prefs.theme.clone());
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tl!("Done")).clicked() {
                        close_requested = true;
                    }
                });
            });
            });

            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            let available_h = ui.available_height().max(260.0);

            ui.horizontal(|ui| {
                // Left sidebar: categories
                crate::theme::vertical(ui, |ui| {
                    ui.set_width(170.0);
                    ui.set_min_height(available_h);
                    egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(6.0).show(ui, |ui| {
                        ui.set_min_height(available_h - 12.0);
                        let categories = [
                            PrefsCategory::General,
                            PrefsCategory::Appearance,
                            PrefsCategory::Media,
                            PrefsCategory::Performance,
                            PrefsCategory::Audio,
                            PrefsCategory::Shortcuts,
                            PrefsCategory::CodecProviders,
                        ];
                        for cat in categories {
                            let is_selected = state.selected_category == cat;
                            if ui.selectable_label(is_selected, tl!(cat.label())).clicked() {
                                state.selected_category = cat;
                            }
                        }
                    });
                });

                ui.separator();

                // Right pane: selected category content inside scroll area
                egui::ScrollArea::vertical()
                    .id_salt("prefs_dialog_category_scroll")
                    .auto_shrink([false, false])
                    .min_scrolled_height(available_h)
                    .show(ui, |ui| {
                        ui.set_min_height(available_h);
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| match state.selected_category {
                            PrefsCategory::General => {
                                egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(10.0).show(ui, |ui| {
                                    ui.label(RichText::new(tl!("General Options")).strong());
                                    ui.add_space(6.0);

                                    ui.checkbox(&mut state.prefs.play_completion_sound, tl!("Play chime when finished encoding"));
                                    ui.checkbox(&mut state.prefs.auto_start_queue, tl!("Auto-start queue when media is added"));
                                    ui.checkbox(&mut state.prefs.auto_start_on_idle, tl!("Start queue automatically when idle for"));
                                    if state.prefs.auto_start_on_idle {
                                        ui.horizontal(|ui| {
                                            ui.add_space(20.0);
                                            ui.add(egui::Slider::new(&mut state.prefs.idle_timeout_minutes, 1..=60).text(tl!("minutes")));
                                        });
                                    }
                                    ui.checkbox(&mut state.prefs.increment_output_filename, tl!("Increment output file names if file exists"));
                                    ui.checkbox(&mut state.prefs.remove_finished_on_exit, tl!("Remove completed items from queue on exit"));
                                    ui.checkbox(&mut state.prefs.auto_encode_watch_folders, tl!("Automatically encode watch folders"));
                                    ui.checkbox(&mut state.prefs.auto_shutdown, tl!("Shut down the computer when the queue finishes"));
                                });
                            }
                            PrefsCategory::Appearance => {
                                egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(10.0).show(ui, |ui| {
                                    ui.label(RichText::new(tl!("Appearance & Theme")).strong());
                                    ui.add_space(6.0);

                                    language_picker(ui, &mut state.prefs.language, tokens);
                                    ui.add_space(4.0);

                                    ui.horizontal(|ui| {
                                        ui.label(tl!("Interface Theme:"));
                                        // "System" follows the OS's light or dark mode.
                                        for (theme, label) in
                                            [("System", "Match System"), ("Dark", "Dark"), ("Light", "Light"), ("High Contrast", "High Contrast")]
                                        {
                                            if ui.selectable_label(state.prefs.theme == theme, tl!(label)).clicked() {
                                                state.prefs.theme = theme.into();
                                                *on_theme_change = Some(theme.into());
                                            }
                                        }
                                    });
                                    ui.add_space(4.0);
                                    ui.checkbox(&mut state.prefs.system_title_bar, tl!("Use the system title bar (applies after restart)"));
                                });
                            }
                            PrefsCategory::Media => {
                                egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(10.0).show(ui, |ui| {
                                    ui.label(RichText::new(tl!("Media & Storage")).strong());
                                    ui.add_space(6.0);

                                    ui.label(tl!("Default Output Directory:"));
                                    ui.horizontal(|ui| {
                                        let path_str = state
                                            .prefs
                                            .default_output_dir
                                            .as_ref()
                                            .map(|p| p.display().to_string())
                                            .unwrap_or_else(|| tl!("Same as source directory").into());
                                        ui.label(RichText::new(path_str).color(tokens.text_secondary));

                                        if ui.button(tl!("Browse…")).clicked() {
                                            let dialog = FileDialog::folder().title(tl!("Select Default Output Directory"));
                                            file_dialogs::ask(dialog, |app, paths| {
                                                if let Some(folder) = first(paths) {
                                                    app.prefs_state.prefs.default_output_dir = Some(folder);
                                                }
                                            });
                                        }

                                        if state.prefs.default_output_dir.is_some() && ui.small_button(tl!("Clear")).clicked() {
                                            state.prefs.default_output_dir = None;
                                        }
                                    });
                                    ui.add_space(6.0);
                                    ui.checkbox(&mut state.prefs.increment_output_filename, tl!("Prevent overwriting by appending incremental suffix"));
                                });
                            }
                            PrefsCategory::Performance => {
                                egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(10.0).show(ui, |ui| {
                                    ui.label(RichText::new(tl!("Rendering & Hardware Acceleration")).strong());
                                    ui.add_space(6.0);

                                    let detected = cached_hardware(&mut state.hardware, encodercraft_platform::detect_hardware);
                                    let available_renderers = &detected.renderers;

                                    // Ensure current selection is valid for active hardware
                                    if !state.prefs.selected_renderer.is_empty()
                                        && !available_renderers.contains(&state.prefs.selected_renderer.as_str())
                                    {
                                        state.prefs.selected_renderer = "Pure-Rust Software (CPU)".to_string();
                                    }

                                    ui.horizontal(|ui| {
                                        ui.label(tl!("Renderer Backend:"));
                                        let current = if state.prefs.selected_renderer.is_empty() {
                                            "Pure-Rust Software (CPU)"
                                        } else {
                                            &state.prefs.selected_renderer
                                        };
                                        egui::ComboBox::from_id_salt("prefs_renderer_combo").selected_text(current).show_ui(ui, |ui| {
                                            for &r in available_renderers {
                                                if ui.selectable_label(state.prefs.selected_renderer == r, r).clicked() {
                                                    state.prefs.selected_renderer = r.to_owned();
                                                }
                                            }
                                        });
                                    });

                                    ui.add_space(2.0);
                                    ui.horizontal(|ui| {
                                        icons::icon_label(ui, icons::Icon::Info, 13.0, tokens.text_dim);
                                        ui.label(
                                            RichText::new(craft_i18n::fmt(tl!("Detected Device: {device}"), &[("device", &detected.capabilities.device_name)]))
                                                .small()
                                                .color(tokens.text_dim),
                                        );
                                    });

                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(tl!("Parallel render concurrency:"));
                                        ui.add(egui::Slider::new(&mut state.prefs.max_parallel_jobs, 1..=16).text(tl!("workers")));
                                    });

                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(tl!("GPU Memory / VRAM Budget:"));
                                        ui.add(egui::Slider::new(&mut state.prefs.vram_budget_percent, 10..=100).text("%"));
                                    });
                                });
                            }
                            PrefsCategory::Audio => {
                                egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(10.0).show(ui, |ui| {
                                    ui.label(RichText::new(tl!("Audio Master Clock & Channels")).strong());
                                    ui.add_space(6.0);

                                    ui.horizontal(|ui| {
                                        ui.label(tl!("Default Sample Rate:"));
                                        let current_rate = format!("{} Hz", state.prefs.default_audio_sample_rate);
                                        egui::ComboBox::from_id_salt("prefs_audio_rate_combo").selected_text(current_rate).show_ui(ui, |ui| {
                                            for rate in [44_100, 48_000, 88_200, 96_000, 192_000] {
                                                let label = format!("{rate} Hz");
                                                if ui.selectable_label(state.prefs.default_audio_sample_rate == rate, label).clicked() {
                                                    state.prefs.default_audio_sample_rate = rate;
                                                }
                                            }
                                        });
                                    });

                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(tl!("Default Channels:"));
                                        let current_ch = match state.prefs.default_audio_channels {
                                            1 => tl!("Mono (1 Channel)"),
                                            6 => tl!("5.1 Surround (6 Channels)"),
                                            _ => tl!("Stereo (2 Channels)"),
                                        };
                                        egui::ComboBox::from_id_salt("prefs_audio_ch_combo").selected_text(current_ch).show_ui(ui, |ui| {
                                            if ui.selectable_label(state.prefs.default_audio_channels == 1, tl!("Mono (1 Channel)")).clicked() {
                                                state.prefs.default_audio_channels = 1;
                                            }
                                            if ui.selectable_label(state.prefs.default_audio_channels == 2, tl!("Stereo (2 Channels)")).clicked() {
                                                state.prefs.default_audio_channels = 2;
                                            }
                                            if ui.selectable_label(state.prefs.default_audio_channels == 6, tl!("5.1 Surround (6 Channels)")).clicked() {
                                                state.prefs.default_audio_channels = 6;
                                            }
                                        });
                                    });
                                });
                            }
                            PrefsCategory::Shortcuts => {
                                egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(10.0).show(ui, |ui| {
                                    ui.label(RichText::new(tl!("Keyboard Shortcuts")).strong());
                                    ui.label(RichText::new(tl!("Select Change, then press the shortcut you want.")).small().color(tokens.text_secondary));
                                    egui::ScrollArea::vertical().id_salt("prefs_shortcuts_scroll_area").max_height(280.0).show(ui, |ui| {
                                        for info in crate::commands::COMMANDS.iter().filter(|info| info.shortcut_configurable) {
                                            let command = info.command;
                                            let display = shortcuts.command_display(command).unwrap_or_else(|| tl!("Not assigned").into());
                                            ui.horizontal(|ui| {
                                                ui.label(crate::i18n::command_label(info.id, info.label));
                                                ui.label(RichText::new(display).color(tokens.text_secondary));
                                                if state.shortcut_recording == Some(command) {
                                                    ui.label(RichText::new(tl!("Press a key…")).color(tokens.accent_primary));
                                                } else if ui.button(tl!("Change")).clicked() {
                                                    state.shortcut_recording = Some(command);
                                                    state.shortcut_message = None;
                                                }
                                            });
                                        }
                                    });
                                    if ui.button(tl!("Reset Keyboard Shortcuts")).clicked() {
                                        *shortcuts = crate::settings::WorkspaceShortcuts::default();
                                        state.shortcut_recording = None;
                                        state.shortcut_message = Some(tl!("Keyboard shortcuts restored to defaults.").into());
                                    }
                                    if let Some(message) = &state.shortcut_message {
                                        ui.label(RichText::new(message).small().color(tokens.text_secondary));
                                    }
                                });
                            }
                            PrefsCategory::CodecProviders => {
                                egui::Frame::new().fill(tokens.bg_surface).corner_radius(4).inner_margin(10.0).show(ui, |ui| {
                                    ui.label(RichText::new(tl!("User-Installable Codec Providers")).strong());
                                    ui.label(RichText::new(tl!("External out-of-process codec engines. Providers run in isolated processes with explicit user enablement (ADR 0002).")).weak().size(11.0));
                                    ui.add_space(8.0);

                                    if state.prefs.enabled_providers.is_empty() {
                                        ui.label(RichText::new(tl!("No external codec providers currently enabled.")).italics());
                                    } else {
                                        ui.label(RichText::new(craft_i18n::fmt(tl!("Enabled Providers ({count}):"), &[("count", &state.prefs.enabled_providers.len().to_string())])).strong());
                                        let mut to_remove = Vec::new();
                                        for id in &state.prefs.enabled_providers {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(id).monospace());
                                                if ui.button(tl!("Disable")).clicked() {
                                                    to_remove.push(id.clone());
                                                }
                                            });
                                        }
                                        for id in to_remove {
                                            state.prefs.enabled_providers.remove(&id);
                                        }
                                    }

                                    ui.add_space(8.0);
                                    ui.separator();
                                    ui.add_space(4.0);
                                    ui.label(RichText::new(tl!("Provider Directories")).strong());
                                    ui.label(RichText::new(tl!("Drop compatible provider bundles into ~/.config/encodercraft/providers/ to install.")).weak().size(11.0));
                                });
                            }
                        });
                    });
            });

            });
        });

    if close_requested {
        is_open = false;
    }
    state.is_open = is_open;
    if !is_open {
        state.hardware = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the widget labelled `label` is drawn, from the frame's accessibility tree.
    fn bounds_of(output: &egui::FullOutput, label: &str) -> Option<egui::Rect> {
        let update = output.platform_output.accesskit_update.as_ref()?;
        let (_, node) = update.nodes.iter().find(|(_, node)| node.label() == Some(label))?;
        let r = node.bounds()?;
        Some(egui::Rect::from_min_max(egui::pos2(r.x0 as f32, r.y0 as f32), egui::pos2(r.x1 as f32, r.y1 as f32)))
    }

    #[test]
    fn a_page_lists_its_options_one_under_another_inside_the_window() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut state = PrefsDialogState { is_open: true, ..PrefsDialogState::default() };
        let mut shortcuts = crate::settings::WorkspaceShortcuts::default();
        let tokens = Tokens::dark();
        let mut theme_change = None;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let mut output = None;
        // The window sizes itself over the first frames.
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut frame = ctx.run_ui(input, |ui| render_prefs_dialog(ui.ctx(), &mut state, &mut shortcuts, &tokens, &mut theme_change));
            frame.textures_delta.clear();
            output = Some(frame);
        }
        let Some(output) = output else { panic!("no frame ran") };
        let options = ["Play chime when finished encoding", "Auto-start queue when media is added", "Remove completed items from queue on exit"];
        let rects: Vec<egui::Rect> = options.iter().map(|option| bounds_of(&output, option).unwrap_or_else(|| panic!("{option} is shown"))).collect();
        for pair in rects.windows(2) {
            assert!(pair[1].top() >= pair[0].bottom() - 1.0, "each option sits below the one before it: {pair:?}");
        }
        assert!(rects.iter().all(|rect| rect.right() <= screen.right()), "every option fits in the window: {rects:?}");
    }

    #[test]
    fn test_prefs_categories_labels_and_defaults() {
        let state = PrefsDialogState::default();
        assert_eq!(state.selected_category, PrefsCategory::General);
        assert_eq!(PrefsCategory::General.label(), "General");
        assert_eq!(PrefsCategory::Appearance.label(), "Appearance");
        assert_eq!(PrefsCategory::Media.label(), "Media & Storage");
        assert_eq!(PrefsCategory::Performance.label(), "Memory & Performance");
        assert_eq!(PrefsCategory::Audio.label(), "Audio");
        assert_eq!(PrefsCategory::Shortcuts.label(), "Keyboard Shortcuts");
    }

    #[test]
    fn test_prefs_audio_and_concurrency_defaults() {
        let state = PrefsDialogState::default();
        assert_eq!(state.prefs.default_audio_sample_rate, 48_000);
        assert_eq!(state.prefs.default_audio_channels, 2);
        assert_eq!(state.prefs.max_parallel_jobs, 2);
        assert_eq!(state.prefs.vram_budget_percent, 80);
    }

    #[test]
    fn renderer_options_cover_every_backend() {
        for (backend, expected) in [
            (HardwareBackend::SoftwareOnly, None),
            (HardwareBackend::VideoToolbox, Some("Hardware: Apple VideoToolbox (Metal)")),
            (HardwareBackend::Nvenc, Some("Hardware: NVIDIA NVENC (CUDA)")),
            (HardwareBackend::Vaapi, Some("Hardware: Linux VA-API (VAAPI)")),
            (HardwareBackend::Amf, Some("Hardware: AMD AMF")),
            (HardwareBackend::MediaFoundation, Some("Hardware: Windows Media Foundation (MF)")),
        ] {
            let mut expected_options = vec!["Pure-Rust Software (CPU)"];
            expected_options.extend(expected);
            assert_eq!(renderer_options(backend), expected_options);
        }
    }

    #[test]
    fn hardware_detection_is_cached_and_refreshed_after_close() {
        let mut state = PrefsDialogState::default();
        let mut calls = 0;
        for _ in 0..2 {
            let detected = cached_hardware(&mut state.hardware, || {
                calls += 1;
                HardwareCapabilities { backend: HardwareBackend::Vaapi, ..Default::default() }
            });
            assert_eq!(detected.renderers, renderer_options(HardwareBackend::Vaapi));
        }
        assert_eq!(calls, 1);
        render_prefs_dialog(&egui::Context::default(), &mut state, &mut crate::settings::WorkspaceShortcuts::default(), &Tokens::dark(), &mut None);
        assert!(state.hardware.is_none());
        cached_hardware(&mut state.hardware, || {
            calls += 1;
            HardwareCapabilities::default()
        });
        assert_eq!(calls, 2);
    }
    /// The window, drawn frame after frame and across its pages, keeps the size it settled at: sized from its own
    /// height minus a guess at the actions' height, the page outgrew it by 2 points a frame and it grew with it (#407).
    #[test]
    fn the_window_keeps_its_size_from_frame_to_frame() {
        let ctx = egui::Context::default();
        let mut state = PrefsDialogState { is_open: true, ..PrefsDialogState::default() };
        let mut shortcuts = crate::settings::WorkspaceShortcuts::default();
        let tokens = Tokens::dark();
        let mut theme_change = None;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let window = |ctx: &egui::Context| {
            ctx.memory(|m| {
                m.areas()
                    .visible_layer_ids()
                    .into_iter()
                    .filter(|layer| layer.order == egui::Order::Middle)
                    .filter_map(|layer| m.area_rect(layer.id))
                    .max_by(|a, b| a.area().total_cmp(&b.area()))
            })
        };
        let mut sizes = Vec::new();
        for category in [PrefsCategory::General, PrefsCategory::Shortcuts, PrefsCategory::CodecProviders, PrefsCategory::General] {
            state.selected_category = category;
            for _ in 0..5 {
                let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let mut frame = ctx.run_ui(input, |ui| render_prefs_dialog(ui.ctx(), &mut state, &mut shortcuts, &tokens, &mut theme_change));
                frame.textures_delta.clear();
                sizes.push(window(&ctx).map(|rect| rect.size()));
            }
        }
        // The first frames lay the window out; from then on its size must not change.
        let settled = sizes.get(2).copied().flatten();
        assert!(settled.is_some(), "the window is drawn");
        assert!(sizes.iter().skip(2).all(|size| *size == settled), "the window changed size: {sizes:?}");
    }
}
