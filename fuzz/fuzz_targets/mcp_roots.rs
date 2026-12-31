#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
#![no_main]

use encodercraft_mcp::roots::AutomationRoots;
use libfuzzer_sys::fuzz_target;

const MAX_INPUT_BYTES: usize = 256 * 1024;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }
    let Ok(dir) = tempfile::tempdir() else {
        return;
    };
    let read_root = dir.path().join("read");
    let write_root = dir.path().join("write");
    if std::fs::create_dir_all(&read_root).is_err() || std::fs::create_dir_all(&write_root).is_err() {
        return;
    }
    let Ok(roots) = AutomationRoots::new(&read_root, &write_root) else {
        return;
    };

    if let Ok(text) = std::str::from_utf8(data) {
        let _ = roots.check_read(std::path::Path::new(text));
        let _ = roots.check_write_file(std::path::Path::new(text));
        let _ = roots.check_write_dir(std::path::Path::new(text));
    }

    if let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(data) {
        for cmd in ["queue.submit", "queue.export_settings_to_file", "media.create_folder", "media.rename_item"] {
            let mut copy = value.clone();
            let _ = roots.sanitize_command_params(cmd, &mut copy);
        }
        let _ = roots.check_command_params("queue.submit", &value);
        let _ = value.as_object_mut();
    }
});
