#!/usr/bin/env python3
"""Build the exhibition's page and copy it, with what it is served with, into the app's resources; or check the copy.

The apps show the Web's exhibition as the page `npm run build:exhibit` makes (web/src/exhibit-page), served from one
root with the 3D viewer build the Web registers (web/src/lib/features/experimental-3d/installation.json) and the
Onpu synthesizer the Web serves (web/static/onpu/<hash>/). The copy, apple/Sources/InkuUI/Resources/exhibit/, is made
at build time and never committed (apple/.gitignore): apple/scripts/build-macos.sh and build-ios.sh run this script
before xcodebuild and check the built app with --check --app after it, so a new drawing version needs no Swift commit.
A package built without the copy (a plain `swift build`) declares no such resource and its app offers no exhibition.

The build stops when any of these do not hold, since the app would show every work as its flat picture:
  - the registered viewer draws with the app core's drawing version
  - the page's synthesizer reads the Onpu the app core writes, and web/static/onpu is current with its sources
  - the page is current with the sources it was made from

  sync-exhibit.py              install web/node_modules when it does not match the lock, build the page, copy
  sync-exhibit.py --check      check the gates and compare every file of the copy with its source
  sync-exhibit.py --check --app PATH/Inku.app   the same, then for the copy inside a built application
                                               (a macOS bundle with Contents/, or a flat iOS bundle)
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
WEB = ROOT / "web"
PAGE = WEB / "build-exhibit"
WEB_REGISTRATION = WEB / "src/lib/features/experimental-3d/installation.json"
APP_COPY = ROOT / "apple/Sources/InkuUI/Resources/exhibit"
# The copy an earlier checkout made of the 3D viewer alone; it is no longer a resource of the package.
EARLIER_COPY = ROOT / "apple/Sources/InkuUI/Resources/ddl3d"
BUNDLED = Path("Contents/Resources/InkuApple_InkuUI.bundle/Contents/Resources/exhibit")
# An iOS application and its resource bundle are flat (no Contents/).
BUNDLED_IOS = Path("InkuApple_InkuUI.bundle/exhibit")
# Web configuredViewer (web/src/lib/features/experimental-3d/input.ts) and the app's ExhibitInstallation.
VIEWER_URL = re.compile(r"^/experimental/ddl-3d/([a-zA-Z0-9][a-zA-Z0-9._-]{0,63})/index\.html$")
ONPU_DIRECTORY = re.compile(r"^onpu/[0-9a-f]{8}$")
IGNORED = {".DS_Store"}


class SyncError(Exception):
    pass


def run(*command: str) -> None:
    if subprocess.run(command, cwd=WEB).returncode != 0:
        raise SyncError(f"`{' '.join(command)}` failed in web/")


def registered_viewer() -> str:
    """The registered viewer's URL, empty when the Web registers none."""
    value = json.loads(WEB_REGISTRATION.read_text(encoding="utf-8")).get("viewerUrl")
    if value == "" or (isinstance(value, str) and VIEWER_URL.match(value)):
        return value
    raise SyncError(f"{WEB_REGISTRATION.relative_to(ROOT)} names no versioned viewer: {value!r}")


def dependencies_match() -> bool:
    """Whether web/node_modules holds what web/package-lock.json locks (npm's own record of what it installed)."""
    record = WEB / "node_modules/.package-lock.json"
    if not record.is_file():
        return False
    locked = json.loads((WEB / "package-lock.json").read_text(encoding="utf-8"))["packages"]
    installed = json.loads(record.read_text(encoding="utf-8"))["packages"]
    same = all(name in locked and (entry.get("version"), entry.get("integrity"))
               == (locked[name].get("version"), locked[name].get("integrity")) for name, entry in installed.items())
    return same and all(name in installed or entry.get("optional") for name, entry in locked.items() if name)


def constant(path: str, pattern: str) -> str:
    found = re.search(pattern, (ROOT / path).read_text(encoding="utf-8"))
    if not found:
        raise SyncError(f"cannot read a version from {path}")
    return found[1]


def core_versions() -> dict:
    """What the core built into the app draws and composes with."""
    return {
        "render": constant("core/crates/inku-render/src/lib.rs", r'pub const RENDER_ENGINE_VERSION: &str = "([^"]+)";'),
        "schema": constant("core/crates/inku-onpu/src/types.rs", r'pub const ONPU_SCHEMA: &str = "([^"]+)";'),
        "engineVersion": int(constant("core/crates/inku-onpu/src/types.rs", r"pub const ONPU_ENGINE_VERSION: u32 = (\d+);")),
        "voicesAssetSha256": constant("core/crates/inku-onpu/src/voices.rs",
                                      r'pub const VOICES_ASSET_SHA256: &str =\s*"([0-9a-f]{64})";'),
    }


