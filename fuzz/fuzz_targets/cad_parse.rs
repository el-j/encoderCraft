#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
#![no_main]

use encodercraft_spatial_io::cad::CadDrawing;
use libfuzzer_sys::fuzz_target;

const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }

    let _ = CadDrawing::from_bytes_auto(data);
    let _ = CadDrawing::from_dwg_bytes(data);
    let _ = CadDrawing::from_dxf_binary(data);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = CadDrawing::from_dxf_ascii(text);
        let _ = CadDrawing::from_hpgl(text);
    }
});
