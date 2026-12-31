#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
#![no_main]

use encodercraft_spatial_io::{alembic, fbx, gltf, obj, ply, step, stl, usdc};
use libfuzzer_sys::fuzz_target;

const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }

    let _ = stl::parse_stl(data);
    let _ = gltf::parse_glb(data);
    let _ = ply::parse_ply_binary(data);
    let _ = fbx::parse_fbx(data);
    let _ = usdc::parse_usdc(data);
    let _ = alembic::parse_alembic(data);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = obj::parse_obj(text);
        let _ = step::parse_step(text);
    }
});