def version_mismatches(manifest: dict, core: dict) -> list[str]:
    """How the page's viewer and synthesizer differ from the app's core."""
    found = []
    viewer = manifest["viewer"]["engineVersion"]
    if viewer != core["render"]:
        found.append(f"the registered 3D viewer draws with version {viewer}, the app's core with {core['render']}")
    for key in ("schema", "engineVersion", "voicesAssetSha256"):
        if manifest["onpu"][key] != core[key]:
            found.append(f"the page's synthesizer reads Onpu {key} {manifest['onpu'][key]}, the app's core writes {core[key]}")
    return found


def manifest() -> dict:
    path = PAGE / "exhibit.json"
    if not path.is_file():
        raise SyncError("no exhibition page; run apple/scripts/sync-exhibit.py")
    return json.loads(path.read_text(encoding="utf-8"))


def gates() -> dict:
    run("node", "scripts/build-onpu-wasm.mjs", "--check-current")
    run("node", "scripts/exhibit-source.mjs", str(PAGE))
    page = manifest()
    if page["viewer"]["url"] != registered_viewer():
        raise SyncError("the exhibition page was built for another 3D viewer; run apple/scripts/sync-exhibit.py")
    mismatches = version_mismatches(page, core_versions())
    if mismatches:
        raise SyncError("; ".join(mismatches))
    return page


def files(directory: Path) -> dict[str, str]:
    """SHA-256 of every regular file below `directory`, by relative path. Links are refused."""
    result: dict[str, str] = {}
    for path in sorted(directory.rglob("*")):
        if path.name in IGNORED:
            continue
        if path.is_symlink():
            raise SyncError(f"{path} is a symbolic link")
        if path.is_file():
            result[path.relative_to(directory).as_posix()] = hashlib.sha256(path.read_bytes()).hexdigest()
    return result


def parts(page: dict) -> list[tuple[str, Path]]:
    """What the app serves from one root: where each folder goes, and what it is copied from."""
    viewer = VIEWER_URL.match(page["viewer"]["url"])[1]
    onpu = page["onpu"]["directory"]
    if not ONPU_DIRECTORY.match(onpu):
        raise SyncError(f"the page names no synthesizer folder: {onpu!r}")
    return [("", PAGE), (f"experimental/ddl-3d/{viewer}/", WEB / f"static/experimental/ddl-3d/{viewer}"),
            (f"{onpu}/", WEB / f"static/{onpu}")]


def expected_files(page: dict) -> dict[str, str]:
    expected: dict[str, str] = {}
    for prefix, source in parts(page):
        found = files(source)
        if not found:
            raise SyncError(f"{source.relative_to(ROOT)} has no files")
        expected.update({prefix + name: digest for name, digest in found.items()})
    return expected


def compare(page: dict, copy: Path, label: str) -> None:
    if not copy.is_dir():
        raise SyncError(f"{label}: no copy of the exhibition; run apple/scripts/sync-exhibit.py and build again")
    expected, actual = expected_files(page), files(copy)
    missing = sorted(set(expected) - set(actual))
    extra = sorted(set(actual) - set(expected))
    different = sorted(key for key in set(expected) & set(actual) if expected[key] != actual[key])
    if missing or extra or different:
        raise SyncError(f"{label}: differs from its sources: missing {missing}, extra {extra}, different {different}")
    print(f"{label}: {len(expected)} files of the exhibition compared; all SHA-256 equal")


def remove(directory: Path) -> None:
    if directory.is_symlink():
        raise SyncError(f"{directory} is a symbolic link")
    if directory.is_dir():
        shutil.rmtree(directory)


def sync() -> None:
    remove(EARLIER_COPY)
    if registered_viewer() == "":
        remove(APP_COPY)
        print("The Web registers no 3D viewer; the app offers no exhibition")
        return
    if not dependencies_match():
        run("npm", "ci")
    run("npm", "run", "build:exhibit")
    page = gates()
    if APP_COPY.is_dir() and files(APP_COPY) == expected_files(page):
        print(f"Exhibition copy unchanged: {APP_COPY.relative_to(ROOT)}")
        return
    remove(APP_COPY)
    for prefix, source in parts(page):
        files(source)  # refuses links before anything is copied
        shutil.copytree(source, APP_COPY / prefix, ignore=shutil.ignore_patterns(*IGNORED), dirs_exist_ok=True)
    print(f"Copied the exhibition into {APP_COPY.relative_to(ROOT)}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="check instead of building and copying")
    parser.add_argument("--app", type=Path, help="with --check, also compare the copy inside this built Inku.app")
    arguments = parser.parse_args()
    try:
        if not arguments.check:
            if arguments.app:
                parser.error("--app needs --check")
            sync()
        if registered_viewer() == "":
            return 0
        page = gates()
        compare(page, APP_COPY, str(APP_COPY.relative_to(ROOT)))
        if arguments.app:
            bundled = arguments.app / (BUNDLED if (arguments.app / "Contents").is_dir() else BUNDLED_IOS)
            compare(page, bundled, str(bundled))
    except (SyncError, OSError, ValueError, KeyError) as error:
        print(f"Exhibition check failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
