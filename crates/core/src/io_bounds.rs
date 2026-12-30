//! Bounded whole-file readers preventing out-of-memory allocations on oversized inputs.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::error::EncoderError;

/// Safety cap for text configuration, LUT, and caption files (16 MiB).
pub const MAX_TEXT_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// Safety cap for documents, vector graphics, CAD drawings, 3D meshes, and project files (256 MiB).
pub const MAX_DOCUMENT_OR_PROJECT_BYTES: u64 = 256 * 1024 * 1024;

/// Safety cap for whole-file media buffers such as audio clips and layered images (512 MiB).
pub const MAX_MEDIA_BUFFER_BYTES: u64 = 512 * 1024 * 1024;

/// Reads up to `max_bytes` from `path`, checking file metadata before allocating and bounding
/// the read with `Read::take(max_bytes + 1)` so concurrent file growth cannot bypass the cap.
pub fn read_file_bounded(path: &Path, max_bytes: u64) -> Result<Vec<u8>, EncoderError> {
    let file = File::open(path).map_err(|e| EncoderError::Io(format!("failed to open '{}': {e}", path.display())))?;
    let meta_len = file.metadata().map_err(|e| EncoderError::Io(format!("failed to inspect '{}': {e}", path.display())))?.len();
    if meta_len > max_bytes {
        return Err(EncoderError::Io(format!("file '{}' ({meta_len} bytes) exceeds the {max_bytes}-byte safety limit", path.display())));
    }

    let capacity = usize::try_from(meta_len.min(max_bytes)).unwrap_or(0);
    let mut buf = Vec::with_capacity(capacity);
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| EncoderError::Io(format!("failed to read '{}': {e}", path.display())))?;

    if buf.len() as u64 > max_bytes {
        return Err(EncoderError::Io(format!("file '{}' exceeds the {max_bytes}-byte safety limit", path.display())));
    }
    Ok(buf)
}

/// Reads up to `max_bytes` from `path` and validates that the contents are UTF-8.
pub fn read_to_string_bounded(path: &Path, max_bytes: u64) -> Result<String, EncoderError> {
    let bytes = read_file_bounded(path, max_bytes)?;
    String::from_utf8(bytes).map_err(|e| EncoderError::Io(format!("file '{}' is not valid UTF-8: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_file_within_limit_and_rejects_oversized_file() {
        let dir = std::env::temp_dir().join(format!("encodercraft-io-bounds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ok_path = dir.join("small.txt");
        std::fs::write(&ok_path, b"hello world").unwrap();
        assert_eq!(read_file_bounded(&ok_path, 11).unwrap(), b"hello world");
        assert_eq!(read_to_string_bounded(&ok_path, 11).unwrap(), "hello world");

        let big_path = dir.join("big.bin");
        std::fs::write(&big_path, vec![0xAB; 65]).unwrap();
        let err = read_file_bounded(&big_path, 64).unwrap_err();
        assert!(err.to_string().contains("safety limit"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
