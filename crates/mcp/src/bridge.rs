//! `encodercraft-cli mcp --bridge` (#399): MCP tools that drive the encoderCraft window open on this computer through
//! its control channel (`encodercraft --control <PORT>`), instead of a headless engine of their own.
//!
//! The channel is craft-libs' craft-control-protocol: one JSON request a line with the session token
//! ([`TOKEN_VAR`], the same variable the application reads), one reply a line. The address must be a loopback one;
//! one connection is kept, and made again when it breaks.
//!
//! The tools are the engine-command pair of the headless server (`encodercraft_list_commands`,
//! `encodercraft_execute_command`), run on the window's queue, and three about the window: its status, its queue and
//! selection, and a screenshot. File paths in command parameters are checked against the automation roots here,
//! before the command goes to the window, as the headless server checks them.

use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use craft_mcp_server::{Info, Server, Tools, text_result};
use encodercraft_engine::cmd::CommandRegistry;
use serde_json::{Value, json};

use crate::roots::AutomationRoots;

/// The environment variable that holds the application's session token (as the application reads it).
pub const TOKEN_VAR: &str = "ENCODERCRAFT_CONTROL_TOKEN";

/// The longest reply line read (64 MiB: a screenshot of a large window, base64).
const MAX_REPLY: usize = 64 << 20;

/// How long a reply may take (the application answers or gives up within a minute).
const REPLY_WAIT: Duration = Duration::from_secs(90);

/// The longest request line read from the MCP client (4 MiB, as the headless server's).
const MAX_LINE: usize = 4 << 20;

/// What every client is told at `initialize`.
const INSTRUCTIONS: &str = "These tools drive the encoderCraft window that is open on this computer: jobs and settings changed here appear in that window. Every change is an engine command: call encodercraft_list_commands for the command ids and their descriptions, then encodercraft_execute_command with a command id and params (for example queue.add, queue.start, queue.list). encodercraft_window_status and encodercraft_window_inspect describe the window and its queue, and encodercraft_screenshot shows it. File paths must lie inside the automation roots this server was started with.";

/// A connection to the running application's control channel.
pub struct Bridge {
    address: SocketAddr,
    token: String,
    connection: Option<(BufReader<TcpStream>, TcpStream)>,
    next_id: u64,
}

impl Bridge {
    /// A bridge to `address` (`127.0.0.1:<PORT>`, `localhost:<PORT>` or `[::1]:<PORT>`) with `token`.
    ///
    /// # Errors
    /// An address that is not a loopback one, or a token that is not 64 hexadecimal characters.
    pub fn new(address: &str, token: Option<&str>) -> Result<Self, String> {
        let address = loopback_address(address)?;
        let token = token
            .filter(|token| craft_control_protocol::valid_token(token))
            .ok_or_else(|| format!("{TOKEN_VAR} must hold the 64-hexadecimal-character token encoderCraft was started with"))?
            .to_owned();
        Ok(Self { address, token, connection: None, next_id: 0 })
    }

    /// Sends `method` with `params` and returns the reply's result.
    ///
    /// # Errors
    /// The application's error, or why it could not be reached.
    pub fn call(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        // A connection the application closed (an idle one, or after a refused line) is made again once.
        match self.exchange(method, params) {
            Ok(reply) => craft_control_protocol::reply_result(&reply),
            Err(_) => {
                self.connection = None;
                let reply = self.exchange(method, params)?;
                craft_control_protocol::reply_result(&reply)
            }
        }
    }

    /// One request and its reply line.
    fn exchange(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        let address = self.address;
        let unreachable =
            |error: std::io::Error| format!("encoderCraft is not reachable at {address} ({error}); start it with --control and the same {TOKEN_VAR}");
        if self.connection.is_none() {
            let stream = TcpStream::connect_timeout(&address, Duration::from_secs(5)).map_err(unreachable)?;
            stream.set_read_timeout(Some(REPLY_WAIT)).map_err(unreachable)?;
            stream.set_write_timeout(Some(REPLY_WAIT)).map_err(unreachable)?;
            let reader = BufReader::new(stream.try_clone().map_err(unreachable)?);
            self.connection = Some((reader, stream));
        }
        self.next_id = self.next_id.wrapping_add(1);
        let line = craft_control_protocol::request_line(self.next_id, Some(&self.token), method, params);
        let Some((reader, writer)) = self.connection.as_mut() else {
            return Err("no connection".to_owned());
        };
        writer.write_all(line.as_bytes()).and_then(|()| writer.flush()).map_err(|error| error.to_string())?;
        let mut reply = Vec::new();
        match craft_control_protocol::read_bounded_line(reader, &mut reply, MAX_REPLY) {
            Ok(true) => {}
            Ok(false) => return Err("encoderCraft closed the connection".to_owned()),
            Err(failure) => return Err(format!("{failure:?}")),
        }
        serde_json::from_slice(&reply).map_err(|error| format!("a reply that is not JSON: {error}"))
    }
}

