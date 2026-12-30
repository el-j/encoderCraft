//! Automated directory monitoring and ingest service.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use encodercraft_core::{ClientInfo, CraftJobSpec, EncoderError, JobPriority, SourceDescriptor, StartPolicy};
use encodercraft_presets::{PresetRegistry, evaluate_preset};

use crate::config::{PostProcessAction, WatchFolderConfig};
use crate::settle::probe_file_settled;

/// Deepest sub-folder level a recursive scan descends to.
const MAX_WATCH_DEPTH: usize = 16;
/// Most files one folder scan collects, so a huge tree cannot stall a pass.
const MAX_WATCH_FILES: usize = 100_000;

/// What a file looked like when it was ingested: a file that is unchanged is not ingested again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileFingerprint {
    len: u64,
    modified: Option<SystemTime>,
}

impl FileFingerprint {
    fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Self { len: meta.len(), modified: meta.modified().ok() })
    }
}

/// The files already ingested (path, size and modification time per watch folder).
///
/// Cloning shares the ledger, so callers that build a fresh [`WatchFolderService`] for every scan keep one ledger.
#[derive(Debug, Clone, Default)]
pub struct WatchIngestLedger {
    inner: Arc<Mutex<HashMap<(String, PathBuf), FileFingerprint>>>,
}

impl WatchIngestLedger {
    /// An empty ledger.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<(String, PathBuf), FileFingerprint>> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Number of files remembered.
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// Whether no file is remembered.
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }
}

/// Watch folder manager scanning directories, probing settled files, and preparing job specs.
pub struct WatchFolderService {
    configs: Vec<WatchFolderConfig>,
    preset_registry: PresetRegistry,
    ledger: WatchIngestLedger,
}

impl WatchFolderService {
    /// Creates a new service with the given preset registry.
    pub fn new(preset_registry: PresetRegistry) -> Self {
        Self::with_ledger(preset_registry, WatchIngestLedger::new())
    }

    /// Creates a service that shares `ledger` with earlier and later services, so files are ingested once.
    pub fn with_ledger(preset_registry: PresetRegistry, ledger: WatchIngestLedger) -> Self {
        Self { configs: Vec::new(), preset_registry, ledger }
    }

    /// Registers a watch folder configuration.
    pub fn add_config(&mut self, config: WatchFolderConfig) {
        self.configs.push(config);
    }

    /// Returns a slice of all registered watch folder configurations.
    pub fn configs(&self) -> &[WatchFolderConfig] {
        &self.configs
    }

    /// Scans all active watch folders once and returns the new or changed settled files as jobs ready for submission.
    pub fn scan_once(&self) -> Result<Vec<(String, CraftJobSpec)>, EncoderError> {
        let mut ready_jobs = Vec::new();

        for cfg in &self.configs {
            if !cfg.enabled || !cfg.watch_dir.exists() {
                continue;
            }

            let mut files = Vec::new();
            collect_files(&cfg.watch_dir, cfg, &excluded_dirs(cfg), 0, &mut files);

            // A file that is gone is forgotten, so a new file dropped at the same path is ingested.
            self.ledger.lock().retain(|(id, path), _| id != &cfg.id || path.exists());

            for path in files {
                if !passes_filters(cfg, &path) {
                    continue;
                }
                let key = (cfg.id.clone(), path.clone());
                let Some(before) = FileFingerprint::of(&path) else { continue };
                let previous = self.ledger.lock().get(&key).copied();
                if previous == Some(before) {
                    continue;
                }
                if !matches!(probe_file_settled(&path, cfg.settle_delay_ms), Ok(true)) {
                    continue;
                }
                let Some(settled) = FileFingerprint::of(&path) else { continue };
                if previous == Some(settled) {
                    continue;
                }
                let Ok(mut spec) = self.build_job_for_file(cfg, &path) else { continue };
                if previous.is_some() {
                    // A changed file is a new job; the earlier job keeps its id.
                    spec.job_id = format!("{}-{}", spec.job_id, chrono::Utc::now().timestamp_millis());
                }
                self.ledger.lock().insert(key, settled);
                ready_jobs.push((cfg.id.clone(), spec));
            }
        }

        Ok(ready_jobs)
    }

