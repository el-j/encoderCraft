//! One encoderCraft per user: a later launch (files opened with encoderCraft, dropped on its executable or named on
//! the command line) hands them to the encoderCraft already running and ends, instead of opening a second window that
//! would load and rewrite the same queue journal. A launch without files only brings the running window forward.
//!
//! Through craft-libs' local IPC between Craft apps (craft-ipc, Craft Link):
//!
//! - the running encoderCraft publishes an instance record in the user's runtime folder (a named pipe with an
//!   owner-only descriptor on Windows, a 0600 Unix socket elsewhere), with a fresh token;
//! - a later launch finds the record there, authenticates with the token and sends `app.activate` with the files'
//!   absolute paths (`{"open": {"paths": [...]}}`);
//! - the running encoderCraft takes the request on the UI's next pass: the window comes forward and the files join the
//!   queue as Add Media does.
//!
//! On Windows the system may flash the taskbar button instead of raising the window: the launch doesn't pass its
//! right to take the foreground, which needs a platform call encoderCraft doesn't make yet.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use craft_ipc::client::Client;
use craft_ipc::server::{Activate, Activation, ControlSink, FrameOpen, Frames, Server, ServerConfig};
use craft_ipc::{Discovery, LinkError, RuntimeDir};
use serde_json::{Value, json};

/// encoderCraft's name in the instance records.
const APP: &str = "encodercraft";

/// What a later launch asked of the running encoderCraft: its window forward, and the files it named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Request {
    pub(crate) paths: Vec<PathBuf>,
}

/// From `main`, before the queue is loaded: hands `paths` (or, with none, only the request to come forward) to an
/// encoderCraft already running. Whether one took them: this launch then ends.
#[must_use]
pub fn hand_off(paths: &[PathBuf]) -> bool {
    let Ok(dir) = RuntimeDir::resolve() else {
        return false;
    };
    hand_off_in(&dir, paths, std::process::id())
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
}

impl Instance {
    /// Starts answering later launches; `None` when the system has no place for it (the log says why).
    fn serve(ctx: &egui::Context) -> Option<Self> {
        let dir = RuntimeDir::resolve().map_err(|error| log::warn!("no instance folder, so later launches open their own window: {error}")).ok()?;
        Self::serve_in(dir, ctx)
    }

    /// [`Self::serve`] with the records in `dir`.
    fn serve_in(dir: RuntimeDir, ctx: &egui::Context) -> Option<Self> {
        let (sender, requests) = channel();
        let config = ServerConfig {
            app: APP.to_owned(),
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            instance: None,
            runtime: Some(dir),
            tcp_port: None,
            sink: Arc::new(OnlyActivate),
            activate: Arc::new(Inbox { sender: Mutex::new(sender), ctx: ctx.clone() }),
            frames: Arc::new(NoFrames),
        };
        match Server::start(config) {
            Ok(server) => Some(Self { server: Some(server), requests }),
            Err(error) => {
                log::warn!("later launches open their own window: {error}");
                None
            }
        }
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
    pub fn serve_later_launches(&mut self, ctx: &egui::Context) {
        self.instance = Instance::serve(ctx);
    }

    /// Adds files and folders to the queue as Add Media does: the files a launch named, or a later launch handed over.
    pub fn open_paths(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            self.add_file_job(path);
        }
    }

    /// The requests later launches made since the last pass: the window comes forward, and their files join the queue.
    pub(crate) fn answer_later_launches(&mut self, ctx: &egui::Context) {
        let requests = match &self.instance {
            Some(instance) => instance.take(),
            None => return,
        };
        for request in requests {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.open_paths(request.paths);
        }
    }
}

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
        let folder = std::env::temp_dir().join(format!("encodercraft-instance-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        // craft-ipc makes the runtime folder itself, not its parent.
        std::fs::create_dir_all(&folder).unwrap();
        let dir = RuntimeDir::at(folder.join("run")).unwrap();
        let later = std::process::id().wrapping_add(1);
        let clip = folder.join("clip.mov");

        assert!(!hand_off_in(&dir, std::slice::from_ref(&clip), later), "nobody is running yet");

        let ctx = egui::Context::default();
        let instance = Instance::serve_in(dir.clone(), &ctx).unwrap();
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

        drop(instance);
        assert!(!hand_off_in(&dir, std::slice::from_ref(&clip), later), "gone: the next launch starts by itself");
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
