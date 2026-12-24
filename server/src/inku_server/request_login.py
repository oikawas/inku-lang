"""Which login a request belongs to, and which logins have signed out.

Work the Server carries on after its request has answered belongs to the login
(one session: a browser, a device, a CLI) that asked for it, so that signing
out stops that login's work and leaves the account's other logins alone.

The record lives in this process, as the running work does (the Server runs
one worker process). A login is named by the digest its session row is keyed
by; the token itself is never kept, and neither is written to a log or a saved
execution.
"""

from __future__ import annotations

import threading
from collections import OrderedDict
from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import ContextVar

# A login that has signed out is remembered for the requests that were already
# past authentication then. They last minutes at most, so the oldest go first.
_SIGNED_OUT_KEPT = 4096

_current: ContextVar[str | None] = ContextVar("inku_request_login", default=None)
_lock = threading.Lock()
_signed_out: OrderedDict[str, None] = OrderedDict()
_stops: dict[str, set[threading.Event]] = {}


def bind(login: str | None) -> None:
    """Name the login of the request being served; None for one that cannot sign out."""
    _current.set(login)


def current() -> str | None:
    return _current.get()


def signed_out(login: str | None) -> bool:
    if login is None:
        return False
    with _lock:
        return login in _signed_out


def sign_out(login: str) -> None:
    """Remember that the login has ended, and set the stops its requests are waiting under."""
    with _lock:
        _signed_out[login] = None
        _signed_out.move_to_end(login)
        while len(_signed_out) > _SIGNED_OUT_KEPT:
            _signed_out.popitem(last=False)
        for stop in _stops.get(login, ()):
            stop.set()


@contextmanager
def stopped_by_sign_out(stop: threading.Event) -> Iterator[None]:
    """Set `stop` if the current request's login signs out before the block ends."""
    login = current()
    if login is None:
        yield
        return
    with _lock:
        if login in _signed_out:
            stop.set()
        _stops.setdefault(login, set()).add(stop)
    try:
        yield
    finally:
        with _lock:
            waiting = _stops.get(login, set())
            waiting.discard(stop)
            if not waiting:
                _stops.pop(login, None)
