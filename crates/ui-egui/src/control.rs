//! The running window's control channel (#399): `encodercraft --control <PORT>` lets MCP clients
//! (`encodercraft-cli mcp --bridge`), tests and scripts drive the open window, as FilmCraft's `--control` does.
//!
//! The server listens on 127.0.0.1 only, and only when `ENCODERCRAFT_CONTROL_TOKEN` holds a 64-hex-character session
//! token: every request must carry it (compared in constant time), and the first request without it closes the
//! connection. Requests are JSON objects, one per line (craft-libs' craft-control-protocol: bounded lines, a line
//! that is not a request gets one error and the connection closes). Each is queued to the UI thread, which runs it
//! on the next pass, against the queue the window shows, and the reply goes back on the same connection. At most
//! [`MAX_CONNECTIONS`] are served at once, and an idle one is closed after [`CONNECTION_TIMEOUT`].
//!
//! Methods (`params` an object):
//! - `ping`: `{app, version}`.
//! - `status`: the number of jobs, whether the queue runs or is paused, the status bar's message, the interface
//!   language and the workspace.
//! - `command` `{command, params}`: an engine command, as `encodercraft-cli command execute` and the headless MCP
//!   server run it, but on the window's queue through the registry its menus use, so the window shows the change.
//!   Settings the command changes (preferences, workspaces, shortcuts, watch folders, favorite folders) are read back
//!   into the window, so its next save keeps them.
//! - `inspect`: every job in the window's queue (as `queue.list` gives them), the selected jobs and the focused panel.
//! - `screenshot`: the main window as a PNG (`{png: base64, width, height}`).
//!
//! A reply is `{"ok": true, "result": …}` or `{"ok": false, "error": "…"}`.

use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The environment variable that holds the session token (64 hexadecimal characters). An environment variable shares
/// it with the owner's bridge process without putting it on a command line or in a file.
pub const TOKEN_VAR: &str = "ENCODERCRAFT_CONTROL_TOKEN";

/// The longest request line (4 MiB, as the headless MCP server's): a longer one is refused and the connection closed.
pub(crate) const MAX_LINE: usize = 4 << 20;

/// Connections served at once; a further one gets an error line and is closed.
pub(crate) const MAX_CONNECTIONS: usize = 16;

/// A peer that stops sending or reading gives back its connection after this long.
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(120);

/// How long a request waits for the window to answer it.
const REPLY_WAIT: Duration = Duration::from_secs(60);

/// How long a screenshot waits for the window's picture.
const SCREENSHOT_WAIT: Duration = Duration::from_secs(10);

/// Commands whose settings the window keeps a copy of: after one runs on the channel, the window reads them back.
const SETTINGS_COMMANDS: [&str; 5] = ["preferences.", "workspace.", "keyboard_shortcuts.", "watch.", "media."];

/// A request for the window, with the way back to the connection that sent it.
pub(crate) struct ControlRequest {
    pub(crate) method: String,
    pub(crate) params: Value,
    reply: Sender<Value>,
}

impl ControlRequest {
    /// Sends the reply back (the connection may have gone meanwhile).
    pub(crate) fn answer(self, reply: Value) {
        let _ = self.reply.send(reply);
    }
}

/// A successful reply.
pub(crate) fn ok(result: Value) -> Value {
    json!({ "ok": true, "result": result })
}

/// A refused or failed request.
pub(crate) fn error(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}

/// The running server: its address, and the requests waiting for the window.
pub struct ControlServer {
    requests: Receiver<ControlRequest>,
    address: SocketAddr,
}

