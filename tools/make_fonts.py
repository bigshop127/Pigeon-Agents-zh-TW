"""由 Google Fonts 的 NotoSansTC[wght].ttf 產生外掛用的兩個字重（需要 fonttools）。
用法：python tools/make_fonts.py NotoSansTC-VF.ttf
行高改成跟 Tahoma 一樣（1.000 / -0.207），遊戲版面才不會跑掉。"""
import sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
for w, name in ((400, "Regular"), (700, "Bold")):
    f = instancer.instantiateVariableFont(TTFont(sys.argv[1]), {"wght": w})
    u = f["head"].unitsPerEm
    up, down = round(u * 2049 / 2048), round(u * 423 / 2048)
    f["hhea"].ascent, f["hhea"].descent, f["hhea"].lineGap = up, -down, 0
    o = f["OS/2"]
    o.sTypoAscender, o.sTypoDescender, o.sTypoLineGap, o.usWinAscent, o.usWinDescent = up, -down, 0, up, down
    for r in f["name"].names:
        if r.nameID in (2, 17): r.string = name
        if r.nameID == 4: r.string = f"Noto Sans TC {name}"
        if r.nameID == 6: r.string = f"NotoSansTC-{name}"
    f.save(f"fonts/NotoSansTC-{name}.ttf")
