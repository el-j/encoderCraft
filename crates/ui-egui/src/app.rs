//! encoderCraft Desktop Application Root State & egui View.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use craft_behavior::dock::{Action as DockAction, Workspace as DockWorkspace};
use craft_ui::contract::{Bind, BodyCx, PlainData, Show as _, ShowContainer, Tracked};
use craft_ui::docking::{DockConfig, DockPanels, PanelSpec, PanelSpecs};
use craft_ui::patterns::dock::DockArea;
use egui::{RichText, Ui};
use encodercraft_core::CraftJobSpec;
use encodercraft_engine::{LossyConversion, LossyConversionKey, QueueManager};
use encodercraft_presets::PresetRegistry;

use crate::file_dialogs::{FileDialog, first};
use crate::i18n::tl;
use crate::icons;
use crate::inspector::{InspectorState, render_inspector_modal};
use crate::log_dialog::{LogDialogState, render_log_dialog};
use crate::prefs_dialog::{PrefsDialogState, render_prefs_dialog};
use crate::preset_browser::{PresetBrowserState, render_preset_browser};
use crate::preview_panel::{PreviewState, render_preview_panel};
use crate::queue_panel::{QueuePanelState, render_queue_panel};
use crate::theme::{Brightness, Tokens, apply_theme};
use crate::watch_panel::{WatchPanelState, render_watch_panel, trigger_watch_scan};

pub(crate) static ENCODERCRAFT_APP: craft_update::App =
    craft_update::App::new("encodercraft", "EncoderCraft", "Media transcoding and batch queue", "el-j/encoderCraft");

/// The app icon (`assets/app-icon/`, see its README) at the left of the in-window menu bar.
const APP_ICON_SVG: &[u8] = include_bytes!("../../../assets/app-icon/icon.svg");

/// The root egui application for encoderCraft.
pub struct EncoderCraftApp {
    pub queue_mgr: Arc<QueueManager>,
    pub preset_registry: Arc<Mutex<PresetRegistry>>,
    pub(crate) engine_commands: encodercraft_engine::cmd::CommandRegistry,
    pub tokens: Tokens,
    /// Who draws the window frame; the menu bar doubles as the title bar.
    pub title_bar: crate::titlebar::TitleBarStyle,
    pub brightness: Brightness,
    pub queue_state: QueuePanelState,
    pub shutdown_watch: crate::queue_footer::ShutdownWatch,
    pub shutdown_error: Option<String>,
    pub watch_state: WatchPanelState,
    pub media_state: crate::media_browser::MediaBrowserState,
    pending_media_item: Option<std::path::PathBuf>,
    pub preset_state: PresetBrowserState,
    pub preview_state: PreviewState,
    pub encoding_state: crate::encoding_panel::EncodingPanelState,
    pub inspector_state: InspectorState,
    pub log_state: LogDialogState,
    pub prefs_state: PrefsDialogState,
    pub source_properties_state: crate::source_properties::SourcePropertiesState,
    pub stitch_state: crate::stitch_dialog::StitchDialogState,
    pub pending_source_properties: Option<std::path::PathBuf>,
    pub show_about_dialog: bool,
    pub(crate) updater: craft_update::updater::Updater,
    pub(crate) check_updates_requested: bool,
    /// Whether the app asks for a newer release when it starts: the desktop app turns it on, tests leave it off.
    pub(crate) startup_update_check: bool,
    /// craft-ui's dialogs, run after the app's own UI: the update prompt and the update check's result window.
    pub(crate) dialogs: craft_ui::dialog::DialogHost,
    /// The craft-ui host for the interface language: the app's name, and the catalogs craft-ui's own parts word their
    /// text with. Made again only when the language changes.
    ui_host: Option<(craft_i18n::Lang, Arc<craft_host::Host>)>,
    /// The workspace name dialog (Save As or Rename) is open for this command.
    name_dialog: Option<crate::commands::AppCommand>,
    /// Set by the Quit command; the next frame asks the window to close.
    pub(crate) quit_requested: bool,
    /// Answers later launches (their files, or a request to come forward) when the desktop app serves them.
    pub(crate) instance: Option<crate::instance::Instance>,
    /// Help ▸ System Compatibility Report's window shows this report while it is set.
    system_report: Option<serde_json::Value>,
    /// Native file dialogs through craft-dialogs: asked for during a frame, shown after it, answered on a later one.
    pub(crate) file_dialogs: crate::file_dialogs::FileDialogs,
    /// The outcome of Help ▸ Reveal Log Files, which the file manager answers on a thread.
    log_reveal: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    #[cfg(target_os = "macos")]
    native_menu: Option<craft_menu::NativeMenu>,
    /// The in-window menu bar's laid-out model, replaced only when the menus change so the bar's view stays memoized.
    window_menu_bar: Tracked<craft_menu::MenuBar>,
    /// Commands the in-window menus fired, run at the start of the next [`Self::render`].
    pending_menu_commands: Vec<craft_menu::CommandRef>,
    pub last_watch_tick: Option<std::time::Instant>,
    pub was_worker_running: bool,
    pub completion_banner_timer: Option<std::time::Instant>,
    pub last_user_interaction: std::time::Instant,
    pub workspaces: crate::workspace::WorkspaceSet,
    panel_specs: Arc<Tracked<EncoderPanelSpecs>>,
    pub workspace_shortcuts: crate::settings::WorkspaceShortcuts,
    pub focused_panel: crate::workspace::PanelId,
    config_dir: Option<std::path::PathBuf>,
    last_saved_prefs: Option<encodercraft_engine::AppPreferences>,
    last_saved_shortcuts: Option<crate::settings::WorkspaceShortcuts>,
    last_saved_watch: Option<Vec<encodercraft_watch::WatchFolderConfig>>,
    last_saved_favorites: Option<Vec<std::path::PathBuf>>,
    workspace_name_input: String,
    last_saved_workspaces: Option<crate::workspace::WorkspaceSet>,
    /// The UI language the installed font stack is for; `None` until the first frame installs it.
    fonts_language: Option<&'static str>,
    pending_conversion_approvals: VecDeque<PendingConversionApproval>,
    pub(crate) conversion_status: Option<String>,
    /// The control channel (`encodercraft --control <PORT>`), when the desktop app started one.
    pub(crate) control: Option<crate::control::ControlServer>,
    /// Screenshots asked for on the control channel, waiting for the window's picture.
    pub(crate) control_shots: Vec<crate::control::PendingShot>,
}

#[derive(Clone)]
struct PendingConversionApproval {
    existing_job_id: Option<String>,
    spec: CraftJobSpec,
    conversions: Vec<LossyConversion>,
    remember_choice: bool,
}

impl EncoderCraftApp {
    /// Creates a new encoderCraft application instance.
    pub fn new(queue_mgr: Arc<QueueManager>, preset_registry: Arc<Mutex<PresetRegistry>>) -> Self {
        encodercraft_pipeline::init_universal_media_openers();
        let brightness = Brightness::Dark;
        let tokens = Tokens::for_brightness(brightness);
        let interrupted_count = queue_mgr.interrupted_job_ids().len();
        let conversion_status = (interrupted_count > 0).then(|| {
            crate::i18n::fill(
                "Recovered {count} interrupted job(s) from previous session; partial temp files were cleaned.",
                &[("count", &interrupted_count.to_string())],
            )
        });

        Self {
            queue_mgr,
            engine_commands: encodercraft_engine::cmd::CommandRegistry::with_preset_registry(Arc::clone(&preset_registry)),
            preset_registry,
            tokens,
            title_bar: crate::titlebar::TitleBarStyle::default(),
            brightness,
            queue_state: QueuePanelState::default(),
            shutdown_watch: crate::queue_footer::ShutdownWatch::default(),
            shutdown_error: None,
            watch_state: WatchPanelState::default(),
            media_state: crate::media_browser::MediaBrowserState::default(),
            pending_media_item: None,
            preset_state: PresetBrowserState::default(),
            preview_state: PreviewState::default(),
            encoding_state: crate::encoding_panel::EncodingPanelState::default(),
            inspector_state: InspectorState::default(),
            log_state: LogDialogState::default(),
            prefs_state: PrefsDialogState::default(),
            source_properties_state: crate::source_properties::SourcePropertiesState::default(),
            stitch_state: crate::stitch_dialog::StitchDialogState::default(),
            pending_source_properties: None,
            show_about_dialog: false,
            updater: craft_update::updater::Updater::new(&ENCODERCRAFT_APP, env!("CARGO_PKG_VERSION")).with_translator(crate::i18n::fill),
            check_updates_requested: false,
            startup_update_check: false,
            dialogs: craft_ui::dialog::DialogHost::new(),
            ui_host: None,
            name_dialog: None,
            quit_requested: false,
            system_report: None,
            file_dialogs: crate::file_dialogs::FileDialogs::default(),
            instance: None,
            log_reveal: None,
            #[cfg(target_os = "macos")]
            native_menu: None,
            window_menu_bar: Tracked::default(),
            pending_menu_commands: Vec::new(),
            last_watch_tick: None,
            was_worker_running: false,
            completion_banner_timer: None,
            last_user_interaction: std::time::Instant::now(),
            workspaces: crate::workspace::WorkspaceSet::default(),
            panel_specs: Arc::new(Tracked::new(EncoderPanelSpecs)),
            workspace_shortcuts: crate::settings::WorkspaceShortcuts::default(),
            focused_panel: crate::workspace::PanelId::Queue,
            config_dir: None,
            last_saved_prefs: None,
            last_saved_shortcuts: None,
            last_saved_watch: None,
            last_saved_favorites: None,
            workspace_name_input: String::new(),
            last_saved_workspaces: None,
            fonts_language: None,
            pending_conversion_approvals: VecDeque::new(),
            conversion_status,
            control: None,
            control_shots: Vec::new(),
        }
    }

    /// Chooses who draws the window frame (decided by the desktop runner before the window opens).
    pub fn with_title_bar(mut self, style: crate::titlebar::TitleBarStyle) -> Self {
        self.title_bar = style;
        self
    }

    /// Overrides the release check source (for headless tests).
    pub fn with_updater_source(mut self, source: craft_update::updater::CheckSource) -> Self {
        let placeholder = craft_update::updater::Updater::new(&ENCODERCRAFT_APP, env!("CARGO_PKG_VERSION"));
        self.updater = std::mem::replace(&mut self.updater, placeholder).with_source(source);
        self
    }

    /// Whether the app asks for a newer release when it starts and offers it, as the other Craft apps do. The desktop
    /// app turns it on; it is off by default so tests and embedders never reach the network.
    pub fn set_startup_update_check(&mut self, on: bool) {
        self.startup_update_check = on;
    }

    /// The craft-ui host for `lang`: the app's name, which the update dialogs show, and the interface catalogs, which
    /// word craft-ui's own text. The same `Arc` while the language stays, as craft-ui asks.
    fn ui_host(&mut self, lang: craft_i18n::Lang) -> Arc<craft_host::Host> {
        match &self.ui_host {
            Some((current, host)) if *current == lang => Arc::clone(host),
            _ => {
                let app = craft_host::AppInfo { id: ENCODERCRAFT_APP.id, name: "encoderCraft", version: env!("CARGO_PKG_VERSION") };
                let host = Arc::new(craft_host::Host::builder(app).i18n(crate::i18n::shared()).lang(lang).build());
                self.ui_host = Some((lang, Arc::clone(&host)));
                host
            }
        }
    }

