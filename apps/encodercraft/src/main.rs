//! encoderCraft desktop application executable.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
// Release builds on Windows are GUI programs: no console window behind the app.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod window;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use encodercraft_engine::{EngineIpcHandler, QueueManager};
use encodercraft_ipc::IpcServer;
use encodercraft_presets::PresetRegistry;
use encodercraft_ui_egui::EncoderCraftApp;

struct DesktopApp {
    inner: EncoderCraftApp,
    window: window::Tracker,
    config_dir: PathBuf,
    _ipc_tcp: Option<IpcServer>,
    #[cfg(unix)]
    _ipc_unix: Option<IpcServer>,
}

impl eframe::App for DesktopApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        encodercraft_ui_egui::run_ui_logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.window.update(ui.ctx(), Some(&self.config_dir));
        encodercraft_ui_egui::before_ui_pass(ui.ctx(), frame);
        self.inner.render(ui);
        // The file dialog asked for in this frame shows after it, owned by the window (craft-dialogs).
        self.inner.show_pending_dialogs(Some(&*frame));
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.inner.raw_input_hook(ctx, raw_input);
        self.inner.prepare_frame(ctx);
    }

    fn on_exit(&mut self) {
        self.inner.on_exit();
    }
}

fn main() -> Result<(), eframe::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("encodercraft {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "encodercraft {}\n\nUSAGE: encodercraft [--version] [--help] [--in-window-menus] [--control <PORT>] [FILE | FOLDER]...\n\n  --in-window-menus  keep the menus in the window on macOS instead of the system menu bar\n  --control <PORT>   let `encodercraft-cli mcp --bridge 127.0.0.1:<PORT>` drive this window; needs a 64-hex-character\n                     session token in {}\n  FILE | FOLDER      media to add to the queue; an encoderCraft already running takes them instead\n\nFor headless use see encodercraft-cli.",
            env!("CARGO_PKG_VERSION"),
            encodercraft_ui_egui::control::TOKEN_VAR
        );
        return Ok(());
    }
    let control = control_port(&args).map_err(|error| eframe::Error::AppCreation(error.into()))?;
    // Standard error and a log file in the settings folder (attached below), as the other Craft apps log.
    let logger = craft_platform::logs::install(craft_platform::logs::LogNames::new("encodercraft"));
    let in_window_menus = args.iter().any(|a| a == "--in-window-menus");
    // Files and folders to add to the queue: every argument that isn't an option.
    let files: Vec<PathBuf> = args
        .iter()
        .enumerate()
        .filter_map(
            |(index, arg)| {
                if arg.starts_with('-') || (index > 0 && args[index - 1] == "--control") { None } else { Some(PathBuf::from(arg)) }
            },
        )
        .collect();
    // Elect exactly one owner before either process loads the shared queue journal, unless an explicit
    // `--control` launch opens its own controlled window.
    let instance_lease = if control.is_none() {
        match encodercraft_ui_egui::instance::elect(&files) {
            Ok(encodercraft_ui_egui::instance::Election::Primary(lease)) => Some(lease),
            Ok(encodercraft_ui_egui::instance::Election::HandedOff) => {
                log::info!("handed {} file(s) to the encoderCraft already running", files.len());
                return Ok(());
            }
            Ok(encodercraft_ui_egui::instance::Election::Busy) => {
                log::error!("another encoderCraft instance is still starting but could not receive this launch");
                return Ok(());
            }
            Err(error) => {
                log::error!("could not reserve the encoderCraft instance: {error}");
                return Ok(());
            }
        }
    } else {
        None
    };

    let app_dir = get_app_data_dir();
    let _ = std::fs::create_dir_all(&app_dir);
    let journal_file = app_dir.join("queue-state.json");
    let prefs_file = encodercraft_engine::default_preferences_path();
    let config_dir = prefs_file.as_deref().and_then(|path| path.parent().map(std::path::Path::to_path_buf)).unwrap_or_else(|| app_dir.clone());
    let logs = encodercraft_ui_egui::help::log_folder(&config_dir);
    if let Some(logger) = logger {
        match logger.attach_dir(&logs) {
            Ok(path) => log::info!("encoderCraft {}, log file {}", env!("CARGO_PKG_VERSION"), path.display()),
            Err(error) => log::warn!("no log file: {error}"),
        }
    }
    craft_platform::logs::crash::install("encoderCraft", env!("CARGO_PKG_VERSION"), Some(logs));

    let queue_mgr = Arc::new(QueueManager::new_persisted(journal_file).unwrap_or_else(|_| QueueManager::new_in_memory()));
    if let Some(path) = &prefs_file {
        queue_mgr.set_conversion_preferences_path(path.clone());
    } else {
        queue_mgr.set_conversion_preferences_memory();
    }
    let preset_registry = Arc::new(Mutex::new(PresetRegistry::new(Some(config_dir.join("presets")))));
    let prefs = match prefs_file.as_deref() {
        Some(path) => match encodercraft_engine::load_preferences(path) {
            Ok(prefs) => prefs,
            Err(error) => {
                log::warn!("could not load preferences: {error}");
                encodercraft_engine::AppPreferences::default()
            }
        },
        None => encodercraft_engine::AppPreferences::default(),
    };

    let handler = Arc::new(EngineIpcHandler::new(queue_mgr.clone(), preset_registry.clone()));

    // Bind TCP daemon on standard port 8998 (or 8999 fallback)
    let ipc_tcp = IpcServer::bind_tcp("127.0.0.1:8998", handler.clone()).or_else(|_| IpcServer::bind_tcp("127.0.0.1:8999", handler.clone())).ok();

    // Bind Unix domain socket on Unix platforms
    #[cfg(unix)]
    let ipc_unix = {
        let sock_file = encodercraft_dispatch::default_socket_path();
        let _ = std::fs::remove_file(&sock_file);
        IpcServer::bind_unix(&sock_file, handler).ok()
    };

    let title_bar = window::title_bar_style(prefs.system_title_bar);
    let options = window::native_options(window::load(&config_dir), title_bar);
    let saved_window = window::load(&config_dir);
    let window_config_dir = config_dir.clone();

    // A panic in platform or GPU code ends the window with an error instead of aborting the process.
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "encoderCraft",
            options,
            Box::new(|cc| {
                encodercraft_ui_egui::install_ui_runtime(&cc.egui_ctx);
                let mut app = EncoderCraftApp::new(queue_mgr, preset_registry);
                app = app.with_config_dir_and_preferences(config_dir, prefs_file.is_some()).with_title_bar(title_bar);
                app.prefs_state.prefs = prefs;
                app.set_startup_update_check(true);
                if let Some(lease) = instance_lease {
                    app.serve_later_launches(&cc.egui_ctx, lease);
                }
                app.open_paths(files);
                #[cfg(target_os = "macos")]
                if !in_window_menus {
                    app.install_native_menu(&cc.egui_ctx);
                }
                #[cfg(not(target_os = "macos"))]
                let _ = (&cc, in_window_menus);
                if let Some(port) = control {
                    // A failure is logged and shown in the status bar; the window opens all the same.
                    let _ = app.start_control(&cc.egui_ctx, port);
                }

                Ok(Box::new(DesktopApp {
                    inner: app,
                    window: window::Tracker::new(saved_window),
                    config_dir: window_config_dir,
                    _ipc_tcp: ipc_tcp,
                    #[cfg(unix)]
                    _ipc_unix: ipc_unix,
                }))
            }),
        )
    }));
    outcome.unwrap_or_else(|_| {
        log::error!("the window stopped after an internal error");
        Err(eframe::Error::AppCreation("internal error in the window system".into()))
    })
}

/// The control channel's port when the command line asks for one (`--control <PORT>`).
fn control_port(args: &[String]) -> Result<Option<u16>, String> {
    let Some(at) = args.iter().position(|arg| arg == "--control") else {
        return Ok(None);
    };
    args.get(at + 1)
        .and_then(|port| port.parse::<u16>().ok())
        .filter(|port| *port != 0)
        .map(Some)
        .ok_or_else(|| "--control needs a port number (1 to 65535)".to_owned())
}

fn get_app_data_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("EncoderCraft");
    }
    if let Ok(config_home) = std::env::var("XDG_CONFIG_HOME") {
        PathBuf::from(config_home).join("encodercraft")
    } else if let Ok(home) = std::env::var("HOME") {
        #[cfg(target_os = "macos")]
        {
            PathBuf::from(home).join("Library").join("Application Support").join("encoderCraft")
        }
        #[cfg(not(target_os = "macos"))]
        {
            PathBuf::from(home).join(".config").join("encodercraft")
        }
    } else {
        std::env::temp_dir().join("encodercraft")
    }
}
