"""Small application-level guards that also work in container deployments."""

from __future__ import annotations

import os
import logging
import time
import urllib.parse
from collections import OrderedDict, deque
from collections.abc import Callable
from dataclasses import dataclass
from threading import BoundedSemaphore, Lock
import anyio
from .error_detail import DB_WRITE_LOCKED_DETAIL
from starlette.exceptions import HTTPException
from starlette.responses import JSONResponse
from starlette.types import ASGIApp, Message, Receive, Scope, Send

_logger = logging.getLogger(__name__)

# Redis shared pool
_REDIS_CLIENT = None
_REDIS_INITIALIZED = False


def _url_without_credentials(url: str) -> str:
    """The URL as a log line may show it: `redis://:secret@host` carries a password."""
    try:
        parts = urllib.parse.urlsplit(url)
        port = parts.port
    except ValueError:
        return "<unparseable URL>"
    if parts.username is None and parts.password is None:
        return url
    host = parts.hostname or ""
    netloc = f"{host}:{port}" if port else host
    return urllib.parse.urlunsplit((parts.scheme, netloc, parts.path, parts.query, parts.fragment))


def _get_redis_client():
    global _REDIS_CLIENT, _REDIS_INITIALIZED
    if _REDIS_INITIALIZED:
        return _REDIS_CLIENT

    _REDIS_INITIALIZED = True
    redis_url = os.getenv("INKU_REDIS_URL")
    if not redis_url:
        return None

    try:
        import redis
        client = redis.from_url(redis_url, decode_responses=True)
        client.ping()
        _REDIS_CLIENT = client
        _logger.info("Connected to Redis for distributed rate limiting.")
    except Exception as e:
        _logger.warning(
            f"Failed to connect to Redis at {_url_without_credentials(redis_url)}: {e}. "
            "Falling back to in-memory rate limiter."
        )
        _REDIS_CLIENT = None
    return _REDIS_CLIENT


class RequestBodyLimitMiddleware:
    """Reject oversized request bodies, including chunked requests."""

    def __init__(self, app: ASGIApp, *, max_bytes: int, upload_limits: dict[str, int] | None = None) -> None:
        self.app = app
        self.max_bytes = max(1, max_bytes)
        self.upload_limits = upload_limits or {}

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] != "http":
            await self.app(scope, receive, send)
            return

        upload_limit = self.upload_limits.get(scope["path"]) if scope["method"] == "POST" else None
        max_bytes = upload_limit or self.max_bytes
        headers = dict(scope.get("headers") or [])
        content_length = headers.get(b"content-length")
        if content_length:
            try:
                if int(content_length) > max_bytes:
                    await self._reject(scope, receive, send)
                    return
            except ValueError:
                await self._reject(scope, receive, send)
                return

        received = 0
        if upload_limit is not None:
            # The multipart parser spools files to disk. Count the stream
            # without retaining a second copy of an entire upload in memory.
            async def receive_upload() -> Message:
                nonlocal received
                message = await receive()
                if message["type"] == "http.request":
                    received += len(message.get("body", b""))
                    if received > max_bytes:
                        raise HTTPException(413, "request body is too large")
                return message

            await self.app(scope, receive_upload, send)
            return
        messages: list[Message] = []
        while True:
            message = await receive()
            messages.append(message)
            if message["type"] == "http.disconnect":
                return
            if message["type"] == "http.request":
                received += len(message.get("body", b""))
                if received > max_bytes:
                    await self._reject(scope, receive, send)
                    return
                if not message.get("more_body", False):
                    break

        message_index = 0

        async def replay_receive() -> Message:
            nonlocal message_index
            if message_index < len(messages):
                message = messages[message_index]
                message_index += 1
                return message
            # The buffered body is exhausted; fall through to the real channel so
            # http.disconnect still reaches the app. Returning a synthetic empty
            # http.request here would hang any streaming response, which waits
            # for a disconnect message.
            return await receive()

        await self.app(scope, replay_receive, send)

    async def _reject(self, scope: Scope, receive: Receive, send: Send) -> None:
        response = JSONResponse(
            {"detail": "request body is too large"},
            status_code=413,
        )
        await response(scope, receive, send)


class ConcurrencyLimitMiddleware:
    """Reject excess in-flight requests before buffering their bodies.

    The liveness check (``GET /health``) is not counted: long streams can hold
    every slot, and the container health check must still answer then.
    """

    _UNCOUNTED_PATHS = frozenset({"/health"})

    def __init__(self, app: ASGIApp, *, max_requests: int) -> None:
        self.app = app
        self._slots = BoundedSemaphore(max(1, max_requests))

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] != "http" or scope.get("path") in self._UNCOUNTED_PATHS:
            await self.app(scope, receive, send)
            return
        if not self._slots.acquire(blocking=False):
            response = JSONResponse(
                {"detail": "server request capacity is full"},
                status_code=503,
                headers={"Retry-After": "1"},
            )
            await response(scope, receive, send)
            return
        try:
            await self.app(scope, receive, send)
        finally:
            self._slots.release()


_UNSAFE_METHODS = frozenset({"POST", "PUT", "PATCH", "DELETE"})