    /// Feeds craft-ui's frame input (the root values and the host for the interface language) before an egui frame
    /// begins, and queues the commands the in-window menus fired in the frame before.
    pub fn prepare_frame(&mut self, ctx: &egui::Context) {
        let lang = crate::i18n::resolve(&self.prefs_state.prefs.language);
        crate::i18n::set_current(lang);
        ctx.global_style_mut(|s| s.right_to_left = crate::i18n::is_rtl_lang(lang));
        let host = self.ui_host(lang);
        let fired = crate::prepare_ui_frame_with_host(ctx, self.root_env(), Some(host));
        self.queue_menu_commands(fired);
    }

    /// Loads preferences, watch folders and workspaces from `dir` and keeps saving changes back.
    pub fn with_config_dir(mut self, dir: std::path::PathBuf) -> Self {
        self.set_config_dir(dir, true);
        self
    }

    /// Loads non-preference state from `dir`, optionally isolating preferences in memory.
    pub fn with_config_dir_and_preferences(mut self, dir: std::path::PathBuf, persist_preferences: bool) -> Self {
        self.set_config_dir(dir, persist_preferences);
        self
    }

    fn set_config_dir(&mut self, dir: std::path::PathBuf, persist_preferences: bool) {
        if persist_preferences {
            self.queue_mgr.set_conversion_preferences_path(crate::settings::preferences_path(&dir));
        }
        self.reload_settings();
        self.config_dir = Some(dir);
    }

    /// Reads the settings the window keeps a copy of (workspaces, shortcuts, preferences, watch folders and favorite
    /// folders) as the engine has them saved, and applies the theme and the parallel-job count.
    pub(crate) fn reload_settings(&mut self) {
        if let Some(value) = self.dispatch_engine_command_value("workspace.get", serde_json::json!({}))
            && !value.is_null()
        {
            self.workspaces = crate::workspace::WorkspaceSet::from_json(&value.to_string());
        }
        self.last_saved_workspaces = Some(self.workspaces.clone());
        if let Some(value) = self.dispatch_engine_command_value("keyboard_shortcuts.get", serde_json::json!({}))
            && !value.is_null()
        {
            self.workspace_shortcuts = crate::settings::WorkspaceShortcuts::from_json(&value.to_string());
        }
        self.last_saved_shortcuts = Some(self.workspace_shortcuts.clone());
        // The messages below are made before the first frame sets the interface language, so set it here: the default
        // preferences' language until the saved ones load, then theirs.
        crate::i18n::set_current(crate::i18n::resolve(&self.prefs_state.prefs.language));
        if let Some(value) = self.dispatch_engine_command_value("preferences.get", serde_json::json!({})) {
            match serde_json::from_value(value) {
                Ok(prefs) => self.prefs_state.prefs = prefs,
                Err(error) => {
                    log::error!("engine returned invalid preferences: {error}");
                    self.conversion_status = Some(crate::i18n::fill("Could not load preferences: {error}", &[("error", &error.to_string())]));
                }
            }
        }
        self.last_saved_prefs = Some(self.prefs_state.prefs.clone());
        crate::i18n::set_current(crate::i18n::resolve(&self.prefs_state.prefs.language));
        let brightness = Self::brightness_from_theme(&self.prefs_state.prefs.theme);
        self.set_brightness(brightness);
        if let Some(value) = self.dispatch_engine_command_value("watch.list_folders", serde_json::json!({})) {
            match serde_json::from_value(value) {
                Ok(configs) => self.watch_state.configs = configs,
                Err(error) => {
                    log::error!("engine returned invalid watch folders: {error}");
                    self.conversion_status = Some(crate::i18n::fill("Could not load watch folders: {error}", &[("error", &error.to_string())]));
                }
            }
        }
        self.last_saved_watch = Some(self.watch_state.configs.clone());
        if let Some(value) = self.dispatch_engine_command_value("media.list_favorites", serde_json::json!({})) {
            match serde_json::from_value(value) {
                Ok(favorites) => self.media_state.model.favorites = favorites,
                Err(error) => {
                    log::error!("engine returned invalid favorites: {error}");
                    self.conversion_status = Some(crate::i18n::fill("Could not load favorites: {error}", &[("error", &error.to_string())]));
                }
            }
        }
        self.last_saved_favorites = Some(self.media_state.model.favorites.clone());
        self.dispatch_engine_command("queue.set_parallelism", serde_json::json!({ "workers": self.prefs_state.prefs.max_parallel_jobs }));
    }

    fn command_state(&self) -> crate::commands::CommandState {
        let jobs = self.queue_mgr.list_jobs();
        let worker_running = self.queue_mgr.is_worker_running();
        let preset_deletable =
            self.preset_state.selected_preset.as_ref().is_some_and(|preset| preset.category == encodercraft_presets::PresetCategory::Custom);
        crate::commands::CommandState {
            selected: self.queue_state.selected_job_ids.len(),
            jobs: jobs.len(),
            finished: jobs.iter().filter(|j| j.status == encodercraft_core::JobStatus::Completed).count(),
            worker_running,
            worker_active: worker_running && !self.queue_mgr.is_paused(),
            preset_selected: self.preset_state.selected_preset.is_some(),
            preset_deletable,
            has_source: false,
            has_output: false,
        }
    }

    fn pick_media(&mut self) {
        self.ask_file(FileDialog::open_many().title(tl!("Select Media Files")), |app, files| {
            for path in files {
                app.add_file_job(path);
            }
        });
    }

    fn pick_folder(&mut self) {
        self.ask_file(FileDialog::folder().title(tl!("Select Folder to Add to Queue")), |app, paths| {
            if let Some(folder) = first(paths) {
                app.add_file_job(folder);
            }
        });
    }

    /// Runs a command from a menu, shortcut or context menu. All entry points share this.
    pub fn run_command(&mut self, cmd: crate::commands::AppCommand) {
        use crate::commands::AppCommand as C;
        if !cmd.enabled(&self.command_state()) {
            return;
        }
        let ids = self.queue_state.selected_ids_list();
        match cmd {
            C::AddMedia => self.pick_media(),
            C::AddFolder => self.pick_folder(),
            C::AddMediaItem => {
                if let Some(path) = self.pending_media_item.take() {
                    self.add_file_job(path);
                } else {
                    self.conversion_status = Some(tl!("No media item is available to add.").into());
                }
            }
            C::AddStitched => {
                self.ask_file(FileDialog::open_many().title(tl!("Select Clips to Stitch Together")), |app, files| {
                    if files.len() > 1
                        && let Some(first) = files.first()
                    {
                        let out = first.with_file_name("stitched_sequence.mp4");
                        if let Some(spec) = app.dispatch_prepared_app_job_spec(
                            C::AddStitched,
                            serde_json::json!({
                                "paths": files,
                                "outputPath": out,
                                "presetName": "Match Source - High Bitrate",
                            }),
                        ) {
                            app.submit_job_for_review(spec);
                        }
                    }
                });
            }
            C::AddWatchFolder => {
                self.ask_file(FileDialog::folder().title(tl!("Select Directory to Watch")), |app, paths| {
                    let Some(watch_dir) = first(paths) else {
                        return;
                    };
                    if let Some(value) = app.dispatch_app_command_value(C::AddWatchFolder, serde_json::json!({ "watchDir": watch_dir })) {
                        match serde_json::from_value::<encodercraft_watch::WatchFolderConfig>(value) {
                            Ok(config) => app.watch_state.configs.push(config),
                            Err(error) => {
                                app.conversion_status =
                                    Some(crate::i18n::fill("Could not add watch folder: {error}", &[("error", &error.to_string())]))
                            }
                        }
                    }
                    if app.workspaces.current().is_some() {
                        app.set_workspace_panel_visible(crate::workspace::PanelId::WatchFolders, true);
                    }
                });
            }
            C::ShowLog => {
                if self.dispatch_app_command_value(C::ShowLog, serde_json::json!({})).is_some() {
                    self.log_state.is_open = !self.log_state.is_open;
                }
            }
            C::SourceProperties => {
                if let Some(id) = ids.first() {
                    let jobs = self.queue_mgr.list_jobs();
                    if let Some(j) = jobs.iter().find(|job| &job.spec.job_id == id)
                        && let encodercraft_core::SourceDescriptor::File { path, .. } = &j.spec.source
                    {
                        self.source_properties_state.open_for_file(path.clone());
                    }
                } else if let Some(path) = self.media_state.selected.clone().or_else(|| self.pending_media_item.clone()) {
                    self.source_properties_state.open_for_file(path);
                }
            }
            C::Preferences => {
                if let Some(value) = self.dispatch_app_command_value(C::Preferences, serde_json::json!({})) {
                    match serde_json::from_value(value) {
                        Ok(prefs) => self.prefs_state.prefs = prefs,
                        Err(error) => {
                            self.conversion_status = Some(crate::i18n::fill("Could not load preferences: {error}", &[("error", &error.to_string())]))
                        }
                    }
                }
                self.prefs_state.is_open = !self.prefs_state.is_open;
            }
            C::ThemeSystem => self.set_theme(C::ThemeSystem, "System", Brightness::System),
            C::ThemeDark => self.set_theme(C::ThemeDark, "Dark", Brightness::Dark),
            C::ThemeLight => self.set_theme(C::ThemeLight, "Light", Brightness::Light),
            C::ThemeHighContrast => self.set_theme(C::ThemeHighContrast, "High Contrast", Brightness::HighContrast),
            C::StartQueue
            | C::PauseQueue
            | C::StopQueue
            | C::ResetSelected
            | C::DuplicateSelected
            | C::RemoveSelected
            | C::MoveSelectedUp
            | C::MoveSelectedDown
            | C::SelectAll
            | C::StitchSelected
            | C::SetDestination
            | C::ClearFinished
            | C::AddOutputTarget
            | C::InspectSettings => self.run_queue_app_command(cmd, ids),
            C::CreatePreset => self.preset_state.editor.open_new(),
            C::ImportPresets => {
                self.ask_file(FileDialog::open().title(tl!("Import Presets")).filter(tl!("Preset bundle"), &["json"]), |app, paths| {
                    if let Some(path) = first(paths)
                        && let Some(result) = app.dispatch_app_command_value(C::ImportPresets, serde_json::json!({ "path": path }))
                    {
                        match result.get("importedCount").and_then(serde_json::Value::as_u64) {
                            Some(count) => {
                                app.preset_state.status = Some(crate::i18n::fill("Imported {count} preset(s)", &[("count", &count.to_string())]))
                            }
                            None => app.preset_state.status = Some("Preset import returned no imported count.".into()),
                        }
                    }
                });
            }
            C::ExportPresets => {
                self.ask_file(FileDialog::save().title(tl!("Export Presets")).file_name("encodercraft-presets.json"), |app, paths| {
                    if let Some(path) = first(paths)
                        && let Some(result) = app.dispatch_app_command_value(C::ExportPresets, serde_json::json!({ "path": path }))
                    {
                        match result.get("exportedCount").and_then(serde_json::Value::as_u64) {
                            Some(count) => {
                                app.preset_state.status = Some(crate::i18n::fill("Exported {count} preset(s)", &[("count", &count.to_string())]))
                            }
                            None => app.preset_state.status = Some("Preset export returned no exported count.".into()),
                        }
                    }
                });
            }
            C::ApplyPreset | C::AddPresetTarget => {
                let Some(preset) = self.preset_state.selected_preset.clone() else { return };
                if crate::preset_browser::preset_incompatible_with_jobs(&preset, &ids, &self.queue_mgr) {
                    self.preset_state.status = Some(tl!("Preset is incompatible with the selected source media.").into());
                    return;
                }
                for id in &ids {
                    if let Some(spec) = self.dispatch_prepared_app_job_spec(cmd, serde_json::json!({ "jobId": id, "presetName": preset.name })) {
                        self.preset_state.pending_updates.push((id.clone(), spec));
                    }
                }
            }
            C::DeletePreset => {
                let Some(preset_name) = self.preset_state.selected_preset.as_ref().map(|preset| preset.name.clone()) else { return };
                if self.dispatch_app_command_value(C::DeletePreset, serde_json::json!({ "name": preset_name })).is_some() {
                    self.preset_state.selected_preset = None;
                    self.preset_state.status = Some(crate::i18n::fill("Deleted '{name}'", &[("name", &preset_name)]));
                }
            }
            C::FocusNextPanel
            | C::FocusPreviousPanel
            | C::ToggleFocusedPanel
            | C::ActivateWorkspace
            | C::SaveWorkspaceAs
            | C::RenameWorkspace
            | C::ResetWorkspace
            | C::DeleteWorkspace
            | C::SetPanelVisibility => self.run_workspace_app_command(cmd),
            C::Quit => {
                if self.dispatch_app_command_value(C::Quit, serde_json::json!({})).is_some() {
                    self.quit_requested = true;
                }
            }
            C::CheckForUpdates => {
                if self.dispatch_app_command_value(C::CheckForUpdates, serde_json::json!({})).is_some() {
                    self.check_updates_requested = true;
                }
            }
            C::About => {
                if self.dispatch_app_command_value(C::About, serde_json::json!({})).is_some() {
                    self.show_about_dialog = true;
                }
            }
            C::JoinDiscord | C::ArtCraftWebsite | C::OpenGitHub | C::ReportIssue => {
                let link = crate::help::link_name(cmd).unwrap_or_default();
                if let Some(answer) = self.dispatch_app_command_value(cmd, serde_json::json!({ "link": link }))
                    && let Some(url) = answer["url"].as_str()
                    && let Err(error) = craft_platform::open::open_external(url)
                {
                    self.conversion_status = Some(crate::i18n::fill("Could not open {url}: {error}", &[("url", url), ("error", &error)]));
                }
            }
            C::RevealLogFiles => {
                if let Some(files) = self.dispatch_app_command_value(C::RevealLogFiles, serde_json::json!({})) {
                    match crate::help::log_to_reveal(&files) {
                        Ok(path) => self.log_reveal = Some(crate::help::reveal_in_background(path)),
                        Err(reason) => self.conversion_status = Some(reason),
                    }
                }
            }
            C::SystemReport => {
                if let Some(report) = self.dispatch_app_command_value(C::SystemReport, serde_json::json!({})) {
                    self.system_report = Some(report);
                }
            }
            C::RevealOutput | C::CopyOutputPath | C::RevealSource | C::CopySourcePath | C::ExportSettings => {
                self.conversion_status = Some(tl!("This action requires a queue-row context menu.").into());
            }
            C::OpenMediaFolder | C::ToggleMediaFavorite => {
                self.conversion_status = Some(tl!("This action requires a media-item context menu.").into());
            }
        }
    }

