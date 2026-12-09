## 安裝

1. 下載下方的 **Unturned-TW-Patch.exe**（單一獨立執行檔，免手動解壓縮）。
2. 關閉遊戲，直接執行 `Unturned-TW-Patch.exe`。
3. 程式會自動找到 Steam 的 Unturned 位置，勾選要套用的項目後按「套用變更」即可。

若你的 Steam 介面語言不是繁體中文，請在 Steam 對 Unturned 按右鍵 →「內容」→「啟動選項」加入 `-Language=Tchinese`（安裝程式內附一鍵複製按鈕）。

詳細說明請看 [README](https://github.com/{{REPO}}#readme)。

## 瀏覽器或 Windows 跳出警告？

這個安裝程式沒有付費的數位簽章，剛發布的版本下載的人還不多，所以 Edge 會顯示「不常下載」，Windows 會顯示「Windows 已保護您的電腦」。這是正常現象，不是病毒：

- **Edge**：在下載提示按「⋯」→「保留」→「顯示更多」→「仍要保留」。
- **Windows**：執行時按「其他資訊」→「仍要執行」。

## 確認檔案沒有被竄改

這個 exe 是由 GitHub Actions 依照本 repo 公開的原始碼自動編譯打包的，不是在任何人的電腦上製作的。

**SHA-256**：`{{SHA256}}`

在 PowerShell 比對：

```powershell
Get-FileHash .\Unturned-TW-Patch.exe -Algorithm SHA256
```

用 [GitHub CLI](https://cli.github.com/) 驗證建置來源證明（確認這個 exe 確實出自本 repo 的 GitHub Actions）：

```sh
gh attestation verify Unturned-TW-Patch.exe -R {{REPO}}
```
