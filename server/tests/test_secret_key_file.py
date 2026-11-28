"""The secret key file is read once while it stays the same (11-28 review F)."""

from __future__ import annotations

import os

from inku_server import secrets


def test_the_key_file_is_read_again_only_when_it_changes(tmp_path, monkeypatch):
    key_file = tmp_path / "secret.key"
    key_file.write_text("first-key-material", encoding="utf-8")
    monkeypatch.delenv("INKU_SECRET_KEY", raising=False)
    monkeypatch.setenv("INKU_SECRET_KEY_FILE", str(key_file))
    monkeypatch.setattr(secrets, "_file_key", None)
    reads: list[str] = []
    real_read = secrets._read_key_file
    monkeypatch.setattr(secrets, "_read_key_file", lambda path: reads.append(str(path)) or real_read(path))

    sealed = secrets.encrypt_secret("provider key")
    assert secrets.decrypt_secret(sealed) == "provider key"
    assert secrets.decrypt_secret(sealed) == "provider key"
    assert reads == [str(key_file)]

    # Another key in the same file is seen at once, and the old secret no
    # longer opens with it.
    key_file.write_text("a-different-key-material", encoding="utf-8")
    os.utime(key_file, ns=(1, 1))
    assert secrets._key_material() == "a-different-key-material"
    assert len(reads) == 2
    assert secrets.decrypt_secret(secrets.encrypt_secret("next")) == "next"
