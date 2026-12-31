"""The pre-release SQLite package check reads apt-cache policy without Docker."""

from __future__ import annotations

import importlib.util
import json
import pathlib
import sys
import types

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "server/scripts/check_sqlite_package_candidate.py"

# Based on ubuntu:22.04 arm64 policy from 2026-12-08, updated to .13 with libsqlite3-0 marked as
# installed to cover the "***" row and its dpkg status source.
POLICY_013 = """\
libsqlite3-0:
  Installed: 3.37.2-2
  Candidate: 3.37.2-2ubuntu0.13
  Version table:
     3.37.2-2ubuntu0.13 500
        500 http://ports.ubuntu.com/ubuntu-ports jammy-updates/main arm64 Packages
        500 http://ports.ubuntu.com/ubuntu-ports jammy-security/main arm64 Packages
 *** 3.37.2-2 500
        500 http://ports.ubuntu.com/ubuntu-ports jammy/main arm64 Packages
        100 /var/lib/dpkg/status
libsqlite3-dev:
  Installed: (none)
  Candidate: 3.37.2-2ubuntu0.13
  Version table:
     3.37.2-2ubuntu0.13 500
        500 http://ports.ubuntu.com/ubuntu-ports jammy-updates/main arm64 Packages
        500 http://ports.ubuntu.com/ubuntu-ports jammy-security/main arm64 Packages
     3.37.2-2 500
        500 http://ports.ubuntu.com/ubuntu-ports jammy/main arm64 Packages
"""


def _module() -> types.ModuleType:
    spec = importlib.util.spec_from_file_location("check_sqlite_package_candidate", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    # dataclasses look their module up in sys.modules while the class is made.
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_policy_rows_are_read_without_source_lines() -> None:
    policies = _module().parse_policy(POLICY_013)
    assert set(policies) == {"libsqlite3-0", "libsqlite3-dev"}
    assert policies["libsqlite3-0"].candidate == "3.37.2-2ubuntu0.13"
    assert policies["libsqlite3-0"].versions == ("3.37.2-2ubuntu0.13", "3.37.2-2")
    assert policies["libsqlite3-dev"].versions == ("3.37.2-2ubuntu0.13", "3.37.2-2")


def test_offered_pin_passes_and_a_removed_pin_names_the_candidate() -> None:
    module = _module()
    policies = module.parse_policy(POLICY_013)
    assert module.judge("linux/arm64", policies, "3.37.2-2ubuntu0.13") == []
    findings = module.judge("linux/arm64", policies, "3.37.2-2ubuntu0.8")
    assert [(f.package, f.candidate) for f in findings] == [
        ("libsqlite3-0", "3.37.2-2ubuntu0.13"),
        ("libsqlite3-dev", "3.37.2-2ubuntu0.13"),
    ]
    message = module.failure_message(findings, "3.37.2-2ubuntu0.8", "3.37.2")
    assert "Raise ubuntu_package_version in server/runtime/sqlite.json to 3.37.2-2ubuntu0.13" in message
    assert "not enough" not in message


def test_a_candidate_of_another_engine_says_raising_is_not_enough() -> None:
    module = _module()
    text = POLICY_013.replace("3.37.2-2ubuntu0.13", "3.40.1-1ubuntu0.1")
    findings = module.judge("linux/amd64", module.parse_policy(text), "3.37.2-2ubuntu0.13")
    message = module.failure_message(findings, "3.37.2-2ubuntu0.13", "3.37.2")
    assert "to 3.40.1-1ubuntu0.1" in message
    assert "upstream version 3.40.1 differs from sqlite_version 3.37.2" in message


def test_missing_package_and_disagreeing_architectures_fail() -> None:
    module = _module()
    only_runtime = POLICY_013.split("libsqlite3-dev:")[0]
    findings = module.judge("linux/amd64", module.parse_policy(only_runtime), "3.37.2-2ubuntu0.13")
    assert [(f.package, f.candidate) for f in findings] == [("libsqlite3-dev", None)]
    split = [
        module.Finding("linux/amd64", "libsqlite3-0", "3.37.2-2ubuntu0.11"),
        module.Finding("linux/arm64", "libsqlite3-0", "3.37.2-2ubuntu0.13"),
    ]
    assert "disagree" in module.failure_message(split, "3.37.2-2ubuntu0.8", "3.37.2")


def test_upstream_version_drops_epoch_and_revision() -> None:
    module = _module()
    assert module.upstream_version("3.37.2-2ubuntu0.13") == "3.37.2"
    assert module.upstream_version("1:3.40.1-1") == "3.40.1"
    assert module.upstream_version("3.37.2") == "3.37.2"


def test_base_image_is_the_sqlite_stage_of_the_api_dockerfile() -> None:
    assert _module().base_image() == "ubuntu:22.04"


def test_main_uses_the_override_and_reports_exit_codes(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    module = _module()
    calls: list[str] = []

    def fake_fetch(image: str, platform: str) -> str:
        calls.append(platform)
        return POLICY_013

    monkeypatch.setattr(module, "fetch_policy", fake_fetch)
    assert module.main([]) == 0
    assert calls == ["linux/amd64", "linux/arm64"]
    assert module.main(["--package-version", "3.37.2-2ubuntu0.8", "--platform", "linux/amd64"]) == 1
    assert "to 3.37.2-2ubuntu0.13" in capsys.readouterr().err


def test_missing_docker_is_a_named_failure(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str], tmp_path: pathlib.Path
) -> None:
    module = _module()
    monkeypatch.setattr(module.shutil, "which", lambda name: None)
    assert module.main([]) == 2
    assert "docker was not found" in capsys.readouterr().err
    broken = tmp_path / "sqlite.json"
    broken.write_text(json.dumps({"sqlite_version": "3.37.2"}))
    assert module.main(["--contract", str(broken)]) == 2
