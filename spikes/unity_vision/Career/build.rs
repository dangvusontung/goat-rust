use std::{env, fs, path::PathBuf};
fn main() {
    let src = PathBuf::from("../../../../goat-mobile-core/crates/goat-bridge/src");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Compile the same DTOs and sessions as Flutter, adding serialization only to this build.
    for part in ["api", "pitch_history", "pitch_fixture", "weekly_session"] {
        let file = src.join(format!("{part}.rs"));
        println!("cargo:rerun-if-changed={}", file.display());
        let code = fs::read_to_string(file)
            .unwrap()
            .replace("#[flutter_rust_bridge::frb(sync)]", "")
            .replace("pub struct ", "#[derive(serde::Serialize)]\npub struct ");
        fs::write(out.join(format!("{part}.rs")), code).unwrap();
    }
    fs::write(
        out.join("modules.rs"),
        "pub mod api; mod pitch_history; mod pitch_fixture; mod weekly_session;",
    )
    .unwrap();
}
