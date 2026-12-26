"""Startup and owner gates shared by the SIWC API, CLI and transport."""

from __future__ import annotations

import asyncio
import ipaddress
import os
import threading
import time
from copy import deepcopy
from dataclasses import dataclass

from .chatgpt_store import ChatGPTError, CredentialStore


@dataclass(frozen=True)
class Startup:
    host: str
    port: int
    self_hosted: bool
    # A fixed sign-in callback (INKU_CHATGPT_CALLBACK_PORT): the Server receives
    # the browser's return itself, even when self-hosted. None: the OS picks a
    # loopback port for each sign-in.
    callback_port: int | None = None
    callback_bind: str = "127.0.0.1"

    @property
    def local_helper(self) -> bool:
        """Whether a sign-in goes through the Mac helper instead of this Server.

        A self-hosted Server without a fixed callback is reached from another
        PC, so the browser's return cannot come back to it. With a callback
        port published on the browser's own loopback (Docker Desktop), it can.
        """
        return self.self_hosted and self.callback_port is None


_startup: Startup | None = None
_stopping = threading.Event()
_cancels: dict[tuple[str, str], threading.Event] = {}
_chatgpt_cancels: set[tuple[str, str]] = set()
_cancel_lock = threading.Lock()


def enabled() -> bool:
    return os.getenv("INKU_CHATGPT_PLAN_ENABLED", "").lower() in {"1", "true", "yes", "on"}


def self_hosted_enabled() -> bool:
    return os.getenv("INKU_CHATGPT_SELF_HOSTED", "").lower() in {"1", "true", "yes", "on"}


def mode_allowed(*, cli: bool = False) -> bool:
    from . import db
    return (os.getenv("INKU_DEVELOPER_MODE", "").lower() in {"1", "true", "yes", "on"}
            or db.single_user_mode_enabled()
            or (self_hosted_enabled() and (cli or bool(_startup and _startup.self_hosted))))


def callback_address() -> tuple[int | None, str]:
    """The fixed sign-in callback, from INKU_CHATGPT_CALLBACK_PORT and INKU_CHATGPT_CALLBACK_BIND.

    The port is a whole number from 1 to 65535; unset or empty, there is no fixed
    callback. The bind address is an IP address, 127.0.0.1 when unset; it is
    read only with a port. A container binds 0.0.0.0 and publishes the port on
    the PC's 127.0.0.1 alone, with the same number on both sides, so the
    browser's Host stays `127.0.0.1:<port>`, as the core requires. A wrong value
    stops the start, naming the variable.
    """
    raw_port = os.getenv("INKU_CHATGPT_CALLBACK_PORT", "").strip()
    raw_bind = os.getenv("INKU_CHATGPT_CALLBACK_BIND", "").strip()
    if not raw_port:
        if raw_bind:
            raise ValueError("INKU_CHATGPT_CALLBACK_BIND is set without INKU_CHATGPT_CALLBACK_PORT")
        return None, "127.0.0.1"
    if not raw_port.isdigit() or not 1 <= int(raw_port) <= 65535:
        raise ValueError("INKU_CHATGPT_CALLBACK_PORT must be a whole number from 1 to 65535")
    bind = raw_bind or "127.0.0.1"
    try:
        ipaddress.ip_address(bind)
    except ValueError:
        raise ValueError("INKU_CHATGPT_CALLBACK_BIND must be an IP address, such as 127.0.0.1 or 0.0.0.0") from None
    return int(raw_port), bind


def configure_startup(host: str, port: int, *, self_hosted: bool) -> None:
    global _startup
    if not self_hosted and host not in {"127.0.0.1", "::1"}:
        raise ChatGPTError("chatgpt_local_bind_required")
    if not 1 <= port <= 65535:
        raise ChatGPTError("chatgpt_startup_unverified")
    callback_port, callback_bind = callback_address()
    _startup = Startup(host, port, self_hosted, callback_port, callback_bind)
    _stopping.clear()


def availability() -> tuple[bool, str | None]:
    if not enabled():
        return False, "chatgpt_disabled"
    if not mode_allowed():
        return False, "chatgpt_mode_not_allowed"
    if _startup is None or _stopping.is_set():
        return False, "chatgpt_startup_unverified"
    return True, None


