"""INFO lines written while `inku_server.api` is imported must reach a handler."""
from __future__ import annotations

import logging

import pytest

from inku_server import logging_setup


@pytest.fixture
def clean_root():
    root = logging.getLogger()
    saved_level, saved_handlers = root.level, list(root.handlers)
    quiet = {n: logging.getLogger(n).level for n in logging_setup._QUIET_LOGGERS}
    yield root
    root.setLevel(saved_level)
    root.handlers[:] = saved_handlers
    for name, level in quiet.items():
        logging.getLogger(name).setLevel(level)


def test_default_warning_root_is_raised_to_info(clean_root):
    clean_root.setLevel(logging.WARNING)
    logging_setup.configure_logging({"enabled": False})
    assert clean_root.level == logging.INFO


def test_operator_debug_level_is_kept(clean_root):
    clean_root.setLevel(logging.DEBUG)
    logging_setup.configure_console_logging()
    assert clean_root.level == logging.DEBUG


def test_http_client_loggers_stay_at_warning(clean_root):
    clean_root.setLevel(logging.WARNING)
    logging.getLogger("httpx").setLevel(logging.NOTSET)
    logging_setup.configure_console_logging()
    assert not logging.getLogger("httpx").isEnabledFor(logging.INFO)
    assert not logging.getLogger("httpcore").isEnabledFor(logging.INFO)


def test_import_time_info_line_reaches_the_handler(clean_root):
    clean_root.setLevel(logging.WARNING)
    seen: list[logging.LogRecord] = []

    class Collect(logging.Handler):
        def emit(self, record):
            seen.append(record)

    clean_root.addHandler(Collect())
    logging_setup.configure_console_logging()
    # The same logger and level api.py uses for "PNG rasterizer: ..." at import.
    logging.getLogger("inku_server.api").info("PNG rasterizer: %s %s", "x", "y")
    assert any(r.getMessage() == "PNG rasterizer: x y" for r in seen)
