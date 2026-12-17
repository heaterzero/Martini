// SPDX-License-Identifier: GPL-3.0-or-later
use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"));
    let manifest_path = root.join("src/stock-shaders.sha256");
    let manifest = fs::read_to_string(&manifest_path).expect("stock shader manifest");
    println!("cargo:rerun-if-changed={}", manifest_path.display());
    let mut code = String::from("const STOCK_PACK: &[(&str, &[u8])] = &[\n");
    for line in manifest.lines() {
        let (_, name) = line.split_once("  ").expect("stock shader manifest line");
        // Only simple flat names and the explicitly supported subdirectory.
        // This is checked again by the runtime before any file creation.
        let base = name.strip_prefix("nvidia-od/").unwrap_or(name);
        assert!(!base.is_empty() && base.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.')
            && !base.starts_with('.') && !base.contains(".."), "invalid stock shader filename");
        let relative = format!("/../../ci/verified-stock-shaders/{name}");
        let source = root.join("../../ci/verified-stock-shaders").join(name);
        assert!(source.is_file(), "missing stock shader: {name}");
        println!("cargo:rerun-if-changed={}", source.display());
        code.push_str(&format!(
            "    ({name:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {relative:?}))),\n"
        ));
    }
    code.push_str("];\n");
    fs::write(PathBuf::from(env::var_os("OUT_DIR").expect("output directory")).join("stock_pack.rs"), code)
        .expect("generate embedded stock pack");
    tauri_build::build()
}
