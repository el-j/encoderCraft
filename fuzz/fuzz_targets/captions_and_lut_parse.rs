#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
#![no_main]

use encodercraft_color::lut::{Lut1D, Lut3D};
use encodercraft_pipeline::captions::CaptionTrack;
use libfuzzer_sys::fuzz_target;

const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }

    for ext in ["srt", "vtt", "ass", "scc", "mcc", "ttml", "stl"] {
        let _ = CaptionTrack::from_bytes(data, Some(ext));
    }
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = Lut1D::parse_cube(text);
        let _ = Lut3D::parse_auto(text);
        let _ = Lut3D::parse_cube(text);
        let _ = Lut3D::parse_3dl(text);
        let _ = Lut3D::parse_look(text);
    }
});
