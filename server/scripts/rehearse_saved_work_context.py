#!/usr/bin/env python3
"""Read a SQLite snapshot and rehearse the saved-work rewrite in memory."""

import argparse
import json
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

from inku_server.persistence.saved_work_migration import migrate, plan
from inku_server.workpack_saved_work import configured_render_defaults


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path, help="SQLite snapshot to read; never written")
    parser.add_argument("--baseline-checkout", type=Path, required=True,
                        help="checkout of the old Server version")
    parser.add_argument("--work", action="append", required=True, help="work ID; supply exactly three")
    args = parser.parse_args()
    if len(args.work) != 3 or len(set(args.work)) != 3:
        parser.error("supply three distinct --work IDs")
    database = args.database.resolve(strict=True)
    defaults = configured_render_defaults()
    worker = Path(__file__).with_name("saved_work_compare_worker.py")
    candidate = Path(__file__).resolve().parents[2]
    with tempfile.TemporaryDirectory(prefix="inku-saved-work-rehearsal-") as directory:
        copied = Path(directory) / "snapshot.db"
        with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as source, sqlite3.connect(copied) as copy:
            source.backup(copy)
            report, _ = plan(copy, defaults)
        if report["refused"]:
            print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))
            return 1
        def compare(checkout):
            output = subprocess.run([sys.executable, str(worker), str(checkout.resolve()), str(copied), *args.work],
                                    check=True, capture_output=True, text=True)
            return json.loads(output.stdout)
        before = compare(args.baseline_checkout)
        with sqlite3.connect(copied) as copy:
            migrate(copy, defaults)
        after = compare(candidate)
        report["comparisons"] = {work: {field: before[work][field] == after[work][field]
                                          for field in ("selected_sha256", "svg_sha256")}
                                 for work in args.work}
        for work in args.work:
            left, right = before[work]["selected_fields"], after[work]["selected_fields"]
            report["comparisons"][work]["different_selected_fields"] = sorted(
                key for key in left.keys() | right.keys() if left.get(key) != right.get(key))
        print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))
        return 0 if all(row["selected_sha256"] and row["svg_sha256"]
                        for row in report["comparisons"].values()) else 1


if __name__ == "__main__":
    raise SystemExit(main())
