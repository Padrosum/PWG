#!/usr/bin/env python3
"""Çeviri kataloğunu günceller: `python3 crates/pwg-app/lang/guncelle.py [--denetle]`

Koddan çevrilecek metinleri toplar (arayüzde `@tr("…")`, Rust'ta `tr!("…")`,
`i18n::tr("…")`, çekirdekteki hata mesajları ve adlar) ve her dilin
`<dil>/LC_MESSAGES/pwg-app.po` dosyasını yeniden yazar. Var olan çeviriler
korunur, yeni metinler boş `msgstr` ile eklenir, koddan kalkanlar silinir.
`--denetle`: dosyaya yazmaz; eksik çeviri varsa 1 ile çıkar.
"""
import glob, os, re, sys
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
ids = []
def add(s):
    if s and s not in ids and re.search(r"[A-Za-zÇĞİÖŞÜçğıöşü]{2}", s): ids.append(s)
def rust_unescape(s):
    s = re.sub(r"\\\n\s*", "", s)
    return s.replace('\\"', '"').replace("\\\\", "\\").replace("\\n", "\n")
for f in [f"{root}/pwg-app/ui/app.slint", f"{root}/pwg-app/ui/theme.slint"]:
    for m in re.finditer(r'@tr\(\s*"((?:[^"\\]|\\.)*)"', open(f).read()):
        add(m.group(1).replace('\\"', '"'))
for f in glob.glob(f"{root}/pwg-app/src/*.rs"):
    src = open(f).read()
    for m in re.finditer(r'(?:tr!\(|i18n::tr\(|line\()\s*"((?:[^"\\]|\\.|\\\n)*)"', src, re.S):
        add(rust_unescape(m.group(1)))
    for m in re.finditer(r'\("((?:[^"\\]|\\.)*)", inc\.', src):
        add(m.group(1))
for f in glob.glob(f"{root}/pwg-core/src/*.rs"):
    src = open(f).read()
    for m in re.finditer(r'#\[error\("((?:[^"\\]|\\.)*)"\)\]', src): add(m.group(1))
    for fn in ["fn name", "fn opinion_word", "fn veterancy_title"]:
        for b in re.finditer(fn + r"[^{]*\{(.*?)\n    \}", src, re.S):
            for m in re.finditer(r'=> "((?:[^"\\]|\\.)*)"', b.group(1)): add(m.group(1))
ids = [s for s in ids if not s.endswith(".po")]

def esc(s):
    return s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")

def unesc(s):
    return re.sub(r'\\(.)', lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), s)

def read_po(path):
    out, cur, field = {}, {"id": "", "str": ""}, None
    def flush():
        if cur["id"]:
            out[cur["id"]] = cur["str"]
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if line.startswith("msgid "):
            flush(); cur = {"id": unesc(line[7:-1]), "str": ""}; field = "id"
        elif line.startswith("msgstr "):
            cur["str"] = unesc(line[8:-1]); field = "str"
        elif line.startswith('"') and field:
            cur[field] += unesc(line[1:-1])
    flush()
    return out

check = "--denetle" in sys.argv
here = os.path.dirname(os.path.abspath(__file__))
bad = 0
for po in sorted(glob.glob(f"{here}/*/LC_MESSAGES/pwg-app.po")):
    lang = po.split(os.sep)[-3]
    old = read_po(po)
    missing = [s for s in ids if not old.get(s)]
    stale = [s for s in old if s not in ids]
    print(f"{lang}: {len(ids)} metin, {len(missing)} eksik, {len(stale)} artık")
    for s in missing:
        print("  eksik:", s)
    bad += len(missing)
    if not check:
        lines = ['msgid ""', 'msgstr ""', '"Content-Type: text/plain; charset=UTF-8\\n"', f'"Language: {lang}\\n"', ""]
        for s in ids:
            lines += [f'msgid "{esc(s)}"', f'msgstr "{esc(old.get(s, ""))}"', ""]
        open(po, "w", encoding="utf-8").write("\n".join(lines))
sys.exit(1 if check and bad else 0)
