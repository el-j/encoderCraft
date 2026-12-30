//! Queue state models and atomic filesystem journaling.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use craft_settings::{LegacyFile, Location, OpenOptions, Portable, Probe, Settings, SettingsStore, Source};
use encodercraft_core::{CraftJobSpec, EncoderError, JobStatus};
use serde::{Deserialize, Serialize};

use crate::conversion::ConversionDecision;

static TMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(1);

fn unique_temp_path(target_path: &Path) -> PathBuf {
    let pid = std::process::id();
    let counter = TMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let base_name = target_path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    target_path.with_file_name(format!("{base_name}.{pid}.{counter}.tmp"))
}

#[cfg(unix)]
fn sync_parent_directory(path: &Path) -> Result<(), EncoderError> {
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let directory = File::open(parent).map_err(|e| EncoderError::Io(format!("failed to open parent directory for sync: {e}")))?;
    directory.sync_all().map_err(|e| EncoderError::Io(format!("failed to sync parent directory: {e}")))
}

#[cfg(not(unix))]
fn sync_parent_directory(_path: &Path) -> Result<(), EncoderError> {
    Ok(())
}

/// Snapshot of an individual job in the encoding queue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueuedJob {
    pub spec: CraftJobSpec,
    /// One-time lossy-conversion approvals scoped to this queued job.
    #[serde(default)]
    pub conversion_approvals: Vec<crate::conversion::LossyConversionKey>,
    pub status: JobStatus,
    pub progress_percent: f64,
    pub current_fps: f64,
    #[serde(default)]
    pub target_eta_seconds: Option<u64>,
    pub added_at_unix_ms: u64,
    pub completed_at_unix_ms: Option<u64>,
    pub error_message: Option<String>,
    #[serde(default)]
    pub interrupted_by_crash: bool,
}

impl QueuedJob {
    /// Creates a new queued job instance with default initial state.
    pub fn new(spec: CraftJobSpec) -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);

        Self {
            spec,
            conversion_approvals: Vec::new(),
            status: JobStatus::Queued,
            progress_percent: 0.0,
            current_fps: 0.0,
            target_eta_seconds: None,
            added_at_unix_ms: now,
            completed_at_unix_ms: None,
            error_message: None,
            interrupted_by_crash: false,
        }
    }
}

/// Historical log entry recording an executed transcode job (AME Parity).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp_unix_ms: u64,
    pub job_id: String,
    pub source_name: String,
    pub preset_name: String,
    pub output_path: String,
    pub duration_ms: u64,
    pub status: String,
    pub error: Option<String>,
}

/// User application preferences and defaults (AME Parity).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    /// Schema of the stored file; files written before versioning load as 0 and are migrated.
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default = "default_true")]
    pub auto_start_queue: bool,
    #[serde(default = "default_true")]
    pub play_completion_sound: bool,
    #[serde(default)]
    pub remove_finished_on_exit: bool,
    #[serde(default)]
    pub default_output_dir: Option<std::path::PathBuf>,
    #[serde(default = "default_parallelism")]
    pub max_parallel_jobs: usize,
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Interface language: `"auto"` follows the operating system's, otherwise a craft-i18n locale code (`"ja"`).
    /// A code the build doesn't offer also follows the system's.
    #[serde(default = "default_language")]
    pub language: String,
    /// Shut the computer down after the queue has finished, after a cancellable countdown.
    #[serde(default)]
    pub auto_shutdown: bool,
    /// Start queue automatically when the user is idle for this timeout.
    #[serde(default)]
    pub auto_start_on_idle: bool,
    /// Inactivity minutes before starting the queue automatically.
    #[serde(default = "default_idle_timeout_minutes")]
    pub idle_timeout_minutes: u32,
    /// Automatically increment output file names if a destination file already exists on disk.
    #[serde(default = "default_true")]
    pub increment_output_filename: bool,
    /// Enable watch folder automatic monitoring and transcode triggering.
    #[serde(default = "default_true")]
    pub auto_encode_watch_folders: bool,
    /// Selected hardware / software renderer backend name.
    #[serde(default = "default_renderer")]
    pub selected_renderer: String,
    /// Percentage of GPU VRAM allocated for hardware rendering and texture caching (10..=100).
    #[serde(default = "default_vram_budget_percent")]
    pub vram_budget_percent: u8,
    /// Queue table columns selected by the user.
    #[serde(default = "default_queue_columns")]
    pub queue_visible_columns: Vec<String>,
    /// Use the operating system's title bar instead of the app-drawn one (takes effect on restart).
    #[serde(default)]
    pub system_title_bar: bool,
    /// Persistent allow/deny decisions for exact source-to-target lossy video conversions.
    #[serde(default)]
    pub lossy_conversion_decisions: Vec<ConversionDecision>,
    /// Default audio master sample rate (Hz) for multi-channel export.
    #[serde(default = "default_audio_sample_rate")]
    pub default_audio_sample_rate: u32,
    /// Default audio master channels (1 = Mono, 2 = Stereo, 6 = 5.1 Surround).
    #[serde(default = "default_audio_channels")]
    pub default_audio_channels: u8,
    /// Explicitly enabled out-of-process codec provider identifiers (ADR 0002).
    #[serde(default)]
    pub enabled_providers: std::collections::HashSet<String>,
}

