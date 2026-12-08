#!/usr/bin/env python3
"""Check that Ubuntu still offers the pinned release SQLite packages.

The API image installs ``libsqlite3-0`` and ``libsqlite3-dev`` at exactly
``ubuntu_package_version`` from ``server/runtime/sqlite.json``. Ubuntu removes
superseded security revisions from apt, and then the image build stops midway
(v2.15.529 on 2026-12-08, when 3.37.2-2ubuntu0.8 disappeared). This check runs
``apt-cache policy`` in the same base image for amd64 and arm64 before any image
is built, so the same stop is seen early and names the revision to pin instead.
It never changes the pin: the exact pin and its stop stay as the SPEC requires.

Exit status: 0 when every architecture offers the pin, 1 when one does not,
2 when the check could not run (no Docker, a failed container, unreadable
inputs).
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CONTRACT = ROOT / "server/runtime/sqlite.json"
DOCKERFILE = ROOT / "server/Dockerfile"
PACKAGES = ("libsqlite3-0", "libsqlite3-dev")
PLATFORMS = ("linux/amd64", "linux/arm64")
SQLITE_STAGE = "sqlite-library"

_HEADER = re.compile(r"^(\S+):$")
_CANDIDATE = re.compile(r"^\s+Candidate:\s+(\S+)$")
# Version rows are indented five columns ("     V PRIO", or " *** V PRIO" for the
# installed one); their source rows are indented further and carry a location.
_VERSION_ROW = re.compile(r"^ (?:\*\*\*|   ) (\S+) (-?\d+)$")


class CheckError(RuntimeError):
    """The check could not run, so nothing is known about the pin."""


@dataclass(frozen=True)
class PackagePolicy:
    candidate: str | None
    versions: tuple[str, ...]


@dataclass(frozen=True)
class Finding:
    platform: str
    package: str
    candidate: str | None


def base_image(dockerfile: Path = DOCKERFILE) -> str:
    """Return the image of the Dockerfile stage that installs the SQLite packages."""
    pattern = re.compile(rf"^FROM\s+(\S+)\s+AS\s+{SQLITE_STAGE}\s*$", re.IGNORECASE)
    for line in dockerfile.read_text(encoding="utf-8").splitlines():
        match = pattern.match(line.strip())
        if match:
            return match.group(1)
    raise CheckError(f"{dockerfile} has no 'FROM <image> AS {SQLITE_STAGE}' stage")


def upstream_version(debian_version: str) -> str:
    """Return the upstream part of a Debian version: no epoch, no revision."""
    version = debian_version.split(":", 1)[1] if ":" in debian_version else debian_version
    return version.rsplit("-", 1)[0] if "-" in version else version


def parse_policy(text: str) -> dict[str, PackagePolicy]:
    """Read ``apt-cache policy`` output into each package's candidate and versions."""
    policies: dict[str, PackagePolicy] = {}
    package: str | None = None
    candidate: str | None = None
    versions: list[str] = []

    def close() -> None:
        if package is not None:
            policies[package] = PackagePolicy(candidate, tuple(versions))

    for line in text.splitlines():
        header = _HEADER.match(line)
        if header:
            close()
            package, candidate, versions = header.group(1), None, []
            continue
        if package is None:
            continue
        found = _CANDIDATE.match(line)
        if found:
            value = found.group(1)
            candidate = None if value == "(none)" else value
            continue
        row = _VERSION_ROW.match(line)
        if row:
            versions.append(row.group(1))
    close()
    return policies


def judge(platform: str, policies: dict[str, PackagePolicy], pin: str) -> list[Finding]:
    """Return one finding per package whose versions do not include the pin."""
    findings = []
    for package in PACKAGES:
        policy = policies.get(package)
        if policy is None or pin not in policy.versions:
            findings.append(Finding(platform, package, policy.candidate if policy else None))
    return findings


def newer_candidates(platform: str, policies: dict[str, PackagePolicy], pin: str) -> list[Finding]:
    """Packages that still offer the pin but whose candidate is another revision."""
    return [
        Finding(platform, package, policies[package].candidate)
        for package in PACKAGES
        if package in policies
        and pin in policies[package].versions
        and policies[package].candidate not in (None, pin)
    ]


