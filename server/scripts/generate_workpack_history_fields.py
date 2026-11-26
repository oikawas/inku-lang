#!/usr/bin/env python3
"""Generate the runtime list from the portable contract's field classifications."""

import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TARGET = ROOT / "server/src/inku_server/persistence/workpack_history_fields.py"


def contents():
    contract = json.loads((ROOT / "persistence/contract.json").read_text())
    fields = [field["name"] for field in contract["records"]["history"]["fields"]
              if field["classification"] in {"required_common", "optional_common"}]
    return ('"""Generated from persistence/contract.json common history field classifications."""\n\n'
            + "HISTORY_FIELDS = (\n" + "".join(f'    "{name}",\n' for name in fields) + ")\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    expected = contents()
    if args.check:
        if TARGET.read_text() != expected:
            raise SystemExit("generated history fields do not match contract")
    else:
        TARGET.write_text(expected)


if __name__ == "__main__":
    main()
