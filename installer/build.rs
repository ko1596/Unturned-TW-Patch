use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

const GAME_VERSION: &str = "3.26.3.16";

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo_root = manifest_dir
        .parent()
        .expect("installer must be inside repo root");
    let translation_dir = repo_root.join("translation");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    println!("cargo:rerun-if-changed={}", translation_dir.display());
    println!(
        "cargo:rerun-if-changed={}",
        repo_root.join("assets").join("bg_unturned.jpg").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        repo_root.join("assets").join("fonts").display()
    );
    println!("cargo:rustc-env=PACK_GAME_VERSION={GAME_VERSION}");

    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let mut ui_count = 0usize;
    let mut bundles_count = 0usize;
    let mut maps_count = 0usize;
    let mut has_econ = false;

    for top in ["Localization", "Bundles", "Maps"] {
        let dir = translation_dir.join(top);
        if !dir.exists() {
            panic!("找不到語系資料夾：{}", dir.display());
        }
        for entry in WalkDir::new(&dir).into_iter().filter_map(Result::ok) {
            if entry.file_type().is_file() {
                let rel = entry
                    .path()
                    .strip_prefix(&translation_dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                match top {
                    "Localization" => {
                        if rel == "Localization/Tchinese/EconInfo.json" {
                            has_econ = true;
                        } else {
                            ui_count += 1;
                        }
                    }
                    "Bundles" => bundles_count += 1,
                    "Maps" => maps_count += 1,
                    _ => {}
                }
                files.push((rel, entry.into_path()));
            }
        }
    }

    // Deterministic order + fixed timestamp for reproducible builds
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let zip_path = out_dir.join("translation_pack.zip");
    let zip_file = File::create(&zip_path).expect("failed to create embedded zip");
    let mut zip = ZipWriter::new(zip_file);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(9))
        .last_modified_time(DateTime::from_date_and_time(2026, 3, 16, 0, 0, 0).unwrap());

    for (rel, full_path) in &files {
        zip.start_file(rel, options)
            .expect("failed to start zip entry");
        let bytes = fs::read(full_path).expect("failed to read translation file");
        zip.write_all(&bytes).expect("failed to write zip entry");
    }
    zip.finish().expect("failed to finalize zip");

    println!("cargo:rustc-env=PACK_UI_COUNT={ui_count}");
    println!("cargo:rustc-env=PACK_BUNDLES_COUNT={bundles_count}");
    println!("cargo:rustc-env=PACK_MAPS_COUNT={maps_count}");
    println!("cargo:rustc-env=PACK_ECON_INCLUDED={has_econ}");
    println!("cargo:rustc-env=PACK_TOTAL_COUNT={}", files.len());

    #[cfg(target_os = "windows")]
    embed_windows_resources(repo_root);
}

#[cfg(target_os = "windows")]
fn embed_windows_resources(repo_root: &Path) {
    let icon_path = repo_root.join("assets").join("icon.ico");
    println!("cargo:rerun-if-changed={}", icon_path.display());

    let mut res = winresource::WindowsResource::new();
    if icon_path.exists() {
        res.set_icon(icon_path.to_str().unwrap());
    }
    res.set("FileDescription", "Unturned 台灣繁體中文漢化安裝程式");
    res.set("ProductName", "Unturned 台灣繁體中文漢化安裝程式");
    res.set("CompanyName", "ko1596");
    res.set("OriginalFilename", "Unturned-TW-Patch.exe");
    res.set("InternalName", "Unturned-TW-Patch");
    res.set("LegalCopyright", "Copyright (c) 2026 ko1596 (MIT License)");
    res.set(
        "Comments",
        "Unturned 3.26.3.16 台灣繁體中文漢化安裝程式 · https://github.com/ko1596/Unturned-TW-Patch",
    );
    if let Err(err) = res.compile() {
        println!("cargo:warning=winresource compile skipped: {err}");
    }
}