fn default_true() -> bool {
    true
}

fn default_parallelism() -> usize {
    2
}

fn default_idle_timeout_minutes() -> u32 {
    2
}

/// Follow the operating system's language.
fn default_language() -> String {
    "auto".into()
}

/// Follow the operating system's light or dark mode.
fn default_theme() -> String {
    "System".into()
}

fn default_vram_budget_percent() -> u8 {
    80
}

fn default_queue_columns() -> Vec<String> {
    ["source", "inOut", "trimmedLength", "format", "preset", "output", "status"].map(str::to_owned).to_vec()
}

fn default_renderer() -> String {
    "Pure-Rust Software (CPU)".into()
}

fn default_audio_sample_rate() -> u32 {
    48_000
}

fn default_audio_channels() -> u8 {
    2
}

/// Current preferences file schema.
pub const PREFERENCES_SCHEMA_VERSION: u32 = 2;

impl Settings for AppPreferences {
    const APP_ID: &'static str = "encodercraft";
    const FOLDER_NAME: &'static str = "encoderCraft";
    const SCHEMA_VERSION: u32 = PREFERENCES_SCHEMA_VERSION;
}

/// The shared per-user configuration directory used by the desktop app and headless clients.
pub fn default_config_dir() -> Option<std::path::PathBuf> {
    let portable = Portable { markers: AppPreferences::PORTABLE_MARKERS, dir: AppPreferences::PORTABLE_DIR };
    craft_settings::paths::resolve_named(AppPreferences::APP_ID, AppPreferences::FOLDER_NAME, &portable, &Location::Auto, &Probe::default()).dir
}

/// Shared preferences file used for saved conversion decisions.
pub fn default_preferences_path() -> Option<std::path::PathBuf> {
    default_config_dir().map(|dir| dir.join(craft_settings::store::CONFIG_FILE))
}

impl AppPreferences {
    /// Upgrades older files and clamps values a hand-edited file could set out of range.
    pub fn migrate(&mut self) {
        if self.schema_version < PREFERENCES_SCHEMA_VERSION {
            self.schema_version = PREFERENCES_SCHEMA_VERSION;
        }
        self.max_parallel_jobs = self.max_parallel_jobs.clamp(1, 16);
        self.vram_budget_percent = self.vram_budget_percent.clamp(10, 100);
        self.idle_timeout_minutes = self.idle_timeout_minutes.clamp(1, 60);
        if !matches!(self.theme.as_str(), "System" | "Dark" | "Medium Dark" | "Light" | "High Contrast") {
            self.theme = default_theme();
        }
        if self.language.trim().is_empty() {
            self.language = default_language();
        }
    }
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            schema_version: PREFERENCES_SCHEMA_VERSION,
            auto_start_queue: true,
            play_completion_sound: true,
            remove_finished_on_exit: false,
            default_output_dir: None,
            max_parallel_jobs: 2,
            theme: default_theme(),
            language: default_language(),
            auto_shutdown: false,
            auto_start_on_idle: false,
            idle_timeout_minutes: 2,
            increment_output_filename: true,
            auto_encode_watch_folders: true,
            selected_renderer: default_renderer(),
            vram_budget_percent: default_vram_budget_percent(),
            queue_visible_columns: default_queue_columns(),
            system_title_bar: false,
            lossy_conversion_decisions: Vec::new(),
            default_audio_sample_rate: default_audio_sample_rate(),
            default_audio_channels: default_audio_channels(),
            enabled_providers: std::collections::HashSet::new(),
        }
    }
}

/// Persistent snapshot of the queue state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueueJournal {
    pub version: u32,
    pub active_parallelism: usize,
    pub jobs: Vec<QueuedJob>,
    #[serde(default)]
    pub log_entries: Vec<LogEntry>,
}

