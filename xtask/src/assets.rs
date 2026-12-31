//! `cargo xtask assets`: verifies committed assets are attributed in `ASSETS.md` and forbids
//! committed font binaries or proprietary preset files (`.epr`).

use std::path::{Path, PathBuf};

const FORBIDDEN_EXTENSIONS: &[&str] = &["ttf", "otf", "woff", "woff2", "ttc", "epr"];
const ASSET_EXTENSIONS: &[&str] = &["svg", "png", "jpg", "jpeg", "webp", "ico", "icns", "tiff", "bmp"];

pub fn check() -> Result<(), String> {
    let assets_md = std::fs::read_to_string("ASSETS.md").map_err(|e| format!("failed to read ASSETS.md: {e}"))?;
    let mut violations = Vec::new();

    // 1. No font binaries or .epr presets anywhere outside target/ and .git/.
    let mut all_files = Vec::new();
    collect_files(Path::new("."), &mut all_files)?;
    for path in &all_files {
        let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
        if FORBIDDEN_EXTENSIONS.contains(&ext.as_str()) {
            violations.push(format!("forbidden binary asset committed: {} (fonts belong in storytold/craft-fonts; no .epr presets)", path.display()));
        }
    }

    // 2. Every visual asset under assets/ and packaging/macos/dmg/ must be covered in ASSETS.md.
    for root in [Path::new("assets"), Path::new("packaging/macos/dmg")] {
        if !root.exists() {
            continue;
        }
        let mut root_files = Vec::new();
        collect_files(root, &mut root_files)?;
        for path in root_files {
            let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
            if !ASSET_EXTENSIONS.contains(&ext.as_str()) {
                continue;
            }
            let rel = path.to_string_lossy().replace('\\', "/");
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let covered = assets_md.contains(&rel)
                || assets_md.contains(file_name)
                || (rel.starts_with("assets/app-icon/hicolor/") && assets_md.contains("hicolor/"));
            if !covered {
                violations.push(format!("asset `{rel}` is not listed in ASSETS.md"));
            }
        }
    }

    if violations.is_empty() {
        println!("Assets check passed ({} files scanned).", all_files.len());
        Ok(())
    } else {
        Err(format!("assets check failed:\n  - {}", violations.join("\n  - ")))
    }
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("failed to read dir entry in {}: {e}", dir.display()))?;
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if matches!(name_str.as_ref(), ".git" | "target" | ".cargo" | "node_modules" | "craft-fonts") {
            continue;
        }
        let ft = entry.file_type().map_err(|e| format!("failed to stat {}: {e}", path.display()))?;
        if ft.is_dir() {
            collect_files(&path, out)?;
        } else if ft.is_file() {
            let stripped = path.strip_prefix(".").unwrap_or(&path);
            out.push(stripped.to_path_buf());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_extension_list_covers_fonts_and_epr() {
        assert!(FORBIDDEN_EXTENSIONS.contains(&"ttf"));
        assert!(FORBIDDEN_EXTENSIONS.contains(&"otf"));
        assert!(FORBIDDEN_EXTENSIONS.contains(&"epr"));
    }
}
