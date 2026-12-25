use crate::dict::Dict;
use core::arch::naked_asm;
use core::ffi::c_void;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

type H = *mut c_void;
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> H;
    fn GetModuleFileNameW(h: H, b: *mut u16, n: u32) -> u32;
    fn VirtualProtect(p: *mut c_void, n: usize, new: u32, old: *mut u32) -> i32;
    fn VirtualAlloc(p: *mut c_void, n: usize, t: u32, prot: u32) -> *mut c_void;
    fn FlushInstructionCache(h: H, p: *const c_void, n: usize) -> i32;
    fn GetCurrentProcess() -> H;
    fn GetProcessHeap() -> H;
    fn HeapAlloc(h: H, f: u32, n: usize) -> *mut u8;
    fn HeapFree(h: H, f: u32, p: *mut u8) -> i32;
    fn CreateFileW(p: *const u16, a: u32, s: u32, sa: *mut c_void, d: u32, f: u32, t: H) -> H;
    fn DisableThreadLibraryCalls(h: H) -> i32;
}

struct State {
    dir: PathBuf,
    dict: Dict,
    cache: Mutex<HashMap<String, Option<String>>>,
    collect: Option<Mutex<(std::fs::File, HashSet<String>)>>,
}
static STATE: OnceLock<State> = OnceLock::new();
static OFF: AtomicBool = AtomicBool::new(false);
static mut TRAMPOLINE: usize = 0;
static mut SELF: usize = 0;

fn log(s: &str) {
    if let Some(st) = STATE.get() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(st.dir.join("zh-TW.log")) {
            let _ = writeln!(f, "{s}");
        }
    }
}

// ───────── 遊戲結構（epaint 0.37，欄位位置由特徵碼一併確認）─────────
#[repr(C)]
struct Job {
    text_cap: usize,
    text_ptr: *mut u8,
    text_len: usize,
    _sec_cap: usize,
    sec_ptr: *mut u8,
    sec_len: usize,
    _wrap: [u8; 0x1c],
    _opts: [u8; 3],
    keep_trailing_whitespace: u8,
}
const _: () = assert!(core::mem::offset_of!(Job, keep_trailing_whitespace) == 0x4f);
const SEC_SIZE: usize = 0x80;
const SEC_START: usize = 0x68;
/// 段落開頭就是 FontFamily：0=Proportional 1=Monospace 2=Name(Arc<str>)，後兩格是 Arc 指標與長度
type Family = [usize; 3];

/// 遊戲實際用過的 Tahoma 字族（粗體、一般）。只借用看過的，才不會指到不存在的字族讓 egui 出錯。
static BOLD: Mutex<Option<Family>> = Mutex::new(None);
static REGULAR: Mutex<Option<Family>> = Mutex::new(None);

unsafe fn family_name<'a>(f: &'a Family) -> &'a [u8] {
    match f[0] {
        2 if f[1] != 0 && f[2] < 64 => core::slice::from_raw_parts((f[1] + 16) as *const u8, f[2]),
        _ => b"",
    }
}

unsafe fn arc_inc(f: &Family) {
    (*(f[1] as *const std::sync::atomic::AtomicUsize)).fetch_add(1, Relaxed);
}

fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x2e80..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xffef | 0x20000..=0x3ffff))
}

/// 只有 Tahoma 字族換成了有中文的字型；其他字族（內建 Noto Serif、Consolas）遇到中文就改用 Tahoma
unsafe fn fix_families(j: &mut Job) {
    let Ok(text) = core::str::from_utf8(core::slice::from_raw_parts(j.text_ptr, j.text_len)) else { return };
    for i in 0..j.sec_len {
        let sec = j.sec_ptr.add(i * SEC_SIZE);
        let fam = &mut *(sec as *mut Family);
        let slot = match family_name(fam) {
            b"tahoma" => Some(&REGULAR),
            b"tahoma-bold" => Some(&BOLD),
            _ => None,
        };
        if let Some(slot) = slot {
            if let Ok(mut g) = slot.lock() {
                if g.is_none() {
                    arc_inc(fam); // 我們自己留一份，永遠不釋放
                    *g = Some(*fam);
                }
            }
            continue;
        }
        let [a, b] = *(sec.add(SEC_START) as *const [usize; 2]);
        if fam[0] > 2 || !text.get(a..b).is_some_and(has_cjk) {
            continue;
        }
        let serif = family_name(fam) != b"consolas" && fam[0] != 1;
        let get = |m: &Mutex<Option<Family>>| m.lock().ok().and_then(|g| *g);
        let new = if serif { get(&BOLD).or_else(|| get(&REGULAR)) } else { get(&REGULAR) };
        let Some(new) = new else { continue };
        arc_inc(&new);
        if fam[0] == 2 {
            // 放掉原本那份；字族名稱遊戲自己還留著，所以不會是最後一份
            (*(fam[1] as *const std::sync::atomic::AtomicUsize)).fetch_sub(1, std::sync::atomic::Ordering::Release);
        }
        *fam = new;
    }
}

