//! 字典：完全比對 → 忽略大小寫 → 含 {} 的句型。這裡不碰任何遊戲記憶體，可以單獨測試。
use std::collections::HashMap;

/// 句型：固定文字片段，片段之間是變數。segs.len() == 變數數 + 1
struct Pattern {
    segs: Vec<String>,
    out: Vec<Piece>,
    fixed: usize,
}
enum Piece {
    Text(String),
    Var(usize),
}

#[derive(Default)]
pub struct Dict {
    exact: HashMap<String, String>,
    lower: HashMap<String, String>,
    patterns: Vec<Pattern>,
}

fn unescape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            o.push(c);
            continue;
        }
        match it.next() {
            Some('n') => o.push('\n'),
            Some('t') => o.push('\t'),
            Some(x) => o.push(x),
            None => o.push('\\'),
        }
    }
    o
}

impl Dict {
    /// 每行「英文<TAB>中文」，# 開頭是註解。壞掉的行略過並回報。
    pub fn parse(src: &str) -> (Dict, Vec<String>) {
        let mut d = Dict::default();
        let mut bad = Vec::new();
        for (i, line) in src.trim_start_matches('\u{feff}').lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((en, zh)) = line.split_once('\t') else {
                bad.push(format!("第 {} 行沒有 TAB", i + 1));
                continue;
            };
            let (en, zh) = (unescape(en), unescape(zh));
            if en.is_empty() || zh.is_empty() {
                continue;
            }
            if en.contains("{}") {
                match Pattern::new(&en, &zh) {
                    Some(p) => d.patterns.push(p),
                    None => bad.push(format!("第 {} 行句型的變數對不上", i + 1)),
                }
            } else {
                d.lower.entry(en.to_lowercase()).or_insert_with(|| zh.clone());
                d.exact.insert(en, zh);
            }
        }
        // 固定文字越多越具體，先比
        d.patterns.sort_by(|a, b| b.fixed.cmp(&a.fixed));
        (d, bad)
    }

    pub fn len(&self) -> usize {
        self.exact.len() + self.patterns.len()
    }

    fn word(&self, s: &str) -> Option<&str> {
        self.exact.get(s).or_else(|| self.lower.get(&s.to_lowercase())).map(|x| x.as_str())
    }

    /// 單行（或整段）翻譯；None = 不用換
    fn one(&self, s: &str) -> Option<String> {
        if let Some(z) = self.word(s) {
            return Some(z.to_owned());
        }
        let core = s.trim();
        if core.is_empty() {
            return None;
        }
        let z = if core.len() != s.len() { self.word(core).map(str::to_owned) } else { None }
            .or_else(|| self.patterns.iter().find_map(|p| p.apply(core, self)))?;
        let start = s.len() - s.trim_start().len();
        Some(format!("{}{}{}", &s[..start], z, &s[start + core.len()..]))
    }

    pub fn translate(&self, s: &str) -> Option<String> {
        if !s.bytes().any(|b| b.is_ascii_alphabetic()) {
            return None;
        }
        if let Some(z) = self.one(s) {
            return Some(z);
        }
        if !s.contains('\n') {
            return None;
        }
        let mut hit = false;
        let out: Vec<String> = s
            .split('\n')
            .map(|l| match self.one(l) {
                Some(z) => {
                    hit = true;
                    z
                }
                None => l.to_owned(),
            })
            .collect();
        hit.then(|| out.join("\n"))
    }
}

impl Pattern {
    fn new(en: &str, zh: &str) -> Option<Pattern> {
        let segs: Vec<String> = en.split("{}").map(str::to_owned).collect();
        let n = segs.len() - 1;
        let fixed: usize = segs.iter().map(|s| s.trim().len()).sum();
        // 相鄰變數分不開；完全沒有固定文字會吃掉所有東西
        if fixed == 0 || segs[1..n].iter().any(|s| s.is_empty()) {
            return None;
        }
        // 中文用 {}（照順序）或 {0} {1}（指定順序）
        let mut out = Vec::new();
        let mut rest = zh;
        let mut next = 0;
        while let Some(a) = rest.find('{') {
            let b = a + rest[a..].find('}')?;
            out.push(Piece::Text(rest[..a].to_owned()));
            let idx = if b == a + 1 {
                next += 1;
                next - 1
            } else {
                rest[a + 1..b].parse().ok()?
            };
            if idx >= n {
                return None;
            }
            out.push(Piece::Var(idx));
            rest = &rest[b + 1..];
        }
        out.push(Piece::Text(rest.to_owned()));
        Some(Pattern { segs, out, fixed })
    }

