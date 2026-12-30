//! Canonical read/write filesystem root sandboxing for MCP automation (`AGENTS.md` Rule 18).

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use encodercraft_core::EncoderError;
use serde_json::Value;

/// Canonical read and write directory boundaries enforced on all MCP tool calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationRoots {
    read_root: PathBuf,
    write_root: PathBuf,
}

impl AutomationRoots {
    /// Creates an [`AutomationRoots`] sandbox after verifying that both directories exist.
    pub fn new(read_root: impl Into<PathBuf>, write_root: impl Into<PathBuf>) -> Result<Self, EncoderError> {
        let read_root = canonical_root_dir("automation read root", read_root.into())?;
        let write_root = canonical_root_dir("automation write root", write_root.into())?;
        Ok(Self { read_root, write_root })
    }

    /// Returns the canonicalized read root directory.
    pub fn read_root(&self) -> &Path {
        &self.read_root
    }

    /// Returns the canonicalized write root directory.
    pub fn write_root(&self) -> &Path {
        &self.write_root
    }

    /// Validates that `candidate` resolves within the configured read root.
    pub fn check_read(&self, candidate: &Path) -> Result<PathBuf, EncoderError> {
        resolve_within_root(&self.read_root, candidate, "read")
    }

    /// Validates that `candidate` resolves within the configured write root,
    /// rejecting the root directory itself so sibling derivations cannot escape.
    pub fn check_write(&self, candidate: &Path) -> Result<PathBuf, EncoderError> {
        self.check_write_file(candidate)
    }

    /// Validates that a file output `candidate` resolves strictly inside the
    /// configured write root (cannot equal `write_root` itself).
    pub fn check_write_file(&self, candidate: &Path) -> Result<PathBuf, EncoderError> {
        let resolved = resolve_within_root(&self.write_root, candidate, "write")?;
        if resolved == self.write_root {
            return Err(EncoderError::InvalidJobSpec(format!(
                "MCP write file path '{}' must name a file inside '{}', not the root directory itself",
                candidate.display(),
                self.write_root.display()
            )));
        }
        Ok(resolved)
    }

    /// Validates that a directory output `candidate` resolves inside the
    /// configured write root (equality with `write_root` is allowed).
    pub fn check_write_dir(&self, candidate: &Path) -> Result<PathBuf, EncoderError> {
        resolve_within_root(&self.write_root, candidate, "write")
    }

    /// Validates any filesystem paths carried in `encodercraft_execute_command` arguments.
    pub fn check_command_params(&self, command_id: &str, params: &Value) -> Result<(), EncoderError> {
        let mut cloned = params.clone();
        self.sanitize_command_params(command_id, &mut cloned)
    }

    /// Validates and rewrites all filesystem paths in `encodercraft_execute_command`
    /// arguments to canonicalized absolute paths anchored inside the configured roots.
    pub fn sanitize_command_params(&self, command_id: &str, params: &mut Value) -> Result<(), EncoderError> {
        if is_disallowed_mcp_command(command_id) {
            return Err(EncoderError::InvalidJobSpec(format!(
                "command '{command_id}' accesses host state outside automation roots and is not permitted over MCP"
            )));
        }
        if command_id == "preset.export" {
            if let Some(val) = params.get_mut("path") {
                self.sanitize_json_paths(val, PathAccess::WriteFile)?;
            }
            return Ok(());
        }
        if command_id == "media.create_folder" {
            if let Some(val) = params.get_mut("path") {
                self.sanitize_json_paths(val, PathAccess::WriteDir)?;
            }
            return Ok(());
        }
        if command_id == "media.rename_item" {
            for key in ["sourcePath", "source_path", "destinationPath", "destination_path"] {
                if let Some(val) = params.get_mut(key) {
                    self.sanitize_json_paths(val, PathAccess::WriteFile)?;
                }
            }
            return Ok(());
        }
        self.sanitize_value_paths(params)
    }

