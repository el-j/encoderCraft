#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
#![no_main]

use encodercraft_audio_dsp::session::DawSession;
use encodercraft_pipeline::project::{MotionProject, TimelineProject};
use libfuzzer_sys::fuzz_target;

const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }

    let _ = MotionProject::from_aep(data);
    let _ = MotionProject::from_effectcraft_binary(data);
    let _ = TimelineProject::from_prproj(data);
    let _ = TimelineProject::from_filmcraft_binary(data);
    let _ = DawSession::from_soundcraft_binary(data);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = DawSession::from_sesx_xml(text);
    }
});