/// `address` as a loopback socket address; `localhost` is 127.0.0.1.
fn loopback_address(address: &str) -> Result<SocketAddr, String> {
    let refused = || format!("the bridge address must be a loopback one (127.0.0.1:<PORT>), not `{address}`");
    let parsed = match address.strip_prefix("localhost:") {
        Some(port) => port.parse::<u16>().map(|port| SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)).map_err(|_| refused())?,
        None => address.parse::<SocketAddr>().map_err(|_| refused())?,
    };
    if parsed.ip().is_loopback() && parsed.port() != 0 { Ok(parsed) } else { Err(refused()) }
}

/// MCP server whose tools drive the running application.
pub struct McpBridgeServer {
    server: Server<BridgeTools>,
}

impl McpBridgeServer {
    /// A server forwarding its tools through `bridge`, with file paths kept inside `roots`.
    #[must_use]
    pub fn new(bridge: Bridge, roots: AutomationRoots) -> Self {
        let info = Info { name: "encodercraft-mcp", title: "encoderCraft", version: env!("CARGO_PKG_VERSION"), max_line: MAX_LINE };
        // The command list is this program's own: the same engine as the application of the same version.
        let commands = CommandRegistry::with_preset_registry(Arc::new(std::sync::Mutex::new(encodercraft_presets::PresetRegistry::new(None))));
        Self { server: Server::new(info, BridgeTools { bridge, roots, commands }) }
    }

    /// Handles one JSON-RPC line; `None` for a notification.
    #[must_use]
    pub fn process_message(&mut self, line: &str) -> Option<String> {
        self.server.handle_line(line)
    }

    /// Serves JSON-RPC lines from `input` until EOF.
    ///
    /// # Errors
    /// Returns an I/O error if reading input or writing output fails.
    pub fn run_stdio(&mut self, mut input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        self.server.serve(&mut input, &mut output)
    }
}

/// The tools, through the bridge.
struct BridgeTools {
    bridge: Bridge,
    roots: AutomationRoots,
    commands: CommandRegistry,
}

impl Tools for BridgeTools {
    fn instructions(&self) -> String {
        INSTRUCTIONS.to_owned()
    }

    fn list(&mut self) -> Vec<Value> {
        let headless = crate::tools::list_tools();
        let mut tools: Vec<Value> = headless
            .as_array()
            .into_iter()
            .flatten()
            .filter(|tool| matches!(tool["name"].as_str(), Some("encodercraft_list_commands" | "encodercraft_execute_command")))
            .cloned()
            .collect();
        let no_params = json!({ "type": "object", "properties": {} });
        tools.push(json!({
            "name": "encodercraft_window_status",
            "description": "The encoderCraft window's state: the number of jobs, whether the queue runs or is paused, the status bar's message, the interface language and the workspace.",
            "inputSchema": no_params,
        }));
        tools.push(json!({
            "name": "encodercraft_window_inspect",
            "description": "Every job in the encoderCraft window's queue, the selected jobs and the focused panel.",
            "inputSchema": no_params,
        }));
        tools.push(json!({
            "name": "encodercraft_screenshot",
            "description": "The encoderCraft window as it is now, as a PNG picture.",
            "inputSchema": no_params,
        }));
        tools
    }

    fn call(&mut self, name: &str, args: &Value) -> Value {
        let result = match name {
            "encodercraft_list_commands" => {
                let commands: Vec<Value> = self
                    .commands
                    .list()
                    .into_iter()
                    .map(|(id, label, description)| json!({ "id": id, "label": label, "description": description }))
                    .collect();
                Ok(json!({ "commands": commands }))
            }
            "encodercraft_execute_command" => {
                let Some(command) = args.get("command_id").and_then(Value::as_str) else {
                    return text_result("missing required argument 'command_id'", true);
                };
                if matches!(command, "preset.create" | "preset.delete" | "preset.import") {
                    return text_result(
                        format!("command '{command}' modifies host presets outside automation roots and is not permitted over MCP bridge"),
                        true,
                    );
                }
                let mut params = args.get("params").cloned().unwrap_or_else(|| json!({}));
                if let Err(error) = self.roots.sanitize_command_params(command, &mut params) {
                    return text_result(error.to_string(), true);
                }
                self.bridge.call("command", &json!({ "command": command, "params": params }))
            }
            "encodercraft_window_status" => self.bridge.call("status", &json!({})),
            "encodercraft_window_inspect" => self.bridge.call("inspect", &json!({})),
            "encodercraft_screenshot" => {
                return match self.bridge.call("screenshot", &json!({})) {
                    Ok(picture) => screenshot_result(&picture),
                    Err(message) => text_result(message, true),
                };
            }
            _ => return text_result(format!("unknown tool: {name}"), true),
        };
        match result {
            Ok(value) => text_result(serde_json::to_string_pretty(&value).unwrap_or_default(), false),
            Err(message) => text_result(message, true),
        }
    }
}