impl State {
    fn tr(&self, s: &str) -> Option<String> {
        let mut c = self.cache.lock().ok()?;
        if let Some(v) = c.get(s) {
            return v.clone();
        }
        let v = self.dict.translate(s);
        if v.is_none() {
            if let Some(m) = &self.collect {
                if let Ok(mut g) = m.lock() {
                    if s.bytes().any(|b| b.is_ascii_alphabetic()) && g.1.insert(s.to_owned()) {
                        let l = s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t");
                        let _ = writeln!(g.0, "{l}");
                    }
                }
            }
        }
        if c.len() > 20000 {
            c.clear();
        }
        c.insert(s.to_owned(), v.clone());
        v
    }
}

unsafe extern "system" fn on_layout(job: *mut Job, top_level: u8) {
    if top_level != 1 || OFF.load(Relaxed) {
        return; // 內層逐段排版：外層已經換過了
    }
    let ok = std::panic::catch_unwind(|| {
        let j = &mut *job;
        translate_job(j);
        if STATE.get().is_some() && j.text_len != 0 && j.text_len <= 8192 && j.sec_len != 0 && j.sec_len <= 256 {
            fix_families(j);
        }
    });
    if ok.is_err() {
        OFF.store(true, Relaxed);
        log("替換文字時出錯，已自動停用中文化");
    }
}

unsafe fn translate_job(j: &mut Job) {
    let Some(st) = STATE.get() else { return };
    // 輸入框會保留行尾空白；玩家打的字不能換，否則游標會錯位
    if j.keep_trailing_whitespace != 0 || j.text_len == 0 || j.text_len > 8192 || j.sec_len == 0 || j.sec_len > 256 {
        return;
    }
    let Ok(text) = core::str::from_utf8(core::slice::from_raw_parts(j.text_ptr, j.text_len)) else { return };
    let range = |i: usize| j.sec_ptr.add(i * SEC_SIZE + SEC_START) as *mut [usize; 2];

    // 段落必須首尾相接涵蓋整串，否則不動
    let mut at = 0;
    for i in 0..j.sec_len {
        let [a, b] = *range(i);
        if a != at || b < a || !text.is_char_boundary(b.min(j.text_len)) || b > j.text_len {
            return;
        }
        at = b;
    }
    if at != j.text_len {
        return;
    }

    let mut ranges = Vec::with_capacity(j.sec_len);
    let out;
    if j.sec_len == 1 {
        let Some(z) = st.tr(text) else { return };
        ranges.push([0, z.len()]);
        out = z;
    } else {
        // 多種樣式的文字：各段分開翻，保留每段的顏色與字級
        let mut o = String::new();
        let mut hit = false;
        for i in 0..j.sec_len {
            let [a, b] = *range(i);
            let s = o.len();
            match st.tr(&text[a..b]) {
                Some(z) => {
                    hit = true;
                    o.push_str(&z)
                }
                None => o.push_str(&text[a..b]),
            }
            ranges.push([s, o.len()]);
        }
        if !hit {
            return;
        }
        out = o;
    }
    // 遊戲用 Rust 系統配置器（行程堆），換上同一個堆的記憶體，之後由遊戲自己釋放
    let heap = GetProcessHeap();
    let p = HeapAlloc(heap, 0, out.len());
    if p.is_null() {
        return;
    }
    core::ptr::copy_nonoverlapping(out.as_ptr(), p, out.len());
    let (old, cap) = (j.text_ptr, j.text_cap);
    j.text_ptr = p;
    j.text_cap = out.len();
    j.text_len = out.len();
    for (i, r) in ranges.iter().enumerate() {
        *range(i) = *r;
    }
    if cap != 0 {
        HeapFree(heap, 0, old);
    }
}

