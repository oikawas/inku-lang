"""Prepare v5 example text without touching installed definitions or notes."""
from __future__ import annotations

import json
from pathlib import Path

from inku_server.ddl_export import migrate_v2_export


def plan_packages(directory: Path) -> dict[Path, bytes]:
    if directory.is_symlink() or not directory.is_dir():
        raise ValueError("invalid_package_root")
    proposed = {}
    for child in sorted(directory.iterdir()):
        if child.is_symlink():
            raise ValueError("symlink_in_package_root")
        path = child / "package.json"
        if path.is_symlink():
            raise ValueError("invalid_package_file")
        if not path.exists():
            continue
        if not path.is_file() or path.stat().st_size > 16_000_000:
            raise ValueError("invalid_package_file")
        package = json.loads(path.read_bytes())
        changed = False
        for word in package["words"]:
            for lang in ("ja", "en"):
                key = f"example_{lang}"
                source = word.get(key)
                if not source:
                    continue
                result = migrate_v2_export(
                    source, lang, [{"definition": word["definition"], "note": ""}],
                    saijiki="inku.saijiki.v4",
                )
                if source != result["ddl"]:
                    word[key] = result["ddl"]
                    changed = True
        if changed:
            proposed[path] = (json.dumps(package, ensure_ascii=False, indent=2) + "\n").encode()
    return proposed
