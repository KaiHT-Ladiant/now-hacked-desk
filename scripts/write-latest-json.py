#!/usr/bin/env python3
"""dist 안의 서명된 설치 파일로 Tauri updater 용 latest.json 을 만든다.

.sig 가 하나도 없으면 파일을 만들지 않고 끝난다.
"""
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

root = Path(__file__).resolve().parents[1]
conf = json.loads((root / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))
ver = conf["version"]
dist = Path(sys.argv[1] if len(sys.argv) > 1 else root / "dist")
base = f"https://github.com/KaiHT-Ladiant/now-hacked-desk/releases/download/v{ver}"


def signature(path: Path) -> str:
    sig = path.with_name(path.name + ".sig")
    if sig.is_file() and sig.stat().st_size > 0:
        return sig.read_text(encoding="utf-8").strip()
    return ""


platforms = {}
notes_path = root / ".github" / "release-notes.md"
notes = notes_path.read_text(encoding="utf-8").replace("__VERSION__", ver).strip() if notes_path.is_file() else ""

if not dist.is_dir():
    print("latest.json: dist is missing")
    sys.exit(0)

for path in sorted(dist.iterdir()):
    if not path.is_file() or path.name.endswith(".sig") or path.name == "latest.json":
        continue
    sig = signature(path)
    if not sig:
        continue
    entry = {"signature": sig, "url": f"{base}/{path.name}"}
    if path.name.endswith("_x64-setup.exe"):
        # NSIS 설치본은 windows-x86_64-nsis 를 먼저 보고, 없으면 windows-x86_64 를 본다.
        platforms["windows-x86_64-nsis"] = entry
        platforms["windows-x86_64"] = dict(entry)
    elif path.name.endswith("_arm64-setup.exe"):
        platforms["windows-aarch64-nsis"] = entry
        platforms["windows-aarch64"] = dict(entry)
    elif path.name.endswith("_amd64.deb"):
        platforms["linux-x86_64-deb"] = entry
    elif path.name.endswith("_arm64.deb"):
        platforms["linux-aarch64-deb"] = entry
    elif path.name.endswith(".app.tar.gz"):
        for key in ("darwin-aarch64-app", "darwin-x86_64-app", "darwin-aarch64", "darwin-x86_64"):
            platforms[key] = dict(entry)

if not platforms:
    print("latest.json: no signed artifacts")
    sys.exit(0)

doc = {
    "version": ver,
    "notes": notes,
    "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": platforms,
}
out = dist / "latest.json"
out.write_text(json.dumps(doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print("latest.json:", ", ".join(sorted(platforms)))