def failure_message(findings: list[Finding], pin: str, sqlite_version: str) -> str:
    lines = [f"Ubuntu no longer offers the pinned SQLite package revision {pin}:"]
    for item in findings:
        lines.append(
            f"  {item.platform} {item.package}: candidate {item.candidate or '(none: package not found)'}"
        )
    candidates = sorted({item.candidate for item in findings if item.candidate})
    if len(candidates) == 1:
        candidate = candidates[0]
        lines.append(
            f"Raise ubuntu_package_version in server/runtime/sqlite.json to {candidate} "
            f"(confirm that its engine version is still sqlite_version {sqlite_version})."
        )
        upstream = upstream_version(candidate)
        if upstream != sqlite_version:
            lines.append(
                f"The candidate's upstream version {upstream} differs from sqlite_version "
                f"{sqlite_version}: raising the revision alone is not enough. A different "
                "SQLite engine changes the pinned release contract (SPEC) and the image's "
                "version checks; decide that change first."
            )
    elif candidates:
        lines.append(
            "Architectures or packages disagree on the candidate ("
            + ", ".join(candidates)
            + "); the API image installs one revision for both, so wait until they agree "
            "or choose a revision every architecture offers."
        )
        if any(upstream_version(candidate) != sqlite_version for candidate in candidates):
            lines.append(
                f"At least one candidate is not SQLite {sqlite_version}: raising the revision "
                "alone is not enough."
            )
    else:
        lines.append("No candidate is offered at all; check the base image and its apt sources.")
    return "\n".join(lines)


def fetch_policy(image: str, platform: str) -> str:
    """Run apt-get update and apt-cache policy in ``image`` for ``platform``."""
    if shutil.which("docker") is None:
        raise CheckError(
            "docker was not found on PATH. This check runs apt-cache policy inside "
            f"{image}; start Docker (or install it) and run the check again."
        )
    command = [
        "docker", "run", "--rm", "--pull", "always", "--platform", platform, image,
        "sh", "-c", "apt-get update -qq >/dev/null && apt-cache policy " + " ".join(PACKAGES),
    ]
    try:
        result = subprocess.run(command, capture_output=True, text=True, timeout=600)
    except subprocess.TimeoutExpired as error:
        raise CheckError(f"{platform}: docker did not finish within 600 s") from error
    if result.returncode != 0:
        detail = (result.stderr or result.stdout).strip().splitlines()[-5:]
        raise CheckError(
            f"{platform}: docker run failed with exit {result.returncode}"
            " (is the Docker daemon running and the network reachable?):\n  "
            + "\n  ".join(detail)
        )
    return result.stdout


def load_contract(path: Path) -> dict:
    try:
        contract = json.loads(path.read_text(encoding="utf-8"))
        contract["ubuntu_package_version"], contract["sqlite_version"]
    except (OSError, ValueError, KeyError) as error:
        raise CheckError(f"cannot read the SQLite release contract {path}: {error}") from error
    return contract


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument(
        "--package-version",
        help="check this Ubuntu revision instead of sqlite.json's ubuntu_package_version",
    )
    parser.add_argument(
        "--platform",
        action="append",
        choices=PLATFORMS,
        help="check only this platform (repeatable; default: both)",
    )
    parser.add_argument("--contract", type=Path, default=CONTRACT, help=argparse.SUPPRESS)
    parser.add_argument("--dockerfile", type=Path, default=DOCKERFILE, help=argparse.SUPPRESS)
    args = parser.parse_args(argv)

    try:
        contract = load_contract(args.contract)
        pin = args.package_version or contract["ubuntu_package_version"]
        sqlite_version = contract["sqlite_version"]
        image = base_image(args.dockerfile)
        findings: list[Finding] = []
        notes: list[Finding] = []
        for platform in args.platform or PLATFORMS:
            policies = parse_policy(fetch_policy(image, platform))
            findings += judge(platform, policies, pin)
            notes += newer_candidates(platform, policies, pin)
    except CheckError as error:
        print(f"check_sqlite_package_candidate: {error}", file=sys.stderr)
        return 2

    if findings:
        print(failure_message(findings, pin, sqlite_version), file=sys.stderr)
        return 1
    platforms = ", ".join(args.platform or PLATFORMS)
    print(f"{image} offers libsqlite3-0 and libsqlite3-dev {pin} for {platforms}.")
    for note in notes:
        print(
            f"Note: {note.platform} {note.package} also offers newer candidate {note.candidate}; "
            "the pin still installs."
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