    fn run_queue_app_command(&mut self, command: crate::commands::AppCommand, ids: Vec<String>) {
        use crate::commands::AppCommand as C;
        match command {
            C::StartQueue | C::PauseQueue | C::StopQueue | C::ClearFinished => {
                self.dispatch_app_command_value(command, serde_json::json!({}));
            }
            C::ResetSelected | C::RemoveSelected | C::MoveSelectedUp => {
                for id in ids {
                    self.dispatch_app_command_value(command, serde_json::json!({ "jobId": id }));
                }
            }
            C::MoveSelectedDown => {
                for id in ids.into_iter().rev() {
                    self.dispatch_app_command_value(command, serde_json::json!({ "jobId": id }));
                }
            }
            C::DuplicateSelected => {
                for id in ids {
                    if let Some(spec) = self.dispatch_prepared_app_job_spec(command, serde_json::json!({ "jobId": id })) {
                        self.submit_job_for_review(spec);
                    }
                }
            }
            C::AddOutputTarget => {
                for id in ids {
                    if let Some(spec) = self.dispatch_prepared_app_job_spec(command, serde_json::json!({ "jobId": id })) {
                        self.queue_state.pending_updates.push((id, spec));
                    }
                }
            }
            C::InspectSettings => {
                if let Some(id) = ids.first()
                    && let Some(spec) = self.dispatch_prepared_app_job_spec(command, serde_json::json!({ "jobId": id }))
                {
                    self.inspector_state.job_spec = Some(spec);
                    self.inspector_state.is_open = true;
                }
            }
            C::SelectAll => {
                if let Some(value) = self.dispatch_app_command_value(command, serde_json::json!({})) {
                    let parsed = value
                        .get("jobIds")
                        .cloned()
                        .ok_or_else(|| "Select All returned no jobIds field.".to_owned())
                        .and_then(|job_ids| serde_json::from_value::<Vec<String>>(job_ids).map_err(|error| error.to_string()));
                    match parsed {
                        Ok(job_ids) => {
                            self.queue_state.selected_job_ids = job_ids.into_iter().collect();
                            self.queue_state.selected_job_id = self.queue_state.selected_job_ids.iter().next().cloned();
                        }
                        Err(error) => self.conversion_status = Some(format!("Could not apply Select All result: {error}")),
                    }
                }
            }
            C::StitchSelected => {
                let all_jobs = self.queue_mgr.list_jobs();
                self.stitch_state.open_for_jobs(ids, &all_jobs);
            }
            C::SetDestination => {
                let owner = crate::file_dialogs::Owner::of(("set destination", &ids));
                self.ask_file_for(owner, FileDialog::folder().title("Select Output Directory"), move |app, paths| {
                    if let Some(folder) = first(paths) {
                        app.dispatch_app_command_value(command, serde_json::json!({ "jobIds": ids, "outputDir": folder }));
                    }
                });
            }
            _ => self.conversion_status = Some(format!("Command {command:?} is not a queue action.")),
        }
    }

    fn run_workspace_app_command(&mut self, command: crate::commands::AppCommand) {
        use crate::commands::AppCommand as C;
        match command {
            C::FocusNextPanel => self.run_workspace_action(crate::settings::WorkspaceShortcutAction::FocusNext),
            C::FocusPreviousPanel => self.run_workspace_action(crate::settings::WorkspaceShortcutAction::FocusPrevious),
            C::ToggleFocusedPanel => self.run_workspace_action(crate::settings::WorkspaceShortcutAction::ToggleFocusedPanel),
            C::ActivateWorkspace => {
                let name = self.workspace_name_input.clone();
                if self.dispatch_workspace_mutation(command, serde_json::json!({ "name": name })).is_some() {
                    self.workspace_name_input.clear();
                    self.reconcile_focused_panel();
                }
            }
            C::SaveWorkspaceAs | C::RenameWorkspace => {
                let name = self.workspace_name_input.clone();
                if self.dispatch_workspace_mutation(command, serde_json::json!({ "name": name })).is_some() {
                    self.workspace_name_input.clear();
                    self.reconcile_focused_panel();
                }
            }
            C::ResetWorkspace => {
                if let Some(default_workspace) = self.default_workspace_for_reset()
                    && self.dispatch_workspace_mutation(command, serde_json::json!({ "defaultWorkspace": default_workspace })).is_some()
                {
                    self.reconcile_focused_panel();
                }
            }
            C::DeleteWorkspace => {
                if self.dispatch_workspace_mutation(command, serde_json::json!({})).is_some() {
                    self.reconcile_focused_panel();
                }
            }
            C::SetPanelVisibility => {
                let visible = self.workspaces.current().is_some_and(|workspace| !workspace.is_visible(self.focused_panel));
                self.set_workspace_panel_visible(self.focused_panel, visible);
            }
            _ => self.conversion_status = Some(format!("Command {command:?} is not a workspace action.")),
        }
    }

    fn dispatch_engine_command(&mut self, command_id: &str, params: serde_json::Value) {
        self.dispatch_engine_command_value(command_id, params);
    }

    fn dispatch_engine_command_value(&mut self, command_id: &str, params: serde_json::Value) -> Option<serde_json::Value> {
        match self.engine_commands.dispatch(&self.queue_mgr, command_id, params) {
            Ok(value) => Some(value),
            Err(error) => {
                self.conversion_status = Some(format!("Command '{command_id}' failed: {error}"));
                None
            }
        }
    }

