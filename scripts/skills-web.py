#!/usr/bin/env python3
"""Copy the published skill packs (skills/packs/*.json) to web/skills/ for
the free simulator, with an index.json listing them.

    python3 scripts/skills-web.py          # copy
    python3 scripts/skills-web.py --check  # fail if web/skills is stale
"""
import json
import pathlib
import sys

src, dst = pathlib.Path("skills/packs"), pathlib.Path("web/skills")
packs = sorted(p.name for p in src.glob("*.json"))
want = {name: (src / name).read_bytes() for name in packs}
want["index.json"] = (json.dumps(packs) + "\n").encode()
have = {p.name: p.read_bytes() for p in dst.glob("*.json")} if dst.is_dir() else {}
if "--check" in sys.argv:
    if have != want:
        sys.exit("FAIL web/skills is stale: run make skills-web")
    print(f"ok   web/skills matches skills/packs ({len(packs)} packs)")
else:
    dst.mkdir(exist_ok=True)
    for name in set(have) - set(want):
        (dst / name).unlink()
    for name, data in want.items():
        (dst / name).write_bytes(data)
    print(f"copied {len(packs)} packs to web/skills/")
