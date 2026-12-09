use crate::pack::{self, Module};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const STATE_DIR: &str = ".unturned_tw_patch";
const STATE_FILE: &str = "state.json";
const BACKUP_DIR: &str = "backup";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileRecord {
    pub module: Module,
    pub sha256: String,
    pub backed_up: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PatchState {
    pub installer_version: String,
    pub game_version: String,
    pub files: BTreeMap<String, FileRecord>,
}

#[derive(Debug, Clone, Default)]
pub struct InstallStatus {
    pub ui_installed: bool,
    pub bundles_installed: bool,
    pub maps_installed: bool,
    pub econ_installed: bool,
    pub legacy_detected: bool,
    pub installed_version: Option<String>,
    pub tracked_files: usize,
}

impl InstallStatus {
    pub fn is_installed(&self, module: Module) -> bool {
        match module {
            Module::Ui => self.ui_installed,
            Module::Bundles => self.bundles_installed,
            Module::Maps => self.maps_installed,
            Module::Economy => self.econ_installed,
        }
    }

    pub fn any_installed(&self) -> bool {
        self.ui_installed
            || self.bundles_installed
            || self.maps_installed
            || self.econ_installed
            || self.legacy_detected
    }

    pub fn summary_labels(&self) -> Vec<&'static str> {
        let mut labels = Vec::new();
        if self.ui_installed {
            labels.push("核心介面");
        }
        if self.bundles_installed {
            labels.push("物品與 NPC");
        }
        if self.maps_installed {
            labels.push("官方地圖");
        }
        if self.econ_installed {
            labels.push("Steam 造型");
        }
        labels
    }
}

