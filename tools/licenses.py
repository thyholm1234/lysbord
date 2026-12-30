#!/usr/bin/env python3
"""Writes web/licenser.txt: the licence texts of everything the app ships. Run it after changing a Cargo.lock.

Stops with an error if a crate has a licence that isn't on the list below, or no licence text can be found.
"""
import json, re, subprocess, sys, textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OK = {"MIT", "MIT-0", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "0BSD", "Zlib", "Unlicense", "CC0-1.0", "Unicode-3.0", "IJG"}
NAMES = ("licen", "copying", "notice", "unlicense", "copyright")

def allowed(expr):
    """Every AND part must hold at least one licence from the list."""
    return all(any(t in OK for t in re.split(r"\s+OR\s+|/", part.strip(" ()"))) for part in re.split(r"\s+AND\s+", expr))

def crates(folder):
    run = lambda *a: subprocess.run(["cargo", *a], cwd=folder, check=True, capture_output=True, text=True).stdout
    used = {tuple(l.split()[:2]) for l in run("tree", "--target", "wasm32-unknown-unknown", "-e", "normal", "--prefix", "none").splitlines() if l.strip()}
    for p in json.loads(run("metadata", "--format-version", "1", "--filter-platform", "wasm32-unknown-unknown"))["packages"]:
        if (p["name"], "v" + p["version"]) in used: yield p

def texts(p):
    d = Path(p["manifest_path"]).parent
    files = sorted(f for f in d.iterdir() if f.is_file() and f.name.lower().startswith(NAMES) and f.suffix != ".rs")
    # The choice is the user's where a crate offers several licences: MIT is taken when its text is there. Notices always follow.
    if " AND " not in p["license"]:
        mit = [f for f in files if "mit" in f.name.lower()]
        if mit: files = mit + [f for f in files if f.name.lower().startswith(("notice", "copyright"))]
    return [f.read_text(errors="replace").strip() for f in files]

def main():
    folders = [Path(a) for a in sys.argv[2:]] or [ROOT / "engine", ROOT / "camera"]
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "web/licenser.txt"
    own = (ROOT / "LICENSE").read_text().strip()
    lc = (ROOT / "LICENSE-LIGHTCRAFT-MIT").read_text().strip()
    groups, found, bad = {}, {}, []
    allp = {(p["name"], p["version"]): p for f in folders for p in crates(f)}
    for k, p in sorted(allp.items()):
        if not k[0].startswith("lysbord") and not allowed(p["license"] or "?"): bad.append(f"{k}: {p['license']}")
        found[k] = texts(p)
    sibling = {"alloc-stdlib": "alloc-no-stdlib", "zune-inflate": "zune-jpeg"}  # same repository, the text is only in one of them
    for (name, ver), t in found.items():
        p = allp[name, ver]
        if name.startswith("lysbord"): continue
        if not t and name.startswith("craft-"): t = [lc.replace("LightCraft", "craft-libs")] 
        elif not t and (name.startswith("lightcraft-") or name == "lutfit"): t = [lc]
        elif not t and name in sibling: t = next(v for (n, _), v in found.items() if n == sibling[name] and v)
        if not t: bad.append(f"{name} {ver}: no licence text")
        for x in t: groups.setdefault(re.sub(r"\s+", " ", x), (x, []))[1].append(f"{name} {ver} ({p['license']})")
    if bad: sys.exit("\n".join(bad))
    line = "=" * 78
    head = (ROOT / "tools/licenser-top.txt").read_text().strip()
    looks = json.loads((ROOT / "web/library/looks.json").read_text())
    for s in ("Fotufilm", "Negs", "spektrafilm"):
        head = head.replace(f"@{s.upper()}@", textwrap.fill(", ".join(sorted({l["film"] for l in looks if l.get("source") == s})) + ".", 90))
    part = [head, f"{line}\nSpectral Film LUT 0.20.1\n{line}\n\n" + (ROOT / "LICENSE-SPECTRAL-FILM-LUT").read_text().strip(),
            f"{line}\nLightCraft: tabellen med kameraers farvematricer (rawtoaces-data)\nApache License 2.0\n{line}\n\n" + (ROOT / "LICENSE-LIGHTCRAFT-APACHE").read_text().strip()]
    rust = "Permission is hereby granted" + lc.split("Permission is hereby granted", 1)[1]
    part.append(f"{line}\nRusts standardbibliotek\n{line}\n\nCopyright (c) The Rust Project Contributors\n\n{rust}")
    part += [f"{line}\n" + "\n".join(sorted(set(n))) + f"\n{line}\n\n{x}" for x, n in sorted(groups.values(), key=lambda g: g[1][0])]
    if len(sys.argv) < 2: part[1:1] = [f"{line}\nLysbord: koden\n{line}\n\n{own}", f"{line}\nLysbord: bibliotekets LUT'er og presets\n{line}\n\n" + (ROOT / "LICENSE-LIBRARY-EXCEPTION").read_text().strip() + "\n\n" + (ROOT / "LICENSE-LIBRARY").read_text().strip(),
                 f"{line}\nLysbord: looks fra Fotufilms data\n{line}\n\n" + (ROOT / "LICENSE-LIBRARY-BY-SA").read_text().strip(), f"{line}\nLysbord: looks fra Negs' og spektrafilms data\n{line}\n\n" + (ROOT / "LICENSE-SPEKTRAFILM.txt").read_text().strip()]
    out.write_text("\n\n\n".join(part) + "\n")
    print(out, len(allp), "crates,", len(groups), "texts,", out.stat().st_size, "bytes")
main()