/// 進入點：rcx=self rdx=fonts r8=job xmm3=ppp [rsp+28h]=allow_split_paragraphs
#[unsafe(naked)]
unsafe extern "system" fn entry() {
    naked_asm!(
        "push rcx", "push rdx", "push r8", "push r9",
        "sub rsp, 0x38",                    // 進來時 rsp%16=8；4 個 push + 0x38 → 對齊
        "movups [rsp + 0x20], xmm3",
        "mov rcx, r8",
        "movzx edx, byte ptr [rsp + 0x80]", // 0x28 + 4*8 + 0x38
        "call {f}",
        "movups xmm3, [rsp + 0x20]",
        "add rsp, 0x38",
        "pop r9", "pop r8", "pop rdx", "pop rcx",
        "jmp qword ptr [rip + {t}]",
        f = sym on_layout, t = sym TRAMPOLINE,
    )
}

// ───────── 安裝 ─────────
unsafe fn sections(base: *const u8) -> Vec<([u8; 8], usize, usize)> {
    let pe = base.add(*(base.add(0x3c) as *const u32) as usize);
    let n = *(pe.add(6) as *const u16) as usize;
    let first = pe.add(24 + *(pe.add(20) as *const u16) as usize);
    (0..n)
        .map(|i| {
            let s = first.add(i * 40);
            (*(s as *const [u8; 8]), *(s.add(12) as *const u32) as usize, *(s.add(8) as *const u32) as usize)
        })
        .collect()
}

/// 找 layout_internal。條件要全部成立才動手，任何一項不符就放棄（維持英文）。
unsafe fn find_layout(base: *const u8) -> Result<*mut u8, &'static str> {
    let secs = sections(base);
    let get = |n: &[u8]| secs.iter().find(|s| s.0.starts_with(n)).copied();
    let (_, tv, tn) = get(b".text\0").ok_or("沒有 .text")?;
    let (_, pv, pn) = get(b".pdata").ok_or("沒有 .pdata")?;
    let text = core::slice::from_raw_parts(base.add(tv), tn);
    // and eax,7FFFFFFFh / cmp eax,7F7FFFFFh ＝ max_width.is_finite()，前面是從 job+3Ch 載入
    const FIN: [u8; 10] = [0x25, 0xff, 0xff, 0xff, 0x7f, 0x3d, 0xff, 0xff, 0x7f, 0x7f];
    let mut found = Vec::new();
    for i in 16..tn - 16 {
        if text[i] == 0x25 && text[i..].starts_with(&FIN) {
            let w = &text[i - 12..i];
            if w.windows(4).any(|x| x[0] == 0x0f && x[1] == 0x6e && x[2] & 0xc0 == 0x40 && x[3] == 0x3c) {
                found.push(i);
            }
        }
    }
    let mut hits = Vec::new();
    for at in found {
        let rva = (tv + at) as u32;
        let pd = core::slice::from_raw_parts(base.add(pv) as *const [u32; 3], pn / 12);
        let Some(f) = pd.iter().find(|f| f[0] <= rva && rva < f[1]) else { continue };
        let body = &text[f[0] as usize - tv..f[1] as usize - tv];
        // 雜湊各欄位時用到的位置：job+4Ch/4Dh/4Eh/4Fh/50h，以及雜湊常數
        let field = |o: u8| body.windows(5).any(|x| x[0] & 0xf0 == 0x40 && x[1] == 0x0f && x[2] == 0xb6 && x[3] & 0xc0 == 0x40 && x[4] == o);
        let konst = body.windows(8).any(|x| x == 0x1eec023d06f7d4ccu64.to_le_bytes());
        if konst && [0x4c, 0x4d, 0x4e, 0x4f, 0x50].iter().all(|&o| field(o)) {
            hits.push(f[0] as usize);
        }
    }
    hits.dedup();
    match hits[..] {
        [r] => Ok(base.add(r) as *mut u8),
        [] => Err("找不到文字排版函式（遊戲大概更新過了）"),
        _ => Err("找到不只一個候選，不冒險"),
    }
}