#[derive(Debug, Clone, Default)]
pub struct SyncSummary {
    pub written: usize,
    pub restored: usize,
    pub removed: usize,
    pub backed_up: usize,
    pub notes: Vec<String>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn state_dir(game: &Path) -> PathBuf {
    game.join(STATE_DIR)
}

fn state_path(game: &Path) -> PathBuf {
    state_dir(game).join(STATE_FILE)
}

fn backup_root(game: &Path) -> PathBuf {
    state_dir(game).join(BACKUP_DIR)
}

fn load_state(game: &Path) -> PatchState {
    let path = state_path(game);
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(game: &Path, state: &PatchState) -> Result<(), String> {
    let dir = state_dir(game);
    if state.files.is_empty() {
        let _ = fs::remove_file(state_path(game));
        let _ = fs::remove_dir_all(&dir);
        return Ok(());
    }
    fs::create_dir_all(&dir).map_err(|e| format!("建立狀態資料夾失敗：{e}"))?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("序列化狀態檔失敗：{e}"))?;
    fs::write(state_path(game), json).map_err(|e| format!("寫入 state.json 失敗：{e}"))
}

fn rel_to_path(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in rel.split('/') {
        if !part.is_empty() {
            p.push(part);
        }
    }
    p
}

/// 檢查遊戲目錄目前的繁體中文安裝狀態。
pub fn inspect_state(game: &Path) -> InstallStatus {
    let state = load_state(game);
    if !state.files.is_empty() {
        let mut status = InstallStatus {
            installed_version: if state.installer_version.is_empty() {
                None
            } else {
                Some(state.installer_version.clone())
            },
            tracked_files: state.files.len(),
            ..Default::default()
        };
        for (rel, rec) in &state.files {
            if rel_to_path(game, rel).is_file() {
                match rec.module {
                    Module::Ui => status.ui_installed = true,
                    Module::Bundles => status.bundles_installed = true,
                    Module::Maps => status.maps_installed = true,
                    Module::Economy => status.econ_installed = true,
                }
            }
        }
        return status;
    }

    // 偵測舊版 .bat 或手動覆蓋安裝的漢化檔
    let legacy_ui = game.join("Localization").join("Tchinese").is_dir();
    InstallStatus {
        legacy_detected: legacy_ui,
        ..Default::default()
    }
}

/// 依照勾選狀態同步套用或還原各模組；`restore_all = true` 時一併清理舊版手動安裝檔。
pub fn sync_modules<F>(
    game: &Path,
    want_ui: bool,
    want_bundles: bool,
    want_maps: bool,
    want_econ: bool,
    restore_all: bool,
    mut on_progress: F,
) -> Result<SyncSummary, String>
where
    F: FnMut(usize, usize, Option<&str>),
{
    let mut state = load_state(game);
    let was_untracked_legacy = state.files.is_empty();
    let mut summary = SyncSummary::default();

    let mut to_apply = Vec::new();
    let mut to_remove_modules = HashSet::new();
    for (module, want) in [
        (Module::Ui, want_ui && !restore_all),
        (Module::Bundles, want_bundles && !restore_all),
        (Module::Maps, want_maps && !restore_all),
        (Module::Economy, want_econ && !restore_all),
    ] {
        if want {
            to_apply.push(module);
        } else {
            to_remove_modules.insert(module);
        }
    }

    let entries = if to_apply.is_empty() {
        Vec::new()
    } else {
        on_progress(0, 1, Some("正在解壓縮內嵌繁體中文語系包……"));
        pack::load_entries(&to_apply)?
    };

    let remove_keys: Vec<String> = state
        .files
        .iter()
        .filter(|(_, rec)| to_remove_modules.contains(&rec.module))
        .map(|(k, _)| k.clone())
        .collect();

    let total_steps = (entries.len() + remove_keys.len()).max(1);
    let mut done = 0usize;

    // 1. 還原／移除未勾選模組的已追蹤檔案
    if !remove_keys.is_empty() {
        on_progress(done, total_steps, Some("正在還原取消勾選的模組……"));
    }
    let bk_root = backup_root(game);
    for rel in remove_keys {
        if let Some(rec) = state.files.remove(&rel) {
            let target = rel_to_path(game, &rel);
            let backup = rel_to_path(&bk_root, &rel);
            if rec.backed_up && backup.is_file() {
                if let Some(parent) = target.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                fs::copy(&backup, &target)
                    .map_err(|e| format!("還原備份檔 {rel} 失敗：{e}"))?;
                let _ = fs::remove_file(&backup);
                summary.restored += 1;
            } else if target.is_file() {
                // 只刪除仍與我們寫入相符、或屬於我們新增的 Tchinese 檔案
                let should_delete = fs::read(&target)
                    .map(|b| sha256_hex(&b) == rec.sha256 || restore_all)
                    .unwrap_or(false);
                if should_delete {
                    fs::remove_file(&target)
                        .map_err(|e| format!("移除檔案 {rel} 失敗：{e}"))?;
                    summary.removed += 1;
                }
            }
        }
        done += 1;
        if done % 40 == 0 || done == total_steps {
            on_progress(done, total_steps, None);
        }
    }

    // 2. 若點「全部還原」且原本為舊版未追蹤的手動／bat 安裝，一併乾淨清除
    if restore_all && was_untracked_legacy {
        let legacy_removed = cleanup_legacy_tchinese(game)?;
        if legacy_removed > 0 {
            summary.removed += legacy_removed;
            summary.notes.push(format!(
                "已一併清理 {legacy_removed} 個舊版或手動安裝的 Tchinese 語系檔"
            ));
        }
    }

    // 3. 若核心介面與造型皆未啟用且 Localization/Tchinese 已空，刪除空資料夾
    if to_remove_modules.contains(&Module::Ui) && to_remove_modules.contains(&Module::Economy) {
        let loc_dir = game.join("Localization").join("Tchinese");
        remove_empty_dirs(&loc_dir);
    }

    // 4. 套用所有勾選的模組
    if !entries.is_empty() {
        on_progress(
            done,
            total_steps,
            Some(&format!("正在寫入 {} 個繁體中文語系檔……", entries.len())),
        );
    }
    for entry in entries {
        let target = rel_to_path(game, &entry.rel_path);
        let new_hash = sha256_hex(&entry.data);
        let prev = state.files.get(&entry.rel_path);

        let mut backed_up = prev.map(|p| p.backed_up).unwrap_or(false);
        if target.is_file() {
            let cur_bytes = fs::read(&target)
                .map_err(|e| format!("讀取既有檔案 {} 失敗：{e}", entry.rel_path))?;
            let cur_hash = sha256_hex(&cur_bytes);
            let is_ours = prev.map(|p| p.sha256 == cur_hash).unwrap_or(false);
            if !is_ours && cur_hash != new_hash {
                let backup = rel_to_path(&bk_root, &entry.rel_path);
                if let Some(parent) = backup.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("建立備份目錄失敗：{e}"))?;
                }
                fs::write(&backup, &cur_bytes)
                    .map_err(|e| format!("備份原檔 {} 失敗：{e}", entry.rel_path))?;
                backed_up = true;
                summary.backed_up += 1;
            }
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "建立目標目錄失敗（若遊戲裝在 Program Files，請以系統管理員身分執行）：{e}"
                )
            })?;
        }
        fs::write(&target, &entry.data).map_err(|e| {
            format!(
                "寫入 {} 失敗（若遊戲裝在 Program Files，請以系統管理員身分執行）：{e}",
                entry.rel_path
            )
        })?;

        state.files.insert(
            entry.rel_path,
            FileRecord {
                module: entry.module,
                sha256: new_hash,
                backed_up,
            },
        );
        summary.written += 1;
        done += 1;
        if done % 40 == 0 || done == total_steps {
            on_progress(done, total_steps, None);
        }
    }

    state.installer_version = env!("CARGO_PKG_VERSION").to_string();
    state.game_version = pack::GAME_VERSION.to_string();
    save_state(game, &state)?;
    on_progress(total_steps, total_steps, Some("操作完成。"));

    Ok(summary)
}