    fn sanitize_value_paths(&self, value: &mut Value) -> Result<(), EncoderError> {
        let Some(obj) = value.as_object_mut() else {
            if let Some(arr) = value.as_array_mut() {
                for item in arr {
                    self.sanitize_value_paths(item)?;
                }
            }
            return Ok(());
        };

        let mutates_watch_dir = obj_post_action_mutates_source(obj);
        if is_write_post_action_object(obj)
            && let Some(val) = obj.get_mut("path")
        {
            self.sanitize_json_paths(val, PathAccess::WriteDir)?;
            return Ok(());
        }

        for (key, val) in obj.iter_mut() {
            let lower = key.to_ascii_lowercase();
            if is_post_action_key(&lower) {
                self.sanitize_post_action(val)?;
            } else if is_write_file_key(&lower) {
                self.sanitize_json_paths(val, PathAccess::WriteFile)?;
            } else if is_write_dir_key(&lower) {
                self.sanitize_json_paths(val, PathAccess::WriteDir)?;
            } else if is_watch_dir_key(&lower) {
                if mutates_watch_dir {
                    self.sanitize_watch_dir_read_write(val)?;
                } else {
                    self.sanitize_json_paths(val, PathAccess::Read)?;
                }
            } else if is_read_key(&lower) {
                self.sanitize_json_paths(val, PathAccess::Read)?;
            } else {
                self.sanitize_value_paths(val)?;
            }
        }
        Ok(())
    }

    fn sanitize_post_action(&self, value: &mut Value) -> Result<(), EncoderError> {
        let Some(obj) = value.as_object_mut() else {
            return Ok(());
        };
        if let Some(val) = obj.get_mut("path") {
            self.sanitize_json_paths(val, PathAccess::WriteDir)?;
        }
        for (key, val) in obj.iter_mut() {
            let lower = key.to_ascii_lowercase();
            if is_write_dir_key(&lower) {
                self.sanitize_json_paths(val, PathAccess::WriteDir)?;
            }
        }
        Ok(())
    }

    fn sanitize_watch_dir_read_write(&self, value: &mut Value) -> Result<(), EncoderError> {
        if let Value::String(raw) = value
            && !raw.is_empty()
        {
            let path = Path::new(raw.as_str());
            let read_resolved = self.check_read(path)?;
            let write_resolved = self.check_write_dir(path)?;
            if read_resolved != write_resolved {
                return Err(EncoderError::InvalidJobSpec(format!(
                    "watch directory '{}' must resolve identically inside both read and write automation roots when postAction mutates sources",
                    path.display()
                )));
            }
            *raw = write_resolved.to_string_lossy().into_owned();
        }
        Ok(())
    }