    /// Builds a `CraftJobSpec` for a settled file using the configured presets.
    pub fn build_job_for_file(&self, cfg: &WatchFolderConfig, file_path: &Path) -> Result<CraftJobSpec, EncoderError> {
        let media_info = encodercraft_source::probe_media_info(file_path)?;
        let file_stem = flat_stem(cfg, file_path);
        let file_stem = file_stem.as_str();

        let targets = if !cfg.targets.is_empty() {
            let mut list = Vec::with_capacity(cfg.targets.len());
            for (idx, target_cfg) in cfg.targets.iter().enumerate() {
                let preset = self
                    .preset_registry
                    .find_by_name(&target_cfg.preset_name)
                    .ok_or_else(|| EncoderError::InvalidJobSpec(format!("preset '{}' not found in registry", target_cfg.preset_name)))?;

                let ext = preset.container.file_extension();
                let out_dir = target_cfg.output_dir.as_ref().unwrap_or(&cfg.output_dir);
                let shares_dir = cfg
                    .targets
                    .iter()
                    .enumerate()
                    .any(|(other_idx, other)| other_idx != idx && other.output_dir.as_ref().unwrap_or(&cfg.output_dir) == out_dir);
                let output_filename = if shares_dir { format!("{file_stem}_{idx}.{ext}") } else { format!("{file_stem}.{ext}") };
                let target_path = out_dir.join(output_filename);
                let target = evaluate_preset(preset, &media_info, target_path)?;
                list.push(target);
            }
            list
        } else {
            let preset = self
                .preset_registry
                .find_by_name(&cfg.preset_name)
                .ok_or_else(|| EncoderError::InvalidJobSpec(format!("preset '{}' not found in registry", cfg.preset_name)))?;
            let ext = preset.container.file_extension();
            let output_filename = format!("{file_stem}.{ext}");
            let target_path = cfg.output_dir.join(output_filename);
            let target = evaluate_preset(preset, &media_info, target_path)?;
            vec![target]
        };

        let job_id = format!("watch-{}-{}", cfg.id, file_stem);

        Ok(CraftJobSpec {
            version: "1.0".into(),
            job_id,
            client_info: ClientInfo {
                app_name: "encoderCraft Watcher".into(),
                app_version: "0.1.0".into(),
                pid: std::process::id(),
                user_notes: Some(format!("Ingested from watch folder: {}", cfg.watch_dir.display())),
            },
            priority: JobPriority::Normal,
            start_policy: StartPolicy::AutoStart,
            source: SourceDescriptor::File { path: file_path.to_path_buf(), start_tick: None, duration_ticks: None, timebase: None },
            targets,
        })
    }

    /// Applies the configured post-processing action to a source file after job completion.
    pub fn handle_post_process(&self, cfg_id: &str, file_path: &Path, success: bool) -> Result<(), EncoderError> {
        let cfg = self
            .configs
            .iter()
            .find(|c| c.id == cfg_id)
            .ok_or_else(|| EncoderError::InvalidJobSpec(format!("unknown watch folder config '{cfg_id}'")))?;

        if !file_path.exists() {
            self.ledger.lock().remove(&(cfg_id.to_owned(), file_path.to_path_buf()));
            return Ok(());
        }

        let forget = |this: &Self| {
            this.ledger.lock().remove(&(cfg_id.to_owned(), file_path.to_path_buf()));
        };

        match &cfg.post_action {
            PostProcessAction::LeaveInPlace => Ok(()),
            PostProcessAction::DeleteSource => {
                if success {
                    std::fs::remove_file(file_path).map_err(|e| EncoderError::Io(format!("failed to delete source file: {e}")))?;
                    forget(self);
                }
                Ok(())
            }
            PostProcessAction::MoveToProcessed(dest_dir) => {
                if success {
                    std::fs::create_dir_all(dest_dir).map_err(|e| EncoderError::Io(format!("failed to create processed dir: {e}")))?;
                    move_file_unique(file_path, dest_dir)?;
                    forget(self);
                }
                Ok(())
            }
            PostProcessAction::MoveToArchive(archive_dir) => {
                if success {
                    let date_str = chrono::Utc::now().format("%Y-%m-%d").to_string();
                    let target_subfolder = archive_dir.join(date_str);
                    std::fs::create_dir_all(&target_subfolder).map_err(|e| EncoderError::Io(format!("failed to create archive subfolder: {e}")))?;
                    move_file_unique(file_path, &target_subfolder)?;
                    forget(self);
                }
                Ok(())
            }
            PostProcessAction::MoveToErrors(err_dir) => {
                if !success {
                    std::fs::create_dir_all(err_dir).map_err(|e| EncoderError::Io(format!("failed to create error dir: {e}")))?;
                    move_file_unique(file_path, err_dir)?;
                    forget(self);
                }
                Ok(())
            }
        }
    }
}