/// The MCP image of the application's screenshot reply (`{png: base64, width, height}`), passed on as it came.
fn screenshot_result(picture: &Value) -> Value {
    let Some(png) = picture
        .get("png")
        .and_then(Value::as_str)
        .filter(|data| !data.is_empty() && data.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'='))
    else {
        return text_result("encoderCraft sent no picture", true);
    };
    let size = |key: &str| picture.get(key).and_then(Value::as_u64).unwrap_or(0);
    json!({ "content": [
        { "type": "image", "data": png, "mimeType": "image/png" },
        { "type": "text", "text": format!("The encoderCraft window, {} × {} pixels.", size("width"), size("height")) },
    ]})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn roots(dir: &std::path::Path) -> AutomationRoots {
        AutomationRoots::new(dir, dir).unwrap()
    }

    #[test]
    fn only_loopback_addresses_and_valid_tokens() {
        assert!(Bridge::new("127.0.0.1:9886", Some(TOKEN)).is_ok());
        assert!(Bridge::new("localhost:9886", Some(TOKEN)).is_ok());
        assert!(Bridge::new("[::1]:9886", Some(TOKEN)).is_ok());
        for address in ["192.168.1.2:9886", "0.0.0.0:9886", "example.com:9886", "127.0.0.1:0", "127.0.0.1"] {
            assert!(Bridge::new(address, Some(TOKEN)).is_err(), "{address}");
        }
        assert!(Bridge::new("127.0.0.1:9886", None).is_err());
        assert!(Bridge::new("127.0.0.1:9886", Some("short")).is_err());
    }

    #[test]
    fn a_screenshot_reply_becomes_an_image() {
        let result = screenshot_result(&json!({ "png": "AQID", "width": 4, "height": 5 }));
        assert_eq!(result["content"][0]["type"], "image");
        assert_eq!(result["content"][0]["data"], "AQID");
        assert_eq!(result["content"][0]["mimeType"], "image/png");
        assert!(result["content"][1]["text"].as_str().unwrap().contains("4 × 5"));
        assert_eq!(screenshot_result(&json!({ "png": "<script>" }))["isError"], true);
    }

    /// A command whose path lies outside the roots is refused before anything reaches the window.
    #[test]
    fn a_path_outside_the_roots_never_reaches_the_window() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let mut tools =
            BridgeTools { bridge: Bridge::new(&address, Some(TOKEN)).unwrap(), roots: roots(dir.path()), commands: CommandRegistry::new() };
        let params = json!({ "path": outside.path().join("out.json").to_string_lossy() });
        let result = tools.call("encodercraft_execute_command", &json!({ "command_id": "preset.export", "params": params }));
        assert_eq!(result["isError"], true, "{result}");
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err(), "the bridge connected to the window");
    }

    /// A relative path inside the roots is rewritten to its canonical absolute path before going over the bridge.
    #[test]
    fn a_relative_path_is_canonicalized_before_reaching_the_window() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let window = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            let mut writer = stream;
            writeln!(writer, "{}", json!({ "id": request["id"], "ok": true, "result": { "exportedCount": 0 } })).unwrap();
            let mut rest = Vec::new();
            let _ = reader.read_to_end(&mut rest);
            request
        });
        let dir = tempfile::tempdir().unwrap();
        let expected = std::fs::canonicalize(dir.path()).unwrap().join("out.json");
        let mut tools =
            BridgeTools { bridge: Bridge::new(&address, Some(TOKEN)).unwrap(), roots: roots(dir.path()), commands: CommandRegistry::new() };
        let result = tools.call("encodercraft_execute_command", &json!({ "command_id": "preset.export", "params": { "path": "out.json" } }));
        assert!(result.get("isError").is_none(), "{result}");
        drop(tools);
        let request = window.join().unwrap();
        assert_eq!(request["params"]["params"]["path"], expected.to_string_lossy().as_ref());
    }

    #[test]
    fn bridge_refuses_host_preset_mutations() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let dir = tempfile::tempdir().unwrap();
        let mut tools =
            BridgeTools { bridge: Bridge::new(&address, Some(TOKEN)).unwrap(), roots: roots(dir.path()), commands: CommandRegistry::new() };
        for cmd in ["preset.create", "preset.delete", "preset.import"] {
            let result = tools.call("encodercraft_execute_command", &json!({ "command_id": cmd, "params": {} }));
            assert_eq!(result["isError"], true, "{cmd}: {result}");
        }
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err(), "the bridge connected to the window");
    }

    /// A command inside the roots goes to the window as a `command` request with the session token.
    #[test]
    fn a_command_goes_to_the_window_with_the_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let window = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            let mut writer = stream;
            writeln!(writer, "{}", json!({ "id": request["id"], "ok": true, "result": { "jobs": [] } })).unwrap();
            let mut rest = Vec::new();
            let _ = reader.read_to_end(&mut rest);
            request
        });
        let dir = tempfile::tempdir().unwrap();
        let mut tools =
            BridgeTools { bridge: Bridge::new(&address, Some(TOKEN)).unwrap(), roots: roots(dir.path()), commands: CommandRegistry::new() };
        let result = tools.call("encodercraft_execute_command", &json!({ "command_id": "queue.list" }));
        assert!(result.get("isError").is_none(), "{result}");
        drop(tools);
        let request = window.join().unwrap();
        assert_eq!(request["method"], "command");
        assert_eq!(request["params"]["command"], "queue.list");
        assert_eq!(request["token"], TOKEN);
    }
}