    fn sanitize_json_paths(&self, value: &mut Value, access: PathAccess) -> Result<(), EncoderError> {
        match value {
            Value::String(raw) => {
                if !raw.is_empty() {
                    let path = Path::new(raw.as_str());
                    let resolved = match access {
                        PathAccess::Read => self.check_read(path)?,
                        PathAccess::WriteFile => self.check_write_file(path)?,
                        PathAccess::WriteDir => self.check_write_dir(path)?,
                    };
                    *raw = resolved.to_string_lossy().into_owned();
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.sanitize_json_paths(item, access)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PathAccess {
    Read,
    WriteFile,
    WriteDir,
}

fn is_disallowed_mcp_command(command_id: &str) -> bool {
    matches!(
        command_id,
        "preferences.update"
            | "preferences.set_theme"
            | "queue.save_conversion_decision"
            | "media.list_favorites"
            | "media.toggle_favorite"
            | "media.set_favorites"
            | "watch.add_folder"
            | "watch.list_folders"
            | "watch.set_folders"
            | "workspace.get"
            | "workspace.save"
            | "workspace.activate"
            | "workspace.save_as"
            | "workspace.rename"
            | "workspace.reset"
            | "workspace.delete"
            | "keyboard_shortcuts.get"
            | "keyboard_shortcuts.save"
            | "app.log_files"
            | "provider.enable"
            | "provider.disable"
            | "provider.test"
    )
}

fn is_post_action_key(lower: &str) -> bool {
    matches!(lower, "post_action" | "postaction")
}

fn is_watch_dir_key(lower: &str) -> bool {
    matches!(lower, "watch_dir" | "watchdir")
}

fn is_write_post_action_object(obj: &serde_json::Map<String, Value>) -> bool {
    obj.get("action")
        .and_then(Value::as_str)
        .is_some_and(|action| matches!(action.to_ascii_lowercase().as_str(), "movetoprocessed" | "movetoerrors" | "movetoarchive"))
}

fn obj_post_action_mutates_source(obj: &serde_json::Map<String, Value>) -> bool {
    let Some(action_val) = obj.get("postAction").or_else(|| obj.get("post_action")) else {
        return false;
    };
    if let Some(action_obj) = action_val.as_object() {
        if let Some(action_name) = action_obj.get("action").and_then(Value::as_str) {
            return !action_name.eq_ignore_ascii_case("leaveinplace");
        }
        return action_obj
            .keys()
            .any(|key| matches!(key.to_ascii_lowercase().as_str(), "deletesource" | "movetoprocessed" | "movetoerrors" | "movetoarchive"));
    }
    if let Some(action_name) = action_val.as_str() {
        return !action_name.eq_ignore_ascii_case("leaveinplace");
    }
    false
}

fn is_write_file_key(lower: &str) -> bool {
    matches!(lower, "output_path" | "outputpath")
}

fn is_write_dir_key(lower: &str) -> bool {
    matches!(
        lower,
        "output_dir"
            | "outputdir"
            | "archive_dir"
            | "archivedir"
            | "default_output_dir"
            | "defaultoutputdir"
            | "movetoprocessed"
            | "movetoerrors"
            | "movetoarchive"
    )
}

fn is_read_key(lower: &str) -> bool {
    matches!(
        lower,
        "path"
            | "source_path"
            | "sourcepath"
            | "source_paths"
            | "sourcepaths"
            | "clip_paths"
            | "clippaths"
            | "paths"
            | "favorites"
            | "watch_dir"
            | "watchdir"
            | "lut_path"
            | "lutpath"
            | "caption_path"
            | "captionpath"
            | "icc_profile_path"
            | "iccprofilepath"
            | "project_path"
            | "projectpath"
            | "host_cli_path"
            | "hostclipath"
    )
}

fn canonical_root_dir(label: &str, path: PathBuf) -> Result<PathBuf, EncoderError> {
    if path.as_os_str().is_empty() {
        return Err(EncoderError::InvalidJobSpec(format!("{label} cannot be empty")));
    }
    let canonical = std::fs::canonicalize(&path).map_err(|e| EncoderError::InvalidJobSpec(format!("invalid {label} '{}': {e}", path.display())))?;
    if !canonical.is_dir() {
        return Err(EncoderError::InvalidJobSpec(format!("{label} '{}' is not a directory", canonical.display())));
    }
    Ok(canonical)
}

fn resolve_within_root(root: &Path, candidate: &Path, access: &str) -> Result<PathBuf, EncoderError> {
    let raw = candidate.to_string_lossy();
    if candidate.as_os_str().is_empty() || raw.contains('\0') {
        return Err(EncoderError::InvalidJobSpec(format!("invalid empty or null path for MCP {access} access")));
    }
    if candidate.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(EncoderError::InvalidJobSpec(format!(
            "refusing MCP {access} access with '..' traversal outside '{}': '{}'",
            root.display(),
            candidate.display()
        )));
    }

    let anchored = if candidate.is_absolute() { candidate.to_path_buf() } else { root.join(candidate) };
    let mut probe = anchored.clone();
    let mut tail: Vec<OsString> = Vec::new();

    while std::fs::symlink_metadata(&probe).is_err() {
        let Some(name) = probe.file_name().map(ToOwned::to_owned) else {
            return Err(EncoderError::InvalidJobSpec(format!("MCP {access} path '{}' is outside '{}'", candidate.display(), root.display())));
        };
        tail.push(name);
        if !probe.pop() {
            return Err(EncoderError::InvalidJobSpec(format!("MCP {access} path '{}' is outside '{}'", candidate.display(), root.display())));
        }
    }

    let mut resolved = std::fs::canonicalize(&probe).map_err(|e| {
        EncoderError::InvalidJobSpec(format!("MCP {access} path '{}' cannot be resolved inside '{}': {e}", candidate.display(), root.display()))
    })?;
    for segment in tail.iter().rev() {
        resolved.push(segment);
    }

    if !resolved.starts_with(root) {
        return Err(EncoderError::InvalidJobSpec(format!(
            "MCP {access} path '{}' resolves outside allowed root '{}'",
            candidate.display(),
            root.display()
        )));
    }
    Ok(resolved)
}
