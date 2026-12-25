//! Pigeon Agents 繁體中文化。
//! 以 version.dll 的名字被遊戲載入，只做兩件事：
//!   1. 介面排版文字前，把英文換成中文（epaint GalleyCache::layout_internal）
//!   2. 遊戲讀 Segoe UI 當後備字型時，改給它有中文字的 Noto Sans TC
//! 不改 pigeon.exe 檔案，不碰連線、玩法、存檔。
pub mod dict;
#[cfg(windows)]
mod hook;
#[cfg(windows)]
mod proxy;
