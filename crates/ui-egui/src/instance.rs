//! One encoderCraft per user: a later launch (files opened with encoderCraft, dropped on its executable or named on
//! the command line) hands them to the encoderCraft already running and ends, instead of opening a second window that
//! would load and rewrite the same queue journal. A launch without files only asks the running window to come forward.
//!
//! Through craft-libs' local IPC between Craft apps (craft-ipc, Craft Link):
//!
//! - the running encoderCraft publishes an instance record in the user's runtime folder (a named pipe with an
//!   owner-only descriptor on Windows, a 0600 Unix socket elsewhere), with a fresh token;
//! - a later launch finds the record there, authenticates with the token and sends `app.activate` with the files'
//!   absolute paths (`{"open": {"paths": [...]}}`);
//! - the running encoderCraft takes the request on the UI's next pass: it asks for its window to be restored and
//!   focused ([`ask_to_come_forward`]), and the files join the queue as Add Media does.
//!
//! Coming forward is a request to the system, not a promise: the system decides which window takes the foreground. On
//! Windows it often only flashes the taskbar button, because the later launch doesn't hand over its own right to take
//! the foreground (`AllowSetForegroundWindow`); that needs a platform call encoderCraft doesn't make. The files are
//! added either way.

use std::fs::{File, OpenOptions};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use craft_ipc::client::Client;
use craft_ipc::server::{Activate, Activation, ControlSink, FrameOpen, Frames, Server, ServerConfig};
use craft_ipc::{Discovery, LinkError, RuntimeDir};
use serde_json::{Value, json};

/// encoderCraft's name in the instance records.
const APP: &str = "encodercraft";
const STARTUP_WAIT: Duration = Duration::from_secs(10);
const STARTUP_RETRY: Duration = Duration::from_millis(50);

/// Exclusive ownership of encoderCraft's queue journal, acquired before the journal is loaded.
#[derive(Debug)]
pub struct InstanceLease {
    dir: RuntimeDir,
    _lock: File,
}

/// The result of competing to become the desktop's only instance.
#[derive(Debug)]
pub enum Election {
    Primary(InstanceLease),
    HandedOff,
    Busy,
}

/// Elects one desktop instance before it loads shared persistent state.
///
/// A process that loses the lock waits for the winner to publish its craft-ipc server, then hands
/// off to it. It never opens the queue journal while another process owns the singleton lock.
pub fn elect(paths: &[PathBuf]) -> Result<Election, LinkError> {
    let dir = RuntimeDir::resolve()?;
    if hand_off_in(&dir, paths, std::process::id()) {
        return Ok(Election::HandedOff);
    }
    elect_in(dir, paths, std::process::id())
}

fn elect_in(dir: RuntimeDir, paths: &[PathBuf], own: u32) -> Result<Election, LinkError> {
    let deadline = Instant::now() + STARTUP_WAIT;
    loop {
        match try_claim(&dir)? {
            Some(lease) => return Ok(Election::Primary(lease)),
            None => {
                if hand_off_in(&dir, paths, own) {
                    return Ok(Election::HandedOff);
                }
                if Instant::now() >= deadline {
                    return Ok(Election::Busy);
                }
                std::thread::sleep(STARTUP_RETRY);
            }
        }
    }
}

fn try_claim(dir: &RuntimeDir) -> Result<Option<InstanceLease>, LinkError> {
    let path = dir.path().join(format!("{APP}.singleton.lock"));
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options.open(&path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    match lock.try_lock() {
        Ok(()) => Ok(Some(InstanceLease { dir: dir.clone(), _lock: lock })),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(error)) => Err(LinkError::from(error)),
    }
}

/// What a later launch asked of the running encoderCraft: its window forward, and the files it named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Request {
    pub(crate) paths: Vec<PathBuf>,
}

/// [`hand_off`] with the records of `dir`, from the process `own`, which never hands off to itself.
fn hand_off_in(dir: &RuntimeDir, paths: &[PathBuf], own: u32) -> bool {
    // A path that isn't Unicode can't travel as JSON text: this launch then opens everything itself.
    let Some(open) =
        paths.iter().map(|path| std::path::absolute(path).ok().and_then(|path| path.to_str().map(str::to_owned))).collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    let params = if open.is_empty() { json!({ "from_pid": own }) } else { json!({ "from_pid": own, "open": { "paths": open } }) };
    let Ok(records) = Discovery::scan(dir) else {
        return false;
    };
    records
        .iter()
        .filter(|record| record.app == APP && record.pid != own)
        .any(|record| Client::connect(record).and_then(|mut client| client.call("app.activate", params.clone())).is_ok())
}

/// The running encoderCraft's end: the requests of later launches, waiting for the UI's next pass.
pub(crate) struct Instance {
    server: Option<Server>,
    requests: Receiver<Request>,
    _lease: InstanceLease,
}

