param(
    [string]$TargetDir = ""
)

$Host.UI.RawUI.WindowTitle = "Unturned 繁體中文漢化包 - 一鍵移除"

Write-Host "============================================================" -ForegroundColor Yellow
Write-Host "  Unturned 繁體中文漢化包 - 一鍵移除工具" -ForegroundColor Yellow
Write-Host "============================================================" -ForegroundColor Yellow
Write-Host ""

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
    $detected = Find-UnturnedPath
    if ($detected) {
        Write-Host "偵測到 Unturned 路徑：$detected"
        $ans = Read-Host "是否從此路徑移除漢化包？(輸入 Y 確認，或輸入 N 取消)"
        if ($ans -ne "Y" -and $ans -ne "y") { exit 0 }
        $gameDir = $detected
    } else {
        $gameDir = (Read-Host "請輸入 Unturned 遊戲資料夾路徑").Trim().Trim('"')
    }
}

if (-not (Test-Path (Join-Path $gameDir "Unturned.exe"))) {
    Write-Host "[錯誤] 找不到 '$gameDir\Unturned.exe'！" -ForegroundColor Red
    exit 1
}

$locDir = Join-Path $gameDir "Localization\Tchinese"
if (Test-Path $locDir) { Remove-Item -Recurse -Force $locDir }

$removed = 0
foreach ($folder in @("Bundles", "Maps")) {
    $p = Join-Path $gameDir $folder
    if (Test-Path $p) {
        Get-ChildItem -Path $p -Recurse -Filter "Tchinese.dat" -File | ForEach-Object {
            Remove-Item -Force $_.FullName
            $removed++
        }
    }
}

Write-Host ""
Write-Host "已完整移除繁體中文漢化包（已清除 Localization\Tchinese 與 $removed 個 Tchinese.dat）。" -ForegroundColor Green
Write-Host "Unturned 已恢復為預設英文版。" -ForegroundColor Green
