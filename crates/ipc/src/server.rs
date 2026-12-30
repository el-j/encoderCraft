//! JSON-RPC IPC server listening over Unix domain sockets and TCP streams.

use std::io::{BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(unix)]
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use encodercraft_core::EncoderError;
use encodercraft_dispatch::{IpcRequest, IpcResponse};

/// Maximum number of concurrent client connections accepted by an [`IpcServer`].
pub const MAX_IPC_CONNECTIONS: usize = 32;

/// Read/write timeout applied to accepted IPC client sockets.
const CONNECTION_IO_TIMEOUT: Duration = Duration::from_secs(120);

/// RAII counter tracking active client connections; decrements when dropped.
struct ConnectionSlot(Arc<AtomicUsize>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn try_acquire_slot(open: &Arc<AtomicUsize>) -> Option<ConnectionSlot> {
    if open.fetch_add(1, Ordering::SeqCst) >= MAX_IPC_CONNECTIONS {
        open.fetch_sub(1, Ordering::SeqCst);
        None
    } else {
        Some(ConnectionSlot(Arc::clone(open)))
    }
}

fn validate_loopback_bind_addr(addr: &str) -> Result<Vec<SocketAddr>, EncoderError> {
    let addrs: Vec<SocketAddr> =
        addr.to_socket_addrs().map_err(|e| EncoderError::Io(format!("failed to resolve TCP address '{addr}': {e}")))?.collect();
    if addrs.is_empty() || addrs.iter().any(|sa| !sa.ip().is_loopback()) {
        return Err(EncoderError::Io(format!("refusing to bind IPC TCP server on non-loopback address '{addr}'")));
    }
    Ok(addrs)
}

/// Trait implemented by command dispatchers and engine hosts to process incoming requests.
pub trait IpcHandler: Send + Sync + 'static {
    fn handle(&self, req: &IpcRequest) -> IpcResponse;

    /// Streaming methods (such as `queue.subscribe`) push notifications until `emit` returns `false`
    /// (the client went away). Returns `true` when the request was a streaming one.
    fn stream(&self, _req: &IpcRequest, _emit: &mut dyn FnMut(IpcResponse) -> bool) -> bool {
        false
    }
}

/// Headless IPC daemon server.
pub struct IpcServer {
    is_running: Arc<AtomicBool>,
    worker_thread: Option<JoinHandle<()>>,
    local_addr: Option<SocketAddr>,
    #[cfg(unix)]
    socket_path: Option<PathBuf>,
    #[cfg(unix)]
    socket_identity: Option<(u64, u64)>,
}

impl IpcServer {
    /// Binds and starts an authenticated loopback TCP IPC server using the per-user token.
    pub fn bind_tcp(addr: &str, handler: Arc<dyn IpcHandler>) -> Result<Self, EncoderError> {
        let token = encodercraft_dispatch::load_or_create_ipc_token()?;
        Self::bind_tcp_with_token(addr, &token, handler)
    }

    /// Binds and starts a loopback-only TCP IPC server requiring `token` on every request.
    pub fn bind_tcp_with_token(addr: &str, token: &str, handler: Arc<dyn IpcHandler>) -> Result<Self, EncoderError> {
        if !encodercraft_dispatch::valid_ipc_token(token) {
            return Err(EncoderError::InvalidJobSpec("IPC TCP server requires a 64-character lowercase hexadecimal token".into()));
        }
        let addrs = validate_loopback_bind_addr(addr)?;
        let listener = TcpListener::bind(addrs.as_slice()).map_err(|e| EncoderError::Io(format!("failed to bind TCP server on {addr}: {e}")))?;
        let bound_addr = listener.local_addr().map_err(|e| EncoderError::Io(format!("failed to read local TCP address on {addr}: {e}")))?;

        listener.set_nonblocking(true).map_err(|e| EncoderError::Io(format!("failed to set nonblocking: {e}")))?;

        let is_running = Arc::new(AtomicBool::new(true));
        let running_flag = is_running.clone();
        let expected_token = Arc::new(token.to_owned());
        let open_connections = Arc::new(AtomicUsize::new(0));

        let handle = thread::spawn(move || {
            while running_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let Some(slot) = try_acquire_slot(&open_connections) else {
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                            let _ = write_response(&mut stream, &IpcResponse::error(0, "too many concurrent IPC connections"));
                            continue;
                        };
                        let _ = stream.set_read_timeout(Some(CONNECTION_IO_TIMEOUT));
                        let _ = stream.set_write_timeout(Some(CONNECTION_IO_TIMEOUT));
                        let h = handler.clone();
                        let tok = expected_token.clone();
                        let _ = thread::Builder::new().name("ipc-tcp-client".into()).spawn(move || {
                            let _slot = slot;
                            let _ = handle_tcp_client(stream, h, &tok);
                        });
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            is_running,
            worker_thread: Some(handle),
            local_addr: Some(bound_addr),
            #[cfg(unix)]
            socket_path: None,
            #[cfg(unix)]
            socket_identity: None,
        })
    }

