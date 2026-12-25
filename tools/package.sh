#!/bin/sh
# 打包給朋友的 zip（dist/）。先 python i18n/build.py、cargo build --release
set -e
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
D=dist/pkg; rm -rf "$D"; mkdir -p "$D/files"
cp installer/* "$D/"; cp fonts/* dist/zh-TW.tsv target/release/version.dll "$D/files/"; cp 使用說明.txt "$D/"
python - "$D" "dist/Pigeon-Agents-zh-TW-v$V.zip" <<'P'
import sys,zipfile,pathlib
d=pathlib.Path(sys.argv[1])
with zipfile.ZipFile(sys.argv[2],'w',zipfile.ZIP_DEFLATED) as z:
    for f in sorted(d.rglob('*')):
        if f.is_file(): z.write(f,'Pigeon-Agents-zh-TW/'+f.relative_to(d).as_posix())
print(sys.argv[2])
P
