//! Integration tests verifying IPC server and dispatch client communication.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use encodercraft_core::{ClientInfo, ContainerType, CraftJobSpec, JobPriority, JobStatus, OutputTarget, SourceDescriptor, StartPolicy};
use encodercraft_dispatch::{DispatchClient, IpcRequest, IpcResponse};
use encodercraft_ipc::{IpcHandler, IpcServer, MAX_IPC_CONNECTIONS};
use serde_json::json;

const TEST_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

struct EchoHandler;

impl IpcHandler for EchoHandler {
    fn handle(&self, req: &IpcRequest) -> IpcResponse {
        match req.method.as_str() {
            "queue.submit" => IpcResponse::success(req.id, json!("ipc-job-1")),
            "queue.status" => IpcResponse::success(req.id, json!(JobStatus::Queued)),
            _ => IpcResponse::error(req.id, "unsupported method"),
        }
    }
}

struct CountingHandler(Arc<AtomicUsize>);

impl IpcHandler for CountingHandler {
    fn handle(&self, req: &IpcRequest) -> IpcResponse {
        self.0.fetch_add(1, Ordering::SeqCst);
        IpcResponse::success(req.id, json!({ "ok": true }))
    }
}

#[test]
fn test_ipc_server_tcp_roundtrip() {
    let mut server = IpcServer::bind_tcp_with_token("127.0.0.1:0", TEST_TOKEN, Arc::new(EchoHandler)).unwrap();
    let addr = server.local_addr().unwrap().to_string();

    let client = DispatchClient::connect_tcp(addr).with_token(TEST_TOKEN);
    let spec = CraftJobSpec {
        version: "1.0".into(),
        job_id: "test-ipc".into(),
        client_info: ClientInfo { app_name: "TestClient".into(), app_version: "1.0".into(), pid: 100, user_notes: None },
        priority: JobPriority::Normal,
        start_policy: StartPolicy::AutoStart,
        source: SourceDescriptor::File { path: "in.mov".into(), start_tick: None, duration_ticks: None, timebase: None },
        targets: vec![OutputTarget {
            target_id: "t1".into(),
            output_path: "out.mp4".into(),
            preset_name: "Web".into(),
            container: ContainerType::IsoBmffMp4,
            custom_width: None,
            custom_height: None,
            custom_frame_rate: None,
            target_bitrate_kbps: None,
            target_lufs: None,
            ..Default::default()
        }],
    };

    let id = client.submit_job(&spec).unwrap();
    assert_eq!(id, "ipc-job-1");

    let status = client.get_status(&id).unwrap();
    assert_eq!(status, JobStatus::Queued);

    server.stop();
}

#[test]
fn test_ipc_server_rejects_non_loopback_bind() {
    assert!(IpcServer::bind_tcp_with_token("0.0.0.0:0", TEST_TOKEN, Arc::new(EchoHandler)).is_err());
    assert!(IpcServer::bind_tcp_with_token("192.168.1.1:8998", TEST_TOKEN, Arc::new(EchoHandler)).is_err());
}

#[test]
fn test_ipc_server_rejects_unauthenticated_tcp_requests() {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut server = IpcServer::bind_tcp_with_token("127.0.0.1:0", TEST_TOKEN, Arc::new(CountingHandler(Arc::clone(&calls)))).unwrap();
    let addr = server.local_addr().unwrap();

    for payload in [
        "{\"id\":1,\"method\":\"queue.list\",\"params\":{}}\n".to_owned(),
        format!("{{\"id\":2,\"token\":\"{}\",\"method\":\"queue.list\",\"params\":{{}}}}\n", "f".repeat(64)),
    ] {
        let mut stream = TcpStream::connect(addr).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        stream.write_all(payload.as_bytes()).unwrap();
        stream.flush().unwrap();

        let mut reader = BufReader::new(stream);
        let mut reply_line = String::new();
        reader.read_line(&mut reply_line).unwrap();
        let reply: IpcResponse = serde_json::from_str(&reply_line).unwrap();
        assert!(reply.error.as_deref().is_some_and(|e| e.contains("unauthorized")), "{reply:?}");

        // Server must close the connection after rejecting authentication.
        let mut eof_buf = String::new();
        assert_eq!(reader.read_line(&mut eof_buf).unwrap(), 0);
    }

    assert_eq!(calls.load(Ordering::SeqCst), 0);
    server.stop();
}

#[test]
fn test_ipc_server_enforces_max_concurrent_connections() {
    let mut server = IpcServer::bind_tcp_with_token("127.0.0.1:0", TEST_TOKEN, Arc::new(EchoHandler)).unwrap();
    let addr = server.local_addr().unwrap();

    let mut held = Vec::with_capacity(MAX_IPC_CONNECTIONS);
    for _ in 0..MAX_IPC_CONNECTIONS {
        let stream = TcpStream::connect(addr).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        held.push(stream);
    }

    // Give the accept loop a moment to register all held connections.
    std::thread::sleep(Duration::from_millis(100));

    let extra = TcpStream::connect(addr).unwrap();
    extra.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut reader = BufReader::new(extra);
    let mut reply_line = String::new();
    reader.read_line(&mut reply_line).unwrap();
    let reply: IpcResponse = serde_json::from_str(&reply_line).unwrap();
    assert!(reply.error.as_deref().is_some_and(|e| e.contains("too many concurrent IPC connections")), "{reply:?}");

    drop(held.pop());
    std::thread::sleep(Duration::from_millis(100));

    let client = DispatchClient::connect_tcp(addr.to_string()).with_token(TEST_TOKEN);
    assert!(client.ping().is_ok());

    drop(held);
    server.stop();
}
