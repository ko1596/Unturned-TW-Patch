use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const GAME_DIR_NAME: &str = "Unturned";
const GAME_EXE: &str = "Unturned.exe";

/// 驗證指定路徑是否為有效的 Unturned 遊戲根目錄。
pub fn is_game_dir(path: &Path) -> bool {
    path.join(GAME_EXE).is_file()
}

/// 自動搜尋 Steam 安裝的 Unturned 路徑（依序檢查 Registry、libraryfolders.vdf 與常見磁碟機路徑）。
pub fn find_game() -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut push_unique = |p: PathBuf| {
        let key = p.to_string_lossy().to_lowercase();
        if seen.insert(key) {
            roots.push(p);
        }
    };

    for steam in steam_roots() {
        for lib in steam_libraries(&steam) {
            push_unique(lib);
        }
    }

    // 常見磁碟機路徑 fallback（C: ~ Z:）
    for letter in b'C'..=b'Z' {
        let drive = format!("{}:\\", letter as char);
        let drive_path = PathBuf::from(&drive);
        if !drive_path.exists() {
            continue;
        }
        for sub in [
            r"Program Files (x86)\Steam",
            r"Program Files\Steam",
            "SteamLibrary",
            "Steam",
            r"Games\Steam",
        ] {
            let cand = drive_path.join(sub);
            if cand.exists() {
                push_unique(cand);
            }
        }
    }

    for root in roots {
        let game = root.join("steamapps").join("common").join(GAME_DIR_NAME);
        if is_game_dir(&game) {
            return Some(game);
        }
    }
    None
}

fn steam_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

        let candidates = [
            (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
            (HKEY_CURRENT_USER, r"Software\Valve\Steam", "InstallPath"),
            (
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\WOW6432Node\Valve\Steam",
                "InstallPath",
            ),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
        ];
        for (hive, subkey, value) in candidates {
            if let Ok(key) = RegKey::predef(hive).open_subkey(subkey) {
                if let Ok(val) = key.get_value::<String, _>(value) {
                    let normalized = val.replace('/', "\\");
                    let p = PathBuf::from(normalized);
                    if p.exists() {
                        out.push(p);
                    }
                }
            }
        }
    }
    let default = PathBuf::from(r"C:\Program Files (x86)\Steam");
    if default.exists() {
        out.push(default);
    }
    out
}

fn steam_libraries(steam_root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam_root.to_path_buf()];
    let vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
    let Ok(content) = fs::read_to_string(&vdf) else {
        return libs;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("\"path\"") {
            let rest = rest.trim();
            if let Some(stripped) = rest.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                let path_str = stripped.replace("\\\\", "\\");
                let p = PathBuf::from(path_str);
                if p.exists() {
                    libs.push(p);
                }
            }
        }
    }
    libs
}

/// 讀取 Steam 目前設定的介面語言（例如 "tchinese"、"english"、"schinese"）。
pub fn detect_steam_language() -> Option<String> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
            if let Ok(lang) = key.get_value::<String, _>("Language") {
                if !lang.trim().is_empty() {
                    return Some(lang.trim().to_lowercase());
                }
            }
        }
    }
    None
}

/// 檢查 Unturned.exe 目前是否正在執行。
pub fn game_running() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let output = Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq Unturned.exe", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(out) = output {
            let stdout = String::from_utf8_lossy(&out.stdout).to_lowercase();
            return stdout.contains("unturned.exe");
        }
    }
    false
}