impl ControlServer {
    /// Listens on 127.0.0.1:`port` (0: a free port) with `token`; `wake` asks the window for a pass when a request
    /// comes in.
    ///
    /// # Errors
    /// Without a valid token, or when the port cannot be had (in use).
    pub fn start(port: u16, token: Option<&str>, wake: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let Some(token) = token.filter(|token| craft_control_protocol::valid_token(token)) else {
            return Err(format!("{TOKEN_VAR} must hold 64 hexadecimal characters (a random session token)"));
        };
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AddrInUse {
                format!("127.0.0.1:{port} is in use by another program; choose a free port")
            } else {
                format!("127.0.0.1:{port}: {error}")
            }
        })?;
        let address = listener.local_addr().map_err(|error| error.to_string())?;
        let (sender, requests) = channel();
        let token = token.to_owned();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        std::thread::Builder::new()
            .name("control-accept".to_owned())
            .spawn(move || accept(&listener, &sender, &token, &wake))
            .map_err(|error| error.to_string())?;
        Ok(Self { requests, address })
    }

    /// Where it listens.
    #[must_use]
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The next request waiting for the window, if any.
    pub(crate) fn next(&self) -> Option<ControlRequest> {
        self.requests.try_recv().ok()
    }
}

/// Takes connections until the listener fails, each on a thread of its own, at most [`MAX_CONNECTIONS`] at once.
fn accept(listener: &TcpListener, sender: &Sender<ControlRequest>, token: &str, wake: &Arc<dyn Fn() + Send + Sync>) {
    let open = Arc::new(AtomicUsize::new(0));
    for mut stream in listener.incoming().flatten() {
        if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            open.fetch_sub(1, Ordering::SeqCst);
            let _ = writeln!(stream, "{}", error("too many control connections"));
            continue;
        }
        let slot = Slot(Arc::clone(&open));
        let sender = sender.clone();
        let token = token.to_owned();
        let wake = Arc::clone(wake);
        let spawned = std::thread::Builder::new().name("control-connection".to_owned()).spawn(move || {
            let _slot = slot;
            if let Err(failure) = serve(stream, &sender, &token, &wake) {
                log::warn!("control connection: {failure}");
            }
        });
        if let Err(failure) = spawned {
            log::warn!("control connection not served: {failure}");
        }
    }
}

/// One counted connection: the count goes down when it is dropped (served, failed, or never started).
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Serves one connection's requests until it closes, sends something that is not a request, or idles too long.
fn serve(stream: TcpStream, sender: &Sender<ControlRequest>, token: &str, wake: &Arc<dyn Fn() + Send + Sync>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(CONNECTION_TIMEOUT))?;
    stream.set_write_timeout(Some(CONNECTION_TIMEOUT))?;
    let read = stream.try_clone()?;
    craft_control_protocol::serve_lines(read, stream, token, MAX_LINE, |method, params| {
        let (reply, answer) = channel();
        sender.send(ControlRequest { method, params, reply }).ok()?;
        wake();
        Some(answer.recv_timeout(REPLY_WAIT).unwrap_or_else(|_| error("encoderCraft did not answer in time")))
    });
    Ok(())
}

/// The window's picture as it arrives from the screenshot callback: PNG bytes and the size, or why there is none.
type Picture = Arc<Mutex<Option<Result<(Vec<u8>, [usize; 2]), String>>>>;

/// A screenshot asked for: the request, and where the window's picture arrives.
pub(crate) struct PendingShot {
    pub(crate) request: ControlRequest,
    pub(crate) picture: Picture,
    pub(crate) asked: Instant,
}

impl PendingShot {
    /// Answers the request once the picture is there (or the wait is over); gives it back while it is still due.
    pub(crate) fn settle(self) -> Option<Self> {
        let arrived = self.picture.lock().unwrap_or_else(PoisonError::into_inner).take();
        match arrived {
            Some(Ok((png, [width, height]))) => {
                self.request.answer(ok(json!({ "png": craft_mcp_server::base64(&png), "width": width, "height": height })));
                None
            }
            Some(Err(failure)) => {
                self.request.answer(error(failure));
                None
            }
            None if self.asked.elapsed() > SCREENSHOT_WAIT => {
                self.request.answer(error("the window's picture did not come in time"));
                None
            }
            None => Some(self),
        }
    }
}