impl Default for QueueJournal {
    fn default() -> Self {
        Self { version: 1, active_parallelism: 2, jobs: Vec::new(), log_entries: Vec::new() }
    }
}

/// Atomically saves the queue journal using a temporary file and rename.
/// On Unix, syncs the containing directory after the rename; newly created ancestor
/// directories and filesystems without durable sync are not covered by this guarantee.
pub fn save_journal_atomic(journal_path: &Path, journal: &QueueJournal) -> Result<(), EncoderError> {
    if let Some(parent) = journal_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| EncoderError::Io(format!("failed to create journal directory: {e}")))?;
    }

    let tmp_path = unique_temp_path(journal_path);
    let json_bytes = serde_json::to_vec_pretty(journal).map_err(|e| EncoderError::Internal(format!("failed to serialize queue journal: {e}")))?;

    let write_res = (|| -> Result<(), EncoderError> {
        let mut tmp_file = File::create(&tmp_path).map_err(|e| EncoderError::Io(format!("failed to create temp journal: {e}")))?;
        tmp_file.write_all(&json_bytes).map_err(|e| EncoderError::Io(format!("failed to write temp journal: {e}")))?;
        tmp_file.sync_all().map_err(|e| EncoderError::Io(format!("failed to sync temp journal: {e}")))?;
        std::fs::rename(&tmp_path, journal_path).map_err(|e| EncoderError::Io(format!("failed to atomically commit journal: {e}")))?;
        sync_parent_directory(journal_path)?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }

    write_res
}