    /// Runs engine command `command_id` for a client other than the window's panels (the control channel): its error
    /// goes back to that client instead of the status bar.
    pub(crate) fn run_engine_command(
        &self,
        command_id: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, encodercraft_core::EncoderError> {
        self.engine_commands.dispatch(&self.queue_mgr, command_id, params)
    }

    /// The status bar's message, if it shows one.
    pub(crate) fn status_message(&self) -> Option<&str> {
        self.conversion_status.as_deref()
    }

    /// Shows `message` in the status bar.
    pub(crate) fn set_status_message(&mut self, message: String) {
        self.conversion_status = Some(message);
    }

    fn dispatch_app_command_value(&mut self, command: crate::commands::AppCommand, params: serde_json::Value) -> Option<serde_json::Value> {
        let Some(info) = command.info() else {
            self.conversion_status = Some(format!("Application command {command:?} is not registered."));
            return None;
        };
        let Some(engine_id) = info.engine_id else {
            self.conversion_status = Some(format!("Command '{}' has no engine binding.", info.id));
            return None;
        };
        self.dispatch_engine_command_value(engine_id, params)
    }

    fn dispatch_workspace_mutation(&mut self, command: crate::commands::AppCommand, mut params: serde_json::Value) -> Option<serde_json::Value> {
        let workspaces = match serde_json::to_value(&self.workspaces) {
            Ok(value) => value,
            Err(error) => {
                self.conversion_status = Some(format!("Could not encode workspaces: {error}"));
                return None;
            }
        };
        params["workspaces"] = workspaces;
        let value = self.dispatch_app_command_value(command, params)?;
        match serde_json::from_value(value.clone()) {
            Ok(workspaces) => {
                self.workspaces = workspaces;
                self.last_saved_workspaces = Some(self.workspaces.clone());
                Some(value)
            }
            Err(error) => {
                self.conversion_status = Some(format!("Workspace command returned invalid data: {error}"));
                None
            }
        }
    }

    fn dispatch_prepared_app_job_spec(&mut self, command: crate::commands::AppCommand, params: serde_json::Value) -> Option<CraftJobSpec> {
        let value = self.dispatch_app_command_value(command, params)?;
        match serde_json::from_value(value) {
            Ok(spec) => Some(spec),
            Err(error) => {
                let id = command.info().map_or("unknown", |info| info.id);
                self.conversion_status = Some(format!("Command '{id}' returned an invalid job specification: {error}"));
                None
            }
        }
    }

    fn default_workspace_for_reset(&mut self) -> Option<serde_json::Value> {
        let active = &self.workspaces.active;
        let name = if matches!(
            active.as_str(),
            crate::workspace::DEFAULT_WORKSPACE | crate::workspace::QUEUE_WORKSPACE | crate::workspace::PREVIEW_WORKSPACE
        ) {
            active.as_str()
        } else {
            crate::workspace::DEFAULT_WORKSPACE
        };
        let defaults = crate::workspace::WorkspaceSet::default();
        match defaults.workspaces.into_iter().find(|workspace| workspace.name == name) {
            Some(workspace) => match serde_json::to_value(workspace) {
                Ok(value) => Some(value),
                Err(error) => {
                    self.conversion_status = Some(format!("Could not encode the default workspace: {error}"));
                    None
                }
            },
            None => {
                self.conversion_status = Some(crate::i18n::fill("No default layout is available for workspace '{name}'.", &[("name", name)]));
                None
            }
        }
    }

    fn set_brightness(&mut self, brightness: Brightness) {
        self.prefs_state.prefs.theme = match brightness {
            Brightness::Dark => "Dark",
            Brightness::MediumDark => "Medium Dark",
            Brightness::Light => "Light",
            Brightness::HighContrast => "High Contrast",
            Brightness::System => "System",
        }
        .into();
        self.brightness = brightness;
        self.tokens = Tokens::for_brightness(brightness);
    }

    fn set_theme(&mut self, command: crate::commands::AppCommand, theme: &str, brightness: Brightness) {
        if self.dispatch_app_command_value(command, serde_json::json!({ "theme": theme })).is_some() {
            self.set_brightness(brightness);
        }
    }

    fn brightness_from_theme(theme: &str) -> Brightness {
        match theme.to_lowercase().replace(['-', '_', ' '], "").as_str() {
            "dark" => Brightness::Dark,
            "mediumdark" => Brightness::MediumDark,
            "light" => Brightness::Light,
            "highcontrast" => Brightness::HighContrast,
            "system" => Brightness::System,
            _ => Brightness::MediumDark,
        }
    }

    fn reconcile_focused_panel(&mut self) {
        if self.workspaces.current().is_some_and(|workspace| !workspace.is_visible(self.focused_panel)) {
            self.focused_panel = self
                .workspaces
                .current()
                .and_then(|workspace| crate::workspace::PanelId::ALL.into_iter().find(|panel| workspace.is_visible(*panel)))
                .unwrap_or(crate::workspace::PanelId::Queue);
        }
    }

    fn handle_workspace_shortcuts(&mut self, ctx: &egui::Context) {
        if self.prefs_state.is_open || self.prefs_state.shortcut_recording.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let pressed = ctx.input(|input| {
            input.events.iter().find_map(|event| {
                let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = event else { return None };
                crate::settings::WorkspaceShortcutAction::ALL
                    .into_iter()
                    .find(|action| self.workspace_shortcuts.matches(*action, *key, modifiers))
                    .map(|action| (action, *key, *modifiers))
            })
        });
        let Some((action, key, modifiers)) = pressed else { return };
        ctx.input_mut(|input| {
            let _ = input.consume_key(modifiers, key);
        });

        let command = match action {
            crate::settings::WorkspaceShortcutAction::FocusNext => crate::commands::AppCommand::FocusNextPanel,
            crate::settings::WorkspaceShortcutAction::FocusPrevious => crate::commands::AppCommand::FocusPreviousPanel,
            crate::settings::WorkspaceShortcutAction::ToggleFocusedPanel => crate::commands::AppCommand::ToggleFocusedPanel,
        };
        self.run_command(command);
    }

    fn run_workspace_action(&mut self, action: crate::settings::WorkspaceShortcutAction) {
        let command = match action {
            crate::settings::WorkspaceShortcutAction::FocusNext => crate::commands::AppCommand::FocusNextPanel,
            crate::settings::WorkspaceShortcutAction::FocusPrevious => crate::commands::AppCommand::FocusPreviousPanel,
            crate::settings::WorkspaceShortcutAction::ToggleFocusedPanel => crate::commands::AppCommand::ToggleFocusedPanel,
        };
        let visible_panels = self.visible_panel_values();
        let current_panel = match serde_json::to_value(self.focused_panel) {
            Ok(value) => value,
            Err(error) => {
                self.conversion_status = Some(format!("Could not encode focused panel: {error}"));
                return;
            }
        };
        let Some(result) =
            self.dispatch_app_command_value(command, serde_json::json!({ "currentPanel": current_panel, "visiblePanels": visible_panels }))
        else {
            return;
        };
        if action == crate::settings::WorkspaceShortcutAction::ToggleFocusedPanel {
            match result.get("visible").and_then(serde_json::Value::as_bool) {
                Some(visible) => self.set_workspace_panel_visible(self.focused_panel, visible),
                None => {
                    self.conversion_status =
                        Some(format!("Command '{}' returned no visibility state.", command.info().map_or("unknown", |info| info.id)))
                }
            }
        } else if let Some(panel) = result.get("panel").cloned().and_then(|value| serde_json::from_value(value).ok()) {
            self.focused_panel = panel;
        } else {
            self.conversion_status =
                Some(format!("Command '{}' returned an invalid focused panel.", command.info().map_or("unknown", |info| info.id)));
        }
    }

    fn visible_panel_values(&self) -> Vec<serde_json::Value> {
        self.workspaces
            .current()
            .into_iter()
            .flat_map(|workspace| crate::workspace::PanelId::ALL.into_iter().filter(|panel| workspace.is_visible(*panel)))
            .filter_map(|panel| serde_json::to_value(panel).ok())
            .collect()
    }

    fn set_workspace_panel_visible(&mut self, panel: crate::workspace::PanelId, visible: bool) {
        let panel_value = match serde_json::to_value(panel) {
            Ok(value) => value,
            Err(error) => {
                self.conversion_status = Some(format!("Could not encode panel visibility: {error}"));
                return;
            }
        };
        let Some(result) = self.dispatch_app_command_value(
            crate::commands::AppCommand::SetPanelVisibility,
            serde_json::json!({ "panel": panel_value, "visible": visible, "visiblePanels": self.visible_panel_values() }),
        ) else {
            return;
        };
        let Some(visible) = result.get("visible").and_then(serde_json::Value::as_bool) else {
            self.conversion_status = Some("Panel visibility command returned no visibility state.".into());
            return;
        };
        match self.workspaces.current_mut().map(|workspace| workspace.set_visible(panel, visible)) {
            Some(Ok(())) if visible => self.focused_panel = panel,
            Some(Ok(())) => self.reconcile_focused_panel(),
            Some(Err(error)) => self.conversion_status = Some(format!("Could not change panel visibility: {error}")),
            None => self.conversion_status = Some(tl!("No workspace is available.").into()),
        }
    }

    fn menu_inputs_snapshot(&self) -> (Vec<String>, String, Vec<(crate::workspace::PanelId, bool)>) {
        let panels = crate::workspace::PanelId::ALL
            .into_iter()
            .map(|panel| (panel, self.workspaces.current().is_some_and(|ws| ws.is_visible(panel))))
            .collect();
        (self.workspaces.names(), self.workspaces.active.clone(), panels)
    }

    fn menu_bar(&self) -> craft_menu::MenuBar {
        let state = self.command_state();
        let (workspaces, active_workspace, panels) = self.menu_inputs_snapshot();
        crate::menus::build_bar(&crate::menus::MenuInputs {
            shortcuts: &self.workspace_shortcuts,
            state: &state,
            workspaces,
            active_workspace,
            panels,
            label: &crate::menus::interface_label,
        })
    }

    /// Installs the native macOS menu bar; returns whether it is in use. Call once from the
    /// eframe creator, on the main thread.
    #[cfg(target_os = "macos")]
    pub fn install_native_menu(&mut self, ctx: &egui::Context) -> bool {
        let layout = craft_menu::mac_layout(&self.menu_bar(), &craft_menu::LayoutOptions::new("encoderCraft").label(&crate::menus::layout_label));
        self.native_menu = craft_menu::mac::install_with(ctx, &layout.bar, craft_menu::mac::MacOptions::default().window_list(false));
        self.native_menu.is_some()
    }

    /// Whether the menus live in the system menu bar instead of the window.
    pub fn has_native_menu(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.native_menu.is_some()
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }

    /// The craft-ui runtime's root values for this frame: its parts take the app's theme choice, a `System` choice
    /// included, instead of the runtime's default light mode. Pass it to [`crate::prepare_ui_frame`].
    pub fn root_env(&self) -> craft_ui::runtime::env::RootEnv {
        let mut root = craft_ui::runtime::env::RootEnv::new().mode(self.brightness.mode());
        root.contrast = self.brightness.contrast();
        root.direction = craft_i18n::direction(crate::i18n::code(crate::i18n::resolve(&self.prefs_state.prefs.language)));
        root
    }

    /// Whether a modal dialog is up, so the menus take no commands or keys.
    fn modal_open(&self) -> bool {
        self.prefs_state.is_open
            || self.show_about_dialog
            || crate::updates_ui::blocks_input(self)
            || self.system_report.is_some()
            || self.name_dialog.is_some()
            || !self.pending_conversion_approvals.is_empty()
    }

    /// Takes the commands the in-window menus fired ([`crate::prepare_ui_frame`] returns them); the next
    /// [`Self::render`] runs them, as the macOS menu bar's clicks are run.
    pub fn queue_menu_commands(&mut self, commands: impl IntoIterator<Item = craft_menu::CommandRef>) {
        self.pending_menu_commands.extend(commands);
    }

    fn run_pending_menu_commands(&mut self) {
        for command in std::mem::take(&mut self.pending_menu_commands) {
            match crate::menus::resolve(&command) {
                Some(action) => self.run_menu_action(action),
                None => log::warn!("unknown menu command {}", command.id),
            }
        }
    }

    /// The menus drawn in the window (Windows and Linux; macOS shows them in the system menu bar): the same craft-menu
    /// tree as the native bar, laid out for the platform, as the classic text-only bar the other Craft apps show,
    /// led by the app icon as theirs is by their brand mark. A chosen item fires through the craft-ui runtime and
    /// comes back through [`Self::queue_menu_commands`].
    fn menu_bar_ui(&mut self, ui: &mut Ui) {
        let target = craft_menu::Target::current();
        let options = craft_menu::LayoutOptions::new("encoderCraft").label(&crate::menus::layout_label);
        let bar = craft_menu::layout(&self.menu_bar(), target, &options).bar;
        if *self.window_menu_bar != bar {
            *self.window_menu_bar = bar;
        }
        let keyboard = !self.modal_open() && self.prefs_state.shortcut_recording.is_none();
        let bar = &self.window_menu_bar;
        // In the bar's own flow, so the bar centres it as it does the menus; a craft row would hang it from the top.
        // Decorative: the empty label keeps a screen reader from announcing it.
        ui.add_space(ui.spacing().item_spacing.x);
        craft_ui::display::Picture::svg("", APP_ICON_SVG).show(ui);
        craft_ui::layout_components::Row::new().show(ui, |ui, _| {
            craft_menu::MenuBarUi::new(bar).target(target).keyboard(keyboard).icons(false).compact(true).show(ui);
        });
    }

    /// Feeds native menu key equivalents to egui; call from `eframe::App::raw_input_hook`.
    pub fn raw_input_hook(&mut self, ctx: &egui::Context, _raw: &mut egui::RawInput) {
        #[cfg(target_os = "macos")]
        if let Some(menu) = self.native_menu.as_mut() {
            menu.poll(ctx);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = ctx;
    }

    /// Runs the native menu's clicks and brings its items up to date.
    fn drive_native_menu(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        {
            let Some(mut menu) = self.native_menu.take() else { return };
            menu.set_gate(
                craft_menu::Gate::default()
                    .modal(self.modal_open())
                    .recording_shortcut(self.prefs_state.shortcut_recording.is_some())
                    .text_editing(ctx.egui_wants_keyboard_input()),
            );
            for click in menu.take_clicks(ctx) {
                match crate::menus::resolve(&click) {
                    Some(action) => self.run_menu_action(action),
                    None => log::warn!("unknown menu command {}", click.id),
                }
            }
            let bar = self.menu_bar();
            let _clashes = menu
                .sync_with(&bar, || craft_menu::mac_layout(&bar, &craft_menu::LayoutOptions::new("encoderCraft").label(&crate::menus::layout_label)));
            self.native_menu = Some(menu);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = ctx;
    }

    fn run_menu_action(&mut self, action: crate::menus::MenuAction) {
        use crate::commands::AppCommand as C;
        use crate::menus::MenuAction;
        match action {
            MenuAction::Command(command @ (C::SaveWorkspaceAs | C::RenameWorkspace)) => {
                self.workspace_name_input.clear();
                self.name_dialog = Some(command);
            }
            MenuAction::Command(command) => {
                if command.enabled(&self.command_state()) {
                    self.run_command(command);
                }
            }
            MenuAction::ActivateWorkspace(name) => {
                if self.dispatch_workspace_mutation(C::ActivateWorkspace, serde_json::json!({ "name": name })).is_some() {
                    self.reconcile_focused_panel();
                }
            }
            MenuAction::TogglePanel(panel) => {
                let visible = self.workspaces.current().is_some_and(|ws| !ws.is_visible(panel));
                self.set_workspace_panel_visible(panel, visible);
            }
        }
    }

    fn render_name_dialog(&mut self, ctx: &egui::Context) {
        let Some(command) = self.name_dialog else { return };
        let title = if command == crate::commands::AppCommand::RenameWorkspace { tl!("Rename Workspace") } else { tl!("Save Workspace As") };
        let mut confirmed = false;
        let mut cancelled = false;
        egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ctx, |ui| {
            let edit = ui.add(egui::TextEdit::singleline(&mut self.workspace_name_input).hint_text(tl!("Workspace name")));
            edit.request_focus();
            let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                confirmed = (ui.add_enabled(!self.workspace_name_input.trim().is_empty(), egui::Button::new(tl!("OK"))).clicked()) || entered;
                cancelled = ui.button(tl!("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if confirmed && !self.workspace_name_input.trim().is_empty() {
            self.name_dialog = None;
            self.run_workspace_app_command(command);
        } else if cancelled {
            self.name_dialog = None;
            self.workspace_name_input.clear();
        }
    }

    fn save_settings_if_changed(&mut self) {
        if self.config_dir.is_none() {
            return;
        }
        if self.last_saved_workspaces.as_ref() != Some(&self.workspaces) {
            let result = self.workspaces.to_json().map_err(|error| error.to_string()).and_then(|text| {
                serde_json::from_str::<serde_json::Value>(&text).map_err(|error| error.to_string()).and_then(|workspaces| {
                    self.engine_commands
                        .dispatch(&self.queue_mgr, "workspace.save", serde_json::json!({ "workspaces": workspaces }))
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })
            });
            if let Err(error) = result {
                self.conversion_status = Some(crate::i18n::fill("Could not save workspaces: {error}", &[("error", &error)]));
            } else {
                self.last_saved_workspaces = Some(self.workspaces.clone());
            }
        }
        if self.last_saved_shortcuts.as_ref() != Some(&self.workspace_shortcuts) {
            let result = serde_json::to_value(&self.workspace_shortcuts).map_err(|error| error.to_string()).and_then(|shortcuts| {
                self.workspace_shortcuts.validate()?;
                self.engine_commands
                    .dispatch(&self.queue_mgr, "keyboard_shortcuts.save", serde_json::json!({ "shortcuts": shortcuts }))
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            });
            match result {
                Ok(()) => self.last_saved_shortcuts = Some(self.workspace_shortcuts.clone()),
                Err(error) => {
                    log::error!("could not save keyboard shortcuts: {error}");
                    self.conversion_status = Some(crate::i18n::fill("Could not save keyboard shortcuts: {error}", &[("error", &error)]));
                }
            }
        }
        if self.last_saved_prefs.as_ref() != Some(&self.prefs_state.prefs) {
            let result = serde_json::to_value(&self.prefs_state.prefs).map_err(|error| error.to_string()).and_then(|preferences| {
                self.engine_commands
                    .dispatch(&self.queue_mgr, "preferences.update", serde_json::json!({ "preferences": preferences }))
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            });
            if let Err(error) = result {
                self.conversion_status = Some(crate::i18n::fill("Could not save preferences: {error}", &[("error", &error)]));
            } else {
                self.last_saved_prefs = Some(self.prefs_state.prefs.clone());
            }
        }
        if self.last_saved_favorites.as_deref() != Some(self.media_state.model.favorites.as_slice()) {
            let result = self.engine_commands.dispatch(
                &self.queue_mgr,
                "media.set_favorites",
                serde_json::json!({ "favorites": self.media_state.model.favorites }),
            );
            if let Err(error) = result {
                self.conversion_status = Some(crate::i18n::fill("Could not save favorite folders: {error}", &[("error", &error.to_string())]));
            } else {
                self.last_saved_favorites = Some(self.media_state.model.favorites.clone());
            }
        }
        if self.last_saved_watch.as_deref() != Some(self.watch_state.configs.as_slice()) {
            let result =
                self.engine_commands.dispatch(&self.queue_mgr, "watch.set_folders", serde_json::json!({ "folders": self.watch_state.configs }));
            if let Err(error) = result {
                self.conversion_status = Some(crate::i18n::fill("Could not save watch folders: {error}", &[("error", &error.to_string())]));
            } else {
                self.last_saved_watch = Some(self.watch_state.configs.clone());
            }
        }
    }

    fn preview_section(&mut self, ui: &mut Ui, job: Option<&CraftJobSpec>, output_ready: bool) {
        let prev_job_id = self.preview_state.active_job_id.clone();
        let prev_in = self.preview_state.transport.in_point;
        let prev_out = self.preview_state.transport.out_point;

        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            render_preview_panel(ui, &mut self.preview_state, job, output_ready, &self.tokens);
        });

        // Persist In/Out trim changes back to the selected job in QueueManager
        if let Some(spec) = job
            && prev_job_id.as_deref() == Some(spec.job_id.as_str())
            && (self.preview_state.transport.in_point != prev_in || self.preview_state.transport.out_point != prev_out)
        {
            self.dispatch_engine_command(
                "queue.set_trim_range",
                serde_json::json!({
                    "jobId": spec.job_id,
                    "inFrame": self.preview_state.transport.in_point,
                    "outFrame": self.preview_state.transport.out_point,
                    "fps": self.preview_state.transport.fps().round().max(1.0) as u64,
                }),
            );
        }
    }

    /// Invoked upon application shutdown: performs final cleanups such as removing completed
    /// queue items if configured in preferences.
    pub fn on_exit(&mut self) {
        if self.prefs_state.prefs.remove_finished_on_exit {
            self.dispatch_engine_command("queue.clear_finished", serde_json::json!({}));
        }
        self.updater.start_pending_update();
    }

    /// Renders the complete application frame inside an egui Ui.
    pub fn render(&mut self, ui: &mut Ui) {
        // The interface language: the `language` preference, `auto` following the operating system's.
        let lang = crate::i18n::resolve(&self.prefs_state.prefs.language);
        crate::i18n::set_current(lang);
        let code = crate::i18n::code(lang);
        if self.fonts_language != Some(code) {
            crate::fonts::install(ui.ctx(), code);
            if self.fonts_language.is_none() {
                crate::fonts::check_static_glyphs(ui.ctx());
            }
            self.fonts_language = Some(code);
        }
        // A `System` choice follows the OS's light or dark mode, read as the craft-ui runtime reads it, so the
        // app's panels and the runtime's parts always agree.
        self.tokens = Tokens::for_brightness(self.brightness.resolve(crate::theme::system_is_dark(ui.ctx())));
        apply_theme(ui.ctx(), &self.tokens);
        // The file dialogs that answered since the last frame, before anything asks for another.
        self.run_file_dialog_answers(ui.ctx());
        let layout = crate::theme::interface_layout(crate::i18n::is_rtl_lang(lang));
        ui.scope_builder(egui::UiBuilder::new().layout(layout), |ui| self.render_interface(ui));
    }

    fn render_interface(&mut self, ui: &mut Ui) {
        self.run_pending_menu_commands();

        let ctx = ui.ctx().clone();
        self.answer_later_launches(&ctx);
        self.serve_control(&ctx);
        if self.prefs_state.shortcut_recording.is_none() {
            self.handle_workspace_shortcuts(&ctx);
            for cmd in self.workspace_shortcuts.triggered_commands(&ctx) {
                if cmd.requires_queue_focus() && self.focused_panel != crate::workspace::PanelId::Queue {
                    continue;
                }
                self.run_command(cmd);
            }
        }

        self.drive_native_menu(&ctx);
        if std::mem::take(&mut self.quit_requested) || ctx.input(|i| i.viewport().close_requested()) {
            self.on_exit();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.render_name_dialog(&ctx);

        // 1. Top Application Menu Bar
        let style = self.title_bar;
        let native = self.has_native_menu();
        let bar_frame = egui::Frame::new().fill(self.tokens.bg_panel).inner_margin(egui::Margin::symmetric(4, 0));
        let bar = egui::Panel::top("top_menu_bar").frame(bar_frame).exact_size(crate::titlebar::BAR_HEIGHT).show(ui, |ui| {
            let bar_rect = ui.max_rect().expand2(egui::vec2(4.0, 0.0));
            if style.drags_window() {
                crate::titlebar::drag_area(ui, bar_rect);
            }
            if native {
                // The menus are in the system menu bar; the strip only names the window.
                let title = format!("encoderCraft — {}", self.workspaces.active);
                let title_resp = ui
                    .centered_and_justified(|ui| {
                        ui.add(egui::Label::new(RichText::new(title).small().color(self.tokens.text_dim)).sense(egui::Sense::click()))
                    })
                    .inner;
                if title_resp.double_clicked() {
                    crate::titlebar::toggle_maximize(ui.ctx());
                }
                return bar_rect;
            }
            ui.horizontal_centered(|ui| {
                ui.add_space(style.leading_inset());
                self.menu_bar_ui(ui);
            });
            bar_rect
        });
        if style.is_custom() {
            crate::titlebar::caption_buttons(ui, &self.tokens, bar.inner);
            crate::titlebar::resize_zones(ui);
        }

        // 2. Bottom Status Bar
        egui::Panel::bottom("status_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let jobs = self.queue_mgr.list_jobs();
                let completed_count = jobs.iter().filter(|j| j.status == encodercraft_core::JobStatus::Completed).count();
                let watch_count = self.watch_state.configs.iter().filter(|c| c.enabled).count();

                ui.label(
                    RichText::new(crate::i18n::fill(
                        "Queue: {jobs} jobs ({finished} finished) · Watch Folders: {watching} active",
                        &[("jobs", &jobs.len().to_string()), ("finished", &completed_count.to_string()), ("watching", &watch_count.to_string())],
                    ))
                    .small()
                    .color(self.tokens.text_dim),
                );
                if let Some(message) = &self.conversion_status {
                    ui.separator();
                    ui.label(RichText::new(message).small().color(self.tokens.status_failed));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(tl!("Pure Rust · Memory Safe · Parity Ready")).small().color(self.tokens.text_dim));
                });
            });
        });

