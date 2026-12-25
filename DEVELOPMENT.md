# 開發紀錄

- 遊戲：Rust 自製引擎＋egui/epaint 0.37，文字寫死在 `pigeon.exe`，沒有語言檔（2026-12-25，build 3354）。
- 做法：`version.dll` 代理載入；掛 `GalleyCache::layout_internal`（build 3354 在 RVA 0x163c80，用特徵碼找），排版前換字。輸入框（keep_trailing_whitespace）不換。
- 字型：主字型是 Tahoma（內文 tahoma、標題 tahoma-bold），**Segoe UI 只在沒有 Tahoma 時頂替，不是缺字後備**（v0.1.0 換錯檔所以全是方框）。攔 `CreateFileW`，把 tahoma.ttf／tahomabd.ttf 換成 Noto Sans TC，行高調成跟 Tahoma 一樣（`tools/make_fonts.py`）。用內建 Noto Serif／Consolas 的段落若有中文，排版前改用 Tahoma 字族。
- 特徵碼對不上時完全不動遊戲，`game\zh-TW\zh-TW.log` 會寫原因。
- 翻譯：改 `i18n/*.txt` → `python i18n/build.py` → `cargo build --release` → `sh tools/package.sh`。
- 找漏翻：在 `game\zh-TW\` 放空檔 `collect.on`，沒翻到的文字會寫進 `untranslated.txt`（含聊天內容，別公開）。
- 遊戲更新後先跑：`PIGEON_EXE=...\pigeon.exe cargo test --lib -- --include-ignored`

## 狀態
- 2026-12-25 v0.2.0：字典 1039 條（選單、設定、房間、對戰、進階規則）。主選單、更衣室實機顯示正常；對戰中的文字還沒逐一看過。
- 待辦：對戰實玩後補漏翻、地圖編輯器。
