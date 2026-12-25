# 鴿子特務 繁體中文化：安裝／移除。只新增 version.dll 和 zh-TW 資料夾，不改遊戲原檔。
param([switch]$Remove, [string]$GameDir)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$mark = 'zh-TW\installed-by-pigeon-zh.txt'

function Find-Game {
    $steam = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).SteamPath
    if (-not $steam) { return $null }
    $libs = @($steam)
    $vdf = Join-Path $steam 'steamapps\libraryfolders.vdf'
    if (Test-Path -LiteralPath $vdf) {
        $libs += [regex]::Matches([IO.File]::ReadAllText($vdf), '"path"\s+"([^"]+)"') | ForEach-Object { $_.Groups[1].Value -replace '\\\\', '\' }
    }
    foreach ($l in $libs) {
        $g = Join-Path $l 'steamapps\common\Pigeon Agents\game'
        if (Test-Path -LiteralPath (Join-Path $g 'pigeon.exe')) { return $g }
    }
}

try {
    if (-not $GameDir) { $GameDir = Find-Game }
    if (-not $GameDir) {
        $GameDir = (Read-Host '找不到遊戲。請貼上 pigeon.exe 所在的資料夾路徑').Trim('"', ' ')
    }
    if (-not (Test-Path -LiteralPath (Join-Path $GameDir 'pigeon.exe'))) { throw "這裡沒有 pigeon.exe：$GameDir" }
    if (Get-Process pigeon -ErrorAction SilentlyContinue) { throw '遊戲正在執行，請先關閉遊戲再試一次。' }

    $dll = Join-Path $GameDir 'version.dll'
    $zh = Join-Path $GameDir 'zh-TW'
    $ours = Test-Path -LiteralPath (Join-Path $GameDir $mark)
    $files = 'NotoSansTC-Regular.ttf', 'NotoSansTC-Bold.ttf', 'OFL.txt', 'zh-TW.tsv'

    if ($Remove) {
        if (-not $ours) { throw '這裡沒有裝過本中文化，沒有東西要移除。' }
        Remove-Item -LiteralPath $dll -Force -ErrorAction SilentlyContinue
        foreach ($f in $files + 'zh-TW.log', 'untranslated.txt', 'collect.on', 'installed-by-pigeon-zh.txt') {
            Remove-Item -LiteralPath (Join-Path $zh $f) -Force -ErrorAction SilentlyContinue
        }
        if (-not (Get-ChildItem -LiteralPath $zh -Force)) { Remove-Item -LiteralPath $zh }
        Write-Host '已移除，遊戲恢復英文。' -ForegroundColor Green
    } else {
        if ((Test-Path -LiteralPath $dll) -and -not $ours) { throw '遊戲資料夾裡已經有別的 version.dll（可能是其他模組），為了安全不覆蓋。' }
        $src = Join-Path $here 'files'
        New-Item -ItemType Directory -Force $zh | Out-Null
        [IO.File]::WriteAllText((Join-Path $GameDir $mark), 'pigeon-zh')
        foreach ($f in $files) { Copy-Item -LiteralPath (Join-Path $src $f) -Destination $zh -Force }
        Copy-Item -LiteralPath (Join-Path $src 'version.dll') -Destination $dll -Force
        Write-Host "安裝完成：$GameDir" -ForegroundColor Green
        Write-Host '從 Steam 正常開遊戲就會是繁體中文。'
    }
} catch {
    Write-Host "沒有完成：$($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