        // 3. Central Workspace with Side Panels
        let mut inspect_job = None;

        // Drag-and-drop detection for external media files (AME Dual-Zone Parity)
        let dropped_files = ui.input(|i| i.raw.dropped_files.clone());
        if !dropped_files.is_empty() {
            let pointer_pos = ui.input(|i| i.pointer.hover_pos());
            let is_stitch_zone = pointer_pos.is_some_and(|pos| pos.x > 450.0);

            let paths: Vec<std::path::PathBuf> =
                dropped_files.into_iter().map(|d| d.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect();

            if paths.len() > 1 && is_stitch_zone {
                if let Some(first) = paths.first() {
                    let out = first.with_file_name("stitched_sequence.mp4");
                    match QueueManager::build_stitched_job_spec(paths, out, "Match Source - High Bitrate".into()) {
                        Ok(spec) => self.submit_job_for_review(spec),
                        Err(error) => {
                            self.conversion_status =
                                Some(crate::i18n::fill("Could not prepare stitched job: {error}", &[("error", &error.to_string())]))
                        }
                    }
                }
            } else {
                for p in paths {
                    self.add_file_job(p);
                }
            }
        }

        // Periodic Watch Folder Ingest Polling
        let now = std::time::Instant::now();
        let should_poll_watch = (self.watch_state.auto_encode_enabled && self.prefs_state.prefs.auto_encode_watch_folders)
            && !self.watch_state.configs.is_empty()
            && self.last_watch_tick.is_none_or(|last| now.duration_since(last) > std::time::Duration::from_secs(2));

        if should_poll_watch {
            self.last_watch_tick = Some(now);
            trigger_watch_scan(&mut self.watch_state, &self.queue_mgr, &self.preset_registry, &self.engine_commands);
        }

        let is_worker_active = self.queue_mgr.is_worker_running();
        if self.was_worker_running && !is_worker_active {
            // Queue finished!
            if self.prefs_state.prefs.play_completion_sound {
                self.completion_banner_timer = Some(std::time::Instant::now());
                encodercraft_engine::play_completion_chime();
            }
        }
        self.was_worker_running = is_worker_active;
        self.queue_state.is_running = is_worker_active && !self.queue_mgr.is_paused();

        let has_input = ui.input(|i| !i.events.is_empty() || i.pointer.has_pointer());
        if has_input {
            self.last_user_interaction = std::time::Instant::now();
        }

        let has_pending_jobs = self.queue_mgr.list_jobs().iter().any(|j| matches!(j.status, encodercraft_core::JobStatus::Queued));

        if encodercraft_engine::should_idle_auto_start(
            self.prefs_state.prefs.auto_start_on_idle,
            self.last_user_interaction.elapsed(),
            self.prefs_state.prefs.idle_timeout_minutes,
            has_pending_jobs,
            is_worker_active,
        ) {
            self.dispatch_engine_command("queue.start", serde_json::json!({}));
        }

        let is_hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        if self.queue_state.is_running || is_worker_active || is_hovering || should_poll_watch {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        } else if self.prefs_state.prefs.auto_start_on_idle && has_pending_jobs {
            let idle_needed = std::time::Duration::from_secs(self.prefs_state.prefs.idle_timeout_minutes as u64 * 60);
            let remaining = idle_needed.saturating_sub(self.last_user_interaction.elapsed());
            ui.ctx().request_repaint_after(remaining.min(std::time::Duration::from_secs(1)));
        }

        let selected_job_spec = self
            .queue_state
            .selected_job_id
            .as_ref()
            .and_then(|id| self.queue_mgr.list_jobs().into_iter().find(|j| &j.spec.job_id == id).map(|j| j.spec));

        let output_ready =
            self.queue_state.selected_job_id.as_ref().is_some_and(|id| {
                self.queue_mgr.list_jobs().iter().any(|j| &j.spec.job_id == id && j.status == encodercraft_core::JobStatus::Completed)
            });

        egui::CentralPanel::default().show(ui, |ui| {
            self.render_dock_area(ui, &mut inspect_job, selected_job_spec, output_ready, is_hovering);
        });
        for (job_id, spec) in std::mem::take(&mut self.preset_state.pending_updates) {
            self.update_job_for_review(&job_id, spec);
        }
        for (job_id, spec) in std::mem::take(&mut self.queue_state.pending_updates) {
            self.update_job_for_review(&job_id, spec);
        }
        for spec in std::mem::take(&mut self.queue_state.pending_specs) {
            self.submit_job_for_review(spec);
        }

        // 4. Handle Inspector Modal
        if let Some(spec) = inspect_job {
            self.inspector_state.job_spec = Some(spec);
            self.inspector_state.is_open = true;
        }

        let mut saved_spec = None;
        render_inspector_modal(&ctx, &mut self.inspector_state, &self.tokens, &mut saved_spec);
        self.render_conversion_approval(&ctx);

        if let Some(new_spec) = saved_spec {
            let job_id = new_spec.job_id.clone();
            self.update_job_for_review(&job_id, new_spec);
        }

        // 5. Log Dialog
        render_log_dialog(&ctx, &mut self.log_state, &self.queue_mgr, &self.engine_commands, &self.tokens);

        // 6. Preferences Dialog
        let mut theme_change = None;
        render_prefs_dialog(&ctx, &mut self.prefs_state, &mut self.workspace_shortcuts, &self.tokens, &mut theme_change);
        if self.queue_mgr.parallelism() != self.prefs_state.prefs.max_parallel_jobs {
            self.dispatch_engine_command("queue.set_parallelism", serde_json::json!({ "workers": self.prefs_state.prefs.max_parallel_jobs }));
        }
        if let Some(theme) = theme_change {
            self.set_brightness(Self::brightness_from_theme(&theme));
        }

        // 7. Source Properties Dialog (AME Parity: Cmd+I)
        crate::source_properties::render_source_properties_dialog(&ctx, &mut self.source_properties_state, &self.tokens);

        // 8. Stitch Sequence Dialog (AME Parity)
        let mut on_stitch = None;
        crate::stitch_dialog::render_stitch_dialog(&ctx, &mut self.stitch_state, &self.tokens, &mut on_stitch);
        if let Some((job_ids, out_path, preset_name)) = on_stitch
            && let Some(spec) = self.dispatch_prepared_app_job_spec(
                crate::commands::AppCommand::StitchSelected,
                serde_json::json!({
                    "jobIds": job_ids,
                    "outputPath": out_path,
                    "presetName": preset_name,
                }),
            )
        {
            self.submit_job_for_review(spec);
        }

        self.save_settings_if_changed();
        self.drive_auto_shutdown(&ctx);

        // 7. About Dialog
        if self.show_about_dialog {
            egui::Window::new(tl!("About encoderCraft")).collapsible(false).resizable(false).open(&mut self.show_about_dialog).show(&ctx, |ui| {
                ui.heading(format!("encoderCraft {}", env!("CARGO_PKG_VERSION")));
                ui.label(tl!("A pure-Rust, universal media transcoding & batch queue system."));
                ui.label(tl!("Designed for seamless ArtCraft upstream integration."));
                ui.add_space(4.0);
                ui.label(RichText::new(tl!("Clean-Room Adobe Media Encoder Parity")).strong());
            });
        }

        self.render_help_windows(&ctx);

        // 8. In-App Updater (`craft-update`): its dialogs run on craft-ui's dialog host, after the app's own UI.
        crate::updates_ui::tick(self, &ctx);
        crate::updates_ui::show(self, &ctx);
        self.dialogs.run(ui);
        // What the panels asked for this frame; the desktop app shows it after the frame.
        self.take_panel_dialog_requests();
    }