/// `image` (the window's picture) as PNG bytes, through encoderCraft's own PNG writer.
pub(crate) fn png_of(image: &egui::ColorImage) -> Result<Vec<u8>, String> {
    let [width, height] = image.size;
    let too_large = || format!("a {width} × {height} picture is too large");
    let dimensions =
        encodercraft_geom::Dimensions::new(u32::try_from(width).map_err(|_| too_large())?, u32::try_from(height).map_err(|_| too_large())?)
            .map_err(|error| error.to_string())?;
    // The window is opaque, so its premultiplied pixels are the straight ones the writer takes.
    let frame = encodercraft_core::VideoFrame::from_raw_bytes(
        dimensions,
        encodercraft_color::PixelFormat::Rgba8,
        encodercraft_color::ColorSpaceTag::SRGB,
        0,
        1,
        encodercraft_core::Rational64 { num: 1, den: 1 },
        image.pixels.iter().flat_map(|pixel| pixel.to_array()).collect(),
    )
    .map_err(|error| error.to_string())?;
    encodercraft_image_codecs::encode_png(&frame).map_err(|error| error.to_string())
}

impl crate::app::EncoderCraftApp {
    /// Starts the control channel on 127.0.0.1:`port` with the token in [`TOKEN_VAR`] (`encodercraft --control
    /// <PORT>`) and returns where it listens.
    ///
    /// # Errors
    /// Without a valid token, or when the port cannot be had; the status bar says so as well.
    pub fn start_control(&mut self, ctx: &egui::Context, port: u16) -> Result<SocketAddr, String> {
        let token = std::env::var(TOKEN_VAR).ok();
        let wake = ctx.clone();
        let server = ControlServer::start(port, token.as_deref(), move || wake.request_repaint()).inspect_err(|failure| {
            log::error!("no control channel: {failure}");
            self.set_status_message(crate::i18n::fill("No control channel: {error}", &[("error", failure)]));
        })?;
        let address = server.address();
        log::info!("control channel on {address}");
        self.control = Some(server);
        Ok(address)
    }

