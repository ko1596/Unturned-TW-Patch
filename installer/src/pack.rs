use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};
use zip::ZipArchive;

/// 內嵌壓縮好的繁體中文語系包（由 build.rs 於編譯時自動打包）
static PACK_ZIP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/translation_pack.zip"));

pub const GAME_VERSION: &str = env!("PACK_GAME_VERSION");
pub const PACK_UI_COUNT: &str = env!("PACK_UI_COUNT");
pub const PACK_BUNDLES_COUNT: &str = env!("PACK_BUNDLES_COUNT");
pub const PACK_MAPS_COUNT: &str = env!("PACK_MAPS_COUNT");
pub const PACK_TOTAL_COUNT: &str = env!("PACK_TOTAL_COUNT");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Module {
    Ui,
    Bundles,
    Maps,
    Economy,
}

impl Module {
    #[cfg(test)]
    pub const ALL: [Module; 4] = [Module::Ui, Module::Bundles, Module::Maps, Module::Economy];

    pub fn title(self) -> &'static str {
        match self {
            Module::Ui => "遊戲核心介面",
            Module::Bundles => "物品、槍械、載具與 NPC",
            Module::Maps => "10 張官方地圖翻譯",
            Module::Economy => "Steam 物品庫與造型翻譯",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Module::Ui => "主選單、遊戲內 HUD、設定選單、地圖編輯器與伺服器訊息",
            Module::Bundles => "裝備、建築、中文優先雙語武器（如 毒蛇 (Viper)）、載具、NPC 對話與任務",
            Module::Maps => "10 張官方地圖標題與介紹（PEI、Washington、Russia、Germany 等）",
            Module::Economy => "16,182 項 Steam 造型、武器塗裝、神話特效、寶箱與道具說明（EconInfo.json）",
        }
    }

    pub fn badge_label(self) -> String {
        match self {
            Module::Ui => format!("{PACK_UI_COUNT} 檔"),
            Module::Bundles => format!("{PACK_BUNDLES_COUNT} 檔"),
            Module::Maps => format!("{PACK_MAPS_COUNT} 檔"),
            Module::Economy => "16,182 項".to_string(),
        }
    }

    pub fn from_rel_path(rel: &str) -> Option<Module> {
        if rel == "Localization/Tchinese/EconInfo.json" {
            Some(Module::Economy)
        } else if rel.starts_with("Localization/") {
            Some(Module::Ui)
        } else if rel.starts_with("Bundles/") {
            Some(Module::Bundles)
        } else if rel.starts_with("Maps/") {
            Some(Module::Maps)
        } else {
            None
        }
    }
}

pub struct PackEntry {
    pub module: Module,
    pub rel_path: String,
    pub data: Vec<u8>,
}

/// 讀取內嵌壓縮包中指定模組的全部語系檔案。
pub fn load_entries(selected: &[Module]) -> Result<Vec<PackEntry>, String> {
    let cursor = Cursor::new(PACK_ZIP);
    let mut archive =
        ZipArchive::new(cursor).map_err(|e| format!("無法讀取內嵌漢化包：{e}"))?;
    let mut entries = Vec::new();

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("讀取內嵌檔案失敗：{e}"))?;
        if file.is_dir() {
            continue;
        }
        let rel_path = file.name().replace('\\', "/");
        let Some(module) = Module::from_rel_path(&rel_path) else {
            continue;
        };
        if !selected.contains(&module) {
            continue;
        }
        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data)
            .map_err(|e| format!("解壓縮 {rel_path} 失敗：{e}"))?;
        entries.push(PackEntry {
            module,
            rel_path,
            data,
        });
    }
    Ok(entries)
}