def check_owner(owner: str, *, cli: bool = False) -> None:
    from . import db
    if cli:
        if not enabled() or not mode_allowed(cli=True):
            raise ChatGPTError("chatgpt_mode_not_allowed")
    else:
        available, reason = availability()
        if not available:
            raise ChatGPTError(reason or "chatgpt_disabled")
    account = db.get_user(owner)
    if not account:
        raise ChatGPTError("chatgpt_owner_not_allowed")
    if db.single_user_mode_enabled():
        fixed = db.single_user_account()
        if not fixed or fixed["id"] != owner:
            raise ChatGPTError("chatgpt_owner_not_allowed")


def cancel_execution(owner: str, execution: str) -> None:
    with _cancel_lock:
        event = _cancels.get((owner, execution))
        if event:
            event.set()


def execution_cancel(owner: str, execution: str, *, chatgpt: bool = False) -> threading.Event:
    with _cancel_lock:
        if chatgpt:
            _chatgpt_cancels.add((owner, execution))
        return _cancels.setdefault((owner, execution), threading.Event())


def begin_execution(owner: str, execution: str, *, chatgpt: bool = False) -> None:
    # Called only when the prior worker has finished. Old requests retain the
    # old event, so a subsequent author action cannot revive cancelled I/O.
    with _cancel_lock:
        _cancels[(owner, execution)] = threading.Event()
        _chatgpt_cancels.discard((owner, execution))
        if chatgpt:
            _chatgpt_cancels.add((owner, execution))


def retire_execution(owner: str, execution: str) -> None:
    with _cancel_lock:
        _cancels.pop((owner, execution), None)
        _chatgpt_cancels.discard((owner, execution))


def cancel_owner(owner: str) -> None:
    with _cancel_lock:
        for (actor, _execution), event in _cancels.items():
            if actor == owner and (actor, _execution) in _chatgpt_cancels:
                event.set()


def stop() -> None:
    _stopping.set()
    with _cancel_lock:
        for event in _cancels.values():
            event.set()
    from .chatgpt_auth import attempts
    attempts.stop()


def check_session(owner: str, profile_id: str, generation: int, cancel: threading.Event | None = None) -> dict:
    check_owner(owner)
    if cancel is not None and cancel.is_set():
        raise ChatGPTError("chatgpt_cancelled")
    profile = CredentialStore().profile(owner, profile_id)
    from .verified_model_catalog import sign_in
    result = sign_in("auth_session", profile=profile, generation=generation)
    if "error" in result:
        raise ChatGPTError(result["error"])
    return profile


def session_checker(owner: str, profile_id: str, generation: int, cancel: threading.Event | None = None, *, validate=None):
    """Reuse one send's validated profile briefly, while checking cancellation every time."""
    checked_at = float("-inf")
    cached = None
    def check(*, force=False):
        nonlocal checked_at, cached
        if cancel is not None and cancel.is_set():
            raise ChatGPTError("chatgpt_cancelled")
        if _stopping.is_set():
            raise ChatGPTError("chatgpt_startup_unverified")
        now = time.monotonic()
        if force or cached is None or now - checked_at >= 1.0:
            cached = (validate or check_session)(owner, profile_id, generation, cancel)
            checked_at = now
        return deepcopy(cached)
    return check


def past_usage_limit(check):
    """`check`, for what is already out: a usage limit another request met does not stop it.

    A request sent may still be answered, and a token refresh sent has spent the
    old refresh token, so its answer must be kept. Everything else stops both.
    """
    def checked(**options):
        try:
            return check(**options)
        except ChatGPTError as error:
            if error.code != "chatgpt_quota":
                raise
    return checked


async def guarded(awaitable, check, deadline: float):
    """Abort a blocked HTTP operation when its trusted runtime changes."""
    task = asyncio.ensure_future(awaitable)
    try:
        while not task.done():
            check()
            if time.monotonic() >= deadline:
                raise TimeoutError
            await asyncio.wait({task}, timeout=min(0.1, max(0, deadline - time.monotonic())))
        check()
        return await task
    finally:
        if not task.done():
            task.cancel()
        await asyncio.gather(task, return_exceptions=True)