    /// Returns the bound TCP socket address when listening over TCP.
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.local_addr
    }

    /// Binds and starts an IPC server listening on a Unix domain socket.
    #[cfg(unix)]
    pub fn bind_unix(path: &Path, handler: Arc<dyn IpcHandler>) -> Result<Self, EncoderError> {
        use std::os::unix::net::{UnixListener, UnixStream};

        use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};

        match std::fs::symlink_metadata(path) {
            Ok(meta) => {
                if !meta.file_type().is_socket() {
                    return Err(EncoderError::Io(format!("refusing to replace non-socket path {}", path.display())));
                }
                match UnixStream::connect(path) {
                    Ok(_) => return Err(EncoderError::Io(format!("Unix socket is already active at {}", path.display()))),
                    Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
                        let current = std::fs::symlink_metadata(path)
                            .map_err(|e| EncoderError::Io(format!("failed to inspect Unix socket {}: {e}", path.display())))?;
                        if current.dev() != meta.dev() || current.ino() != meta.ino() || !current.file_type().is_socket() {
                            return Err(EncoderError::Io(format!("Unix socket path changed while binding {}", path.display())));
                        }
                        std::fs::remove_file(path)
                            .map_err(|e| EncoderError::Io(format!("failed to remove stale Unix socket {}: {e}", path.display())))?;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        return Err(EncoderError::Io(format!("failed to check Unix socket {}: {error}", path.display())));
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(EncoderError::Io(format!("failed to inspect Unix socket {}: {error}", path.display()))),
        }

        // Bind under a private name, restrict to the owner (0600), then atomically rename into place
        // so the public path is never reachable with looser permissions.
        static NEXT_STAGING_ID: AtomicU64 = AtomicU64::new(0);
        let mut staging = path.as_os_str().to_owned();
        staging.push(format!(".{}.{}.tmp", std::process::id(), NEXT_STAGING_ID.fetch_add(1, Ordering::Relaxed)));
        let staging = PathBuf::from(staging);

        let listener =
            UnixListener::bind(&staging).map_err(|e| EncoderError::Io(format!("failed to bind Unix socket {}: {e}", staging.display())))?;
        if let Err(e) = listener.set_nonblocking(true) {
            let _ = std::fs::remove_file(&staging);
            return Err(EncoderError::Io(format!("failed to set nonblocking: {e}")));
        }
        let secured = std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o600)).and_then(|()| std::fs::rename(&staging, path));
        if let Err(e) = secured {
            let _ = std::fs::remove_file(&staging);
            return Err(EncoderError::Io(format!("failed to secure Unix socket {}: {e}", path.display())));
        }

        let socket_meta =
            std::fs::symlink_metadata(path).map_err(|e| EncoderError::Io(format!("failed to inspect bound Unix socket {}: {e}", path.display())))?;
        let socket_identity = (socket_meta.dev(), socket_meta.ino());

        let is_running = Arc::new(AtomicBool::new(true));
        let running_flag = is_running.clone();
        let sock_path = path.to_path_buf();
        let open_connections = Arc::new(AtomicUsize::new(0));

        let handle = thread::spawn(move || {
            while running_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let Some(slot) = try_acquire_slot(&open_connections) else {
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                            let _ = write_response(&mut stream, &IpcResponse::error(0, "too many concurrent IPC connections"));
                            continue;
                        };
                        let _ = stream.set_read_timeout(Some(CONNECTION_IO_TIMEOUT));
                        let _ = stream.set_write_timeout(Some(CONNECTION_IO_TIMEOUT));
                        let h = handler.clone();
                        let _ = thread::Builder::new().name("ipc-unix-client".into()).spawn(move || {
                            let _slot = slot;
                            let _ = handle_unix_client(stream, h);
                        });
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self { is_running, worker_thread: Some(handle), local_addr: None, socket_path: Some(sock_path), socket_identity: Some(socket_identity) })
    }

    /// Returns whether the server is currently running.
    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }

    /// Stops the server and joins the listener thread.
    pub fn stop(&mut self) {
        self.is_running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.worker_thread.take() {
            let _ = handle.join();
        }
        #[cfg(unix)]
        if let (Some(path), Some(identity)) = (&self.socket_path, self.socket_identity) {
            use std::os::unix::fs::{FileTypeExt, MetadataExt};

            if let Ok(meta) = std::fs::symlink_metadata(path)
                && meta.file_type().is_socket()
                && (meta.dev(), meta.ino()) == identity
            {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_tcp_client(stream: TcpStream, handler: Arc<dyn IpcHandler>, expected_token: &str) -> Result<(), EncoderError> {
    let reader = stream.try_clone().map_err(|e| EncoderError::Io(e.to_string()))?;
    serve_client_with_limit(reader, stream, handler.as_ref(), MAX_IPC_LINE_BYTES, Some(expected_token))
}

#[cfg(unix)]
fn handle_unix_client(stream: std::os::unix::net::UnixStream, handler: Arc<dyn IpcHandler>) -> Result<(), EncoderError> {
    let reader = stream.try_clone().map_err(|e| EncoderError::Io(e.to_string()))?;
    serve_client_with_limit(reader, stream, handler.as_ref(), MAX_IPC_LINE_BYTES, None)
}

fn write_response(writer: &mut impl Write, resp: &IpcResponse) -> bool {
    let Ok(mut json) = serde_json::to_string(resp) else { return true };
    json.push('\n');
    writer.write_all(json.as_bytes()).and_then(|()| writer.flush()).is_ok()
}

/// Maximum accepted length of a single newline-delimited IPC request line (4 MiB).
const MAX_IPC_LINE_BYTES: usize = 4 * 1024 * 1024;

fn serve_client_with_limit(
    reader: impl std::io::Read,
    mut writer: impl Write,
    handler: &dyn IpcHandler,
    max_bytes: usize,
    expected_token: Option<&str>,
) -> Result<(), EncoderError> {
    let mut reader = BufReader::new(reader);

    loop {
        match craft_jsonrpc::read_line(&mut reader, max_bytes) {
            Ok(None) => break,
            Ok(Some(bytes)) => {
                let Ok(line) = std::str::from_utf8(&bytes) else {
                    if !write_response(&mut writer, &IpcResponse::error(0, "malformed request: invalid UTF-8")) {
                        break;
                    }
                    continue;
                };
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<IpcRequest>(line) {
                    Ok(req) => {
                        if let Some(expected) = expected_token {
                            let authed = req.token.as_deref().is_some_and(|presented| encodercraft_dispatch::ipc_tokens_equal(expected, presented));
                            if !authed {
                                let _ = write_response(&mut writer, &IpcResponse::error(req.id, "unauthorized: invalid or missing IPC token"));
                                break;
                            }
                        }
                        let mut alive = true;
                        if !handler.stream(&req, &mut |resp| {
                            alive = write_response(&mut writer, &resp);
                            alive
                        }) {
                            alive = write_response(&mut writer, &handler.handle(&req));
                        }
                        if !alive {
                            break;
                        }
                    }
                    Err(e) => {
                        if !write_response(&mut writer, &IpcResponse::error(0, format!("malformed request: {e}"))) {
                            break;
                        }
                    }
                }
            }
            Err(craft_jsonrpc::LineError::TooLong) => {
                let _ = write_response(&mut writer, &IpcResponse::error(0, "request exceeds maximum line length"));
                break;
            }
            Err(craft_jsonrpc::LineError::Io(_)) => break,
        }
    }
    Ok(())
}

#[cfg(test)]
mod bounded_tests {
    use super::*;

    struct PingHandler;
    impl IpcHandler for PingHandler {
        fn handle(&self, req: &IpcRequest) -> IpcResponse {
            IpcResponse::success(req.id, serde_json::json!({ "ok": true }))
        }
    }

    #[test]
    fn oversized_request_line_returns_error_without_unbounded_allocation() {
        let oversized = format!("{{\"id\":1,\"method\":\"ping\",\"params\":{{\"pad\":\"{}\"}}}}\n", "x".repeat(256));
        let mut out = Vec::new();
        serve_client_with_limit(oversized.as_bytes(), &mut out, &PingHandler, 128, None).unwrap();
        let reply: IpcResponse = serde_json::from_slice(&out).unwrap();
        assert!(reply.error.as_deref().is_some_and(|msg| msg.contains("maximum line length")));
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct Noop;
    impl IpcHandler for Noop {
        fn handle(&self, req: &IpcRequest) -> IpcResponse {
            IpcResponse::success(req.id, serde_json::json!({}))
        }
    }

    #[test]
    fn unix_socket_is_owner_only_and_staging_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ec.sock");
        let server = IpcServer::bind_unix(&path, Arc::new(Noop)).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let leftovers = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(leftovers, 1);
        drop(server);
        assert!(!path.exists());
    }

    #[test]
    fn stale_socket_is_replaced_but_regular_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ec.sock");
        let stale = std::os::unix::net::UnixListener::bind(&path).unwrap();
        drop(stale);
        assert!(path.exists());
        let server = IpcServer::bind_unix(&path, Arc::new(Noop)).unwrap();
        drop(server);

        std::fs::write(&path, b"precious").unwrap();
        assert!(IpcServer::bind_unix(&path, Arc::new(Noop)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"precious");
    }

    #[test]
    fn active_socket_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ec.sock");
        let server = IpcServer::bind_unix(&path, Arc::new(Noop)).unwrap();
        let identity = {
            use std::os::unix::fs::MetadataExt;
            let meta = std::fs::symlink_metadata(&path).unwrap();
            (meta.dev(), meta.ino())
        };

        assert!(IpcServer::bind_unix(&path, Arc::new(Noop)).is_err());
        let meta = std::fs::symlink_metadata(&path).unwrap();
        use std::os::unix::fs::MetadataExt;
        assert_eq!((meta.dev(), meta.ino()), identity);
        drop(server);
    }

    #[test]
    fn stopping_server_does_not_remove_replacement_socket() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ec.sock");
        let server = IpcServer::bind_unix(&path, Arc::new(Noop)).unwrap();
        std::fs::remove_file(&path).unwrap();
        let replacement = std::os::unix::net::UnixListener::bind(&path).unwrap();

        drop(server);
        assert!(path.exists());
        drop(replacement);
    }
}