impl Instance {
    /// Starts answering later launches; `None` when the system has no place for it (the log says why).
    fn serve(lease: InstanceLease, ctx: &egui::Context) -> Option<Self> {
        Self::serve_in(lease, ctx).map_err(|error| log::warn!("later launches open their own window: {error}")).ok()
    }

    /// [`Self::serve`] with the records in `dir`.
    fn serve_in(lease: InstanceLease, ctx: &egui::Context) -> Result<Self, LinkError> {
        let (sender, requests) = channel();
        let config = ServerConfig {
            app: APP.to_owned(),
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            instance: None,
            runtime: Some(lease.dir.clone()),
            tcp_port: None,
            sink: Arc::new(OnlyActivate),
            activate: Arc::new(Inbox { sender: Mutex::new(sender), ctx: ctx.clone() }),
            frames: Arc::new(NoFrames),
        };
        Server::start(config).map(|server| Self { server: Some(server), requests, _lease: lease })
    }

    /// The requests that came since the last pass.
    fn take(&self) -> Vec<Request> {
        self.requests.try_iter().collect()
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            let _ = server.shutdown();
        }
    }
}

impl crate::EncoderCraftApp {
    /// From the desktop app's start: answers later launches from now on. Tests and embedders never call it.
    pub fn serve_later_launches(&mut self, ctx: &egui::Context, lease: InstanceLease) {
        self.instance = Instance::serve(lease, ctx);
    }

    /// Adds files and folders to the queue as Add Media does: the files a launch named, or a later launch handed over.
    pub fn open_paths(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            self.add_file_job(path);
        }
    }

    /// The requests later launches made since the last pass: the window asks to come forward, once for all of them, and
    /// their files join the queue.
    pub(crate) fn answer_later_launches(&mut self, ctx: &egui::Context) {
        let requests = match &self.instance {
            Some(instance) => instance.take(),
            None => return,
        };
        if requests.is_empty() {
            return;
        }
        ask_to_come_forward(ctx);
        for request in requests {
            self.open_paths(request.paths);
        }
    }
}

/// Asks for the window to be restored if minimized and to take the focus. The system may refuse the focus (see the
/// module docs), so nothing after this counts on it.
fn ask_to_come_forward(ctx: &egui::Context) {
    for command in COME_FORWARD {
        ctx.send_viewport_cmd(command);
    }
}

/// What [`ask_to_come_forward`] sends, in order.
const COME_FORWARD: [egui::ViewportCommand; 2] = [egui::ViewportCommand::Minimized(false), egui::ViewportCommand::Focus];

/// `app.activate` from a later launch: its request goes to the UI, which is woken for it. The window comes forward on
/// that pass, so the system decides whether it takes the focus ("requested").
struct Inbox {
    sender: Mutex<Sender<Request>>,
    ctx: egui::Context,
}

impl Activate for Inbox {
    fn activate(&self, _token: Option<String>, _from_pid: Option<u32>, open: Option<Value>) -> Activation {
        let paths: Option<Vec<PathBuf>> = match open.as_ref().map(|open| open.get("paths")) {
            None => Some(Vec::new()),
            Some(Some(Value::Array(paths))) => paths.iter().map(|path| path.as_str().map(PathBuf::from)).collect(),
            Some(_) => None,
        };
        // Only absolute paths: the launch made them so, and a relative one would be read against this process's folder.
        let Some(paths) = paths.filter(|paths| paths.iter().all(|path| path.is_absolute())) else {
            return Activation::No;
        };
        let sent = self.sender.lock().is_ok_and(|sender| sender.send(Request { paths }).is_ok());
        if !sent {
            return Activation::No;
        }
        self.ctx.request_repaint();
        Activation::Requested
    }
}

/// encoderCraft answers no other method of the protocol: its automation goes through the engine's commands.
struct OnlyActivate;

impl ControlSink for OnlyActivate {
    fn submit(&self, method: String, _params: Value) -> Option<Receiver<Value>> {
        let (sender, receiver) = channel();
        let _ = sender.send(json!({ "ok": false, "error": format!("encoderCraft does not answer {method}") }));
        Some(receiver)
    }
}

/// encoderCraft serves no frames to other apps.
struct NoFrames;

impl Frames for NoFrames {
    fn open(&self, _params: &serde_json::Map<String, Value>) -> Result<FrameOpen, LinkError> {
        Err(LinkError::NotReady("encoderCraft serves no frames".to_owned()))
    }

    fn render(&self, _ticket: &str, _header: &Value) -> Result<(Value, Vec<u8>), LinkError> {
        Err(LinkError::NotReady("encoderCraft serves no frames".to_owned()))
    }

