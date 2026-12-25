//! 把 version.dll 的全部匯出轉給 System32 的正本。
use core::arch::naked_asm;
use core::ffi::c_void;

const NAMES: [&str; 17] = [
    "GetFileVersionInfoA\0", "GetFileVersionInfoByHandle\0", "GetFileVersionInfoExA\0", "GetFileVersionInfoExW\0",
    "GetFileVersionInfoSizeA\0", "GetFileVersionInfoSizeExA\0", "GetFileVersionInfoSizeExW\0", "GetFileVersionInfoSizeW\0",
    "GetFileVersionInfoW\0", "VerFindFileA\0", "VerFindFileW\0", "VerInstallFileA\0", "VerInstallFileW\0",
    "VerLanguageNameA\0", "VerLanguageNameW\0", "VerQueryValueA\0", "VerQueryValueW\0",
];
static mut REAL: [usize; 17] = [0; 17];

extern "system" {
    fn GetSystemDirectoryW(buf: *mut u16, n: u32) -> u32;
    fn LoadLibraryW(p: *const u16) -> *mut c_void;
    fn GetProcAddress(h: *mut c_void, n: *const u8) -> usize;
}

extern "system" fn missing() -> usize {
    0
}

pub unsafe fn init() -> bool {
    let mut b = [0u16; 320];
    let n = GetSystemDirectoryW(b.as_mut_ptr(), 260) as usize;
    if n == 0 || n > 260 {
        return false;
    }
    for (i, c) in "\\version.dll\0".encode_utf16().enumerate() {
        b[n + i] = c;
    }
    let h = LoadLibraryW(b.as_ptr());
    for (i, name) in NAMES.iter().enumerate() {
        let p = if h.is_null() { 0 } else { GetProcAddress(h, name.as_ptr()) };
        REAL[i] = if p == 0 { missing as *const () as usize } else { p };
    }
    !h.is_null()
}

macro_rules! fwd {
    ($($name:ident = $i:literal),* $(,)?) => {$(
        #[no_mangle]
        #[unsafe(naked)]
        pub unsafe extern "system" fn $name() {
            naked_asm!("jmp qword ptr [rip + {t} + {o}]", t = sym REAL, o = const $i * 8)
        }
    )*};
}
fwd! {
    GetFileVersionInfoA = 0, GetFileVersionInfoByHandle = 1, GetFileVersionInfoExA = 2, GetFileVersionInfoExW = 3,
    GetFileVersionInfoSizeA = 4, GetFileVersionInfoSizeExA = 5, GetFileVersionInfoSizeExW = 6, GetFileVersionInfoSizeW = 7,
    GetFileVersionInfoW = 8, VerFindFileA = 9, VerFindFileW = 10, VerInstallFileA = 11, VerInstallFileW = 12,
    VerLanguageNameA = 13, VerLanguageNameW = 14, VerQueryValueA = 15, VerQueryValueW = 16,
}