/// Removes orphaned `.{output_name}.{pid}.{seq}.partial` staged temp files left by a crashed encode.
pub fn cleanup_staged_partials_for_job(spec: &CraftJobSpec) {
    for target in &spec.targets {
        let Some(output_name) = target.output_path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        let parent = match target.output_path.parent() {
            Some(dir) if !dir.as_os_str().is_empty() => dir,
            _ => Path::new("."),
        };
        let prefix = format!(".{output_name}.");
        let Ok(entries) = std::fs::read_dir(parent) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(&prefix) && name.ends_with(".partial") && entry.file_type().is_ok_and(|t| t.is_file()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Loads the queue journal from disk, recovering from interrupted jobs if necessary.
pub fn load_journal(journal_path: &Path) -> Result<QueueJournal, EncoderError> {
    if !journal_path.exists() {
        return Ok(QueueJournal::default());
    }

    let file = File::open(journal_path).map_err(|e| EncoderError::Io(format!("failed to open queue journal: {e}")))?;
    let mut journal: QueueJournal =
        serde_json::from_reader(file).map_err(|e| EncoderError::Internal(format!("failed to deserialize queue journal: {e}")))?;

    // Crash recovery: clean orphaned partial outputs, mark the job as interrupted, and requeue it.
    for job in &mut journal.jobs {
        if matches!(job.status, JobStatus::Processing) {
            cleanup_staged_partials_for_job(&job.spec);
            job.status = JobStatus::Queued;
            job.interrupted_by_crash = true;
            job.progress_percent = 0.0;
            job.current_fps = 0.0;
            job.target_eta_seconds = None;
            job.error_message = Some("Interrupted by unexpected process exit; partial temp outputs cleaned and reset to Queued".into());
        }
    }

    Ok(journal)
}

fn parse_legacy_preferences(
    inputs: &[craft_settings::migrate::LegacyInput<'_>],
) -> Result<(AppPreferences, Vec<craft_settings::SectionError>), String> {
    let bytes = match inputs.first() {
        Some(Ok(Some(bytes))) => *bytes,
        Some(Err(error)) => return Err(error.to_string()),
        None | Some(Ok(None)) => return Err("legacy preferences file not found".into()),
    };
    let mut preferences: AppPreferences = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    preferences.migrate();
    Ok((preferences, Vec::new()))
}

/// The canonical `config.toml` path for a preferences path from current or older callers.
pub fn preferences_config_path(prefs_path: &Path) -> PathBuf {
    if prefs_path.file_name().is_some_and(|name| name == craft_settings::store::CONFIG_FILE) {
        prefs_path.to_path_buf()
    } else {
        prefs_path.with_file_name(craft_settings::store::CONFIG_FILE)
    }
}

fn preferences_options(prefs_path: &Path) -> Result<OpenOptions<AppPreferences>, EncoderError> {
    let config_path = preferences_config_path(prefs_path);
    let dir = config_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| EncoderError::Io("preferences path has no configuration directory".into()))?
        .to_path_buf();
    let legacy_path = if prefs_path == config_path { dir.join("preferences.json") } else { prefs_path.to_path_buf() };
    Ok(OpenOptions::new(Location::Dir(dir)).legacy(vec![LegacyFile { paths: vec![legacy_path], parse: parse_legacy_preferences }]))
}

fn preference_messages(report: &craft_settings::LoadReport) -> Vec<String> {
    let mut messages = Vec::new();
    if let Some(moved) = &report.broken_moved_to {
        messages.push(format!("A damaged preferences file was moved to {}.", moved.display()));
    }
    if let Some(reason) = &report.read_only {
        messages.push(format!("Preferences are read-only: {reason}."));
    }
    if let Source::Legacy(path) = &report.source {
        messages.push(format!("Preferences were imported from {}.", path.display()));
    }
    if !report.section_errors.is_empty() {
        messages.push(format!("{} invalid preference values were reset to their defaults.", report.section_errors.len()));
    }
    messages.extend(report.warning.iter().cloned());
    messages
}

fn log_preferences_report(report: &craft_settings::LoadReport) {
    for message in preference_messages(report) {
        log::warn!("{message}");
    }
}

/// Loads application preferences through `craft-settings`. Missing or damaged files recover to
/// defaults; a legacy `preferences.json` is imported once and left in place for rollback.
pub fn load_preferences(prefs_path: &Path) -> Result<AppPreferences, EncoderError> {
    let (mut store, report) = SettingsStore::open_with(preferences_options(prefs_path)?);
    log_preferences_report(&report);
    let mut preferences = store.get().clone();
    preferences.migrate();
    store.set(preferences.clone());
    if let Err(error) = store.flush() {
        log::warn!("could not persist recovered preferences: {error}");
    }
    Ok(store.get().clone())
}

/// Atomically saves application preferences through `craft-settings`.
pub fn save_preferences_atomic(prefs_path: &Path, prefs: &AppPreferences) -> Result<(), EncoderError> {
    let (mut store, report) = SettingsStore::open_with(preferences_options(prefs_path)?);
    log_preferences_report(&report);
    let mut next = prefs.clone();
    next.migrate();
    store.set(next);
    store.flush().map_err(|error| EncoderError::Io(format!("failed to save preferences: {error}")))
}

#[cfg(test)]
mod prefs_tests {
    use super::*;

    #[test]
    fn unversioned_file_is_migrated_and_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.json");
        std::fs::write(&path, r#"{"max_parallel_jobs":99,"theme":"Neon","auto_start_queue":false}"#).unwrap();
        let p = load_preferences(&path).unwrap();
        assert_eq!(p.schema_version, PREFERENCES_SCHEMA_VERSION);
        assert_eq!(p.max_parallel_jobs, 16);
        assert_eq!(p.theme, "System");
        assert_eq!(p.language, "auto", "a file from before the language setting follows the system language");
        assert!(!p.auto_start_queue);
        assert!(p.lossy_conversion_decisions.is_empty());
    }

    #[test]
    fn preferences_round_trip_uses_toml_and_recovers_corruption() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let p = AppPreferences { max_parallel_jobs: 4, queue_visible_columns: vec!["source".into(), "status".into()], ..AppPreferences::default() };
        save_preferences_atomic(&path, &p).unwrap();
        assert_eq!(load_preferences(&path).unwrap(), p);
        std::fs::write(&path, "[broken").unwrap();
        assert_eq!(load_preferences(&path).unwrap(), AppPreferences::default());
        assert!(std::fs::read_dir(dir.path()).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().starts_with("config.broken-")));
        assert!(path.exists(), "the damaged config is replaced by recoverable defaults");
    }

    #[test]
    fn current_toml_values_are_still_migrated_and_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            r#"schema_version = 2
max_parallel_jobs = 99
theme = "Neon"
language = ""
vram_budget_percent = 0
"#,
        )
        .unwrap();

        let preferences = load_preferences(&path).unwrap();
        assert_eq!(preferences.max_parallel_jobs, 16);
        assert_eq!(preferences.vram_budget_percent, 10);
        assert_eq!(preferences.theme, "System");
        assert_eq!(preferences.language, "auto");
        assert_eq!(load_preferences(&path).unwrap(), preferences);
    }

    #[test]
    fn preferences_import_legacy_json_and_preserve_conversion_decisions() {
        let dir = tempfile::tempdir().unwrap();
        let legacy_path = dir.path().join("preferences.json");
        let prefs = AppPreferences {
            theme: "Light".into(),
            lossy_conversion_decisions: vec![crate::conversion::ConversionDecision {
                key: crate::conversion::LossyConversionKey {
                    source_pixel_format: "yuv422p10le".into(),
                    source_bit_depth: 10,
                    source_color_space: encodercraft_color::ColorSpaceTag::REC709,
                    source_has_alpha: false,
                    target_pixel_format: encodercraft_color::PixelFormat::Yuv420p,
                    target_color: encodercraft_core::ColorTag::Bt709,
                },
                allowed: true,
            }],
            ..AppPreferences::default()
        };
        std::fs::write(&legacy_path, serde_json::to_vec_pretty(&prefs).unwrap()).unwrap();

        let config_path = dir.path().join("config.toml");
        assert_eq!(load_preferences(&config_path).unwrap(), prefs);
        assert!(legacy_path.exists(), "an older build can still read the legacy file");
        assert!(config_path.exists(), "the imported preferences are persisted as TOML");
    }

    #[test]
    fn a_damaged_legacy_file_does_not_block_recovery_or_later_saves() {
        let dir = tempfile::tempdir().unwrap();
        let legacy_path = dir.path().join("preferences.json");
        let config_path = dir.path().join("config.toml");
        std::fs::write(&legacy_path, "{broken").unwrap();

        assert_eq!(load_preferences(&config_path).unwrap(), AppPreferences::default());
        assert_eq!(std::fs::read(&legacy_path).unwrap(), b"{broken");
        assert!(config_path.exists());

        save_preferences_atomic(&config_path, &AppPreferences { theme: "Light".into(), ..AppPreferences::default() }).unwrap();
        assert_eq!(load_preferences(&config_path).unwrap().theme, "Light");
    }

    #[test]
    fn preference_migration_preserves_supported_themes() {
        for theme in ["System", "Dark", "Medium Dark", "Light", "High Contrast"] {
            let mut preferences = AppPreferences { theme: theme.into(), schema_version: 1, ..AppPreferences::default() };
            preferences.migrate();
            assert_eq!(preferences.theme, theme);
            assert_eq!(preferences.schema_version, PREFERENCES_SCHEMA_VERSION);
        }
    }

    #[test]
    fn preference_migration_turns_an_empty_language_back_into_auto() {
        for blank in ["", "  "] {
            let mut p = AppPreferences { language: blank.into(), ..AppPreferences::default() };
            p.migrate();
            assert_eq!(p.language, "auto", "{blank:?} follows the system language");
        }
        let mut p = AppPreferences { language: "ja".into(), ..AppPreferences::default() };
        p.migrate();
        assert_eq!(p.language, "ja", "a chosen language is kept");
    }

    #[test]
    fn preference_migration_clamps_vram_and_workers() {
        let mut p = AppPreferences { max_parallel_jobs: 99, vram_budget_percent: 5, ..AppPreferences::default() };
        p.migrate();
        assert_eq!(p.max_parallel_jobs, 16);
        assert_eq!(p.vram_budget_percent, 10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use encodercraft_core::{ClientInfo, ContainerType, JobPriority, OutputTarget, SourceDescriptor, StartPolicy};
    use std::path::PathBuf;
    use tempfile::tempdir;

    #[cfg(unix)]
    #[test]
    fn parent_directory_sync_handles_relative_paths_and_reports_errors() {
        assert!(sync_parent_directory(Path::new("queue.json")).is_ok());
        let dir = tempdir().unwrap();
        let path = dir.path().join("missing").join("queue.json");
        assert!(matches!(sync_parent_directory(&path), Err(EncoderError::Io(_))));
    }

    #[test]
    fn test_atomic_journal_roundtrip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("queue-journal.json");

        let spec = CraftJobSpec {
            version: "1.0".into(),
            job_id: "job-1".into(),
            client_info: ClientInfo { app_name: "test".into(), app_version: "1.0".into(), pid: 100, user_notes: None },
            priority: JobPriority::Normal,
            start_policy: StartPolicy::AutoStart,
            source: SourceDescriptor::File { path: PathBuf::from("in.mov"), start_tick: None, duration_ticks: None, timebase: None },
            targets: vec![OutputTarget {
                target_id: "t1".into(),
                output_path: PathBuf::from("out.mp4"),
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

        let mut journal = QueueJournal::default();
        journal.jobs.push(QueuedJob::new(spec));

        save_journal_atomic(&path, &journal).unwrap();
        assert!(path.exists());

        let loaded = load_journal(&path).unwrap();
        assert_eq!(loaded.jobs.len(), 1);
        assert_eq!(loaded.jobs[0].spec.job_id, "job-1");
    }
}