/// 只接受「一串 push ＋ sub rsp, imm32」的開頭，這些指令搬到別處執行也一樣
unsafe fn prologue_len(p: *const u8) -> Option<usize> {
    let mut i = 0;
    while i < 14 {
        let b = core::slice::from_raw_parts(p.add(i), 7);
        i += match b {
            [0x50..=0x57, ..] => 1,
            [0x41, 0x50..=0x57, ..] => 2,
            [0x48, 0x81, 0xec, ..] => 7,
            [0x48, 0x83, 0xec, ..] => 4,
            _ => return None,
        };
    }
    Some(i)
}

fn abs_jmp(to: usize) -> [u8; 14] {
    let mut j = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    j[6..].copy_from_slice(&to.to_le_bytes());
    j
}

unsafe fn install_layout(base: *const u8) -> Result<usize, &'static str> {
    let f = find_layout(base)?;
    let n = prologue_len(f).ok_or("函式開頭跟預期不同")?;
    let t = VirtualAlloc(core::ptr::null_mut(), 4096, 0x3000, 0x04) as *mut u8;
    if t.is_null() {
        return Err("配置記憶體失敗");
    }
    core::ptr::copy_nonoverlapping(f, t, n);
    core::ptr::copy_nonoverlapping(abs_jmp(f as usize + n).as_ptr(), t.add(n), 14);
    let mut old = 0;
    if VirtualProtect(t as _, 4096, 0x20, &mut old) == 0 {
        return Err("設定記憶體權限失敗");
    }
    TRAMPOLINE = t as usize;
    if VirtualProtect(f as _, n, 0x40, &mut old) == 0 {
        return Err("設定程式碼權限失敗");
    }
    core::ptr::copy_nonoverlapping(abs_jmp(entry as *const () as usize).as_ptr(), f, 14);
    VirtualProtect(f as _, n, old, &mut old);
    FlushInstructionCache(GetCurrentProcess(), f as _, n);
    Ok(f as usize - base as usize)
}

unsafe extern "system" fn create_file(p: *const u16, a: u32, s: u32, sa: *mut c_void, d: u32, f: u32, t: H) -> H {
    if !p.is_null() {
        if let Some(st) = STATE.get() {
            let mut n = 0;
            while n < 1024 && *p.add(n) != 0 {
                n += 1;
            }
            let name = core::slice::from_raw_parts(p, n);
            let ends = |x: &str| {
                let x: Vec<u16> = x.encode_utf16().collect();
                n >= x.len() && name[n - x.len()..].iter().zip(&x).all(|(&a, &b)| (a | 0x20) == (b | 0x20) || (b == 92 && (a == 47 || a == 92)))
            };
            // 遊戲的字型表：Tahoma 是主字型，Segoe UI 只在沒有 Tahoma 時頂替，所以要換 Tahoma
            let to = if ends("\\tahoma.ttf") {
                Some("NotoSansTC-Regular.ttf")
            } else if ends("\\tahomabd.ttf") {
                Some("NotoSansTC-Bold.ttf")
            } else {
                None
            };
            if let Some(to) = to {
                let q: Vec<u16> = st.dir.join(to).as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
                let h = CreateFileW(q.as_ptr(), a, s, sa, d, f, t);
                if h as isize != -1 {
                    log(&format!("字型已換成 {to}"));
                    return h;
                }
            }
        }
    }
    CreateFileW(p, a, s, sa, d, f, t)
}

unsafe fn install_font(base: *mut u8) -> bool {
    let pe = base.add(*(base.add(0x3c) as *const u32) as usize);
    let imp = *(pe.add(24 + 112 + 8) as *const u32) as usize;
    if imp == 0 {
        return false;
    }
    let mut d = base.add(imp) as *const [u32; 5];
    let mut hit = false;
    while (*d)[3] != 0 {
        let (names, iat) = ((*d)[0] as usize, (*d)[4] as usize);
        let mut i = 0;
        while names != 0 {
            let e = *(base.add(names) as *const u64).add(i);
            if e == 0 {
                break;
            }
            if e >> 63 == 0 && std::ffi::CStr::from_ptr(base.add(e as usize + 2) as _).to_bytes() == b"CreateFileW" {
                let slot = (base.add(iat) as *mut usize).add(i);
                let mut old = 0;
                if VirtualProtect(slot as _, 8, 0x04, &mut old) != 0 {
                    *slot = create_file as *const () as usize;
                    VirtualProtect(slot as _, 8, old, &mut old);
                    hit = true;
                }
            }
            i += 1;
        }
        d = d.add(1);
    }
    hit
}

