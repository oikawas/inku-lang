"""Direct ownership coverage for bootstrap-admin password resolution."""

from __future__ import annotations

from inku_server import db
from inku_server.persistence import accounts


def _resolver(values):
    return accounts.BootstrapAdminPasswordResolver(lambda name, default=None: values.get(name, default))


def test_bootstrap_password_factory_receives_runtime_getenv(monkeypatch) -> None:
    received = []

    class Recording:
        def __init__(self, *args):
            received.append(args)

    marker = object()
    monkeypatch.setattr(db._accounts, "BootstrapAdminPasswordResolver", Recording)
    monkeypatch.setattr(db.os, "getenv", marker)
    db._bootstrap_admin_password_resolver()
    assert received == [(marker,)]


def test_bootstrap_password_preserves_insecure_opt_in_spellings_and_fallback() -> None:
    assert _resolver({}).resolve() is None
    for value in ("1", "true", "TRUE", "yes"):
        assert _resolver({"INKU_ALLOW_INSECURE_BOOTSTRAP_ADMIN": value}).resolve() == (
            "inku-admin"
        )
    assert _resolver({"INKU_ALLOW_INSECURE_BOOTSTRAP_ADMIN": "on"}).resolve() is None
