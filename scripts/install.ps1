param(
    [string]$PackRoot = (Join-Path (Split-Path -Parent $PSScriptRoot) "translation"),
    [string]$TargetDir = ""
)

$Host.UI.RawUI.WindowTitle = "Unturned 3.26.3.16 繁體中文漢化包 - 一鍵安裝"

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "  Unturned 3.26.3.16 台灣繁體中文漢化包 - 一鍵安裝工具" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host ""

$PackRoot = (Resolve-Path $PackRoot).Path
if (-not (Test-Path (Join-Path $PackRoot "Localization\Tchinese"))) {
    Write-Host "[錯誤] 找不到 Localization\Tchinese 資料夾！" -ForegroundColor Red
    Write-Host "請先將整個 ZIP 壓縮檔「完整解壓縮」後，再執行本安裝檔。" -ForegroundColor Yellow
    exit 1
}

function Find-UnturnedPath {
    $roots = New-Object System.Collections.Generic.List[string]
    $steamReg = (Get-ItemProperty -Path "HKCU:\Software\Valve\Steam" -ErrorAction SilentlyContinue).SteamPath
    if ($steamReg) {
        $sp = $steamReg -replace '/', '\'
        $roots.Add($sp)
        $vdf = Join-Path $sp "steamapps\libraryfolders.vdf"
        if (Test-Path $vdf) {
            foreach ($line in (Get-Content $vdf -ErrorAction SilentlyContinue)) {
                if ($line -match '"path"\s+"([^"]+)"') {
                    $roots.Add(($matches[1] -replace '\\\\', '\'))
                }
            }
        }
    }
    foreach ($drv in (Get-PSDrive -PSProvider FileSystem)) {
        $r = $drv.Root
        foreach ($sub in @("Program Files (x86)\Steam", "Program Files\Steam", "SteamLibrary", "Steam", "Games\Steam")) {
            $roots.Add((Join-Path $r $sub))
        }
    }
    foreach ($rt in ($roots | Select-Object -Unique)) {
        $cand = Join-Path $rt "steamapps\common\Unturned"
        if (Test-Path (Join-Path $cand "Unturned.exe")) {
            return $cand
        }
    }
    return $null
}

$gameDir = $TargetDir
if (-not $gameDir) {
    Write-Host "正在自動搜尋 Unturned 安裝位置..."
    $detected = Find-UnturnedPath
    if ($detected) {
        Write-Host "已自動偵測到 Unturned 路徑：" -ForegroundColor Green
        Write-Host "  $detected"
        Write-Host ""
        $ans = Read-Host "是否安裝到此路徑？(直接按 Enter 確認，或輸入 N 手動指定路徑)"
        if ($ans -ne "N" -and $ans -ne "n") {
            $gameDir = $detected
        }
    }
}

if (-not $gameDir) {
    Write-Host ""
    Write-Host "請手動輸入或將 Unturned 遊戲資料夾拖曳至此視窗後按 Enter：" -ForegroundColor Yellow
    Write-Host "（例如 C:\Program Files (x86)\Steam\steamapps\common\Unturned）"
    $gameDir = (Read-Host "Unturned 路徑").Trim().Trim('"')
}

if (-not (Test-Path (Join-Path $gameDir "Unturned.exe"))) {
    Write-Host ""
    Write-Host "[錯誤] 找不到 '$gameDir\Unturned.exe'！" -ForegroundColor Red
    Write-Host "請確認輸入的是 Unturned 的遊戲根目錄（裡面要有 Unturned.exe）。" -ForegroundColor Yellow
    exit 1
}

Write-Host ""
Write-Host "正在安裝繁體中文語系檔至：$gameDir" -ForegroundColor Cyan
Write-Host "（僅寫入 Tchinese 語系檔，不會覆蓋英文原檔或遊戲程式，請稍候...）"

try {
    $copied = 0
    foreach ($folder in @("Localization", "Maps", "Bundles")) {
        $srcFolder = Join-Path $PackRoot $folder
        if (-not (Test-Path $srcFolder)) { continue }
        $files = Get-ChildItem -Path $srcFolder -Recurse -File
        foreach ($f in $files) {
            $rel = $f.FullName.Substring($PackRoot.Length).TrimStart('\')
            $dst = Join-Path $gameDir $rel
            $dstParent = Split-Path -Parent $dst
            if (-not (Test-Path $dstParent)) {
                New-Item -ItemType Directory -Force -Path $dstParent | Out-Null
            }
            Copy-Item -Path $f.FullName -Destination $dst -Force
            $copied++
        }
    }
    Write-Host ""
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host "  安裝完成！共寫入 $copied 個繁體中文語系檔。" -ForegroundColor Green
    Write-Host "  現在可以啟動 Unturned 遊玩繁體中文版了！" -ForegroundColor Green
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host ""
    Write-Host "提醒：若你的 Steam 介面不是繁體中文，請在 Steam 對 Unturned" -ForegroundColor Yellow
    Write-Host "      按右鍵 → 內容 → 啟動選項 加入： -Language=Tchinese" -ForegroundColor Yellow
    Write-Host ""
} catch {
    Write-Host ""
    Write-Host "[錯誤] 寫入檔案失敗：$($_.Exception.Message)" -ForegroundColor Red
    Write-Host "若遊戲裝在 C:\Program Files，請對「一鍵安裝漢化包.bat」按右鍵 →「以系統管理員身分執行」再試一次。" -ForegroundColor Yellow
    exit 1
}