unsafe fn start() {
    let mut b = [0u16; 1024];
    let n = GetModuleFileNameW(core::ptr::null_mut(), b.as_mut_ptr(), 1024) as usize;
    let exe = PathBuf::from(std::ffi::OsString::from_wide(&b[..n]));
    if !exe.file_name().is_some_and(|f| f.eq_ignore_ascii_case("pigeon.exe")) {
        return;
    }
    let Some(dir) = exe.parent().map(|p| p.join("zh-TW")) else { return };
    let Ok(src) = std::fs::read_to_string(dir.join("zh-TW.tsv")) else { return };
    let (dict, bad) = Dict::parse(&src);
    let _ = std::fs::remove_file(dir.join("zh-TW.log"));
    // 只有放了 collect.on 才記錄沒翻到的文字（給翻譯者用，平常不留任何紀錄）
    let collect = dir.join("collect.on").exists().then(|| {
        std::fs::OpenOptions::new().create(true).append(true).open(dir.join("untranslated.txt")).ok()
    });
    let count = dict.len();
    let _ = STATE.set(State {
        collect: collect.flatten().map(|f| Mutex::new((f, HashSet::new()))),
        dir,
        dict,
        cache: Mutex::new(HashMap::new()),
    });
    log(&format!("Pigeon Agents 繁中化 {}，字典 {} 條", env!("CARGO_PKG_VERSION"), count));
    for b in bad {
        log(&b);
    }
    let base = GetModuleHandleW(core::ptr::null()) as *mut u8;
    // 先確定文字掛得上，才換字型；不然就完全不動遊戲
    match install_layout(base) {
        Ok(rva) => {
            log(&format!("文字掛接成功 0x{rva:x}"));
            log(if install_font(base) { "字型掛接成功" } else { "字型掛接失敗，中文可能變方框" });
        }
        Err(e) => log(&format!("沒有啟用中文化：{e}")),
    }
}

#[no_mangle]
unsafe extern "system" fn DllMain(h: H, reason: u32, _: *mut c_void) -> i32 {
    if reason == 1 {
        SELF = h as usize;
        DisableThreadLibraryCalls(h);
        crate::proxy::init();
        let _ = std::panic::catch_unwind(|| start());
    }
    1
}

/// 離線檢查：把某個 pigeon.exe 當資料載入（不執行），看特徵碼還認不認得。
/// PIGEON_EXE=路徑 cargo test --lib offline -- --ignored --nocapture
#[cfg(test)]
mod tests {
    use super::*;
    extern "system" {
        fn LoadLibraryExW(p: *const u16, h: H, f: u32) -> H;
    }
    #[test]
    #[ignore]
    fn offline() {
        let p = std::env::var("PIGEON_EXE").expect("PIGEON_EXE");
        let w: Vec<u16> = p.encode_utf16().chain([0]).collect();
        unsafe {
            let b = LoadLibraryExW(w.as_ptr(), core::ptr::null_mut(), 1) as *const u8;
            assert!(!b.is_null());
            let f = find_layout(b).unwrap();
            println!("layout rva 0x{:x}, prologue {:?}", f as usize - b as usize, prologue_len(f));
            assert!(prologue_len(f).is_some());
        }
    }