fn cleanup_legacy_tchinese(game: &Path) -> Result<usize, String> {
    let mut removed = 0usize;
    let loc_dir = game.join("Localization").join("Tchinese");
    if loc_dir.is_dir() {
        removed += count_files_recursive(&loc_dir);
        fs::remove_dir_all(&loc_dir)
            .map_err(|e| format!("移除 Localization\\Tchinese 失敗：{e}"))?;
    }
    for folder in ["Bundles", "Maps"] {
        let dir = game.join(folder);
        if dir.is_dir() {
            removed += remove_tchinese_dat_recursive(&dir)?;
        }
    }
    Ok(removed)
}

fn count_files_recursive(dir: &Path) -> usize {
    let mut count = 0;
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                count += count_files_recursive(&p);
            } else if p.is_file() {
                count += 1;
            }
        }
    }
    count
}

fn remove_tchinese_dat_recursive(dir: &Path) -> Result<usize, String> {
    let mut removed = 0;
    let Ok(rd) = fs::read_dir(dir) else {
        return Ok(0);
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            removed += remove_tchinese_dat_recursive(&p)?;
        } else if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.eq_ignore_ascii_case("Tchinese.dat") {
                    fs::remove_file(&p)
                        .map_err(|e| format!("移除 {} 失敗：{e}", p.display()))?;
                    removed += 1;
                }
            }
        }
    }
    Ok(removed)
}

fn remove_empty_dirs(dir: &Path) {
    if !dir.is_dir() {
        return;
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                remove_empty_dirs(&p);
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_game_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("unturned_tw_test_{tag}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Unturned.exe"), b"stub").unwrap();
        dir
    }

    #[test]
    fn embedded_pack_has_all_modules() {
        let all = pack::load_entries(&Module::ALL).unwrap();
        let expected: usize = pack::PACK_TOTAL_COUNT.parse().unwrap();
        assert_eq!(all.len(), expected);
        assert!(all.len() > 2900);
    }

    #[test]
    fn apply_backup_and_restore_roundtrip() {
        let game = make_temp_game_dir("roundtrip");
        // 模擬玩家原本已有一個自訂的 Tchinese 語系檔
        let sample_rel = pack::load_entries(&[Module::Ui]).unwrap()[0].rel_path.clone();
        let existing = rel_to_path(&game, &sample_rel);
        fs::create_dir_all(existing.parent().unwrap()).unwrap();
        fs::write(&existing, b"ORIGINAL_USER_FILE").unwrap();

        // 1. 套用核心介面 + 官方地圖 + Steam 造型（不裝 Bundles）
        let sum = sync_modules(&game, true, false, true, true, false, |_, _, _| {}).unwrap();
        assert!(sum.written > 150);
        assert_eq!(sum.backed_up, 1);

        let st = inspect_state(&game);
        assert!(st.ui_installed);
        assert!(!st.bundles_installed);
        assert!(st.maps_installed);
        assert!(st.econ_installed);
        assert!(game.join("Localization/Tchinese/EconInfo.json").is_file());

        // 2. 取消勾選官方地圖與 Steam 造型並套用 -> 應只保留核心介面
        let sum2 = sync_modules(&game, true, false, false, false, false, |_, _, _| {}).unwrap();
        assert_eq!(
            sum2.removed,
            pack::PACK_MAPS_COUNT.parse::<usize>().unwrap() + 1
        );
        let st2 = inspect_state(&game);
        assert!(st2.ui_installed);
        assert!(!st2.maps_installed);
        assert!(!st2.econ_installed);

        // 3. 全部還原 -> 原先已存在的檔案應完整還原，新增檔案全部移除，狀態資料夾也清除
        let sum3 = sync_modules(&game, false, false, false, false, true, |_, _, _| {}).unwrap();
        assert_eq!(sum3.restored, 1);
        assert_eq!(fs::read(&existing).unwrap(), b"ORIGINAL_USER_FILE");
        assert!(!game.join(STATE_DIR).exists());

        let _ = fs::remove_dir_all(&game);
    }
}

