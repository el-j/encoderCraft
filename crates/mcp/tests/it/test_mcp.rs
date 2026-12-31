//! Integration tests verifying MCP server initialization, tool discovery, and tool execution.

use std::sync::{Arc, Mutex};

use encodercraft_engine::QueueManager;
use encodercraft_mcp::{AutomationRoots, McpServer};
use encodercraft_presets::PresetRegistry;
use serde_json::{Value, json};

#[test]
fn test_mcp_handshake_and_tools() {
    let queue_mgr = Arc::new(QueueManager::new_in_memory());
    let preset_reg = Arc::new(Mutex::new(PresetRegistry::default()));
    let server = McpServer::new(queue_mgr, preset_reg);

    // 1. Initialize
    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "TestClient", "version": "1.0" }
        }
    });
    let init_resp: Value = serde_json::from_str(&server.process_message(&init_req.to_string()).unwrap()).unwrap();
    assert_eq!(init_resp.get("id").and_then(Value::as_u64), Some(1));
    assert!(init_resp.get("result").unwrap().get("serverInfo").is_some());

    // 2. Tools List
    let list_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list"
    });
    let list_resp: Value = serde_json::from_str(&server.process_message(&list_req.to_string()).unwrap()).unwrap();
    let tools = list_resp.get("result").unwrap().get("tools").and_then(Value::as_array).unwrap();
    assert!(tools.len() >= 4);
    assert!(tools.iter().any(|tool| tool.get("name").and_then(Value::as_str) == Some("encodercraft_execute_command")));

    // 3. Call encodercraft_list_presets
    let call_req = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "encodercraft_list_presets",
            "arguments": {}
        }
    });
    let call_resp: Value = serde_json::from_str(&server.process_message(&call_req.to_string()).unwrap()).unwrap();
    assert!(call_resp.get("result").unwrap().get("content").is_some());

    let command_list = json!({
        "jsonrpc": "2.0",
        "id": 9,
        "method": "tools/call",
        "params": {
            "name": "encodercraft_list_commands",
            "arguments": {}
        }
    });
    let command_list_resp: Value = serde_json::from_str(&server.process_message(&command_list.to_string()).unwrap()).unwrap();
    let command_list_text = command_list_resp["result"]["content"][0]["text"].as_str().unwrap();
    let command_list_value: Value = serde_json::from_str(command_list_text).unwrap();
    assert!(command_list_value["commands"].as_array().unwrap().iter().any(|item| item["id"] == "queue.select_all"));

    let command_execute = json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": {
            "name": "encodercraft_execute_command",
            "arguments": {
                "command_id": "queue.select_all",
                "params": {}
            }
        }
    });
    let command_execute_resp: Value = serde_json::from_str(&server.process_message(&command_execute.to_string()).unwrap()).unwrap();
    let command_execute_text = command_execute_resp["result"]["content"][0]["text"].as_str().unwrap();
    let command_execute_value: Value = serde_json::from_str(command_execute_text).unwrap();
    assert_eq!(command_execute_value["jobIds"].as_array().map(Vec::len), Some(0));

    // 4. Call encodercraft_submit_transcode
    let transcode_req = json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "encodercraft_submit_transcode",
            "arguments": {
                "source_path": "test_input.mov",
                "preset_name": "YouTube 1080p Full HD",
                "output_path": "test_out.mp4"
            }
        }
    });
    let transcode_resp: Value = serde_json::from_str(&server.process_message(&transcode_req.to_string()).unwrap()).unwrap();
    assert!(transcode_resp.get("result").unwrap().get("content").is_some());

    // 5. Call encodercraft_get_queue_status
    let status_req = json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": {
            "name": "encodercraft_get_queue_status",
            "arguments": {}
        }
    });
    let status_resp: Value = serde_json::from_str(&server.process_message(&status_req.to_string()).unwrap()).unwrap();
    assert!(status_resp.get("result").unwrap().get("content").is_some());

    // 6. Call encodercraft_batch_transcode
    let batch_req = json!({
        "jsonrpc": "2.0",
        "id": 6,
        "method": "tools/call",
        "params": {
            "name": "encodercraft_batch_transcode",
            "arguments": {
                "source_paths": ["clip_a.mov", "clip_b.mov"],
                "preset_name": "YouTube 1080p Full HD"
            }
        }
    });
    let batch_resp: Value = serde_json::from_str(&server.process_message(&batch_req.to_string()).unwrap()).unwrap();
    assert!(batch_resp.get("result").unwrap().get("content").is_some());

    // 7. Call encodercraft_stitch_clips
    let stitch_req = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": {
            "name": "encodercraft_stitch_clips",
            "arguments": {
                "clip_paths": ["clip_1.mov", "clip_2.mov"],
                "output_path": "stitched_mcp.mp4"
            }
        }
    });
    let stitch_resp: Value = serde_json::from_str(&server.process_message(&stitch_req.to_string()).unwrap()).unwrap();
    assert!(stitch_resp.get("result").unwrap().get("content").is_some());

    // 8. Call encodercraft_manage_queue
    let manage_req = json!({
        "jsonrpc": "2.0",
        "id": 8,
        "method": "tools/call",
        "params": {
            "name": "encodercraft_manage_queue",
            "arguments": {
                "action": "clear_finished"
            }
        }
    });
    let manage_resp: Value = serde_json::from_str(&server.process_message(&manage_req.to_string()).unwrap()).unwrap();
    assert!(manage_resp.get("result").unwrap().get("content").is_some());
}