    /// Every pass: runs the requests that came in, and answers the screenshots whose picture is in.
    pub(crate) fn serve_control(&mut self, ctx: &egui::Context) {
        while let Some(request) = self.control.as_ref().and_then(ControlServer::next) {
            self.control_request(ctx, request);
        }
        if !self.control_shots.is_empty() {
            self.control_shots = std::mem::take(&mut self.control_shots).into_iter().filter_map(PendingShot::settle).collect();
            // The picture comes with a later pass.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    /// One request, run on the window's queue.
    fn control_request(&mut self, ctx: &egui::Context, request: ControlRequest) {
        let reply = match request.method.as_str() {
            "ping" => ok(json!({ "app": "encoderCraft", "version": env!("CARGO_PKG_VERSION") })),
            "status" => ok(json!({
                "jobs": self.queue_mgr.list_jobs().len(),
                "queueRunning": self.queue_mgr.is_worker_running(),
                "queuePaused": self.queue_mgr.is_paused(),
                "status": self.status_message(),
                "language": crate::i18n::code(crate::i18n::current()),
                "workspace": self.workspaces.current().map(|workspace| workspace.name.clone()),
            })),
            "command" => {
                let Some(id) = request.params.get("command").and_then(Value::as_str) else {
                    request.answer(error("command: a string `command` is required"));
                    return;
                };
                let id = id.to_owned();
                let params = request.params.get("params").cloned().unwrap_or_else(|| json!({}));
                match self.run_engine_command(&id, params) {
                    Ok(value) => {
                        if SETTINGS_COMMANDS.iter().any(|family| id.starts_with(family)) {
                            self.reload_settings();
                        }
                        ok(value)
                    }
                    Err(failure) => error(failure.to_string()),
                }
            }
            "inspect" => {
                let mut selected: Vec<&String> = self.queue_state.selected_job_ids.iter().collect();
                selected.sort();
                ok(json!({
                    "jobs": self.queue_mgr.list_jobs(),
                    "selected": selected,
                    "focusedPanel": self.focused_panel,
                }))
            }
            "screenshot" => {
                let picture: Picture = Arc::new(Mutex::new(None));
                let slot = Arc::clone(&picture);
                let wake = ctx.clone();
                let callback = egui::ScreenshotCallback::new(move |image: Arc<egui::ColorImage>| {
                    let png = png_of(&image).map(|png| (png, image.size));
                    *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(png);
                    wake.request_repaint();
                });
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
                self.control_shots.push(PendingShot { request, picture, asked: Instant::now() });
                return;
            }
            other => error(format!("unknown method `{other}` (ping, status, command, inspect, screenshot)")),
        };
        request.answer(reply);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// A server on a free port whose window answers every request with `answer` (on a thread standing in for the UI).
    fn server(answer: fn(&str, &Value) -> Value) -> SocketAddr {
        let server = ControlServer::start(0, Some(TOKEN), || {}).unwrap();
        let address = server.address();
        std::thread::spawn(move || {
            while let Ok(request) = server.requests.recv() {
                let reply = answer(&request.method, &request.params);
                request.answer(reply);
            }
        });
        address
    }

    /// Sends each line and reads its reply before sending the next so early closes don't trigger a pipelined TCP RST race.
    fn exchange(address: SocketAddr, lines: &[String], count: usize) -> Vec<Value> {
        let stream = TcpStream::connect(address).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let mut replies = Vec::new();
        let mut line = String::new();
        for request in lines.iter().take(count) {
            let _ = writer.write_all(request.as_bytes());
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            replies.push(serde_json::from_str(line.trim()).unwrap());
            line.clear();
        }
        replies
    }

    fn request(id: u64, token: Option<&str>, method: &str, params: Value) -> String {
        craft_control_protocol::request_line(id, token, method, &params)
    }

    /// Serves `app`'s channel on this thread until the client thread is done, and returns its replies.
    fn drive(app: &mut crate::app::EncoderCraftApp, client: std::thread::JoinHandle<Vec<Value>>) -> Vec<Value> {
        let ctx = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(20);
        while !client.is_finished() && Instant::now() < deadline {
            app.serve_control(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        client.join().unwrap()
    }

    fn app() -> crate::app::EncoderCraftApp {
        let queue = Arc::new(encodercraft_engine::QueueManager::new_in_memory());
        let presets = Arc::new(Mutex::new(encodercraft_presets::PresetRegistry::new(None)));
        crate::app::EncoderCraftApp::new(queue, presets)
    }

    #[test]
    fn no_server_without_a_valid_token() {
        assert!(ControlServer::start(0, None, || {}).is_err());
        assert!(ControlServer::start(0, Some("short"), || {}).is_err());
        assert!(ControlServer::start(0, Some(&"g".repeat(64)), || {}).is_err());
    }

    #[test]
    fn a_request_with_the_token_reaches_the_window_and_one_without_closes_the_connection() {
        let address = server(|method, _| ok(json!({ "method": method })));
        let replies = exchange(
            address,
            &[request(1, Some(TOKEN), "ping", json!({})), request(2, None, "ping", json!({})), request(3, Some(TOKEN), "ping", json!({}))],
            3,
        );
        assert_eq!(replies.len(), 2, "{replies:?}");
        assert_eq!(replies[0]["ok"], true);
        assert_eq!(replies[0]["id"], 1);
        assert_eq!(replies[0]["result"]["method"], "ping");
        assert_eq!(replies[1]["ok"], false);
        // A wrong token is refused as a missing one is.
        let wrong = TOKEN.replace('0', "1");
        let replies = exchange(address, &[request(4, Some(&wrong), "ping", json!({}))], 1);
        assert_eq!(replies[0]["ok"], false);
    }

    #[test]
    fn junk_and_oversize_lines_are_refused() {
        let address = server(|_, _| error("nothing reaches the window"));
        let replies = exchange(address, &["GET / HTTP/1.1\r\n".to_owned()], 1);
        assert_eq!(replies[0]["ok"], false);
        let mut long = "x".repeat(MAX_LINE + 1);
        long.push('\n');
        let replies = exchange(address, &[long], 1);
        assert_eq!(replies[0]["ok"], false);
    }

    #[test]
    fn a_screenshot_answers_once_its_picture_is_in() {
        let (reply, answer) = channel();
        let picture: Picture = Arc::new(Mutex::new(None));
        let pending = PendingShot {
            request: ControlRequest { method: "screenshot".to_owned(), params: json!({}), reply },
            picture: Arc::clone(&picture),
            asked: Instant::now(),
        };
        let pending = pending.settle().expect("still waiting");
        *picture.lock().unwrap() = Some(Ok((vec![1, 2, 3], [4, 5])));
        assert!(pending.settle().is_none());
        let reply = answer.recv().unwrap();
        assert_eq!(reply["result"]["png"], "AQID");
        assert_eq!(reply["result"]["width"], 4);
    }

    /// The window's picture goes out as a PNG of its size.
    #[test]
    fn the_windows_picture_is_a_png() {
        let image = egui::ColorImage::new([3, 2], vec![egui::Color32::RED; 6]);
        let png = png_of(&image).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(png.get(16..24), Some([0, 0, 0, 3, 0, 0, 0, 2].as_slice()), "IHDR width and height");
    }

    /// A command on the channel runs on the window's queue, and `status` and `inspect` see the job it added.
    #[test]
    fn a_command_runs_on_the_windows_queue() {
        let mut app = app();
        app.control = Some(ControlServer::start(0, Some(TOKEN), || {}).unwrap());
        let address = app.control.as_ref().unwrap().address();
        let jobs = app.queue_mgr.list_jobs().len();
        let spec = encodercraft_core::CraftJobSpec {
            version: "1.0".into(),
            job_id: "control-job".into(),
            client_info: encodercraft_core::ClientInfo { app_name: "test".into(), app_version: "0".into(), pid: 1, user_notes: None },
            priority: encodercraft_core::JobPriority::default(),
            start_policy: encodercraft_core::StartPolicy::default(),
            source: encodercraft_core::SourceDescriptor::File { path: "in.mov".into(), start_tick: None, duration_ticks: None, timebase: None },
            targets: vec![encodercraft_core::OutputTarget { target_id: "t1".into(), output_path: "out.mov".into(), ..Default::default() }],
        };
        let client = std::thread::spawn(move || {
            exchange(
                address,
                &[
                    request(1, Some(TOKEN), "command", json!({ "command": "queue.add", "params": spec })),
                    request(2, Some(TOKEN), "status", json!({})),
                    request(3, Some(TOKEN), "inspect", json!({})),
                    request(4, Some(TOKEN), "command", json!({ "command": "no.such" })),
                    request(5, Some(TOKEN), "nothing", json!({})),
                ],
                5,
            )
        });
        let replies = drive(&mut app, client);
        assert_eq!(replies.len(), 5, "{replies:?}");
        assert_eq!(replies[0]["ok"], true, "{replies:?}");
        assert!(app.queue_mgr.list_jobs().len() > jobs, "the window's queue has the job");
        assert_eq!(replies[1]["result"]["jobs"], app.queue_mgr.list_jobs().len());
        assert!(replies[2]["result"]["jobs"].as_array().unwrap().iter().any(|job| job["spec"]["jobId"] == "control-job"), "{:?}", replies[2]);
        assert_eq!(replies[3]["ok"], false);
        assert!(replies[4]["error"].as_str().unwrap().contains("unknown method"));
    }

    /// A preferences change on the channel reaches the window's copy, so the window's next save keeps it.
    #[test]
    fn a_settings_command_is_read_back_into_the_window() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app().with_config_dir(dir.path().to_path_buf());
        app.control = Some(ControlServer::start(0, Some(TOKEN), || {}).unwrap());
        let address = app.control.as_ref().unwrap().address();
        let mut preferences = app.prefs_state.prefs.clone();
        preferences.max_parallel_jobs = preferences.max_parallel_jobs.saturating_add(1);
        let wanted = preferences.max_parallel_jobs;
        let client = std::thread::spawn(move || {
            exchange(
                address,
                &[request(1, Some(TOKEN), "command", json!({ "command": "preferences.update", "params": { "preferences": preferences } }))],
                1,
            )
        });
        let replies = drive(&mut app, client);
        assert_eq!(replies.first().map(|reply| reply["ok"].clone()), Some(json!(true)), "{replies:?}");
        assert_eq!(app.prefs_state.prefs.max_parallel_jobs, wanted);
    }
}
