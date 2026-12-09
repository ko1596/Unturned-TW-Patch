# Unturned 台灣繁體中文漢化補丁

對應《Unturned》**3.26.3.16** 的完整台灣繁體中文漢化包，附 **Rust + GPUI 原生獨立安裝程式**（單一 `.exe`，免手動解壓縮與覆蓋檔案）。

## 內容特色

- **完整涵蓋 2,978 個語系檔**：包含遊戲核心介面（145 檔）、物品／槍械／建築／服裝／載具／NPC 對話與任務／神話特效／樹木／物件（2,822 檔）、10 張官方地圖標題與說明（10 檔），以及 **Steam 物品庫／造型翻譯**（`EconInfo.json`，涵蓋 16,182 項造型、武器塗裝、神話特效與寶箱）。
- **全面台灣繁體中文潤飾**：統一台灣用語，修正舊版錯字、機翻腔與格式佔位符錯誤。
- **全武器與配件「中文優先」雙語命名**：全部 60 把槍械及對應彈匣、瞄具與藍圖採中文優先＋括號英文（例如 `毒蛇 (Viper)`、`碎心者 (Heartbreaker)`、`鷹火 (Eaglefire)`），閱讀流暢同時方便下 `/give` 指令與查攻略。
- **安全相容 VAC 與 BattlEye**：僅新增 Unturned 官方原生支援的 `Tchinese` 語系檔，完全不覆蓋英文原檔（`English.dat`），也不修改執行檔或任何遊戲數值／DLL。
- **GPUI 原生獨立安裝程式**：
  - 自動讀取 Steam 登錄檔與 `libraryfolders.vdf` 偵測 `Unturned.exe` 路徑，並支援手動瀏覽選擇。
  - 模組化安裝（核心介面／物品與 NPC／官方地圖／Steam 物品庫與造型），**勾選＝套用、取消勾選＝單獨還原**，並附「全部還原」。
  - 寫入前自動備份既有的 `Tchinese` 檔案並記錄 SHA-256 狀態，確保 100% 可逆。
  - 自動偵測 Steam 介面語言，若非繁體中文會主動提示並提供 `-Language=Tchinese` 一鍵複製。

## 安裝

1. 在 Steam 安裝《Unturned》。
2. 到 [Releases](../../releases) 下載 **`Unturned-TW-Patch.exe`** 並執行。
3. 程式會自動找到 Unturned 安裝位置；勾選要套用的項目，按下「套用變更」即可完成。

請先關閉遊戲再執行安裝或還原。

### 安裝後進入遊戲還是英文？

請確認你的 Steam 介面語言為「繁體中文」。如果 Steam 使用英文或其他語言，請在 Steam 對《Unturned》按右鍵 → **內容** → **一般** → **啟動選項** 填入：

```text
-Language=Tchinese
```

（安裝程式內也已提供一鍵複製按鈕。）

### 瀏覽器或 Windows 跳出警告？

安裝程式沒有付費的數位簽章，剛發布的版本下載的人還不多，因此可能會看到警告，這是正常現象：

- **Edge 顯示「不常下載」**：在下載提示按「⋯」→「保留」→「顯示更多」→「仍要保留」。
- **Windows 顯示「Windows 已保護您的電腦」**：按「其他資訊」→「仍要執行」。

想確認檔案安全的話：每個版本的 exe 都是由 GitHub Actions 依照本 repo 公開的原始碼自動編譯打包，Release 頁面附有 SHA-256 校驗碼與 GitHub 建置來源證明（Build Provenance），可以用以下指令驗證：

```sh
gh attestation verify Unturned-TW-Patch.exe -R ko1596/Unturned-TW-Patch
```

也可以依照 [技術說明](docs/TECHNICAL.md) 自行從原始碼編譯。

### 備用安裝方式（不使用 `.exe`）

如果你偏好直接用腳本或手動複製：
- 執行 `scripts/install.ps1`（自動偵測路徑並安裝 `translation/` 下的語系檔）或 `scripts/uninstall.ps1` 移除。
- 或將 `translation/` 內的 `Bundles`、`Localization`、`Maps` 三個資料夾直接合併複製到 Unturned 根目錄。

## 常見問題

**Q：會不會被 VAC 或 BattlEye 鎖帳號？**  
A：不會。本補丁僅新增 Unturned 官方原生支援的 `Tchinese` 語系檔，完全不更動執行檔、DLL 或數值檔。

**Q：Steam 更新或驗證遊戲完整性後需要重裝嗎？**  
A：一般情況下不會刪除額外新增的 `Tchinese` 檔，但若遊戲版本更新有新增字串，建議下載新版安裝程式重新點一次「套用變更」即可無痛更新。

**Q：如何移除漢化包？**  
A：打開 `Unturned-TW-Patch.exe` 按「全部還原」，即可還原至安裝前的原版狀態（若有舊版自訂 `Tchinese` 檔也會自動還原備份）。

## 開發文件

- [技術說明](docs/TECHNICAL.md)：Unturned 語系檔架構、Rust + GPUI 安裝程式設計、備份與還原機制、本地編譯步驟。
- [參與貢獻](CONTRIBUTING.md)：回報錯字／譯文建議或提交 Pull Request。

## 授權與聲明

- 程式碼（`installer/`、`scripts/`）：[MIT License](LICENSE)。
- 譯文（`translation/`）：非商業粉絲繁體中文翻譯，詳見 [NOTICE.md](NOTICE.md)。
- 《Unturned》© Smartly Dressed Games。本專案與 Smartly Dressed Games 無官方關聯。
- 本漢化補丁免費提供，禁止販售。