/// One second of 48 kHz mono 16-bit silence-free tone as a canonical WAV file.
fn write_test_wav(path: &std::path::Path) {
    let samples: Vec<i16> = (0..48_000_i32).map(|n| ((n % 100) as i16 - 50) * 200).collect();
    let data_len = (samples.len() * 2) as u32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&48_000_u32.to_le_bytes());
    bytes.extend_from_slice(&96_000_u32.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, bytes).unwrap();
}

fn call_tool(server: &McpServer, id: u64, name: &str, arguments: Value) -> Value {
    let req = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let resp: Value = serde_json::from_str(&server.process_message(&req.to_string()).unwrap()).unwrap();
    if let Some(err) = resp.get("error") {
        panic!("call_tool {name} failed with error: {err}");
    }
    serde_json::from_str(resp["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

/// A headless MCP client must be able to submit a job and have it run without any GUI starting the queue.
#[test]
fn submitted_job_runs_to_completion_without_a_gui() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("tone.wav");
    let output = dir.path().join("tone.flac");
    write_test_wav(&source);

    let queue_mgr = Arc::new(QueueManager::new_in_memory());
    let server = McpServer::new(queue_mgr, Arc::new(Mutex::new(PresetRegistry::default())));

    let submitted = call_tool(
        &server,
        1,
        "encodercraft_submit_transcode",
        json!({
            "source_path": source.to_string_lossy(),
            "preset_name": "Lossless FLAC Master (24-bit 48kHz)",
            "output_path": output.to_string_lossy(),
        }),
    );
    let job_id = submitted["jobId"].as_str().unwrap().to_string();

    let mut status = String::new();
    for _ in 0..240 {
        let job = call_tool(&server, 2, "encodercraft_get_queue_status", json!({ "job_id": job_id }));
        status = job["status"].as_str().unwrap_or_default().to_string();
        if matches!(status.as_str(), "Completed" | "Failed" | "Cancelled") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    assert_eq!(status, "Completed");
    assert!(std::fs::metadata(&output).map(|m| m.len() > 0).unwrap_or(false));
}

#[test]
fn test_all_mcp_tools_and_queue_actions() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("probe_test.wav");
    let output1 = dir.path().join("probe_out1.wav");
    write_test_wav(&source);

    let queue_mgr = Arc::new(QueueManager::new_in_memory());
    let server = McpServer::new(queue_mgr.clone(), Arc::new(Mutex::new(PresetRegistry::default())));

    // 1. Probe media
    let probe_res = call_tool(&server, 101, "encodercraft_probe_media", json!({ "path": source.to_string_lossy() }));
    assert_eq!(probe_res["container"], "Wav");
    assert!(!probe_res["audio_streams"].as_array().unwrap().is_empty());

    // 2. Submit paused jobs
    let sub1 = call_tool(
        &server,
        102,
        "encodercraft_submit_transcode",
        json!({
            "source_path": source.to_string_lossy(),
            "preset_name": "Broadcast Wave BWF (-23 LUFS)",
            "output_path": output1.to_string_lossy(),
        }),
    );
    let job_id1 = sub1["jobId"].as_str().unwrap().to_string();

    // 3. Duplicate job
    let dup_res = call_tool(&server, 103, "encodercraft_manage_queue", json!({ "action": "duplicate", "job_id": job_id1 }));
    let job_id2 = dup_res["newJobId"].as_str().unwrap().to_string();
    assert_ne!(job_id1, job_id2);

    // 4. Set output dir
    let out_subfolder = dir.path().join("subfolder");
    std::fs::create_dir_all(&out_subfolder).unwrap();
    let set_dir_res = call_tool(
        &server,
        104,
        "encodercraft_set_output_dir",
        json!({
            "job_ids": [job_id1.clone(), job_id2.clone()],
            "output_dir": out_subfolder.to_string_lossy(),
        }),
    );
    assert_eq!(set_dir_res["modifiedCount"].as_u64(), Some(2));

    // 5. Cancel and Reset job
    let cancel_res = call_tool(&server, 105, "encodercraft_manage_queue", json!({ "action": "cancel", "job_id": job_id2 }));
    assert_eq!(cancel_res["status"], "cancelled");

    let reset_res = call_tool(&server, 106, "encodercraft_manage_queue", json!({ "action": "reset", "job_id": job_id2 }));
    assert_eq!(reset_res["status"], "queued");

    // 6. Get queue status
    let queue_status = call_tool(&server, 107, "encodercraft_get_queue_status", json!({}));
    assert!(queue_status["totalJobs"].as_u64().unwrap() >= 2);

    // 7. Get log
    let log_res = call_tool(&server, 108, "encodercraft_get_log", json!({}));
    assert!(log_res["logEntries"].is_array());

    // 8. Execute command app.about
    let about_res = call_tool(&server, 109, "encodercraft_execute_command", json!({ "command_id": "app.about", "params": {} }));
    assert_eq!(about_res["name"], "encoderCraft");
}

#[test]
fn test_mcp_rejects_oversized_request_line() {
    let queue_mgr = Arc::new(QueueManager::new_in_memory());
    let server = McpServer::new(queue_mgr, Arc::new(Mutex::new(PresetRegistry::default())));
    let oversized = " ".repeat((4 * 1024 * 1024) + 16);
    let resp: Value = serde_json::from_str(&server.process_message(&oversized).unwrap()).unwrap();
    assert_eq!(resp["error"]["code"].as_i64(), Some(-32600));
    assert!(resp["error"]["message"].as_str().is_some_and(|m| m.contains("too large")));
}

fn call_tool_raw(server: &McpServer, id: u64, name: &str, arguments: Value) -> Value {
    let req = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    serde_json::from_str(&server.process_message(&req.to_string()).unwrap()).unwrap()
}

fn assert_tool_refused(server: &McpServer, id: u64, name: &str, arguments: Value) {
    let resp = call_tool_raw(server, id, name, arguments);
    let is_err = resp["result"]["isError"].as_bool() == Some(true) || resp.get("error").is_some();
    assert!(is_err, "expected MCP call {name} to be refused, got {resp}");
}

#[test]
fn test_mcp_enforces_automation_read_and_write_roots() {
    let read_dir = tempfile::tempdir().unwrap();
    let write_dir = tempfile::tempdir().unwrap();
    let outside_dir = tempfile::tempdir().unwrap();

    let in_read = read_dir.path().join("inside.wav");
    let out_read = outside_dir.path().join("outside.wav");
    let in_write = write_dir.path().join("out.flac");
    let forbidden_write_in_read = read_dir.path().join("should_not_write.flac");
    write_test_wav(&in_read);
    write_test_wav(&out_read);

    let roots = AutomationRoots::new(read_dir.path(), write_dir.path()).unwrap();
    let queue_mgr = Arc::new(QueueManager::new_in_memory());
    let server = McpServer::with_roots(queue_mgr, Arc::new(Mutex::new(PresetRegistry::default())), roots.clone());

    // Allowed inside roots
    let probe_ok = call_tool(&server, 1, "encodercraft_probe_media", json!({ "path": in_read.to_string_lossy() }));
    assert_eq!(probe_ok["container"], "Wav");

    let submit_ok = call_tool(
        &server,
        2,
        "encodercraft_submit_transcode",
        json!({
            "source_path": in_read.to_string_lossy(),
            "preset_name": "Lossless FLAC Master (24-bit 48kHz)",
            "output_path": in_write.to_string_lossy(),
        }),
    );
    assert!(submit_ok["jobId"].as_str().is_some());

    // Refused outside read/write roots and '..' traversal
    assert_tool_refused(&server, 3, "encodercraft_probe_media", json!({ "path": out_read.to_string_lossy() }));
    assert_tool_refused(&server, 4, "encodercraft_probe_media", json!({ "path": "../outside.wav" }));
    assert_tool_refused(
        &server,
        5,
        "encodercraft_submit_transcode",
        json!({
            "source_path": in_read.to_string_lossy(),
            "preset_name": "Lossless FLAC Master (24-bit 48kHz)",
            "output_path": forbidden_write_in_read.to_string_lossy(),
        }),
    );
    assert_tool_refused(
        &server,
        6,
        "encodercraft_batch_transcode",
        json!({
            "source_paths": [in_read.to_string_lossy()],
            "preset_name": "Lossless FLAC Master (24-bit 48kHz)",
        }),
    );
    assert_tool_refused(
        &server,
        7,
        "encodercraft_stitch_clips",
        json!({
            "clip_paths": [in_read.to_string_lossy(), out_read.to_string_lossy()],
            "output_path": write_dir.path().join("stitched.mp4").to_string_lossy(),
        }),
    );
    assert_tool_refused(
        &server,
        8,
        "encodercraft_set_output_dir",
        json!({
            "job_ids": [],
            "output_dir": outside_dir.path().to_string_lossy(),
        }),
    );
    assert_tool_refused(
        &server,
        9,
        "encodercraft_execute_command",
        json!({
            "command_id": "preset.export",
            "params": { "path": outside_dir.path().join("presets.json").to_string_lossy() },
        }),
    );
    assert_tool_refused(
        &server,
        10,
        "encodercraft_execute_command",
        json!({
            "command_id": "media.source_properties",
            "params": { "path": out_read.to_string_lossy() },
        }),
    );

    #[cfg(unix)]
    {
        let link = read_dir.path().join("escape.wav");
        std::os::unix::fs::symlink(&out_read, &link).unwrap();
        assert_tool_refused(&server, 11, "encodercraft_probe_media", json!({ "path": link.to_string_lossy() }));
    }

    // Relative path in encodercraft_execute_command is rewritten to the canonical root (never CWD).
    let rel_probe = call_tool(
        &server,
        12,
        "encodercraft_execute_command",
        json!({ "command_id": "media.source_properties", "params": { "path": "inside.wav" } }),
    );
    assert_eq!(rel_probe["container"], "Wav");
    let rel_export =
        call_tool(&server, 13, "encodercraft_execute_command", json!({ "command_id": "preset.export", "params": { "path": "bundle.json" } }));
    assert_eq!(std::path::PathBuf::from(rel_export["path"].as_str().unwrap()), std::fs::canonicalize(write_dir.path()).unwrap().join("bundle.json"));
    assert!(write_dir.path().join("bundle.json").exists());

    // Root-equality sibling escape: file outputs cannot equal write_root itself, while output_dir may.
    assert_tool_refused(
        &server,
        14,
        "encodercraft_submit_transcode",
        json!({
            "source_path": in_read.to_string_lossy(),
            "preset_name": "Lossless FLAC Master (24-bit 48kHz)",
            "output_path": write_dir.path().to_string_lossy(),
        }),
    );
    assert_tool_refused(
        &server,
        15,
        "encodercraft_execute_command",
        json!({
            "command_id": "preset.export",
            "params": { "path": write_dir.path().to_string_lossy() },
        }),
    );
    let set_root_dir = call_tool(
        &server,
        16,
        "encodercraft_set_output_dir",
        json!({
            "job_ids": [],
            "output_dir": write_dir.path().to_string_lossy(),
        }),
    );
    assert_eq!(set_root_dir["modifiedCount"].as_u64(), Some(0));

    // Host-state / $HOME config commands are refused under automation roots.
    for (idx, cmd) in ["preferences.update", "watch.add_folder", "workspace.save", "keyboard_shortcuts.save", "provider.enable", "app.log_files"]
        .into_iter()
        .enumerate()
    {
        assert_tool_refused(&server, 20 + idx as u64, "encodercraft_execute_command", json!({ "command_id": cmd, "params": {} }));
    }

    // PostProcessAction (tagged and externally tagged), defaultOutputDir, and mutating watchDir checks.
    let read_only_sub = read_dir.path().join("ro_watch");
    std::fs::create_dir_all(&read_only_sub).unwrap();
    let mut bad_post_action = json!({ "postAction": { "action": "moveToProcessed", "path": read_only_sub.to_string_lossy() } });
    assert!(roots.sanitize_command_params("queue.list", &mut bad_post_action).is_err());

    let mut bad_ext_post_action = json!({ "postAction": { "MoveToArchive": outside_dir.path().to_string_lossy() } });
    assert!(roots.sanitize_command_params("queue.list", &mut bad_ext_post_action).is_err());

    let mut bad_default_out = json!({ "defaultOutputDir": outside_dir.path().to_string_lossy() });
    assert!(roots.sanitize_command_params("queue.list", &mut bad_default_out).is_err());

    let mut bad_mutating_watch = json!({
        "watchDir": read_only_sub.to_string_lossy(),
        "postAction": { "action": "deleteSource" }
    });
    assert!(roots.sanitize_command_params("queue.list", &mut bad_mutating_watch).is_err());

    let mut ok_post_action = json!({ "postAction": { "action": "moveToErrors", "path": "errs" }, "defaultOutputDir": "defs" });
    roots.sanitize_command_params("queue.list", &mut ok_post_action).unwrap();
    let canon_write = std::fs::canonicalize(write_dir.path()).unwrap();
    assert_eq!(ok_post_action["postAction"]["path"], canon_write.join("errs").to_string_lossy().as_ref());
    assert_eq!(ok_post_action["defaultOutputDir"], canon_write.join("defs").to_string_lossy().as_ref());

    // Newly registered filesystem-mutating commands (#451) must be confined to write_root.
    assert_tool_refused(
        &server,
        40,
        "encodercraft_execute_command",
        json!({ "command_id": "media.create_folder", "params": { "path": outside_dir.path().join("nope").to_string_lossy() } }),
    );
    assert_tool_refused(
        &server,
        41,
        "encodercraft_execute_command",
        json!({ "command_id": "media.rename_item", "params": { "sourcePath": in_read.to_string_lossy(), "destinationPath": write_dir.path().join("moved.wav").to_string_lossy() } }),
    );
    assert_tool_refused(
        &server,
        42,
        "encodercraft_execute_command",
        json!({ "command_id": "queue.export_settings_to_file", "params": { "jobId": "missing", "outputPath": outside_dir.path().join("job.json").to_string_lossy() } }),
    );
    let created = call_tool(&server, 43, "encodercraft_execute_command", json!({ "command_id": "media.create_folder", "params": { "path": "sub" } }));
    assert_eq!(std::path::PathBuf::from(created["path"].as_str().unwrap()), canon_write.join("sub"));
    assert!(write_dir.path().join("sub").is_dir());
    let src_in_write = write_dir.path().join("a.txt");
    std::fs::write(&src_in_write, b"ok").unwrap();
    let renamed = call_tool(
        &server,
        44,
        "encodercraft_execute_command",
        json!({ "command_id": "media.rename_item", "params": { "sourcePath": "a.txt", "destinationPath": "b.txt" } }),
    );
    assert_eq!(std::path::PathBuf::from(renamed["destinationPath"].as_str().unwrap()), canon_write.join("b.txt"));
    assert!(write_dir.path().join("b.txt").exists());
}
