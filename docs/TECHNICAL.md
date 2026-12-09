# 技術說明

本文件說明《Unturned》繁體中文語系檔架構，以及 `installer/`（Rust + GPUI）獨立安裝程式的設計與編譯方式。

## 1. Unturned 原生語系架構

Unturned 原生支援以資料夾／檔名方式載入多國語言，當 Steam 語言設為繁體中文（`tchinese`）或啟動參數帶有 `-Language=Tchinese` 時，遊戲會自動讀取對應的 `Tchinese` 語系檔，缺失的鍵值則回退至英文原檔（`English.dat`）：

| 模組 | 專案路徑 | 數量 | 涵蓋內容 |
|---|---|---:|---|
| 遊戲核心介面 | `translation/Localization/Tchinese/` | 145 檔 | 主選單、HUD、設定介面、地圖編輯器、伺服器訊息 |
| 物品、槍械、載具與 NPC | `translation/Bundles/**/Tchinese.dat` | 2,822 檔 | 物品、中文優先雙語武器與配件（如 `毒蛇 (Viper)`）、建築、載具、NPC 對話與任務、神話特效、樹木與物件 |
| 官方地圖翻譯 | `translation/Maps/*/Tchinese.dat` | 10 檔 | 10 張官方地圖標題（`Name`）與說明（`Description`） |
| Steam 物品庫與造型 | `translation/Localization/Tchinese/EconInfo.json` | 16,182 項 | Steam 造型、武器塗裝、84 種神話特效、寶箱與道具說明（可由 `scripts/generate_econ_tw.js` 重新從遊戲 `EconInfo.bin` 產生） |

因為不覆蓋任何 `English.dat`、執行檔或數值檔，與 VAC 及 BattlEye 完全相容。

## 2. Rust + GPUI 安裝程式架構

安裝程式位於 `installer/`，使用 Rust 與 Zed 的 GPU 加速框架 **GPUI** 開發：

- **`build.rs`（單檔封裝與可重現建置）**：
  - 編譯時遞迴掃描 `translation/`（`Localization`、`Bundles`、`Maps`），依路徑排序並使用固定時間戳記壓縮成 `translation_pack.zip`（Deflate 等級 9，約 80 KB），透過 `include_bytes!` 內嵌進執行檔。
  - 在 Windows 平台透過 `winresource` 嵌入 `assets/icon.ico` 與版本中繼資料。
- **`src/game.rs`（遊戲與環境偵測）**：
  - 依序查詢 `HKCU\Software\Valve\Steam`、`HKLM\SOFTWARE\WOW6432Node\Valve\Steam` 並解析 `steamapps/libraryfolders.vdf`，再掃描常見磁碟機路徑尋找 `Unturned.exe`。
  - 讀取 `HKCU\Software\Valve\Steam\Language` 自動判斷 Steam 介面語言是否為 `tchinese`。
  - 執行操作前透過 `tasklist`（隱藏視窗）檢查 `Unturned.exe` 是否正在執行。
- **`src/patcher.rs`（可逆套用與備份狀態機）**：
  - 於 `<遊戲目錄>/.unturned_tw_patch/state.json` 記錄安裝版本與每個寫入檔案的 SHA-256 與備份旗標。
  - 寫入前若發現目標已存在且非本程式先前寫入的檔案，會先備份至 `.unturned_tw_patch/backup/`。
  - 取消勾選某模組再按「套用變更」時，會還原該模組的備份檔或移除本程式新增的檔案；按「全部還原」則完整清理並移除 `.unturned_tw_patch/`（同時支援清理舊版 `.bat` 或手動覆蓋安裝的殘留檔）。
- **`src/ui.rs`（GPUI 原生介面）**：
  - 所有檔案 I/O 均透過 `cx.background_executor()` 在背景執行緒處理，搭配原子計數器即時更新進度條與捲動式操作日誌，UI 全程不卡頓。

## 3. 開發環境與本地編譯

### 環境需求（Windows）
- Rust 最新穩定版（`x86_64-pc-windows-msvc`）
- Visual Studio Build Tools（需含 **Desktop development with C++** 與 **Windows 10/11 SDK**，GPUI 編譯著色器需要 `fxc.exe`）

### 執行測試與建置
```powershell
cd installer
cargo test
cargo build --release
```

建置完成後的單一可執行檔位於：
```text
installer\target\release\Unturned-TW-Patch.exe
```