/// The file name stem, prefixed with the sub-folders it sits in below the watch folder (`sub_clip`), so files of
/// the same name in different sub-folders get different job ids and output names.
fn flat_stem(cfg: &WatchFolderConfig, file_path: &Path) -> String {
    let stem = file_path.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
    let prefix: Vec<String> = file_path
        .strip_prefix(&cfg.watch_dir)
        .ok()
        .and_then(Path::parent)
        .map(|rel| rel.components().filter_map(|c| c.as_os_str().to_str()).map(str::to_owned).collect())
        .unwrap_or_default();
    if prefix.is_empty() { stem.to_owned() } else { format!("{}_{stem}", prefix.join("_")) }
}

/// Folders inside the watch folder that are never scanned: the outputs and the post-process destinations.
fn excluded_dirs(cfg: &WatchFolderConfig) -> Vec<PathBuf> {
    let watch = canonical_or_raw(&cfg.watch_dir);
    let mut dirs: Vec<PathBuf> = vec![cfg.output_dir.clone()];
    dirs.extend(cfg.targets.iter().filter_map(|t| t.output_dir.clone()));
    match &cfg.post_action {
        PostProcessAction::MoveToProcessed(d) | PostProcessAction::MoveToErrors(d) | PostProcessAction::MoveToArchive(d) => dirs.push(d.clone()),
        PostProcessAction::LeaveInPlace | PostProcessAction::DeleteSource => {}
    }
    dirs.into_iter().map(|d| canonical_or_raw(&d)).filter(|d| d != &watch && d.starts_with(&watch)).collect()
}

fn canonical_or_raw(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Collects the candidate files of `dir` (recursively when configured), skipping hidden and partial files,
/// excluded folders and symbolic-linked folders.
fn collect_files(dir: &Path, cfg: &WatchFolderConfig, excluded: &[PathBuf], depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if out.len() >= MAX_WATCH_FILES {
            return;
        }
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = entry.file_type() else { continue };
        if file_type.is_dir() {
            if cfg.recursive && depth < MAX_WATCH_DEPTH && !excluded.contains(&canonical_or_raw(&path)) {
                collect_files(&path, cfg, excluded, depth + 1, out);
            }
        } else if (file_type.is_file() || (file_type.is_symlink() && path.is_file())) && !name.ends_with(".partial") && !name.ends_with(".tmp") {
            out.push(path);
        }
    }
}

/// Whether the folder's extension and ignore filters let `path` through.
fn passes_filters(cfg: &WatchFolderConfig, path: &Path) -> bool {
    if !cfg.include_extensions.is_empty() {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let listed =
            cfg.include_extensions.iter().any(|wanted| wanted.trim().trim_start_matches("*.").trim_start_matches('.').eq_ignore_ascii_case(&ext));
        if !listed {
            return false;
        }
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    let relative = path.strip_prefix(&cfg.watch_dir).ok().map(|r| r.to_string_lossy().replace('\\', "/").to_ascii_lowercase()).unwrap_or_default();
    !cfg.ignore_patterns.iter().any(|pattern| {
        let pattern = pattern.trim().to_ascii_lowercase();
        !pattern.is_empty() && (glob_match(&pattern, &name) || glob_match(&pattern, &relative))
    })
}

/// `*` (any run) and `?` (any one character) matching, iterative and bounded by `pattern.len() * text.len()`.
fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p, t));
                p += 1;
            }
            Some(&c) if c == '?' || Some(&c) == text.get(t) => {
                p += 1;
                t += 1;
            }
            _ => match star {
                Some((star_p, star_t)) => {
                    p = star_p + 1;
                    t = star_t + 1;
                    star = Some((star_p, star_t + 1));
                }
                None => return false,
            },
        }
    }
    pattern.get(p..).is_some_and(|rest| rest.iter().all(|&c| c == '*'))
}

