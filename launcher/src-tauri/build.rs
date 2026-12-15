use std::{env, fs, path::PathBuf};

include!("../../crates/larp-gpu/src/retired_shaders.rs");

fn emit_shipped_shaders() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let shaders_dir = manifest_dir.join("../../shaders/replace");
    println!("cargo:rerun-if-changed=../../crates/larp-gpu/src/retired_shaders.rs");
    println!("cargo:rerun-if-changed={}", shaders_dir.display());

    let mut names: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(&shaders_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let shipped = match ext.to_ascii_lowercase().as_str() {
                "hlsl" => path.with_extension("dxil"),
                "views" | "interface" | "cbvs" | "srvs" | "tsrvs" | "tuavs" => path,
                _ => continue,
            };
            if let Some(name) = shipped.file_name().and_then(|n| n.to_str()) {
                names.push(name.to_ascii_lowercase());
            }
        }
    }
    names.sort();
    names.dedup();

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut code = String::from("pub(crate) const SHIPPED_SHADERS: &[&str] = &[\n");
    for name in &names {
        code.push_str(&format!("    {name:?},\n"));
    }
    code.push_str("];\n");
    code.push_str("pub(crate) const RELEASE_SHADERS: &[&str] = &[\n");
    for name in &names {
        if let Some((stem, _)) = name.rsplit_once('.') && !RETIRED.contains(&stem) {
            code.push_str(&format!("    {name:?},\n"));
        }
    }
    code.push_str("];\n");
    fs::write(out_dir.join("shipped_shaders.rs"), code).unwrap();
    // Diagnostic-only reference manifest. The runtime trusts it only if its
    // aggregate fingerprint matches the existing pinned stock fingerprint.
    // Source-only builds without the verified pack retain the aggregate check.
    use sha2::{Digest, Sha256};
    let stock = manifest_dir.join("../../ci/verified-stock-shaders");
    println!("cargo:rerun-if-changed={}", stock.display());
    let mut expected: Vec<String> = names.into_iter()
        .filter(|name| name.rsplit_once('.').is_some_and(|(stem, _)| !RETIRED.contains(&stem)))
        .collect();
    expected.push("nvidia-od/191ecaed66eea3b1.compute.dxil".into());
    expected.sort_unstable();
    let mut pack = Sha256::new();
    let mut hashes = Vec::new();
    for name in expected {
        let path = stock.join(&name);
        let Ok(bytes) = fs::read(&path) else { break };
        let hash: [u8; 32] = Sha256::digest(bytes).into();
        pack.update(name.as_bytes());
        pack.update([0]);
        pack.update(hash);
        hashes.push((name, hash));
    }
    let mut code = format!("const STOCK_DIAGNOSTIC_FINGERPRINT: &str = \"{:x}\";\n", pack.finalize());
    code.push_str("const STOCK_DIAGNOSTIC_HASHES: &[(&str, [u8; 32])] = &[\n");
    for (name, hash) in hashes {
        code.push_str(&format!("    ({name:?}, {hash:?}),\n"));
    }
    code.push_str("];\n");
    fs::write(out_dir.join("stock_shader_diagnostics.rs"), code).unwrap();
}

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    // Release identity checked by scripts/build-release.ps1 (see apps/larp/build.rs).
    println!("cargo:rerun-if-env-changed=VODKA_BUILD_ID");
    let id = env::var("VODKA_BUILD_ID").ok().filter(|v| !v.is_empty());
    println!("cargo:rustc-env=VODKA_BUILD_ID={}", id.as_deref().unwrap_or("dev"));
    println!("cargo:rerun-if-env-changed=VODKA_SOURCE_COMMIT");
    let commit = env::var("VODKA_SOURCE_COMMIT").unwrap_or_else(|_| "dev".into());
    println!("cargo:rustc-env=VODKA_SOURCE_COMMIT={commit}");
    emit_shipped_shaders();
    tauri_build::build();
}
