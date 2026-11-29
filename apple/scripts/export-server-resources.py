"""Keep the drawing-size estimate from Server until core provides it."""

from __future__ import annotations

import argparse
import ast
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "apple/Sources/InkuUI/Resources/server-defaults.json"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-root", type=Path, default=ROOT)
    args = parser.parse_args()
    source = args.source_root / "server/src/inku_server/limits.py"
    module = ast.parse(source.read_text(encoding="utf-8"))
    values = next(ast.literal_eval(node.value) for node in module.body
                  if isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name)
                  and node.target.id == "BYTES_PER_MARK")
    content = json.dumps({"drawing_limits": {"bytesPerMark": values}}, ensure_ascii=False, sort_keys=True, indent=2) + "\n"
    if not OUTPUT.exists() or OUTPUT.read_text(encoding="utf-8") != content:
        OUTPUT.write_text(content, encoding="utf-8")
        print(f"Generated changed resource: {OUTPUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
