//! `cargo xtask wasm`: checks wasm32 compatibility on core platform-independent crates
//! (`encodercraft-geom`, `encodercraft-color`, `encodercraft-core`). Higher-layer crates and
//! desktop/CLI binaries use native OS I/O, threads, sockets, and hardware bridges and are
//! intentionally excluded from `wasm32-unknown-unknown`.

use std::process::Command;

const WASM_CRATES: &[&str] = &["encodercraft-geom", "encodercraft-color", "encodercraft-core"];

pub fn check() -> Result<(), String> {
    let output = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
        .map_err(|e| format!("failed to query installed rustup targets: {e}"))?;
    let installed = String::from_utf8_lossy(&output.stdout);
    if !installed.lines().any(|l| l.trim() == "wasm32-unknown-unknown") {
        println!("wasm check SKIPPED (target `wasm32-unknown-unknown` is not installed).");
        return Ok(());
    }

    let mut args = vec!["check", "--target", "wasm32-unknown-unknown"];
    for pkg in WASM_CRATES {
        args.push("-p");
        args.push(pkg);
    }

    let status = Command::new("cargo").args(&args).status().map_err(|e| format!("failed to run cargo check for wasm32: {e}"))?;
    if !status.success() {
        return Err("wasm32-unknown-unknown check failed for core crates".into());
    }
    println!("wasm32 check passed for {}.", WASM_CRATES.join(", "));
    Ok(())
}
