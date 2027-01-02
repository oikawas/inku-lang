"""Direct compatibility coverage for account password credentials."""

from __future__ import annotations

from hashlib import pbkdf2_hmac

import pytest

from inku_server import db
from inku_server.persistence import accounts


def test_accounts_owns_password_credentials_and_db_delegates() -> None:
    stored = db._hash_password("password-123")
    assert db.verify_password("password-123", stored)
    assert hasattr(accounts, "DUMMY_PASSWORD_HASH")
    assert db._DUMMY_PASSWORD_HASH is accounts.DUMMY_PASSWORD_HASH


def test_password_hash_preserves_exact_format_and_cost(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    hash_password = accounts.hash_password
    salt = bytes(range(16))
    monkeypatch.setattr(accounts.secrets, "token_bytes", lambda size: salt)
    expected = pbkdf2_hmac("sha256", b"password-123", salt, 310_000)
    assert hash_password("password-123") == (
        f"pbkdf2_sha256$310000${salt.hex()}${expected.hex()}"
    )
    with pytest.raises(ValueError, match="password is required"):
        hash_password("")


def test_password_verification_preserves_valid_wrong_and_malformed() -> None:
    hash_password = accounts.hash_password
    stored = hash_password("correct-password")
    assert accounts.verify_password("correct-password", stored) is True
    assert accounts.verify_password("wrong-password", stored) is False
    for malformed in ("", "broken", "sha256$1$00$00", "pbkdf2_sha256$x$00$00"):
        assert accounts.verify_password("password", malformed) is False


@pytest.mark.parametrize("iterations", [0, -1])
def test_password_verification_rejects_nonpositive_cost_before_kdf(
    monkeypatch: pytest.MonkeyPatch,
    iterations: int,
) -> None:
    def unexpected_kdf(*_args, **_kwargs):
        raise AssertionError("invalid work factors must not reach PBKDF2")

    monkeypatch.setattr(accounts, "pbkdf2_hmac", unexpected_kdf)
    stored = f"pbkdf2_sha256${iterations}$00$00"
    assert accounts.verify_password("password", stored) is False


def test_dummy_hash_remains_a_valid_timing_guard() -> None:
    assert accounts.verify_password(
        "inku-nonexistent-account-timing-guard", accounts.DUMMY_PASSWORD_HASH
    )
    assert not accounts.verify_password("wrong", accounts.DUMMY_PASSWORD_HASH)