    /// Help ▸ System Compatibility Report's window, and what came of Help ▸ Reveal Log Files.
    fn render_help_windows(&mut self, ctx: &egui::Context) {
        crate::help::render_system_report(ctx, &mut self.system_report);
        if let Some(outcome) = self.log_reveal.as_ref().and_then(|receiver| receiver.try_recv().ok()) {
            self.log_reveal = None;
            if let Err(error) = outcome {
                self.conversion_status = Some(crate::i18n::fill("Could not show the log files: {error}", &[("error", &error)]));
            }
        }
    }

    fn render_dock_area(
        &mut self,
        ui: &mut Ui,
        inspect_job: &mut Option<CraftJobSpec>,
        selected_job: Option<CraftJobSpec>,
        output_ready: bool,
        is_hovering: bool,
    ) {
        if let Some(timer) = self.completion_banner_timer {
            if timer.elapsed().as_secs() < 5 {
                egui::Frame::new().fill(self.tokens.status_completed.gamma_multiply(0.2)).corner_radius(4).inner_margin(6.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        icons::icon_label(ui, icons::Icon::Check, 15.0, self.tokens.status_completed);
                        ui.label(
                            RichText::new(tl!("All batch transcode queue jobs completed successfully!")).color(self.tokens.status_completed).strong(),
                        );
                    });
                });
            } else {
                self.completion_banner_timer = None;
            }
        }
        if is_hovering {
            ui.label(RichText::new(tl!("Drop media onto the workspace to add it to the queue.")).small().color(self.tokens.accent_primary));
        }

        let Some(workspace) = self.workspaces.current() else {
            ui.label(RichText::new(tl!("No workspace is available.")).color(self.tokens.status_failed));
            return;
        };
        let dock_arc: Arc<DockWorkspace<crate::workspace::PanelId>> = Arc::new(workspace.dock.clone());
        let visible_panels = dock_arc.layout().panels().into_iter().copied().collect();
        let specs = Arc::clone(&self.panel_specs);

        let mut content = EncoderDockContent { app: self, inspect_job, selected_job, output_ready, visible_panels, visibility_changes: Vec::new() };
        let output = DockArea::new("Panels", Bind::given(dock_arc), specs.as_ref(), &mut content, DockConfig::default()).show(ui);
        let visibility_changes = std::mem::take(&mut content.visibility_changes);
        drop(content);

        if let Some(error) = output.error {
            self.conversion_status = Some(format!("Workspace layout could not be rendered: {:?}", error.error));
        }
        let mut focused_panel_closed = false;
        for action in &output.actions {
            match action {
                DockAction::Activate { panel, .. } => self.focused_panel = *panel,
                DockAction::Close { panel, .. } if *panel == self.focused_panel => focused_panel_closed = true,
                _ => {}
            }
        }
        if !output.actions.is_empty()
            && let Some(workspace) = self.workspaces.current_mut()
            && let Err(error) = workspace.apply_actions(output.actions)
        {
            self.conversion_status = Some(format!("Workspace change was rejected: {error}"));
        }
        for (panel, visible) in visibility_changes {
            if let Some(workspace) = self.workspaces.current_mut()
                && let Err(error) = workspace.set_visible(panel, visible)
            {
                self.conversion_status = Some(format!("Could not change panel visibility: {error}"));
            } else if visible {
                self.focused_panel = panel;
            } else if panel == self.focused_panel {
                focused_panel_closed = true;
            }
        }
        if focused_panel_closed {
            self.reconcile_focused_panel();
        }
        for dropped in output.window_files {
            for file in dropped.files {
                if let Some(path) = file.path
                    && !path.as_os_str().is_empty()
                {
                    self.add_file_job(path);
                }
            }
        }
    }

    /// Runs the Auto Computer Shutdown countdown once the whole queue has finished.
    fn drive_auto_shutdown(&mut self, ctx: &egui::Context) {
        use crate::queue_footer::{ShutdownAction, queue_finished, shut_down_computer};
        let finished = queue_finished(&self.queue_mgr.list_jobs());
        match self.shutdown_watch.update(self.prefs_state.prefs.auto_shutdown, finished, std::time::Instant::now()) {
            ShutdownAction::Idle => {}
            ShutdownAction::Countdown { remaining_secs } => {
                let mut cancel = false;
                egui::Window::new(tl!("Auto Computer Shutdown"))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.label(crate::i18n::fill(
                            "The queue has finished. This computer shuts down in {seconds} s.",
                            &[("seconds", &remaining_secs.to_string())],
                        ));
                        if ui.button(tl!("Cancel Shutdown")).clicked() {
                            cancel = true;
                        }
                    });
                if cancel {
                    self.shutdown_watch.cancel();
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
            ShutdownAction::ShutDownNow => {
                if let Err(e) = shut_down_computer() {
                    log::error!("automatic shutdown failed: {e}");
                    self.shutdown_error = Some(e);
                }
            }
        }
        if let Some(err) = self.shutdown_error.clone() {
            let mut open = true;
            egui::Window::new(tl!("Shutdown failed")).open(&mut open).show(ctx, |ui| {
                ui.label(err);
            });
            if !open {
                self.shutdown_error = None;
            }
        }
    }

    /// Builds a local-file job through the shared engine command and submits it for review.
    /// If `path` is a directory, recursively scans and queues all contained media files.
    pub fn add_file_job(&mut self, path: std::path::PathBuf) {
        if path.is_dir() {
            self.add_folder_recursive(&path);
            return;
        }
        if let Some(spec) = self.dispatch_prepared_app_job_spec(
            crate::commands::AppCommand::AddMedia,
            serde_json::json!({ "path": path, "clientApp": "encoderCraft GUI" }),
        ) {
            self.submit_job_for_review(spec);
        }
    }

    fn add_folder_recursive(&mut self, dir: &std::path::Path) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            paths.sort();
            for p in paths {
                if p.is_dir() {
                    self.add_folder_recursive(&p);
                } else if encodercraft_demux::classify_stream_kind(&p) != encodercraft_core::MediaStreamKind::Unknown {
                    self.add_file_job(p);
                }
            }
        }
    }

    fn submit_job_for_review(&mut self, spec: CraftJobSpec) {
        match self.queue_mgr.conversion_review(&spec) {
            Ok(conversions) if conversions.is_empty() => match serde_json::to_value(spec) {
                Ok(params) => self.dispatch_engine_command("queue.add", params),
                Err(error) => self.conversion_status = Some(format!("Could not serialize job for queueing: {error}")),
            },
            Ok(conversions) => {
                self.pending_conversion_approvals.push_back(PendingConversionApproval {
                    existing_job_id: None,
                    spec,
                    conversions,
                    remember_choice: false,
                });
            }
            Err(error) => {
                self.conversion_status = Some(crate::i18n::fill("Could not queue job: {error}", &[("error", &error.to_string())]));
            }
        }
    }

    fn update_job_for_review(&mut self, job_id: &str, spec: CraftJobSpec) {
        match self.queue_mgr.conversion_review(&spec) {
            Ok(conversions) if conversions.is_empty() => match serde_json::to_value(spec) {
                Ok(spec) => {
                    self.dispatch_engine_command("queue.update_with_approvals", serde_json::json!({ "jobId": job_id, "spec": spec, "approvals": [] }))
                }
                Err(error) => self.conversion_status = Some(format!("Could not serialize updated job: {error}")),
            },
            Ok(conversions) => {
                self.pending_conversion_approvals.push_back(PendingConversionApproval {
                    existing_job_id: Some(job_id.into()),
                    spec,
                    conversions,
                    remember_choice: false,
                });
            }
            Err(error) => {
                self.conversion_status = Some(crate::i18n::fill("Could not update job: {error}", &[("error", &error.to_string())]));
            }
        }
    }

    fn render_conversion_approval(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_conversion_approvals.front_mut() else { return };
        let mut open = true;
        let mut action = None;
        egui::Window::new(tl!("Approve Lossy Conversion"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(tl!("This output requires irreversible video changes:"));
                ui.add_space(4.0);
                for conversion in &pending.conversions {
                    ui.label(RichText::new(conversion.description()).small().color(self.tokens.text_secondary));
                }
                ui.add_space(8.0);
                ui.checkbox(&mut pending.remember_choice, tl!("Don't ask again for these exact format pairs"));
                ui.horizontal(|ui| {
                    if ui.button(tl!("Refuse")).clicked() {
                        action = Some(false);
                    }
                    if ui.button(tl!("Allow")).clicked() {
                        action = Some(true);
                    }
                });
            });
        if !open {
            action = Some(false);
        }
        if let Some(allowed) = action {
            self.resolve_conversion_approval(allowed);
        }
    }

    fn resolve_conversion_approval(&mut self, allowed: bool) {
        let Some(pending) = self.pending_conversion_approvals.front().cloned() else { return };
        if pending.remember_choice {
            for conversion in &pending.conversions {
                let result = serde_json::to_value(&conversion.key).map_err(|error| error.to_string()).and_then(|key| {
                    self.engine_commands
                        .dispatch(&self.queue_mgr, "queue.save_conversion_decision", serde_json::json!({ "key": key, "allowed": allowed }))
                        .map_err(|error| error.to_string())
                });
                if let Err(error) = result {
                    self.conversion_status = Some(crate::i18n::fill("Could not save conversion choice: {error}", &[("error", &error)]));
                    return;
                }
            }
        }

        if allowed {
            let approved: Vec<LossyConversionKey> = pending.conversions.iter().map(|conversion| conversion.key.clone()).collect();
            let command_id = if pending.existing_job_id.is_some() { "queue.update_with_approvals" } else { "queue.add_with_approvals" };
            let spec = match serde_json::to_value(&pending.spec) {
                Ok(spec) => spec,
                Err(error) => {
                    self.conversion_status = Some(format!("Could not serialize approved job: {error}"));
                    return;
                }
            };
            let approvals = match serde_json::to_value(&approved) {
                Ok(approvals) => approvals,
                Err(error) => {
                    self.conversion_status = Some(format!("Could not serialize conversion approvals: {error}"));
                    return;
                }
            };
            let params = match &pending.existing_job_id {
                Some(job_id) => serde_json::json!({ "jobId": job_id, "spec": spec, "approvals": approvals }),
                None => serde_json::json!({ "spec": spec, "approvals": approvals }),
            };
            if self.dispatch_engine_command_value(command_id, params).is_some() {
                self.conversion_status = Some(if pending.existing_job_id.is_some() {
                    tl!("Lossy conversion approved; job settings updated.").into()
                } else {
                    tl!("Lossy conversion approved and queued.").into()
                });
            }
        } else {
            self.conversion_status = Some(if pending.remember_choice {
                tl!("Conversion refused; choice saved for these format pairs.").into()
            } else {
                tl!("Conversion refused; job was not queued.").into()
            });
        }
        self.pending_conversion_approvals.pop_front();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PlainData)]
