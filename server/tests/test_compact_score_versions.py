"""A Score newer than the schema lists takes the compact route, as the core reads it (S4)."""
from typing import get_args

from inku_server.api_core.rendering import _COMPACT_SCORE_VERSIONS
from inku_server.schema import ScoreVersion


def test_every_listed_version_from_0_10_is_compact_and_the_older_are_not():
    for version in get_args(ScoreVersion):
        major_minor = tuple(int(part) for part in version.split("."))[:2]
        assert (version in _COMPACT_SCORE_VERSIONS) == (major_minor >= (0, 10)), version


def test_a_version_newer_than_the_newest_listed_is_compact():
    for version in ("0.27.0", "0.26.1", "0.100.0", "1.0.0"):
        assert version in _COMPACT_SCORE_VERSIONS, version


def test_what_is_no_version_is_not_compact():
    for version in ("", "x", "0.9.5", "0.27", "0.27.0.1", "0.27.0-beta", " 0.27.0", None, 27, ["0.27.0"]):
        assert version not in _COMPACT_SCORE_VERSIONS, version
