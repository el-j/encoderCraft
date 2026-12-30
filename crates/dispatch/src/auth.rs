//! Per-user IPC session token management for authenticated loopback TCP transport.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use encodercraft_core::EncoderError;

/// Environment variable allowing callers and daemons to supply an explicit 64-lowercase-hex IPC token.
pub const IPC_TOKEN_VAR: &str = "ENCODERCRAFT_IPC_TOKEN";

/// File name storing the per-user IPC token inside the owner-only runtime directory.
const IPC_TOKEN_FILE: &str = "encodercraft.ipc.token";

/// Returns `true` when `token` is a 64-character lowercase hexadecimal session token.
pub fn valid_ipc_token(token: &str) -> bool {
    craft_control_protocol::valid_token(token) && craft_ipc::auth::is_lower_hex(token)
}

/// Compares two IPC session tokens in constant time.
pub fn ipc_tokens_equal(expected: &str, presented: &str) -> bool {
    craft_ipc::tokens_equal(expected, presented)
}

fn resolve_ipc_runtime_dir() -> Result<craft_ipc::RuntimeDir, EncoderError> {
    match craft_ipc::RuntimeDir::resolve() {
        Ok(dir) => Ok(dir),
        #[cfg(unix)]
        Err(_) => {
            let fallback = format!("/tmp/craft-{}", rustix::process::getuid().as_raw());
            craft_ipc::RuntimeDir::at(fallback).map_err(|e| EncoderError::Io(format!("failed to resolve IPC runtime directory: {e}")))
        }
        #[cfg(not(unix))]
        Err(e) => Err(EncoderError::Io(format!("failed to resolve IPC runtime directory: {e}"))),
    }
}

/// Loads the IPC token from [`IPC_TOKEN_VAR`] or from the owner-only runtime directory,
/// creating and persisting a fresh 64-lowercase-hex token atomically when none exists.
pub fn load_or_create_ipc_token() -> Result<String, EncoderError> {
    if let Ok(env_token) = std::env::var(IPC_TOKEN_VAR) {
        if valid_ipc_token(&env_token) {
            return Ok(env_token);
        }
        return Err(EncoderError::InvalidJobSpec(format!("{IPC_TOKEN_VAR} must hold 64 lowercase hexadecimal characters")));
    }
    let dir = resolve_ipc_runtime_dir()?;
    load_or_create_ipc_token_in(dir.path())
}

/// Loads or atomically creates `encodercraft.ipc.token` inside `dir`.
pub fn load_or_create_ipc_token_in(dir: &Path) -> Result<String, EncoderError> {
    let token_path = dir.join(IPC_TOKEN_FILE);
    if let Some(existing) = read_existing_token(&token_path)? {
        return Ok(existing);
    }

    let generated = craft_ipc::generate_token().map_err(|e| EncoderError::Io(format!("failed to generate IPC token: {e}")))?;

    static NEXT_TOKEN_TMP: AtomicU64 = AtomicU64::new(0);
    let staging = dir.join(format!("{IPC_TOKEN_FILE}.{}.{}.tmp", std::process::id(), NEXT_TOKEN_TMP.fetch_add(1, Ordering::Relaxed)));

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let write_result = options.open(&staging).and_then(|mut file| {
        file.write_all(generated.as_bytes())?;
        file.sync_all()
    });
    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&staging);
        return Err(EncoderError::Io(format!("failed to write IPC token file {}: {e}", staging.display())));
    }

    if let Err(e) = std::fs::rename(&staging, &token_path) {
        let _ = std::fs::remove_file(&staging);
        return Err(EncoderError::Io(format!("failed to install IPC token file {}: {e}", token_path.display())));
    }

    // Re-read after atomic rename so racing processes agree on the winning token on disk.
    read_existing_token(&token_path)?.ok_or_else(|| EncoderError::Io(format!("failed to reload IPC token file {}", token_path.display())))
}

fn read_existing_token(token_path: &Path) -> Result<Option<String>, EncoderError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        match std::fs::symlink_metadata(token_path) {
            Ok(meta) => {
                if !meta.file_type().is_file() {
                    return Err(EncoderError::Io(format!("IPC token path {} is not a regular file", token_path.display())));
                }
                if meta.permissions().mode() & 0o077 != 0 {
                    return Err(EncoderError::Io(format!("IPC token file {} has unsafe group/other permissions", token_path.display())));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(EncoderError::Io(format!("failed to inspect IPC token file {}: {e}", token_path.display()))),
        }
    }
    #[cfg(not(unix))]
    if !token_path.exists() {
        return Ok(None);
    }

    let text = match std::fs::read_to_string(token_path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(EncoderError::Io(format!("failed to read IPC token file {}: {e}", token_path.display()))),
    };
    let trimmed = text.trim();
    if valid_ipc_token(trimmed) { Ok(Some(trimmed.to_owned())) } else { Ok(None) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_created_persisted_and_owner_only() {
        let dir = tempfile::tempdir().unwrap();
        let first = load_or_create_ipc_token_in(dir.path()).unwrap();
        assert!(valid_ipc_token(&first));
        let second = load_or_create_ipc_token_in(dir.path()).unwrap();
        assert_eq!(first, second);
        assert!(ipc_tokens_equal(&first, &second));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join(IPC_TOKEN_FILE)).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[cfg(unix)]
    #[test]
    fn refuses_group_or_world_readable_token_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let token_path = dir.path().join(IPC_TOKEN_FILE);
        std::fs::write(&token_path, "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef").unwrap();
        std::fs::set_permissions(&token_path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(load_or_create_ipc_token_in(dir.path()).is_err());
    }

    #[test]
    fn validates_lower_hex_tokens_only() {
        let lower = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert!(valid_ipc_token(lower));
        assert!(!valid_ipc_token(&lower.to_ascii_uppercase()));
        assert!(!valid_ipc_token("short"));
        assert!(!ipc_tokens_equal(lower, &lower.replace('0', "1")));
    }
}