    // 模擬遊戲的呼叫方式：假的 layout 函式檢查參數有沒有原封不動傳到
    static mut SEEN: (usize, usize, usize, f32, u8, String) = (0, 0, 0, 0.0, 0, String::new());
    unsafe extern "system" fn fake(a: usize, b: usize, j: *mut Job, p: f32, allow: u8) -> usize {
        let t = core::slice::from_raw_parts((*j).text_ptr, (*j).text_len);
        SEEN = (a, b, j as usize, p, allow, String::from_utf8(t.to_vec()).unwrap());
        777
    }
    #[test]
    fn hook_path() {
        let (dict, _) = Dict::parse("Play\t開始遊戲\nQuit\t離開\n");
        let _ = STATE.set(State { dir: "".into(), dict, cache: Default::default(), collect: None });
        unsafe {
            TRAMPOLINE = fake as *const () as usize;
            let call: unsafe extern "system" fn(usize, usize, *mut Job, f32, u8) -> usize =
                core::mem::transmute(entry as *const ());
            let run = |text: &str, cuts: &[usize], keep: u8, allow: u8| {
                let h = GetProcessHeap();
                let p = HeapAlloc(h, 0, text.len());
                core::ptr::copy_nonoverlapping(text.as_ptr(), p, text.len());
                let mut secs = vec![0u8; SEC_SIZE * cuts.len()];
                let mut at = 0;
                for (i, &c) in cuts.iter().enumerate() {
                    *(secs.as_mut_ptr().add(i * SEC_SIZE + SEC_START) as *mut [usize; 2]) = [at, c];
                    at = c;
                }
                let mut j = Job { text_cap: text.len(), text_ptr: p, text_len: text.len(), _sec_cap: 0,
                    sec_ptr: secs.as_mut_ptr(), sec_len: cuts.len(), _wrap: [0; 0x1c], _opts: [0; 3], keep_trailing_whitespace: keep };
                assert_eq!(call(11, 22, &mut j, 1.5, allow), 777);
                #[allow(static_mut_refs)]
                let s = SEEN.clone();
                assert_eq!((s.0, s.1, s.2, s.3, s.4), (11, 22, &j as *const _ as usize, 1.5, allow));
                let r: Vec<[usize; 2]> = (0..cuts.len()).map(|i| *(secs.as_ptr().add(i * SEC_SIZE + SEC_START) as *const [usize; 2])).collect();
                HeapFree(h, 0, j.text_ptr);
                (s.5, r)
            };
            assert_eq!(run("Play", &[4], 0, 1), ("開始遊戲".into(), vec![[0, 12]]));
            assert_eq!(run("Play", &[4], 1, 1).0, "Play"); // 輸入框
            assert_eq!(run("Play", &[4], 0, 0).0, "Play"); // 內層段落
            assert_eq!(run("PlayxxQuit", &[4, 6, 10], 0, 1), ("開始遊戲xx離開".into(), vec![[0, 12], [12, 14], [14, 20]]));
            assert_eq!(run("Play", &[3], 0, 1).0, "Play"); // 段落沒涵蓋整串 → 不動
        }
    }

    #[test]
    fn families() {
        unsafe {
            let arc = |n: &str| -> Family {
                let p = HeapAlloc(GetProcessHeap(), 0, 16 + n.len());
                *(p as *mut [usize; 2]) = [5, 1];
                core::ptr::copy_nonoverlapping(n.as_ptr(), p.add(16), n.len());
                [2, p as usize, n.len()]
            };
            let count = |f: &Family| *(f[1] as *const usize);
            let (tahoma, serif) = (arc("tahoma"), arc("noto-serif"));
            let go = |fam: Family, text: &str| -> Family {
                let mut sec = [0usize; SEC_SIZE / 8];
                sec[..3].copy_from_slice(&fam);
                sec[SEC_START / 8] = 0;
                sec[SEC_START / 8 + 1] = text.len();
                let mut j = Job { text_cap: 0, text_ptr: text.as_ptr() as _, text_len: text.len(), _sec_cap: 0,
                    sec_ptr: sec.as_mut_ptr() as _, sec_len: 1, _wrap: [0; 0x1c], _opts: [0; 3], keep_trailing_whitespace: 0 };
                fix_families(&mut j);
                [sec[0], sec[1], sec[2]]
            };
            assert_eq!(go(serif, "鴿子"), serif); // 還沒看過 tahoma → 不動
            assert_eq!(go(tahoma, "Play"), tahoma);
            assert_eq!(count(&tahoma), 6); // 自己留一份
            assert_eq!(go(serif, "鴿子"), tahoma);
            assert_eq!((count(&tahoma), count(&serif)), (7, 4));
            assert_eq!(go(serif, "Pigeon"), serif); // 英文不動
            assert_eq!(go([0, 0, 0], "鴿子"), tahoma); // Proportional
            assert_eq!(go(tahoma, "鴿子"), tahoma);
            assert_eq!(count(&tahoma), 8);
        }
    }
}
