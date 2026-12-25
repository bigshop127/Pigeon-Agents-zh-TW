"""把 i18n/*.txt（英文 = 中文）合併成外掛讀的 dist/zh-TW.tsv，順便檢查錯誤。"""
import collections
import pathlib
import re
import sys

sys.stdout.reconfigure(encoding="utf-8")
here = pathlib.Path(__file__).parent
out, seen, bad = [], {}, []
for f in sorted(here.glob("*.txt"), key=lambda p: (p.name != "core.txt", p.name)):
    for n, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip() or line.startswith("##"):
            continue
        en, sep, zh = line.partition(" = ")
        where = f"{f.name}:{n}"
        if not sep or not en or not zh:
            bad.append(f"{where} 格式不對：{line}")
            continue
        v = en.count("{}")
        used = zh.count("{}") or len(set(re.findall(r"\{(\d+)\}", zh)))
        if used != v:
            bad.append(f"{where} 變數數量不同：{line}")
        if v and not en.replace("{}", "").strip():
            bad.append(f"{where} 句型沒有固定文字：{line}")
        if en in seen:
            if seen[en][0] != zh:
                bad.append(f"{where} 跟 {seen[en][1]} 重複但譯文不同：{en}")
            continue
        seen[en] = (zh, where)
        out.append(f"{en}\t{zh}")
low = collections.defaultdict(set)
for k, (z, _) in seen.items():
    low[k.lower()].add(z)
if bad:
    print("\n".join(bad))
    sys.exit(1)
dst = here.parent / "dist" / "zh-TW.tsv"
dst.parent.mkdir(exist_ok=True)
dst.write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
print(f"{len(out)} 條 → {dst}")
