#!/usr/bin/env python3
"""Rewrite a stopped Server database once; preserve a pre-migration backup."""

import argparse
import json
import os
import sqlite3
from pathlib import Path

from inku_server.persistence.saved_work_migration import DONE_SETTING, MigrationRefused, migrate
from inku_server.workpack_saved_work import configured_render_defaults


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("apply", "recover"))
    parser.add_argument("database", type=Path)
    parser.add_argument("backup", type=Path)
    args = parser.parse_args()
    if args.database.is_symlink() or args.backup.is_symlink():
        raise SystemExit("symbolic links are not allowed")
    database = args.database.resolve(strict=True)
    if args.mode == "recover":
        backup = args.backup.resolve(strict=True)
        with sqlite3.connect(backup.as_uri() + "?mode=ro", uri=True) as before:
            if before.execute("PRAGMA integrity_check").fetchone()[0] != "ok":
                raise SystemExit("backup integrity check failed")
        with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as current:
            committed = current.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone()
        print("committed" if committed else "rolled_back")
        return
    # Exclusive creation makes a repeated or uncertain attempt visible.
    descriptor = os.open(args.backup, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    os.close(descriptor)
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as source, sqlite3.connect(args.backup) as backup:
        source.backup(backup)
        if backup.execute("PRAGMA integrity_check").fetchone()[0] != "ok":
            raise SystemExit("backup integrity check failed")
    defaults = configured_render_defaults()
    with sqlite3.connect(database) as connection:
        try:
            report = migrate(connection, defaults)
        except MigrationRefused as error:
            print(json.dumps(error.report, ensure_ascii=False, indent=2, sort_keys=True))
            raise SystemExit(1) from error
    print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
