#!/usr/bin/env python3
"""서명 비밀과 공개키가 둘 다 있을 때만 createUpdaterArtifacts 를 켠다.

키가 없으면 tauri.conf.json 을 그대로 둔다. 서명 없는 릴리스 빌드가 깨지지 않게 하기 위해서다.
"""
import json
import os
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
conf_path = root / "src-tauri" / "tauri.conf.json"
key = os.environ.get("TAURI_SIGNING_PRIVATE_KEY", "").strip()
conf = json.loads(conf_path.read_text(encoding="utf-8"))
pubkey = str(((conf.get("plugins") or {}).get("updater") or {}).get("pubkey") or "").strip()
if not key or not pubkey:
    print("updater artifacts: skipped (need TAURI_SIGNING_PRIVATE_KEY and plugins.updater.pubkey)")
    sys.exit(0)
conf.setdefault("bundle", {})["createUpdaterArtifacts"] = True
conf_path.write_text(json.dumps(conf, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print("updater artifacts: enabled")
