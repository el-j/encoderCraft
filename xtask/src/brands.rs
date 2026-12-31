//! `cargo xtask brands`: scans UI code for proprietary competitor feature trademarks
//! (`AGENTS.md` Rule 22). File-format and interoperability names remain permitted.

use std::path::{Path, PathBuf};

/// Proprietary feature-name phrases that should not be used as encoderCraft feature labels.
const PROHIBITED_FEATURE_TERMS: &[&str] =
    &["Creative Cloud", "Dynamic Link", "Mercury Playback", "Smart Rendering", "Adobe Sensei", "Lumetri Color", "Media Core"];

pub fn check() -> Result<(), String> {
    let mut files = Vec::new();
    let ui_src = Path::new("crates/ui-egui/src");
    if ui_src.exists() {
        collect_rs_files(ui_src, &mut files)?;
    }

    let mut violations = Vec::new();
    for path in &files {
        let contents = std::fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        for (line_idx, line) in contents.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            for term in PROHIBITED_FEATURE_TERMS {
                if line.contains(term) {
                    violations.push(format!("{}:{}: prohibited feature trademark `{term}`", path.display(), line_idx + 1));
                }
            }
        }
    }

    if violations.is_empty() {
        println!("Brands check passed ({} UI source files scanned).", files.len());
        Ok(())
    } else {
        Err(format!("brands check failed:\n  - {}", violations.join("\n  - ")))
    }
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("failed to read dir entry in {}: {e}", dir.display()))?;
        let path = entry.path();
        let ft = entry.file_type().map_err(|e| format!("failed to stat {}: {e}", path.display()))?;
        if ft.is_dir() {
            collect_rs_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brands_list_is_non_empty() {
        assert!(!PROHIBITED_FEATURE_TERMS.is_empty());
    }
}