    fn close_ticket(&self, _ticket: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands a pass of `app.answer_later_launches` sent to the main window.
    fn commands_of_a_pass(ctx: &egui::Context, app: &mut crate::EncoderCraftApp) -> Vec<egui::ViewportCommand> {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.answer_later_launches(ui.ctx()));
        output.textures_delta.clear();
        output.viewport_output.get(&egui::ViewportId::ROOT).map(|viewport| viewport.commands.clone()).unwrap_or_default()
    }

    /// The requests of `instance`, waiting a moment for them: the server takes `app.activate` on its own threads.
    fn requests(instance: &Instance) -> Vec<Request> {
        for _ in 0..100 {
            let taken = instance.take();
            if !taken.is_empty() {
                return taken;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Vec::new()
    }

    /// A later launch finds the running encoderCraft in the runtime folder and hands it its files (made absolute), or
    /// only asks it to come forward. Without a running encoderCraft the launch starts by itself. One server for the
    /// whole test: its pipe is named after this process.
    #[test]
    fn a_later_launch_hands_its_files_to_the_running_encodercraft() {
        #[cfg(unix)]
        let folder = PathBuf::from("/tmp").join(format!("ec-instance-{}", std::process::id()));
        #[cfg(not(unix))]
        let folder = std::env::temp_dir().join(format!("ec-instance-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        // craft-ipc makes the runtime folder itself, not its parent.
        std::fs::create_dir_all(&folder).unwrap();
        let dir = RuntimeDir::at(folder.join("run")).unwrap();
        let later = std::process::id().wrapping_add(1);
        let clip = folder.join("clip.mov");

        assert!(!hand_off_in(&dir, std::slice::from_ref(&clip), later), "nobody is running yet");

        let Election::Primary(lease) = elect_in(dir.clone(), &[], std::process::id().wrapping_add(2)).unwrap() else {
            panic!("test should own the first instance");
        };
        let ctx = egui::Context::default();
        let instance = Instance::serve_in(lease, &ctx).unwrap();
        let folder_of_clips = folder.join("Clips");
        assert!(hand_off_in(&dir, &[clip.clone(), folder_of_clips.clone()], later));
        assert_eq!(requests(&instance), [Request { paths: vec![clip.clone(), folder_of_clips] }]);

        // A relative path is made absolute against the launch's folder.
        assert!(hand_off_in(&dir, &[PathBuf::from("relative.mp4")], later));
        assert_eq!(requests(&instance), [Request { paths: vec![std::env::current_dir().unwrap().join("relative.mp4")] }]);

        assert!(hand_off_in(&dir, &[], later), "without files: only forward");
        assert_eq!(requests(&instance), [Request { paths: Vec::new() }]);

        assert!(!hand_off_in(&dir, std::slice::from_ref(&clip), std::process::id()), "a launch never hands off to itself");
        assert!(instance.take().is_empty());

        // The window only asks to come forward (restored, then focused, through egui), once for all the launches since
        // the last pass. It makes no platform call that would force the foreground. `app.activate` has put a request
        // in the inbox by the time a launch gets its answer.
        let mut app = crate::EncoderCraftApp::new(
            Arc::new(encodercraft_engine::QueueManager::new_in_memory()),
            Arc::new(Mutex::new(encodercraft_presets::PresetRegistry::default())),
        );
        // egui's own first pass sets the theme; the passes that count come after it.
        let _ = commands_of_a_pass(&ctx, &mut app);
        assert!(commands_of_a_pass(&ctx, &mut app).is_empty(), "nothing to answer without an instance");
        app.instance = Some(instance);
        assert!(hand_off_in(&dir, &[], later));
        assert!(hand_off_in(&dir, &[], later));
        assert_eq!(commands_of_a_pass(&ctx, &mut app), COME_FORWARD);
        assert!(commands_of_a_pass(&ctx, &mut app).is_empty(), "nothing more until another launch");

        drop(app);
        assert!(!hand_off_in(&dir, std::slice::from_ref(&clip), later), "gone: the next launch starts by itself");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_second_launch_cannot_claim_the_queue_before_handoff_is_ready() {
        let folder = std::env::temp_dir().join(format!("encodercraft-election-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let dir = RuntimeDir::at(folder.join("run")).unwrap();

        let first = try_claim(&dir).unwrap();
        assert!(first.is_some());
        assert!(try_claim(&dir).unwrap().is_none());

        drop(first);
        assert!(try_claim(&dir).unwrap().is_some());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_request_with_a_relative_or_malformed_path_is_refused() {
        let (sender, requests) = channel();
        let inbox = Inbox { sender: Mutex::new(sender), ctx: egui::Context::default() };
        assert_eq!(inbox.activate(None, None, Some(json!({ "paths": ["relative.mov"] }))), Activation::No);
        assert_eq!(inbox.activate(None, None, Some(json!({ "paths": "not a list" }))), Activation::No);
        assert_eq!(inbox.activate(None, None, Some(json!({ "paths": [42] }))), Activation::No);
        assert!(requests.try_recv().is_err(), "nothing reaches the UI");
    }
}