class CrossSiteWriteGuardMiddleware:
    """Refuse a request that changes something when the browser says another site sent it.

    Single-user mode answers every request without credentials as the owner,
    an administrator. A page on any other site could therefore have the
    owner's browser send a POST that needs no body -- start a backup, rebuild
    the thumbnails, reload the plugins -- and a browser sends that without a
    CORS preflight. Browsers mark such a request `Sec-Fetch-Site: cross-site`.
    The CLI and the Android app send no such header, and the Web's own proxy
    forwards `same-origin`, so they pass untouched; so does an origin the CORS
    policy admits, which is a cross-site client someone configured on purpose.
    """

    def __init__(self, app: ASGIApp, *, origin_allowed: Callable[[str], bool]) -> None:
        self.app = app
        self._origin_allowed = origin_allowed

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] == "http" and scope.get("method", "GET").upper() in _UNSAFE_METHODS:
            headers = dict(scope.get("headers") or [])
            if headers.get(b"sec-fetch-site") == b"cross-site":
                origin = headers.get(b"origin", b"").decode("latin-1")
                if not (origin and self._origin_allowed(origin)):
                    response = JSONResponse({"detail": "cross-site request refused"}, status_code=403)
                    await response(scope, receive, send)
                    return
        await self.app(scope, receive, send)




class DbWriteLockMiddleware:
    """Refuse every request that would write while an administrator has locked writes.

    The saved records then hold still: a copy of the database can be counted,
    and what the copy says stays true until the service stops. The switch
    itself, and signing in and out, still pass, so an administrator can always
    unlock. The lock is read from the database on each such request, so every
    process of the Server follows it at once; if it cannot be read, the request
    is refused rather than let through.
    """

    def __init__(self, app: ASGIApp, *, is_locked: Callable[[], bool], exempt_paths: frozenset[str]) -> None:
        self.app = app
        self._is_locked = is_locked
        self._exempt_paths = exempt_paths

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if (
            scope["type"] == "http"
            and scope.get("method", "GET").upper() in _UNSAFE_METHODS
            and scope.get("path", "") not in self._exempt_paths
        ):
            try:
                locked = await anyio.to_thread.run_sync(self._is_locked)
            except Exception:  # noqa: BLE001
                locked = True
            if locked:
                response = JSONResponse({"detail": DB_WRITE_LOCKED_DETAIL}, status_code=503)
                await response(scope, receive, send)
                return
        await self.app(scope, receive, send)


@dataclass(frozen=True)
class RateLimitResult:
    allowed: bool
    retry_after: int = 0


class SlidingWindowRateLimiter:
    """Bounded in-process or distributed limiter.

    Uses Redis if INKU_REDIS_URL is set and redis-py is installed,
    falling back to in-memory deque otherwise.
    """

    def __init__(self, *, attempts: int, window_seconds: int, max_keys: int = 10_000) -> None:
        self.attempts = max(1, attempts)
        self.window_seconds = max(1, window_seconds)
        self.max_keys = max(100, max_keys)
        self._entries: OrderedDict[str, deque[float]] = OrderedDict()
        self._lock = Lock()

    def check(self, key: str, *, now: float | None = None) -> RateLimitResult:
        redis_client = _get_redis_client()
        if redis_client is not None:
            try:
                redis_key = f"ratelimit:{key}"
                now_timestamp = time.time() if now is None else now
                clear_before = now_timestamp - self.window_seconds

                pipe = redis_client.pipeline()
                pipe.zremrangebyscore(redis_key, 0, clear_before)
                pipe.zcard(redis_key)
                pipe.zadd(redis_key, {str(now_timestamp): now_timestamp})
                pipe.expire(redis_key, self.window_seconds)
                results = pipe.execute()

                count = results[1]
                if count >= self.attempts:
                    oldest_items = redis_client.zrange(redis_key, 0, 0, withscores=True)
                    if oldest_items:
                        oldest = oldest_items[0][1]
                        retry_after = max(1, int(self.window_seconds - (now_timestamp - oldest)))
                    else:
                        retry_after = self.window_seconds
                    return RateLimitResult(False, retry_after)
                return RateLimitResult(True)
            except Exception as e:
                _logger.error(f"Redis rate limiting error: {e}. Falling back to in-memory check.")

        # In-memory fallback
        timestamp = time.monotonic() if now is None else now
        cutoff = timestamp - self.window_seconds
        with self._lock:
            attempts = self._entries.pop(key, deque())
            while attempts and attempts[0] <= cutoff:
                attempts.popleft()
            if len(attempts) >= self.attempts:
                self._entries[key] = attempts
                retry_after = max(1, int(self.window_seconds - (timestamp - attempts[0])))
                return RateLimitResult(False, retry_after)
            attempts.append(timestamp)
            self._entries[key] = attempts
            while len(self._entries) > self.max_keys:
                self._entries.popitem(last=False)
            return RateLimitResult(True)

    def reset(self, key: str) -> None:
        redis_client = _get_redis_client()
        if redis_client is not None:
            try:
                redis_client.delete(f"ratelimit:{key}")
                return
            except Exception as e:
                _logger.error(f"Failed to reset Redis rate limit for {key}: {e}")

        with self._lock:
            self._entries.pop(key, None)
