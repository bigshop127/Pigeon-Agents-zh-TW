# 開發紀錄

- 遊戲：Rust 自製引擎＋egui/epaint 0.37，文字寫死在 `pigeon.exe`，沒有語言檔（2026-12-25，build 3354）。
- 做法：`version.dll` 代理載入；掛 `GalleyCache::layout_internal`（build 3354 在 RVA 0x163c80，用特徵碼找），排版前換字。輸入框（keep_trailing_whitespace）不換。
- 字型：遊戲字型順序是 Tahoma → Segoe UI；攔 `CreateFileW`，把 segoeui/segoeuib.ttf 換成 Noto Sans TC。
- 特徵碼對不上時完全不動遊戲，`game\zh-TW\zh-TW.log` 會寫原因。
- 翻譯：改 `i18n/*.txt` → `python i18n/build.py` → `cargo build --release` → `sh tools/package.sh`。
- 找漏翻：在 `game\zh-TW\` 放空檔 `collect.on`，沒翻到的文字會寫進 `untranslated.txt`（含聊天內容，別公開）。
- 遊戲更新後先跑：`PIGEON_EXE=...\pigeon.exe cargo test --lib -- --include-ignored`

## 狀態
- 2026-12-25：核心字典 595 條、安裝程式完成；離線測試通過。**還沒開遊戲實測**，未建立遠端 repo、未發 Release。
- 待辦：主選單實測 → 補漏翻（地圖編輯器、圖示裡的字另看）→ 公開 repo＋Release。
