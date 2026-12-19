"""Shared fixtures of the CLI tests."""

from __future__ import annotations

import pytest

from fake_pipeline import FakePipeline


@pytest.fixture
def make_pipeline():
    """The fake pipeline server class, for a test that needs its own variant of it."""
    return FakePipeline
