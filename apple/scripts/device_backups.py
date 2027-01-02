#!/usr/bin/env python3
"""Keep a device's app data copies to the author's rule: one copy a day, at most two kept (2026-11-15).

build-ios.sh --device --backup copies the installed app's data into <backup root>/<UDID>/<YYYYMMDD-HHMMSS>[-<note>] before
installing. Every folder there whose name starts with a date and time is one copy, a note such as
"-before-check" included.

  device_backups.py taken-today DIR    print the newest copy of today in DIR and exit 0; exit 1 when there is none
  device_backups.py prune DIR          remove the oldest copies in DIR until two remain, printing each one removed
  device_backups.py app-data UDID BUNDLE_ID
      print what the device holds to copy: "stored", "no-data" (installed, nothing stored yet) or "not-installed".
      A listing that cannot be read is read again; after the last try, exit 1. It is never taken for "no data"
      (2026-12-27: an iPhone's works were left uncopied without a word).

Only the folders directly in DIR are read or removed.
"""

from __future__ import annotations

import argparse
import datetime
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

KEEP = 2
LISTING_TRIES = 3
COPY_NAME = re.compile(r"^(\d{8})-\d{6}(?:-[A-Za-z0-9._-]+)?$")


def copies(directory: Path) -> list[Path]:
    """The copies in a device's folder, newest first (by the date and time in the name)."""
    if not directory.is_dir():
        return []
    found = [path for path in directory.iterdir() if path.is_dir() and not path.is_symlink() and COPY_NAME.match(path.name)]
    return sorted(found, key=lambda path: path.name, reverse=True)


def taken_today(directory: Path, today: str) -> Path | None:
    return next((path for path in copies(directory) if COPY_NAME.match(path.name).group(1) == today), None)


def prune(directory: Path, keep: int = KEEP) -> list[Path]:
    removed = copies(directory)[keep:]
    for path in removed:
        shutil.rmtree(path)
    return removed


def listing(arguments: list[str], pause: float) -> str:
    """What `devicectl device info` prints; RuntimeError with its last error when every try fails."""
    for remaining in reversed(range(LISTING_TRIES)):
        result = subprocess.run(["xcrun", "devicectl", "device", "info", *arguments], capture_output=True, text=True)
        if result.returncode == 0 and result.stdout.strip():
            return result.stdout
        if remaining:
            time.sleep(pause)
    raise RuntimeError(result.stderr.strip() or f"devicectl device info {arguments[0]} printed nothing")


def app_data(device: str, bundle: str, pause: float) -> str:
    apps = listing(["apps", "--device", device, "--bundle-id", bundle], pause)
    if bundle not in apps.split():
        return "not-installed"
    library = listing(["files", "--device", device, "--domain-type", "appDataContainer", "--domain-identifier", bundle,
                       "--subdirectory", "Library", "--no-recurse"], pause)
    return "stored" if re.search(r"^Application Support\s", library, re.MULTILINE) else "no-data"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("command", choices=["taken-today", "prune", "app-data"])
    parser.add_argument("target", help="the device's folder of copies, or the UDID for app-data")
    parser.add_argument("bundle", nargs="?", help="the application identifier, for app-data")
    parser.add_argument("--today", default=datetime.date.today().strftime("%Y%m%d"), help=argparse.SUPPRESS)
    parser.add_argument("--pause", type=float, default=3, help=argparse.SUPPRESS)
    arguments = parser.parse_args(argv)
    if (arguments.command == "app-data") != (arguments.bundle is not None):
        parser.error("app-data takes a UDID and an application identifier; the others take one folder")
    if arguments.command == "app-data":
        try:
            print(app_data(arguments.target, arguments.bundle, arguments.pause))
        except RuntimeError as error:
            print(f"Could not read what {arguments.bundle} holds on {arguments.target}: {error}", file=sys.stderr)
            return 1
        return 0
    directory = Path(arguments.target)
    if arguments.command == "taken-today":
        found = taken_today(directory, arguments.today)
        if found is None:
            return 1
        print(found)
        return 0
    for path in prune(directory):
        print(f"removed {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