    fn apply(&self, s: &str, d: &Dict) -> Option<String> {
        let last = self.segs.len() - 1;
        let mut rest = s.strip_prefix(self.segs[0].as_str())?.strip_suffix(self.segs[last].as_str())?;
        let mut vars = Vec::with_capacity(last);
        for seg in &self.segs[1..last] {
            let i = rest.find(seg.as_str())?;
            vars.push(&rest[..i]);
            rest = &rest[i + seg.len()..];
        }
        vars.push(rest);
        if vars.iter().any(|v| v.is_empty() || v.contains('\n')) {
            return None;
        }
        let mut o = String::new();
        for p in &self.out {
            match p {
                Piece::Text(t) => o.push_str(t),
                // 變數本身可能是武器名之類的詞
                Piece::Var(i) => o.push_str(d.word(vars[*i]).unwrap_or(vars[*i])),
            }
        }
        Some(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d() -> Dict {
        let (d, bad) = Dict::parse("# c\nPlay\t開始遊戲\nRevolver\t左輪手槍\n{} picked up {}\t{0} 撿起了 {1}\n{} s\t{} 秒\nbad line\nA\\nB\t甲\\n乙\n{}{} x\tz\n{} of {}\t共 {1}，第 {0}\n");
        assert_eq!(bad.len(), 2, "{bad:?}");
        d
    }
    /// 真正的字典＋實機收集到的句子（先跑 python i18n/build.py）
    #[test]
    fn shipped_dictionary() {
        let (d, bad) = Dict::parse(&std::fs::read_to_string("dist/zh-TW.tsv").unwrap());
        assert!(bad.is_empty(), "{bad:?}");
        for (en, zh) in [
            ("round 7 of 25 · join in", "第 7／25 回合 · 加入"),
            ("round 44 · join in", "第 44 回合 · 加入"),
            ("round 2 of 25 · watch · 1 watching", "第 2／25 回合 · 觀戰 · 1 人觀戰"),
            ("waiting · join", "等待中 · 加入"),
            ("match on · join in", "對戰中 · 加入"),
            ("Random roof (medium)", "隨機屋頂（中）"),
            ("23 December", "12 月 23 日"),
            ("Unseen", "未暴露"),
            ("25 Dec 14:41", "12 月 25 日 14:41"),
            ("Hot bar 3", "快捷欄 3"),
            ("Left Mouse", "滑鼠左鍵"),
            ("Weapons", "武器"),
            ("Watch the reveal", "觀看拔槍現身"),
        ] {
            assert_eq!(d.translate(en).as_deref(), Some(zh), "{en}");
        }
        for name in ["Parker", "Join dis bish", "bingle bop", "nikenikenike~", "Pigeon Engine 1.015"] {
            assert_eq!(d.translate(name), None, "{name}");
        }
    }
    #[test]
    fn exact_case_and_space() {
        let d = d();
        assert_eq!(d.translate("Play").unwrap(), "開始遊戲");
        assert_eq!(d.translate("PLAY").unwrap(), "開始遊戲");
        assert_eq!(d.translate("  Play ").unwrap(), "  開始遊戲 ");
        assert_eq!(d.translate("Player"), None);
        assert_eq!(d.translate("123"), None);
    }
    #[test]
    fn patterns() {
        let d = d();
        assert_eq!(d.translate("Bob picked up Revolver").unwrap(), "Bob 撿起了 左輪手槍");
        assert_eq!(d.translate("3 of 9").unwrap(), "共 9，第 3");
        assert_eq!(d.translate(" picked up "), None);
        assert_eq!(d.translate("小明 picked up 刀").unwrap(), "小明 撿起了 刀");
    }
    #[test]
    fn multiline() {
        let d = d();
        assert_eq!(d.translate("A\nB").unwrap(), "甲\n乙");
        assert_eq!(d.translate("Play\nxyz").unwrap(), "開始遊戲\nxyz");
        assert_eq!(d.translate("x\ny"), None);
    }
    #[test]
    fn idempotent() {
        let d = d();
        let z = d.translate("Play").unwrap();
        assert_eq!(d.translate(&z), None);
    }
}
