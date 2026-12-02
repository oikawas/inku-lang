#!/usr/bin/env python3
"""Backfill history.draw_route = read_and_draw in a stopped Server DB, with backup."""

import argparse
import json
import os
import sqlite3
from pathlib import Path

from inku_server.persistence.draw_route_backfill import migrate


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("backup", type=Path)
    args = parser.parse_args()
    if args.database.is_symlink() or args.backup.is_symlink():
        raise SystemExit("symbolic links are not allowed")
    database = args.database.resolve(strict=True)
    descriptor = os.open(args.backup, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    os.close(descriptor)
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as source, sqlite3.connect(args.backup) as backup:
        source.backup(backup)
        if backup.execute("PRAGMA integrity_check").fetchone()[0] != "ok":
            raise SystemExit("backup integrity check failed")
    with sqlite3.connect(database) as connection:
        report = migrate(connection)
    print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
