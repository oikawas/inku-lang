"""Direct compatibility coverage for authentication session token hashes."""

from __future__ import annotations

from hashlib import sha256

import pytest

from inku_server import db
from inku_server.persistence import sessions


def test_token_hash_preserves_exact_utf8_sha256_vectors() -> None:
    hash_token = sessions.hash_token
    for token in ("", "raw-token", "認証トークン"):
        assert db._hash_token(token) == hash_token(token) == sha256(token.encode("utf-8")).hexdigest()


def test_token_hash_preserves_raw_input_without_normalization() -> None:
    hash_token = sessions.hash_token
    assert hash_token(" token ") != hash_token("token")
    assert hash_token("Token") != hash_token("token")
    assert len(hash_token("token")) == 64
    assert hash_token("token") == hash_token("token").lower()


def test_session_factory_still_receives_db_compatibility_hash(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    received: list[tuple[object, ...]] = []

    class RecordingStore:
        def __init__(self, *dependencies: object) -> None:
            received.append(dependencies)

    marker = object()
    monkeypatch.setattr(db, "_hash_token", marker)
    monkeypatch.setattr(db._sessions, "SessionStore", RecordingStore)
    db._session_store()
    assert received[0][2] is marker
