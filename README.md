# 鴿子特務（Pigeon Agents）非官方繁體中文化

把 Steam 免費遊戲 [Pigeon Agents](https://store.steampowered.com/app/5538620/) 的畫面文字換成繁體中文。玩家自製，跟遊戲作者無關。

## 安裝
1. 到 [Releases](../../releases/latest) 下載 zip，**整包解壓縮**
2. 關掉遊戲，點兩下「安裝.cmd」（會自動找到遊戲）
3. 從 Steam 正常開遊戲

移除：關掉遊戲，點兩下「移除.cmd」。

## 安裝前請先知道
- 會在遊戲資料夾新增 `version.dll` 和 `zh-TW` 資料夾，不修改遊戲原檔，也不改玩法與連線。
- 這是線上對戰遊戲。目前沒看到反作弊，但**不能保證作者以後不會阻擋或處罰外掛模組**，請自行決定要不要用。
- DLL 沒有數位簽章，Windows 或防毒軟體可能會警告。不放心可以看原始碼自己編譯。
- 遊戲更新後新句子可能是英文；如果整個變回英文，請等新版中文化。
- 遇到當機請先移除中文化再試，不要把裝了中文化的當機回報給遊戲作者。
- 地圖編輯器目前大多還是英文。

## 自己編譯
需要 Rust（`x86_64-pc-windows-gnu`）與 Python＋fonttools，步驟見 [DEVELOPMENT.md](DEVELOPMENT.md)。

字型：Noto Sans TC（SIL Open Font License 1.1，見 `fonts/OFL.txt`）。