/// Moves `src` into `dest_dir` without ever replacing a file there: a taken name gets `_1`, `_2`, ... before its
/// extension. Same-volume moves use a hard link (the kernel refuses to overwrite); across volumes the file is copied
/// to a newly created destination, then the source is removed.
fn move_file_unique(src: &Path, dest_dir: &Path) -> Result<PathBuf, EncoderError> {
    let name = src.file_name().ok_or_else(|| EncoderError::Io(format!("source {} has no file name", src.display())))?;
    let stem = Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = Path::new(name).extension().and_then(|e| e.to_str());
    for attempt in 0..10_000u32 {
        let candidate = if attempt == 0 {
            dest_dir.join(name)
        } else {
            dest_dir.join(match ext {
                Some(ext) => format!("{stem}_{attempt}.{ext}"),
                None => format!("{stem}_{attempt}"),
            })
        };
        match std::fs::hard_link(src, &candidate) {
            Ok(()) => {
                std::fs::remove_file(src).map_err(|e| EncoderError::Io(format!("moved {} but could not remove the source: {e}", src.display())))?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => match OpenOptions::new().write(true).create_new(true).open(&candidate) {
                Ok(mut dest) => {
                    let copied = File::open(src).and_then(|mut source| std::io::copy(&mut source, &mut dest)).and_then(|_| dest.sync_all());
                    drop(dest);
                    if let Err(e) = copied {
                        let _ = std::fs::remove_file(&candidate);
                        return Err(EncoderError::Io(format!("failed to copy {} to {}: {e}", src.display(), candidate.display())));
                    }
                    std::fs::remove_file(src)
                        .map_err(|e| EncoderError::Io(format!("copied {} but could not remove the source: {e}", src.display())))?;
                    return Ok(candidate);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(EncoderError::Io(format!("failed to create {}: {e}", candidate.display()))),
            },
        }
    }
    Err(EncoderError::Io(format!("no free name for {} in {}", src.display(), dest_dir.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn test_watch_service_scan() {
        let dir = tempdir().unwrap();
        let watch_dir = dir.path().join("watch");
        let out_dir = dir.path().join("output");
        let processed_dir = dir.path().join("processed");

        std::fs::create_dir_all(&watch_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        let mut service = WatchFolderService::new(PresetRegistry::default());
        let mut cfg = WatchFolderConfig::new("wf-1", watch_dir.clone(), out_dir, "Match Source - High Bitrate");
        cfg.settle_delay_ms = 100;
        cfg.post_action = PostProcessAction::MoveToProcessed(processed_dir.clone());
        service.add_config(cfg);

        // Place a mock PNG file into the watch directory
        let test_png = watch_dir.join("input.png");
        let mut f = std::fs::File::create(&test_png).unwrap();
        // PNG header
        f.write_all(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();
        f.write_all(&[0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R']).unwrap();
        f.write_all(&16u32.to_be_bytes()).unwrap(); // width
        f.write_all(&16u32.to_be_bytes()).unwrap(); // height
        f.write_all(&[8, 2, 0, 0, 0]).unwrap(); // 8-bit RGB
        f.write_all(&[0, 0, 0, 0]).unwrap(); // CRC
        f.flush().unwrap();
        drop(f);

        let jobs = service.scan_once().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].0, "wf-1");

        // Test post-process move
        service.handle_post_process("wf-1", &test_png, true).unwrap();
        assert!(!test_png.exists());
        assert!(processed_dir.join("input.png").exists());
    }

    #[test]
    fn test_watch_service_multi_target_output_routing() {
        let dir = tempdir().unwrap();
        let watch_dir = dir.path().join("watch_multi");
        let out_dir = dir.path().join("output_main");
        let sub_out_dir = dir.path().join("output_sub");

        std::fs::create_dir_all(&watch_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::create_dir_all(&sub_out_dir).unwrap();

        let mut service = WatchFolderService::new(PresetRegistry::default());
        let mut cfg = WatchFolderConfig::new("wf-multi", watch_dir.clone(), out_dir.clone(), "Match Source - High Bitrate");
        cfg.settle_delay_ms = 100;
        cfg.targets.clear();
        cfg.add_target("Match Source - High Bitrate", None);
        cfg.add_target("YouTube 4K Ultra HD", Some(sub_out_dir.clone()));
        service.add_config(cfg.clone());

        // Place a mock PNG file
        let test_png = watch_dir.join("clip.png");
        let mut f = std::fs::File::create(&test_png).unwrap();
        f.write_all(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();
        f.write_all(&[0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R']).unwrap();
        f.write_all(&16u32.to_be_bytes()).unwrap();
        f.write_all(&16u32.to_be_bytes()).unwrap();
        f.write_all(&[8, 2, 0, 0, 0]).unwrap();
        f.write_all(&[0, 0, 0, 0]).unwrap();
        f.flush().unwrap();
        drop(f);

        let jobs = service.scan_once().unwrap();
        assert_eq!(jobs.len(), 1);
        let (_, spec) = &jobs[0];
        assert_eq!(spec.targets.len(), 2);
        assert_eq!(spec.targets[0].output_path, out_dir.join("clip.mp4"));
        assert_eq!(spec.targets[1].output_path, sub_out_dir.join("clip.mp4"));
    }

    #[test]
    fn test_watch_service_archive_action() {
        let dir = tempdir().unwrap();
        let watch_dir = dir.path().join("watch_arch");
        let out_dir = dir.path().join("out");
        let archive_dir = dir.path().join("archive");

        std::fs::create_dir_all(&watch_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        let mut service = WatchFolderService::new(PresetRegistry::default());
        let mut cfg = WatchFolderConfig::new("wf-arch", watch_dir.clone(), out_dir, "Match Source - High Bitrate");
        cfg.post_action = PostProcessAction::MoveToArchive(archive_dir.clone());
        service.add_config(cfg);

        let test_file = watch_dir.join("done.mov");
        std::fs::write(&test_file, b"content").unwrap();

        service.handle_post_process("wf-arch", &test_file, true).unwrap();
        assert!(!test_file.exists());

        let date_str = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let expected_archived = archive_dir.join(date_str).join("done.mov");
        assert!(expected_archived.exists());
    }

    fn write_tiny_png(path: &Path, extra: &[u8]) {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
        bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R']);
        bytes.extend_from_slice(&16u32.to_be_bytes());
        bytes.extend_from_slice(&16u32.to_be_bytes());
        bytes.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
        bytes.extend_from_slice(extra);
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn leave_in_place_skips_unchanged_file_and_reingests_on_change() {
        let dir = tempdir().unwrap();
        let watch_dir = dir.path().join("watch");
        let out_dir = dir.path().join("out");
        std::fs::create_dir_all(&watch_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        let mut service = WatchFolderService::new(PresetRegistry::default());
        let mut cfg = WatchFolderConfig::new("wf-dedup", watch_dir.clone(), out_dir, "Match Source - High Bitrate");
        cfg.settle_delay_ms = 100;
        service.add_config(cfg);

        let clip = watch_dir.join("clip.png");
        write_tiny_png(&clip, b"v1");

        let first = service.scan_once().unwrap();
        assert_eq!(first.len(), 1);
        let second = service.scan_once().unwrap();
        assert!(second.is_empty(), "unchanged LeaveInPlace file must not be re-ingested");

        write_tiny_png(&clip, b"version-2-modified");
        let third = service.scan_once().unwrap();
        assert_eq!(third.len(), 1);
        assert_ne!(third[0].1.job_id, first[0].1.job_id);
    }

    #[test]
    fn recursive_scan_respects_filters_and_excludes_nested_output_dir() {
        let dir = tempdir().unwrap();
        let watch_dir = dir.path().join("watch");
        let nested_out = watch_dir.join("_encoded");
        let sub_dir = watch_dir.join("reel_a");
        std::fs::create_dir_all(&nested_out).unwrap();
        std::fs::create_dir_all(&sub_dir).unwrap();

        write_tiny_png(&sub_dir.join("keep.png"), b"1");
        write_tiny_png(&sub_dir.join("ignore_me.png"), b"2");
        write_tiny_png(&sub_dir.join("skip.jpg"), b"3");
        write_tiny_png(&nested_out.join("already_encoded.png"), b"4");

        let mut service = WatchFolderService::new(PresetRegistry::default());
        let mut cfg = WatchFolderConfig::new("wf-rec", watch_dir, nested_out, "Match Source - High Bitrate");
        cfg.settle_delay_ms = 100;
        cfg.recursive = true;
        cfg.include_extensions = vec!["png".into()];
        cfg.ignore_patterns = vec!["ignore_*".into()];
        service.add_config(cfg);

        let jobs = service.scan_once().unwrap();
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].1.job_id.contains("reel_a_keep"), "unexpected job_id: {}", jobs[0].1.job_id);
    }

    #[test]
    fn post_process_moves_never_overwrite_existing_files() {
        let dir = tempdir().unwrap();
        let watch_dir = dir.path().join("watch");
        let processed = dir.path().join("processed");
        let errors = dir.path().join("errors");
        let archive = dir.path().join("archive");
        let date_str = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let archive_today = archive.join(&date_str);
        for d in [&watch_dir, &processed, &errors, &archive_today] {
            std::fs::create_dir_all(d).unwrap();
        }

        // Processed
        std::fs::write(processed.join("clip.mov"), b"existing-processed").unwrap();
        let src_p = watch_dir.join("clip.mov");
        std::fs::write(&src_p, b"new-processed").unwrap();

        let mut svc_p = WatchFolderService::new(PresetRegistry::default());
        let mut cfg_p = WatchFolderConfig::new("p", watch_dir.clone(), dir.path().join("o"), "Match Source - High Bitrate");
        cfg_p.post_action = PostProcessAction::MoveToProcessed(processed.clone());
        svc_p.add_config(cfg_p);
        svc_p.handle_post_process("p", &src_p, true).unwrap();
        assert_eq!(std::fs::read(processed.join("clip.mov")).unwrap(), b"existing-processed");
        assert_eq!(std::fs::read(processed.join("clip_1.mov")).unwrap(), b"new-processed");

        // Errors
        std::fs::write(errors.join("clip.mov"), b"existing-error").unwrap();
        let src_e = watch_dir.join("clip.mov");
        std::fs::write(&src_e, b"new-error").unwrap();

        let mut svc_e = WatchFolderService::new(PresetRegistry::default());
        let mut cfg_e = WatchFolderConfig::new("e", watch_dir.clone(), dir.path().join("o"), "Match Source - High Bitrate");
        cfg_e.post_action = PostProcessAction::MoveToErrors(errors.clone());
        svc_e.add_config(cfg_e);
        svc_e.handle_post_process("e", &src_e, false).unwrap();
        assert_eq!(std::fs::read(errors.join("clip.mov")).unwrap(), b"existing-error");
        assert_eq!(std::fs::read(errors.join("clip_1.mov")).unwrap(), b"new-error");

        // Archive
        std::fs::write(archive_today.join("clip.mov"), b"existing-archive").unwrap();
        let src_a = watch_dir.join("clip.mov");
        std::fs::write(&src_a, b"new-archive").unwrap();

        let mut svc_a = WatchFolderService::new(PresetRegistry::default());
        let mut cfg_a = WatchFolderConfig::new("a", watch_dir, dir.path().join("o"), "Match Source - High Bitrate");
        cfg_a.post_action = PostProcessAction::MoveToArchive(archive);
        svc_a.add_config(cfg_a);
        svc_a.handle_post_process("a", &src_a, true).unwrap();
        assert_eq!(std::fs::read(archive_today.join("clip.mov")).unwrap(), b"existing-archive");
        assert_eq!(std::fs::read(archive_today.join("clip_1.mov")).unwrap(), b"new-archive");
    }
}
