#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
#![no_main]

use encodercraft_image_codecs::layered::LayeredImage;
use libfuzzer_sys::fuzz_target;

const MAX_INPUT_BYTES: usize = 8 * 1024 * 1024;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }

    let _ = LayeredImage::from_bytes_auto(data);
    let _ = LayeredImage::from_psd_bytes(data);
    let _ = LayeredImage::from_photocraft_binary(data);
});