struct EncoderPanelSpecs;

impl PanelSpecs<crate::workspace::PanelId> for EncoderPanelSpecs {
    fn spec(&self, panel: &crate::workspace::PanelId) -> PanelSpec {
        PanelSpec::new(crate::i18n::tl!(panel.label()))
    }
}

struct EncoderDockContent<'a, 'b> {
    app: &'a mut EncoderCraftApp,
    inspect_job: &'b mut Option<CraftJobSpec>,
    selected_job: Option<CraftJobSpec>,
    output_ready: bool,
    visible_panels: std::collections::HashSet<crate::workspace::PanelId>,
    visibility_changes: Vec<(crate::workspace::PanelId, bool)>,
}

impl DockPanels<crate::workspace::PanelId> for EncoderDockContent<'_, '_> {
    fn body(&mut self, panel: &crate::workspace::PanelId, ui: &mut Ui, _cx: &mut BodyCx<'_>) {
        use crate::workspace::PanelId;

        ui.push_id(*panel, |ui| {
            egui::Frame::new().fill(self.app.tokens.bg_panel).inner_margin(self.app.tokens.panel_margin()).show(ui, |ui| match panel {
                PanelId::MediaBrowser => {
                    for path in crate::media_browser::render_media_browser(
                        ui,
                        &mut self.app.media_state,
                        &self.app.tokens,
                        &self.app.engine_commands,
                        &self.app.queue_mgr,
                    ) {
                        self.app.pending_media_item = Some(path);
                        self.app.run_command(crate::commands::AppCommand::AddMediaItem);
                    }
                    if let Some(path) = self.app.media_state.inspect_properties.take() {
                        self.app.source_properties_state.open_for_file(path);
                    }
                }

                PanelId::Presets => {
                    if let Some(command) = render_preset_browser(
                        ui,
                        &mut self.app.preset_state,
                        &self.app.queue_mgr,
                        &self.app.engine_commands,
                        &self.app.queue_state.selected_ids_list(),
                        &self.app.tokens,
                    ) {
                        self.app.run_command(command);
                    }
                }
                PanelId::Queue => {
                    let mut add_media = false;
                    let mut add_folder = false;
                    render_queue_panel(
                        ui,
                        &mut self.app.queue_state,
                        crate::queue_panel::QueuePanelContext {
                            queue_mgr: &self.app.queue_mgr,
                            commands: &self.app.engine_commands,
                            tokens: &self.app.tokens,
                            on_inspect_job: self.inspect_job,
                            on_open_log: &mut self.app.log_state.is_open,
                            auto_shutdown: &mut self.app.prefs_state.prefs.auto_shutdown,
                            on_add_media: &mut add_media,
                            on_add_folder: &mut add_folder,
                            selected_renderer: &mut self.app.prefs_state.prefs.selected_renderer,
                            visible_columns: &mut self.app.prefs_state.prefs.queue_visible_columns,
                            on_show_source_properties: &mut self.app.pending_source_properties,
                        },
                    );
                    if let Some(path) = self.app.pending_source_properties.take() {
                        self.app.source_properties_state.open_for_file(path);
                    }
                    if add_media {
                        self.app.pick_media();
                    }
                    if add_folder {
                        self.app.pick_folder();
                    }
                }
                PanelId::WatchFolders => {
                    render_watch_panel(
                        ui,
                        &mut self.app.watch_state,
                        &self.app.queue_mgr,
                        &self.app.preset_registry,
                        &self.app.engine_commands,
                        &self.app.tokens,
                    );
                }
                PanelId::Preview => self.app.preview_section(ui, self.selected_job.as_ref(), self.output_ready),
                PanelId::Encoding => {
                    if let Some(job_id) =
                        crate::encoding_panel::render_encoding_panel(ui, &mut self.app.encoding_state, &self.app.queue_mgr, &self.app.tokens)
                    {
                        self.app.dispatch_engine_command("queue.stop", serde_json::json!({ "jobId": job_id }));
                    }
                }
            });

            if self.app.focused_panel == *panel {
                ui.painter().rect_stroke(
                    ui.max_rect().shrink(1.0),
                    4.0,
                    egui::Stroke::new(1.5, self.app.tokens.accent_primary),
                    egui::StrokeKind::Inside,
                );
            }
        });
    }

