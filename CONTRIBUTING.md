# 參與貢獻

歡迎協助改進《Unturned》台灣繁體中文翻譯品質與安裝程式！

## 回報翻譯問題

如果你在遊戲中發現錯字、漏翻、顯示跑版或更自然的台灣用語，歡迎直接到 [Issues](../../issues) 回報，建議附上：
- 遊戲內畫面截圖
- 該字串的英文原文（或對應的物品／地圖／選單名稱）
- 你建議的修改譯法

## 直接提交修改（Pull Request）

1. Fork 本專案並修改 `translation/` 下對應的 `.dat` 檔案（請保持 **UTF-8** 編碼，不要更動原本的鍵名與 `{0}`、`{1}` 等佔位符）。
2. 若想修改安裝程式本身，原始碼位於 `installer/`（Rust + GPUI），請先確認本地可通過：
   ```powershell
   cd installer
   cargo test
   cargo build --release
   ```
3. 提交 Pull Request 並簡述修改內容。
