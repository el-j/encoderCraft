#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde::{Deserialize, Serialize};

/// Supported hardware acceleration backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardwareBackend {
    /// Apple VideoToolbox (macOS / iOS hardware engine).
    VideoToolbox,
    /// NVIDIA NVENC (via CUDA / NVEncode driver).
    Nvenc,
    /// Linux Video Acceleration API (VAAPI).
    Vaapi,
    /// AMD Advanced Media Framework (AMF).
    Amf,
    /// Microsoft Windows Media Foundation (MF).
    MediaFoundation,
    /// No hardware acceleration available (pure-Rust software fallback).
    SoftwareOnly,
}

impl HardwareBackend {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::VideoToolbox => "Apple VideoToolbox (Hardware)",
            Self::Nvenc => "NVIDIA NVENC (Hardware)",
            Self::Vaapi => "Linux VA-API (Hardware)",
            Self::Amf => "AMD AMF (Hardware)",
            Self::MediaFoundation => "Windows Media Foundation (Hardware)",
            Self::SoftwareOnly => "Pure-Rust Software (CPU)",
        }
    }

    pub fn is_hardware(&self) -> bool {
        !matches!(self, Self::SoftwareOnly)
    }
}

/// Returns `true` when this build includes an active native hardware video encoder bridge.
///
/// Currently `false` until native VideoToolbox, NVENC, VA-API, AMF, or Media Foundation encoder
/// bridges are implemented under ADR 0001.
pub fn has_hardware_encoder() -> bool {
    false
}

/// Comprehensive hardware acceleration capabilities report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareCapabilities {
    pub backend: HardwareBackend,
    pub device_name: String,
    #[serde(default)]
    pub detected_gpu_hint: Option<String>,
    pub supports_h264: bool,
    pub supports_hevc: bool,
    pub supports_prores: bool,
    pub supports_av1: bool,
    pub max_width: u32,
    pub max_height: u32,
}

impl Default for HardwareCapabilities {
    fn default() -> Self {
        Self {
            backend: HardwareBackend::SoftwareOnly,
            device_name: HardwareBackend::SoftwareOnly.display_name().into(),
            detected_gpu_hint: None,
            supports_h264: false,
            supports_hevc: false,
            supports_prores: false,
            supports_av1: false,
            max_width: 8192,
            max_height: 8192,
        }
    }
}

/// Detects available platform hardware acceleration capabilities safely.
///
/// Because no native hardware encoder bridges are active in this build yet (ADR 0001), this
/// honestly reports [`HardwareBackend::SoftwareOnly`] while recording any discovered host GPU or
/// media framework hint in [`HardwareCapabilities::detected_gpu_hint`].
pub fn detect_hardware() -> HardwareCapabilities {
    let hint = detect_host_gpu_hint();
    HardwareCapabilities { detected_gpu_hint: hint, ..HardwareCapabilities::default() }
}

fn detect_host_gpu_hint() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        detect_macos_hint()
    }
    #[cfg(target_os = "linux")]
    {
        detect_linux_hint()
    }
    #[cfg(target_os = "windows")]
    {
        detect_windows_hint()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
fn detect_macos_hint() -> Option<String> {
    let model = std::process::Command::new("sysctl")
        .arg("-n")
        .arg("hw.model")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Apple Hardware Engine".to_string());
    Some(format!("Apple VideoToolbox [{model}] detected (native hardware bridge not active in this build)"))
}

#[cfg(target_os = "linux")]
fn detect_linux_hint() -> Option<String> {
    std::path::Path::new("/dev/dri/renderD128")
        .exists()
        .then(|| "Linux VA-API (/dev/dri/renderD128) detected (native hardware bridge not active in this build)".into())
}

#[cfg(target_os = "windows")]
fn detect_windows_hint() -> Option<String> {
    Some("Windows Media Foundation detected (native hardware bridge not active in this build)".into())
}

/// Returns the list of available renderer display names for the current host system.
///
/// Only backends the pipeline can actually invoke are listed (`AGENTS.md` Rule 15).
pub fn available_renderers() -> Vec<String> {
    let caps = detect_hardware();
    let mut renderers = Vec::new();
    if caps.backend.is_hardware() {
        renderers.push(caps.backend.display_name().to_string());
    }
    renderers.push(HardwareBackend::SoftwareOnly.display_name().to_string());
    renderers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_hardware_no_panic() {
        let caps = detect_hardware();
        assert!(!caps.device_name.is_empty());
        assert!(caps.max_width > 0);
        assert!(caps.max_height > 0);
    }

    #[test]
    fn test_available_renderers_lists_at_least_software() {
        let renderers = available_renderers();
        assert!(!renderers.is_empty());
        assert!(renderers.iter().any(|r| r.contains("Software")));
    }

    #[test]
    fn test_detect_hardware_reports_software_until_bridge_exists() {
        assert!(!has_hardware_encoder());
        let caps = detect_hardware();
        assert_eq!(caps.backend, HardwareBackend::SoftwareOnly);
        assert!(!caps.supports_h264 && !caps.supports_hevc && !caps.supports_prores && !caps.supports_av1);
        assert_eq!(available_renderers(), vec![HardwareBackend::SoftwareOnly.display_name().to_string()]);
    }
}