    fn group_header(&mut self, _panels: &[crate::workspace::PanelId], _active: usize, ui: &mut Ui, _cx: &mut BodyCx<'_>) {
        ui.menu_button("☰", |ui| {
            for panel in crate::workspace::PanelId::ALL {
                let mut visible = self.visible_panels.contains(&panel);
                if ui.checkbox(&mut visible, panel.label()).changed() {
                    self.visibility_changes.push((panel, visible));
                    if visible {
                        self.visible_panels.insert(panel);
                    } else {
                        self.visible_panels.remove(&panel);
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut_input(key: egui::Key, modifiers: egui::Modifiers) -> egui::RawInput {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers });
        input
    }

    fn run_shortcut_frame(app: &mut EncoderCraftApp, input: egui::RawInput) {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(input, |ui| app.handle_workspace_shortcuts(ui.ctx()));
        output.textures_delta.clear();
    }

    #[test]
    fn craft_ui_root_follows_the_theme_choice_not_the_runtime_default() {
        let mut app = EncoderCraftApp::new(Arc::new(QueueManager::new_in_memory()), Arc::new(Mutex::new(PresetRegistry::default())));
        let runtime_default = craft_ui::runtime::env::RootEnv::default().mode;
        for (choice, theme) in [(Brightness::Dark, "Dark"), (Brightness::Light, "Light"), (Brightness::System, "System")] {
            app.set_brightness(choice);
            assert_eq!(app.root_env().mode, choice.mode(), "{choice:?}");
            assert_eq!(app.prefs_state.prefs.theme, theme);
            assert_eq!(EncoderCraftApp::brightness_from_theme(theme), choice, "a saved {theme:?} loads back");
        }
        app.set_brightness(Brightness::Dark);
        assert_ne!(app.root_env().mode, runtime_default, "a dark theme must not leave craft-ui parts in the runtime's light default");
    }

    #[test]
    fn workspace_commands_cycle_focus_and_toggle_the_focused_panel() {
        let queue_mgr = Arc::new(QueueManager::new_in_memory());
        let preset_registry = Arc::new(Mutex::new(PresetRegistry::default()));
        let mut app = EncoderCraftApp::new(queue_mgr, preset_registry);
        app.focused_panel = crate::workspace::PanelId::MediaBrowser;

        app.run_workspace_action(crate::settings::WorkspaceShortcutAction::FocusNext);
        assert_eq!(app.focused_panel, crate::workspace::PanelId::Presets);

        app.run_workspace_action(crate::settings::WorkspaceShortcutAction::ToggleFocusedPanel);
        assert!(!app.workspaces.current().is_some_and(|workspace| workspace.is_visible(crate::workspace::PanelId::Presets)));
        assert_eq!(app.focused_panel, crate::workspace::PanelId::MediaBrowser);

        app.run_workspace_action(crate::settings::WorkspaceShortcutAction::FocusPrevious);
        assert_eq!(app.focused_panel, crate::workspace::PanelId::Encoding);
    }

    #[test]
    fn configured_workspace_shortcuts_dispatch_focus_and_visibility_commands() {
        let mut app = EncoderCraftApp::new(Arc::new(QueueManager::new_in_memory()), Arc::new(Mutex::new(PresetRegistry::default())));

        run_shortcut_frame(&mut app, shortcut_input(egui::Key::F6, egui::Modifiers::default()));
        assert_eq!(app.focused_panel, crate::workspace::PanelId::WatchFolders);

        run_shortcut_frame(&mut app, shortcut_input(egui::Key::F6, egui::Modifiers { shift: true, ..Default::default() }));
        assert_eq!(app.focused_panel, crate::workspace::PanelId::Queue);

        run_shortcut_frame(&mut app, shortcut_input(egui::Key::P, egui::Modifiers { command: true, shift: true, ..Default::default() }));
        assert!(!app.workspaces.current().is_some_and(|workspace| workspace.is_visible(crate::workspace::PanelId::Queue)));
    }

    #[test]
    fn workspace_menu_commands_persist_shared_engine_transitions() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = EncoderCraftApp::new(Arc::new(QueueManager::new_in_memory()), Arc::new(Mutex::new(PresetRegistry::default())))
            .with_config_dir(dir.path().to_path_buf());

        app.workspace_name_input = "Studio".into();
        app.run_command(crate::commands::AppCommand::SaveWorkspaceAs);
        assert_eq!(app.workspaces.active, "Studio");

        app.workspace_name_input = "Edit Suite".into();
        app.run_command(crate::commands::AppCommand::RenameWorkspace);
        assert_eq!(app.workspaces.active, "Edit Suite");

        app.run_command(crate::commands::AppCommand::DeleteWorkspace);
        assert_eq!(app.workspaces.active, crate::workspace::DEFAULT_WORKSPACE);

        let persisted = app.engine_commands.dispatch(&app.queue_mgr, "workspace.get", serde_json::json!({})).unwrap();
        assert_eq!(persisted["active"], crate::workspace::DEFAULT_WORKSPACE);
        assert_eq!(persisted["workspaces"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn test_add_folder_recursive_queues_all_contained_media() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir_all(&sub).unwrap();

        let audio1 = dir.path().join("clip1.mp3");
        let audio2 = sub.join("track1.wav");
        let text = sub.join("notes.txt");

        std::fs::write(&audio1, b"fake mp3 audio content").unwrap();
        std::fs::write(&audio2, b"fake wav audio content").unwrap();
        std::fs::write(&text, b"plain notes").unwrap();

        let mut app = EncoderCraftApp::new(Arc::new(QueueManager::new_in_memory()), Arc::new(Mutex::new(PresetRegistry::default())));
        app.add_file_job(dir.path().to_path_buf());

        let jobs = app.queue_mgr.list_jobs();
        assert_eq!(jobs.len(), 2, "Should have queued both clip1.mp3 and track1.wav, ignoring notes.txt");
    }

    #[test]
    fn the_window_menu_bar_leads_with_the_app_icon() {
        fn walk(shape: &egui::Shape, transform: egui::emath::TSTransform, pictures: &mut Vec<egui::Rect>, labels: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, transform, pictures, labels)),
                egui::Shape::PaintChunk(shapes) => {
                    shapes.iter().for_each(|clipped| {
                        walk(&clipped.shape, transform * clipped.transform_after_tessellation, pictures, labels);
                    });
                }
                egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => pictures.push(transform * mesh.calc_bounds()),
                // The label's line box, which the menu centres in the bar.
                egui::Shape::Text(text) => labels.push(transform * text.galley.rect.translate(text.pos.to_vec2())),
                _ => {}
            }
        }
        let mut app = EncoderCraftApp::new(Arc::new(QueueManager::new_in_memory()), Arc::new(Mutex::new(PresetRegistry::default())));
        let ctx = egui::Context::default();
        crate::install_ui_runtime(&ctx);
        let (mut pictures, mut labels) = (Vec::new(), Vec::new());
        // The first frame lays the bar out; the second paints the rasterised icon.
        for _ in 0..2 {
            crate::prepare_ui_frame(&ctx, app.root_env());
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                // As the window's top bar holds it.
                ui.allocate_ui(egui::vec2(800.0, crate::titlebar::BAR_HEIGHT), |ui| ui.horizontal_centered(|ui| app.menu_bar_ui(ui)));
            });
            out.textures_delta.clear();
            (pictures, labels) = (Vec::new(), Vec::new());
            for clipped in &out.shapes {
                walk(&clipped.shape, clipped.transform_after_tessellation, &mut pictures, &mut labels);
            }
        }
        let [icon] = pictures[..] else { panic!("the bar paints one picture, the app icon: {pictures:?}") };
        assert!(icon.width() > 8.0 && (icon.width() - icon.height()).abs() < 0.5, "the icon is a square tile: {icon:?}");
        assert!(icon.min.x >= 4.0, "the icon keeps clear of the window's edge: {icon:?}");
        assert!(!labels.is_empty(), "the bar shows its menus");
        for label in &labels {
            assert!(label.min.x >= icon.max.x, "the menus follow the icon: {label:?} starts left of {icon:?}");
            let off = (label.center().y - icon.center().y).abs();
            assert!(off <= 1.0, "the icon sits level with the menus, {off} pt off: {icon:?} beside {label:?}");
        }
    }

    #[test]
    fn test_check_for_updates_command_drives_updater_without_network() {
        let mut app = EncoderCraftApp::new(Arc::new(QueueManager::new_in_memory()), Arc::new(Mutex::new(PresetRegistry::default())))
            .with_updater_source(Arc::new(|| Ok(None)));
        app.run_command(crate::commands::AppCommand::CheckForUpdates);
        assert!(app.check_updates_requested);

        let ctx = egui::Context::default();
        crate::install_ui_runtime(&ctx);
        // The check runs on a thread: give it up to five seconds, so a loaded machine doesn't fail the test.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            app.prepare_frame(&ctx);
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.render(ui));
            out.textures_delta.clear();
            let done = matches!(app.updater.status(), craft_update::updater::Status::UpToDate)
                && app.dialogs.is_open::<craft_update::stack_dialogs::UpdateCheckDialog>();
            if done || std::time::Instant::now() > deadline {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.updater.status(), &craft_update::updater::Status::UpToDate);
        assert!(app.dialogs.is_open::<craft_update::stack_dialogs::UpdateCheckDialog>(), "the outcome shows in craft-update's window");
    }
}
