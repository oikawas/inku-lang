"""Command line client for controlling an inku API server."""

from __future__ import annotations

import argparse
import base64
import io
import getpass
import hashlib
import html
import json
import math
import os
import re
import ssl
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
import zipfile
from collections import Counter
from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime
from importlib.metadata import PackageNotFoundError, version
from http.cookies import SimpleCookie
from pathlib import Path
from typing import Any, TypeVar

from inku_analysis import (
    composition_distance as _composition_distance,
    composition_family as _composition_family_from_score,
    motif_signatures as _motif_signatures,
)
from inku_analysis.raster_metrics import measure_dir
from inku_analysis.rasterize_batch import rasterize_dir
from inku_analysis.rasterizer import (
    RasterizerUnavailable,
    rasterizer_backend,
    rasterizer_info,
    svg_to_png,
)
from .watermark import (
    apply_png_watermark,
    apply_svg_watermark,
    read_watermark,
    watermark_settings_from_args,
)

SESSION_COOKIE_NAME = "inku_session"

# The render limits, in the order `config show` reports them. Named here rather
# than derived from the server so the CLI keeps working against a server that
# has not been restarted yet; an unknown name is refused by the API.
RENDER_LIMIT_FIELDS = (
    "max_expanded_primitives",
    "max_expanded_per_instruction",
    "max_instructions",
    "literal_count_threshold",
    "represented_count_min",
    "represented_count_max",
    "ddl_count_max",
    "ddl_count_max_grid",
    "schema_count_max",
)
# The SVG output ceiling (MiB) is saved with the limits but is not a mark budget:
# no work records it, so it is not one of RENDER_LIMIT_FIELDS and `paint --limits`
# does not take it.
SVG_LIMIT_FIELD = "max_generated_svg_mib"
# What the Server's run options take for the composition choices (RunOptions in
# pipeline_product.py).
COMPOSITION_FORMS = ("one_corner", "all_over", "bands", "dividing_line", "grid", "flock_and_stray", "unequal_triangle")
COMPOSITION_MAIN_LAWS = ("B1", "B2", "B3", "B4", "B5", "B6", "B7", "B8", "B9", "B10", "B12", "B15",
                         "C1", "C2", "C3", "C4", "C5", "C6")
COMPOSITION_THESIS_MAX = 400
SVG_LIMIT_MIB_RANGE = (1, 32)
DEFAULT_BASE_URL = "http://127.0.0.1:8100"
DEFAULT_REQUEST_TIMEOUT_SECONDS = 600
SERVER_DEFAULT_MODEL_LABEL = "server default"
SERVER_DEFAULT_PROVIDER_LABEL = "server default"
COLOR_KEYS = ("white", "black", "blue", "red", "green", "gray")
ACHROMATIC_COLOR_KEYS = {"white", "black", "gray"}
CHROMATIC_ACCENT_COLOR_KEYS = {"blue", "red", "green"}
DEFAULT_COLOR_CATALOG_ID = "default"
SVG_PROFILES = ("display", "editable", "compat", "live")
CANVAS_ASPECT_RATIOS = {
    "square": 1.0,
    "golden": 1.618,
    "a4": 1.0 / 1.414,
    "b4": 1.0 / 1.414,
    "pillar": 1.0 / 5.0,
    "oban": 2.0 / 3.0,
    "wide": 2.35,
    "byobu": 2.2,
    "vertical": 9.0 / 16.0,
    "sd_monitor": 4.0 / 3.0,
    "hd_monitor": 16.0 / 9.0,
}

FIGURATIVE_HINT_RE = re.compile(r"\b(body|face|eye|mouth)\b")
CANVAS_ASPECTS = tuple(CANVAS_ASPECT_RATIOS.keys())
COLOR_MARKERS: dict[str, tuple[str, ...]] = {
    "white": ("white", "ivory", "snow", "白", "雪", "光"),
    "black": ("black", "dark", "shadow", "ink", "黒", "闇", "影", "墨"),
    "blue": ("blue", "water", "night", "cold", "sky", "青", "水", "夜", "冷", "空", "湖"),
    "red": ("red", "pink", "warm", "fire", "fruit", "赤", "紅", "桜", "桃", "温", "火", "果実"),
    "green": (
        "green",
        "forest",
        "leaf",
        "grass",
        "moss",
        "bamboo",
        "garden",
        "scent",
        "緑",
        "森",
        "草",
        "苔",
        "竹",
        "庭",
        "香り",
        "芽",
        "落ち葉",
        "若葉",
        "木の葉",
        "葉っぱ",
        "葉脈",
    ),
    "gray": ("gray", "grey", "silver", "ash", "stone", "灰", "銀", "石", "埃"),
}

def _marker_in_text(marker: str, text: str, lower: str) -> bool:
    marker_lower = marker.lower()
    if marker.isascii() and any(ch.isalpha() for ch in marker):
        return re.search(rf"(?<![a-z]){re.escape(marker_lower)}(?![a-z])", lower) is not None
    return marker in text or marker_lower in lower

def _canvas_aspect_ratio(canvas_aspect: str | None) -> float:
    return CANVAS_ASPECT_RATIOS.get(canvas_aspect or "square", CANVAS_ASPECT_RATIOS["square"])
NEGATED_COLOR_MARKERS: dict[str, tuple[str, ...]] = {
    "green": (
        "not green",
        "avoid green",
        "without green",
        "no green",
        "緑には寄せず",
        "緑に寄せず",
        "緑ではなく",
        "緑を避け",
        "緑を使わず",
        "緑なし",
    ),
}
MOTIF_HINT_KEYS = ("leaf_cluster", "paper_shard", "ripple_knot", "mountain_sign")
T = TypeVar("T")

class CliError(RuntimeError):
    """Expected command-line failure."""

class RenderCapacityFull(CliError):
    """The server had no free render slot and said when to ask again."""

    def __init__(self, message: str, retry_after: float) -> None:
        super().__init__(message)
        self.retry_after = retry_after

_RENDER_WAIT_LIMIT_SECONDS = 60.0

def _send_when_render_free(send: Callable[[], T]) -> T:
    """Send again while the server's render slots are full, for up to a minute.

    Only for a request that calls no model and saves nothing, so that sending it
    twice costs and keeps nothing more. Never for paint, batch, compose or
    POST /api/history. The minute counts from the first refusal.
    """
    deadline: float | None = None
    while True:
        try:
            return send()
        except RenderCapacityFull as exc:
            wait = max(1.0, exc.retry_after)
            now = time.monotonic()
            first = deadline is None
            if deadline is None:
                deadline = now + _RENDER_WAIT_LIMIT_SECONDS
            if now + wait > deadline:
                raise
            if first:
                print(f"render capacity is full; waiting and sending again "
                      f"(up to {_RENDER_WAIT_LIMIT_SECONDS:g} seconds)", file=sys.stderr)
            time.sleep(wait)

@dataclass(frozen=True)
class CliConfig:
    base_url: str = DEFAULT_BASE_URL
    token: str | None = None
    username: str | None = None
    stage1_model: str | None = None
    vision_model: str | None = None
    timeout_seconds: int | None = None
    color_catalog: str | None = None
    ca_file: str | None = None

def _config_path() -> Path:
    env_path = os.getenv("INKU_CLI_CONFIG")
    if env_path:
        return Path(env_path).expanduser()
    config_home = Path(os.getenv("XDG_CONFIG_HOME", Path.home() / ".config")).expanduser()
    return config_home / "inku-cli" / "config.json"

def _ca_file(value: str | None) -> str | None:
    if not value:
        return None
    try:
        return str(Path(value).expanduser())
    except (TypeError, RuntimeError) as exc:
        raise CliError("ca_file must be a certificate file path") from exc

def load_config(path: Path | None = None) -> CliConfig:
    path = path or _config_path()
    if not path.exists():
        timeout_env = os.getenv("INKU_CLI_TIMEOUT_SECONDS")
        catalog_env = os.getenv("INKU_COLOR_CATALOG")
        return CliConfig(
            base_url=os.getenv("INKU_BASE_URL", DEFAULT_BASE_URL),
            timeout_seconds=int(timeout_env) if timeout_env else None,
            color_catalog=catalog_env or None,
            ca_file=_ca_file(os.getenv("INKU_CA_FILE")),
        )
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise CliError(f"failed to read config: {path}") from exc
    return CliConfig(
        base_url=str(raw.get("base_url") or os.getenv("INKU_BASE_URL") or DEFAULT_BASE_URL),
        token=raw.get("token") or None,
        username=raw.get("username") or None,
        stage1_model=raw.get("stage1_model") or None,
        # A config written before one model drew both stages may still hold
        # stage2_provider / stage2_model, and one written before the provider
        # flags left may hold stage1_provider / vision_provider; none of them
        # is read or written now.
        vision_model=raw.get("vision_model") or None,
        timeout_seconds=int(raw["timeout_seconds"]) if raw.get("timeout_seconds") is not None else None,
        color_catalog=raw.get("color_catalog") or None,
        ca_file=_ca_file(raw.get("ca_file") or os.getenv("INKU_CA_FILE")),
    )

def save_config(config: CliConfig, path: Path | None = None) -> None:
    path = path or _config_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    data = {
        "base_url": config.base_url,
        "token": config.token,
        "username": config.username,
        "stage1_model": config.stage1_model,
        "vision_model": config.vision_model,
        "timeout_seconds": config.timeout_seconds,
        "color_catalog": config.color_catalog,
    }
    if config.ca_file is not None:
        data["ca_file"] = config.ca_file
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    try:
        path.chmod(0o600)
    except OSError:
        pass

def clear_config(path: Path | None = None) -> None:
    path = path or _config_path()
    try:
        path.unlink()
    except FileNotFoundError:
        pass

def _join_url(base_url: str, path: str) -> str:
    parsed = urllib.parse.urlsplit(path)
    if parsed.scheme or parsed.netloc:
        raise CliError("API path must be relative to the configured inku server")
    if parsed.query or parsed.fragment:
        raise CliError("put query parameters in --query and omit URL fragments")
    return urllib.parse.urljoin(base_url.rstrip("/") + "/", parsed.path.lstrip("/"))

def _extract_session_token(set_cookie: str | None) -> str | None:
    if not set_cookie:
        return None
    cookie = SimpleCookie()
    cookie.load(set_cookie)
    morsel = cookie.get(SESSION_COOKIE_NAME)
    return morsel.value if morsel else None

# The render core's refusal codes (`fixtures/render-refusal-codes.json`), in the
# words the Web uses.
RENDER_REFUSAL_REASONS = {
    "resource_authority": "the work's resource policy could not be confirmed",
    "performance_stopped": "drawing stopped at a limit",
    "invalid_score": "the Score is not in a drawable form",
    "mark_too_large": "a mark is too large",
    "output_too_large": "the drawn SVG is too large",
    "svg_output_too_large": "the drawn SVG exceeded the configured limit, so this work was not saved",
    "non_finite_value": "a value is not a finite number",
    "invalid_saved_performance": "the saved content cannot be read",
    "internal_invariant": "something went wrong inside the drawing core",
    "invalid_svg_limit": "the SVG size limit setting is not valid",
}


def _refused_drawing_message(detail: dict[str, Any]) -> str | None:
    if detail.get("code") != "semantic_violation":
        return None
    reason = RENDER_REFUSAL_REASONS.get(str(detail.get("reason")))
    if reason:
        return f"This Score cannot be drawn: {reason}"
    return "The picture could not be made. You can draw it again."


def _pipeline_continue_hint(detail: dict[str, Any]) -> str:
    """Where a run that stopped for the author's action can be taken up again.

    A 409 from /api/paint that waits for a patch approval or for the author's
    DDL names its run in `current_view`; without the ids the author could only
    read them out of a raw response.
    """
    if detail.get("code") == "render_capacity_full":
        execution = detail.get("pipeline_execution_id")
        if not execution:
            return ""
        variation = detail.get("pipeline_variation_id")
        prefix = f"variation_id={variation} " if variation else ""
        return (
            f"[{prefix}execution_id={execution}; the run is kept: draw it with "
            f"`inku-cli execution perform {execution}` instead of sending the request again]"
        )
    view = detail.get("current_view")
    if not isinstance(view, dict):
        return ""
    variation = detail.get("pipeline_variation_id") or view.get("variation_id")
    execution = detail.get("pipeline_execution_id") or view.get("execution_id")
    if not variation or not execution:
        return ""
    revision = detail.get("current_revision") or (view.get("authority") or {}).get("revision")
    return (
        f"[variation_id={variation} execution_id={execution} revision={revision}; "
        f"continue with `inku-cli execution show {variation}`]"
    )


class ApiClient:
    def __init__(
        self,
        base_url: str,
        token: str | None = None,
        *,
        timeout_seconds: int = DEFAULT_REQUEST_TIMEOUT_SECONDS,
        ca_file: str | None = None,
    ) -> None:
        self.base_url = base_url
        self.token = token
        self.timeout_seconds = timeout_seconds
        self.ca_file = ca_file

    def request(
        self,
        method: str,
        path: str,
        *,
        data: Any = None,
        content: bytes | None = None,
        query: dict[str, Any] | None = None,
        auth: bool = True,
        headers: dict[str, str] | None = None,
    ) -> tuple[Any, urllib.response.addinfourl]:
        raw, response = self.request_raw(
            method,
            path,
            data=data,
            content=content,
            query=query,
            auth=auth,
            headers=headers,
        )
        try:
            parsed = json.loads(raw.decode("utf-8")) if raw else {}
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise CliError("server returned a non-JSON response; use `inku-cli api --output`") from exc
        return parsed, response

    def request_raw(
        self,
        method: str,
        path: str,
        *,
        data: Any = None,
        content: bytes | None = None,
        query: dict[str, Any] | None = None,
        auth: bool = True,
        headers: dict[str, str] | None = None,
    ) -> tuple[bytes, urllib.response.addinfourl]:
        url = _join_url(self.base_url, path)
        if query:
            clean_query = {k: v for k, v in query.items() if v is not None}
            if clean_query:
                url += "?" + urllib.parse.urlencode(clean_query, doseq=True)
        body = None
        request_headers = {"Accept": "application/json"}
        request_headers.update(headers or {})
        if content is not None:
            # A file sent as it is, such as the image POST /api/pipeline/images reads.
            body = content
            request_headers.setdefault("Content-Type", "application/octet-stream")
        elif data is not None:
            body = json.dumps(data, ensure_ascii=False).encode("utf-8")
            request_headers.setdefault("Content-Type", "application/json")
        if auth:
            # Having no stored session is not the same as having no access: a
            # server in single-user mode answers an unauthenticated request as
            # the one person it belongs to. Refusing here would decide that on
            # the client, where the mode is not known. Send it, and turn a 401
            # back into the old advice where the error is handled below.
            if self.token:
                request_headers["Authorization"] = f"Bearer {self.token}"
        req = urllib.request.Request(url, data=body, headers=request_headers, method=method.upper())
        tls_options = {}
        if self.ca_file is not None:
            try:
                tls_options["context"] = ssl.create_default_context(cafile=self.ca_file)
            except FileNotFoundError as exc:
                raise CliError(f"ca_file not found: {self.ca_file}") from exc
            except (OSError, ValueError) as exc:
                raise CliError(f"failed to load ca_file: {self.ca_file}: {exc}") from exc
        try:
            with urllib.request.urlopen(req, timeout=self.timeout_seconds, **tls_options) as response:
                raw = response.read()
                return raw, response
        except urllib.error.HTTPError as exc:
            if exc.code == 401 and auth and not self.token:
                # The server does want to know who this is, and nothing was
                # stored to tell it. Same advice as before single-user mode
                # existed -- it is just given after asking, not instead.
                raise CliError("not logged in; run `inku-cli login` first") from exc
            message = exc.reason
            capacity_full = False
            try:
                parsed_error = json.loads(exc.read().decode("utf-8"))
                message = parsed_error.get("detail") or parsed_error.get("message") or str(parsed_error)
                capacity_full = exc.code == 503 and (
                    message.get("code") == "render_capacity_full" if isinstance(message, dict)
                    else message == "render capacity is full"
                )
                # A refusal with a machine code answers {"code", "message"}.
                if isinstance(message, dict):
                    hint = _pipeline_continue_hint(message)
                    message = (_refused_drawing_message(message) or message.get("message")
                               or message.get("code") or str(message))
                    if hint:
                        message = f"{message} {hint}"
            except Exception:
                pass
            retry_after = exc.headers.get("Retry-After") if exc.code in (429, 503) else None
            suffix = f" (Retry-After: {retry_after})" if retry_after else ""
            text = f"HTTP {exc.code}: {message}{suffix}"
            if capacity_full and retry_after and retry_after.isdigit():
                raise RenderCapacityFull(text, float(retry_after)) from exc
            raise CliError(text) from exc
        except urllib.error.URLError as exc:
            raise CliError(f"failed to connect to {self.base_url}: {exc.reason}") from exc

    def request_text(
        self,
        method: str,
        path: str,
        *,
        data: Any = None,
        query: dict[str, Any] | None = None,
        auth: bool = True,
    ) -> str:
        raw, _ = self.request_raw(
            method,
            path,
            data=data,
            query=query,
            auth=auth,
            headers={"Accept": "image/svg+xml,text/plain,*/*"},
        )
        return raw.decode("utf-8")

def _cli_version() -> str:
    try:
        return version("inku-cli")
    except PackageNotFoundError:
        return "0.1.0"

def _cli_build_number() -> str | None:
    for parent in Path(__file__).resolve().parents:
        candidate = parent / "web" / "BUILD_NUMBER"
        try:
            return candidate.read_text(encoding="utf-8").strip() or None
        except OSError:
            continue
    return None


def _app_version() -> str | None:
    # web/APP_VERSION is the single source the UI and the server also read. An
    # installed CLI with no repository tree above it simply reports nothing,
    # exactly as _cli_build_number does.
    for parent in Path(__file__).resolve().parents:
        candidate = parent / "web" / "APP_VERSION"
        try:
            return candidate.read_text(encoding="utf-8").strip() or None
        except OSError:
            continue
    return None

def _render_color_map(catalog: dict[str, Any]) -> dict[str, str]:
    base = catalog.get("map")
    if not isinstance(base, dict):
        raise CliError(f"invalid color catalog from server: {catalog.get('id')}")
    color_map = {str(key): str(value) for key, value in base.items()}
    palette = catalog.get("palette")
    if isinstance(palette, list):
        for item in palette:
            if isinstance(item, dict) and isinstance(item.get("name"), str) and isinstance(item.get("code"), str):
                color_map[f"palette:{item['name']}"] = item["code"]
    return color_map

def _fetch_color_catalogs(client: ApiClient) -> dict[str, Any]:
    data, _ = client.request("GET", "/api/color-catalogs")
    catalogs = data.get("catalogs")
    if not isinstance(catalogs, list):
        raise CliError("server returned invalid color catalog list")
    by_id: dict[str, dict[str, Any]] = {}
    for catalog in catalogs:
        if isinstance(catalog, dict) and isinstance(catalog.get("id"), str):
            by_id[catalog["id"]] = catalog
    default_id = data.get("default_catalog_id") or DEFAULT_COLOR_CATALOG_ID
    if default_id not in by_id:
        raise CliError("server color catalog list does not include default catalog")
    return {"default_catalog_id": default_id, "catalogs": by_id}

def _catalog_choices(catalog_data: dict[str, Any]) -> tuple[str, ...]:
    catalogs = catalog_data.get("catalogs")
    return tuple(catalogs.keys()) if isinstance(catalogs, dict) else ()

def _catalog_by_id(catalog_data: dict[str, Any], catalog_id: str) -> dict[str, Any]:
    catalogs = catalog_data.get("catalogs")
    if not isinstance(catalogs, dict) or catalog_id not in catalogs:
        choices = ", ".join(_catalog_choices(catalog_data))
        raise CliError(f"unknown color catalog: {catalog_id}. choices: {choices}")
    catalog = catalogs[catalog_id]
    if not isinstance(catalog, dict):
        raise CliError(f"invalid color catalog from server: {catalog_id}")
    return catalog

def _print_json(data: Any) -> None:
    print(json.dumps(data, ensure_ascii=False, indent=2))

def _write_json_file(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

def _display_model(model: str | None) -> str:
    return model or SERVER_DEFAULT_MODEL_LABEL

def _display_provider(provider: str | None) -> str:
    return provider or SERVER_DEFAULT_PROVIDER_LABEL

def _resolved_stage1_model(args: argparse.Namespace, config: CliConfig) -> str | None:
    return args.stage1_model or config.stage1_model

def _resolved_stage2_model(args: argparse.Namespace, config: CliConfig) -> str | None:
    return _resolved_stage1_model(args, config)

def _resolved_timeout_seconds(args: argparse.Namespace, config: CliConfig) -> int:
    return args.timeout_seconds or config.timeout_seconds or DEFAULT_REQUEST_TIMEOUT_SECONDS

def _configured_client(args: argparse.Namespace, config: CliConfig, *, login: bool = False) -> ApiClient:
    ca_options = {"ca_file": config.ca_file} if config.ca_file is not None else {}
    return ApiClient(
        args.base_url or config.base_url,
        None if login else config.token,
        timeout_seconds=_resolved_timeout_seconds(args, config),
        **ca_options,
    )

def _resolved_color_catalog(args: argparse.Namespace, config: CliConfig, catalog_data: dict[str, Any]) -> str:
    requested = getattr(args, "color_catalog", None) or getattr(args, "catalog_id", None) or config.color_catalog
    catalog = requested or str(catalog_data.get("default_catalog_id") or DEFAULT_COLOR_CATALOG_ID)
    _catalog_by_id(catalog_data, catalog)
    return catalog

def _drawn_color_catalog(
    result: dict[str, Any] | None,
    catalog_id: str,
    catalog_data: dict[str, Any],
) -> dict[str, Any]:
    """The catalog the work was drawn in: its id, name and colors (I-771).

    The server says which catalog it drew in (`render_color_catalog_id`), and
    that is not always the one asked for: `--catalog-mode auto` picks from the
    description and a failed pick draws in `default`, and `random` draws
    another. A result without the field (a server from before it) is read as
    drawn in the catalog asked for, as the CLI always did; the summary's own
    `render_color_catalog_id` is then null, which says so.

    The colors come from today's catalog list, as they did for the requested
    catalog, so a work drawn as asked prints what it printed before. Only a
    catalog the list no longer holds takes the name and map the server
    reported for the work.
    """
    drawn = result.get("render_color_catalog_id") if isinstance(result, dict) else None
    if not isinstance(drawn, str) or not drawn:
        drawn = catalog_id
    catalogs = catalog_data.get("catalogs")
    if drawn == catalog_id or not isinstance(catalogs, dict) or drawn in catalogs:
        # _catalog_by_id refuses an id outside the list, as it always has for
        # the requested one.
        catalog = _catalog_by_id(catalog_data, drawn)
        return {"id": catalog["id"], "name": catalog.get("name"), "map": _render_color_map(catalog)}
    reported = result.get("render_color_map") if isinstance(result, dict) else None
    return {
        "id": drawn,
        "name": result.get("render_color_catalog_name") if isinstance(result, dict) else None,
        "map": {str(key): str(value) for key, value in reported.items()} if isinstance(reported, dict) else {},
    }


def _color_catalog_summary(
    catalog_id: str,
    catalog_data: dict[str, Any],
    result: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """The catalog asked for, and the catalog the result was drawn in.

    `requested_color_catalog` is what the command sent. The other three name
    the catalog the server drew in; without a result (a batch's total, which
    covers works that may differ) they name the one asked for.
    """
    drawn = _drawn_color_catalog(result, catalog_id, catalog_data)
    return {
        "requested_color_catalog": catalog_id,
        "resolved_color_catalog": drawn["id"],
        "color_catalog_name": drawn["name"],
        "color_map": dict(drawn["map"]),
    }

def _render_builds(works: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Each build that drew the works, with its device (2026-12-07).

    Devices number their builds separately, so a number is reported with the
    device that ran it: server, android, apple-macos or apple-ios (None when a
    work predates the record).
    """
    pairs = {
        (work.get("render_platform"), str(work["render_build_number"]))
        for work in works
        if work.get("render_build_number") is not None
    }
    return [
        {"render_platform": platform, "render_build_number": build}
        for platform, build in sorted(pairs, key=lambda pair: (pair[0] or "", pair[1]))
    ]


def _render_response_summary(result: dict[str, Any]) -> dict[str, Any]:
    return {
        "render_platform": result.get("render_platform"),
        "render_build_number": result.get("render_build_number"),
        "render_seed": result.get("render_seed"),
        "render_hash": result.get("render_hash"),
        "render_hash_short": result.get("render_hash_short"),
        "render_color_catalog_id": result.get("render_color_catalog_id"),
        "render_color_catalog_name": result.get("render_color_catalog_name"),
        "render_color_catalog_sub": result.get("render_color_catalog_sub"),
        "render_color_map": result.get("render_color_map"),
        "coerce_relation_input_count": result.get("coerce_relation_input_count"),
        "coerce_relation_output_count": result.get("coerce_relation_output_count"),
        "coerce_relation_dropped_count": result.get("coerce_relation_dropped_count"),
        "coerce_relation_drop_rate": result.get("coerce_relation_drop_rate"),
        "coerce_warnings": result.get("coerce_warnings") or [],
        "coerce_branch_counts": result.get("coerce_branch_counts") or {},
    }

def _sketch_response_summary(result: dict[str, Any]) -> dict[str, Any]:
    """What Stage 0.5 wrote, carried into the artifacts.

    The server has always returned these three, but until the CLI could ask for
    the layer it had no reason to read them. Without this, a bench run through
    --sketch keeps the drawing and loses what was sketched, so nobody can tell
    which sentence the later stages actually read.
    """
    return {
        "sketch_text": result.get("sketch_text"),
        "sketch_grain": result.get("sketch_grain"),
        "sketch_fallback_used": result.get("sketch_fallback_used", False),
        # What the history row records for this drawing. Without it a bench run
        # cannot tell a work the layer skipped from one it tried and lost.
        "sketch_state": result.get("sketch_state"),
    }

def _provider_of_model(model: str | None) -> str | None:
    """The provider written inside a provider:model reference, if any."""
    if model and ":" in model:
        provider = model.split(":", 1)[0]
        return provider or None
    return None


def _model_summary(
    stage1_model: str | None,
    stage2_model: str | None,
) -> dict[str, str | None]:
    # provider:model is split here, so the provider needs no flag of its own.
    stage1_provider = _provider_of_model(stage1_model)
    stage2_provider = _provider_of_model(stage2_model)
    return {
        "stage1_provider": stage1_provider,
        "stage1_model": stage1_model,
        "stage2_provider": stage2_provider,
        "stage2_model": stage2_model,
        "stage1_provider_display": _display_provider(stage1_provider),
        "stage1_model_display": _display_model(stage1_model),
        "stage2_provider_display": _display_provider(stage2_provider),
        "stage2_model_display": _display_model(stage2_model),
    }

def _print_model_summary(
    stage1_model: str | None,
    stage2_model: str | None,
) -> None:
    stage1_provider = _provider_of_model(stage1_model)
    stage2_provider = _provider_of_model(stage2_model)
    print(f"Stage1 provider: {_display_provider(stage1_provider)}", file=sys.stderr)
    print(f"Stage1 model: {_display_model(stage1_model)}", file=sys.stderr)
    print(f"Stage2 provider: {_display_provider(stage2_provider)}", file=sys.stderr)
    print(f"Stage2 model: {_display_model(stage2_model)}", file=sys.stderr)

def _print_color_catalog_summary(
    catalog_id: str,
    catalog_data: dict[str, Any],
    args: argparse.Namespace | None = None,
) -> None:
    """Before sending: the catalog asked for, which is not yet what is drawn."""
    catalog = _catalog_by_id(catalog_data, catalog_id)
    print(f"Requested color catalog: {catalog['id']} ({catalog.get('name') or catalog['id']})", file=sys.stderr)
    named = (getattr(args, "color_catalog", None) or getattr(args, "catalog_id", None)) if args else None
    if named and getattr(args, "catalog_mode", None) == "auto":
        # The request is still sent: the warning only says what auto does.
        print(
            f"Note: --catalog-mode auto picks the color catalog from the description; "
            f"--color-catalog {named} is not used (a failed pick draws in default)",
            file=sys.stderr,
        )

def _print_drawn_color_catalog(
    catalog_id: str,
    catalog_data: dict[str, Any],
    result: dict[str, Any],
) -> None:
    """After drawing: say so when the work was drawn in another catalog (I-771)."""
    drawn = _drawn_color_catalog(result, catalog_id, catalog_data)
    if drawn["id"] != catalog_id:
        print(
            f"Drawn in color catalog: {drawn['id']} ({drawn['name'] or drawn['id']}), "
            f"not the requested {catalog_id}",
            file=sys.stderr,
        )

def _run_with_progress(
    label: str,
    operation: Callable[[], T],
    *,
    enabled: bool = True,
) -> T:
    if not enabled:
        return operation()

    result: list[T] = []
    errors: list[BaseException] = []

    def target() -> None:
        try:
            result.append(operation())
        except BaseException as exc:  # noqa: BLE001
            errors.append(exc)

    thread = threading.Thread(target=target, daemon=True)
    thread.start()
    started = time.monotonic()
    frames = ("(^_^)   ", "(^_^).  ", "(^_^).. ", "(^_^)...", "(^_^) ..", "(^_^)  .")
    index = 0
    while thread.is_alive():
        elapsed = int(time.monotonic() - started)
        frame = frames[index % len(frames)]
        print(f"\r{frame} {label} {elapsed:>3}s", end="", file=sys.stderr, flush=True)
        index += 1
        thread.join(0.5)
    print("\r" + " " * 48 + "\r", end="", file=sys.stderr, flush=True)
    if errors:
        raise errors[0]
    return result[0]

def _read_text_argument(text: str | None, file_path: str | None) -> str:
    if file_path:
        if file_path == "-":
            return sys.stdin.read().strip()
        return Path(file_path).read_text(encoding="utf-8").strip()
    if text:
        return text.strip()
    raise CliError("text is required")

def _bundled_watermark_font_files() -> list[str]:
    candidates = [
        Path(__file__).resolve().parents[3] / "server" / "src" / "inku_server" / "fonts" / "NotoSerifJP-Variable.ttf",
        Path(__file__).resolve().parent / "fonts" / "NotoSerifJP-Variable.ttf",
    ]
    for path in candidates:
        if path.is_file():
            return [str(path)]
    return []


def _rasterize_png(svg: str, **kwargs: Any) -> bytes:
    """Rasterize through resvg, the only supported backend.

    There used to be a fallback here, and a warning to say it had been taken. Both
    are gone: a backend that silently drops the material filters writes a PNG that
    looks cleaner than the work is, and that PNG gets used to decide things.
    """
    return svg_to_png(svg, **kwargs)


def _report_left_out_sentences(result: dict[str, Any]) -> None:
    """Name on standard error the sentences a limit left out, one line a limit.

    The core names them (`label`); an older Server's records do not, and are
    left to the JSON as before.
    """
    found = (result.get("pipeline_diagnostics") or {}).get("resource_omissions") or []
    left_out: dict[tuple[str, int], dict[tuple[int, str], str]] = {}
    for omission in found:
        if not isinstance(omission, dict) or omission.get("partial_execution"):
            continue
        label = omission.get("label")
        reason = (omission.get("cause") or {}).get("reason") or {}
        if not isinstance(label, dict) or reason.get("kind") != "budget_exceeded":
            continue
        exceeded = reason["value"]
        names = left_out.setdefault((exceeded["dimension"], exceeded["maximum"]), {})
        names[(label["line"], label["name"])] = label["name"]
    for (dimension, maximum), names_by_line in left_out.items():
        names = [f'"{name}"' for name in names_by_line.values()]
        if len(names) == 1:
            named = f"{names[0]} was not drawn."
        elif len(names) == 2:
            named = f"{names[0]} and {names[1]} were not drawn."
        else:
            named = f"{names[0]}, {names[1]} and {len(names) - 2} more were not drawn."
        because = {
            "object_templates": f"The drawing sentences exceed the limit of {maximum}.",
            "primitive_marks": f"The marks exceed the limit of {maximum}.",
        }.get(dimension, f"{dimension.replace('_', ' ')} exceeded the limit of {maximum}.")
        print(f"warning: {named} {because} The rest was drawn.", file=sys.stderr)


def _write_paint_outputs(
    result: dict[str, Any],
    *,
    out_dir: Path | None,
    prefix: str,
    png: bool,
) -> dict[str, Any]:
    if out_dir is None:
        return {}
    out_dir.mkdir(parents=True, exist_ok=True)
    paths: dict[str, Any] = {}
    json_path = out_dir / f"{prefix}.json"
    svg_path = out_dir / f"{prefix}.svg"
    # The response drops null fields on the wire, so a drawing made without
    # --sketch arrives with no `sketch_text` key at all rather than a null one.
    # Written straight through, the artifacts of two runs of the same bench then
    # have different key sets, and "was Stage 0.5 asked for here?" can only be
    # answered by a key that is absent -- which is also what an older CLI, an
    # older server, or a truncated file looks like. Say it explicitly instead.
    record = {**result, **_sketch_response_summary(result)}
    json_path.write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    svg_path.write_text(str(result["svg"]), encoding="utf-8")
    paths["json"] = str(json_path)
    paths["svg"] = str(svg_path)
    if png:
        png_path = out_dir / f"{prefix}.png"
        try:
            png_path.write_bytes(_rasterize_png(str(result["svg"])))
        except RasterizerUnavailable as exc:
            raise CliError("PNG output requires the inku_render core wheel") from exc
        paths["png"] = str(png_path)
        # Different backends and versions produce different pixels from one SVG.
        paths["png_rasterizer"] = rasterizer_info()
    return paths

def _result_with_svg_profile(
    client: ApiClient,
    result: dict[str, Any],
    *,
    svg_profile: str,
    color_catalog: str,
) -> dict[str, Any]:
    output = dict(result)
    output["svg_profile"] = svg_profile
    if svg_profile == "display":
        return output
    request_data: dict[str, Any] = {
        "score": result.get("score") or {},
        "catalog_id": result.get("render_color_catalog_id") or color_catalog,
        "svg_profile": svg_profile,
        "render_seed": result.get("render_seed"),
        # The performance seed was sent and the placement seed was not, so
        # a non-display export put the marks somewhere else than the
        # picture it was exporting. Raw: renderer.py:3486 falls back to the
        # performance seed when there is no composition seed.
        "composition_seed": result.get("composition_seed"),
    }
    # Name the work when there is one. The export then draws under the limits
    # the work was drawn under, the way the browser's export already does
    # through GET /api/history/{id}/svg. A fresh drawing has no history row, and
    # sending a null id would only be able to 404.
    history_id = result.get("history_id")
    if history_id:
        request_data["work_id"] = history_id
    output["svg"] = client.request_text("POST", "/api/render-svg", data=request_data)
    return output

def _review_sets(results: list[dict[str, Any]], *, slow_ms: int = 100_000) -> dict[str, list[int]]:
    fallback: list[int] = []
    slow: list[int] = []
    normal: list[int] = []
    for result in results:
        line = int(result.get("line") or 0)
        if not line:
            continue
        uses_fallback = bool(result.get("interpret_fallback_used") or result.get("compose_fallback_used"))
        is_slow = int(result.get("elapsed_total_ms") or 0) >= slow_ms
        if uses_fallback:
            fallback.append(line)
        if is_slow:
            slow.append(line)
        if not uses_fallback and not is_slow:
            normal.append(line)
    return {
        "all_success_samples": [int(result.get("line") or 0) for result in results if result.get("line")],
        "fallback_samples": fallback,
        "slow_samples": slow,
        "normal_samples": normal,
    }

def _server_timeout_reasons(result: dict[str, Any]) -> list[str]:
    reasons: list[str] = []
    for key in ("interpret_fallback_reasons", "compose_retry_reasons"):
        values = result.get(key)
        if not isinstance(values, list):
            continue
        for value in values:
            if isinstance(value, str) and "hard_timeout" in value:
                reasons.append(value)
    return reasons

def _make_contact_sheet(input_dir: Path, output_path: Path, *, columns: int, thumb_size: int, order: str = "name") -> None:
    try:
        from PIL import Image, ImageDraw
    except ImportError as exc:
        raise CliError("contact-sheet requires Pillow") from exc

    pngs = sorted(path for path in input_dir.glob("*.png") if path.name != output_path.name)
    if order == "similarity":
        artifact_scores = {Path(item["path"]).stem: item["score"] for item in _iter_score_artifacts(input_dir)}
        remaining = list(pngs)
        ordered: list[Path] = []
        if remaining:
            ordered.append(remaining.pop(0))
        while remaining:
            previous = artifact_scores.get(ordered[-1].stem, {})
            next_path = min(
                remaining,
                key=lambda candidate: (_composition_distance(previous, artifact_scores.get(candidate.stem, {})), candidate.name),
            )
            remaining.remove(next_path)
            ordered.append(next_path)
        pngs = ordered
    if not pngs:
        raise CliError(f"no PNG files found in {input_dir}")

    columns = max(1, columns)
    thumb_size = max(64, thumb_size)
    label_h = 24
    gap = 12
    rows = (len(pngs) + columns - 1) // columns
    width = columns * thumb_size + (columns + 1) * gap
    height = rows * (thumb_size + label_h) + (rows + 1) * gap
    sheet = Image.new("RGB", (width, height), "white")
    draw = ImageDraw.Draw(sheet)

    for index, image_path in enumerate(pngs):
        row, col = divmod(index, columns)
        x = gap + col * (thumb_size + gap)
        y = gap + row * (thumb_size + label_h + gap)
        with Image.open(image_path) as image:
            image = image.convert("RGB")
            image.thumbnail((thumb_size, thumb_size))
            px = x + (thumb_size - image.width) // 2
            py = y + (thumb_size - image.height) // 2
            sheet.paste(image, (px, py))
        draw.text((x, y + thumb_size + 4), image_path.stem, fill=(40, 40, 40))

    output_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(output_path)

def _png_occupancy_grid(path: Path, *, cells: int = 16) -> list[float]:
    try:
        from PIL import Image
    except ImportError as exc:
        raise CliError("analyze --diversity requires Pillow") from exc
    with Image.open(path) as image:
        image = image.convert("L").resize((cells, cells))
        pixels = list(image.get_flattened_data())
    return [1.0 - (float(pixel) / 255.0) for pixel in pixels]

def _svg_occupancy_grid(svg: str, *, cells: int = 16) -> list[float]:
    try:
        from PIL import Image
    except ImportError as exc:
        raise CliError("analyze --replay requires Pillow") from exc
    try:
        buffer = io.BytesIO(_rasterize_png(svg))
    except RasterizerUnavailable as exc:
        raise CliError("analyze --replay requires the inku_render core wheel") from exc
    with Image.open(buffer) as image:
        image = image.convert("L").resize((cells, cells))
        pixels = list(image.get_flattened_data())
    return [1.0 - (float(pixel) / 255.0) for pixel in pixels]

# Render engine 23 split the placement off the performance: the renderer takes
# composition_seed for where the marks go and render_seed for how the hand moves.
# Omitting composition_seed makes the placement follow the performance seed, so a
# sweep over render_seed alone moves both at once and reports one composite
# number. Measured on a 12-circle scattered group: the composite came to 0.472
# while the performance on its own is 0.014 -- a signal 32x smaller, invisible
# inside the sum. So a sweep has to name which seed it varies and pin the other.
_REPLAY_VARY_COMPOSITION = "composition"
_REPLAY_VARY_PERFORMANCE = "performance"
_REPLAY_PINNED_SEED = 1
_REPLAY_SEED_NOTE = (
    "composition_distance varies composition_seed with render_seed pinned to "
    f"{_REPLAY_PINNED_SEED}; performance_distance varies render_seed with "
    f"composition_seed pinned to {_REPLAY_PINNED_SEED}. Earlier runs swept one seed "
    "that moved both, so their number is a composite and is not comparable with "
    "either column."
)

def _replay_vectors(
    client: ApiClient,
    score: dict[str, Any],
    *,
    replay: int,
    vary: str,
    color_catalog: str,
    canvas_aspect: str | None,
) -> list[list[float]]:
    vectors: list[list[float]] = []
    for seed in range(1, replay + 1):
        varies_composition = vary == _REPLAY_VARY_COMPOSITION
        svg = client.request_text(
            "POST",
            "/api/render-svg",
            data={
                "score": score,
                "catalog_id": color_catalog,
                "canvas_aspect": canvas_aspect,
                "composition_seed": seed if varies_composition else _REPLAY_PINNED_SEED,
                "render_seed": _REPLAY_PINNED_SEED if varies_composition else seed,
            },
        )
        vectors.append(_svg_occupancy_grid(svg))
    return vectors

def _cosine_distance(a: list[float], b: list[float]) -> float:
    dot = sum(x * y for x, y in zip(a, b))
    na = math.sqrt(sum(x * x for x in a))
    nb = math.sqrt(sum(y * y for y in b))
    if na <= 1e-12 and nb <= 1e-12:
        return 0.0
    if na <= 1e-12 or nb <= 1e-12:
        return 1.0
    return max(0.0, min(1.0, 1.0 - dot / (na * nb)))

def _mean_pair_distance(vectors: list[list[float]]) -> float | None:
    if len(vectors) < 2:
        return None
    total = 0.0
    count = 0
    for i, first in enumerate(vectors):
        for second in vectors[i + 1:]:
            total += _cosine_distance(first, second)
            count += 1
    return round(total / count, 6) if count else None

def _entropy_bits(counter: Counter[str]) -> float:
    total = sum(counter.values())
    if total <= 0:
        return 0.0
    entropy = 0.0
    for count in counter.values():
        if count <= 0:
            continue
        p = count / total
        entropy -= p * math.log2(p)
    return entropy

def _normalized_entropy(counter: Counter[str]) -> float | None:
    if not counter:
        return None
    k = len(counter)
    if k <= 1:
        return 0.0
    return round(_entropy_bits(counter) / math.log2(k), 6)

def _score_from_artifact(data: dict[str, Any]) -> dict[str, Any] | None:
    score = data.get("score") if isinstance(data, dict) else None
    if isinstance(score, dict):
        return score
    if isinstance(data.get("instructions"), list):
        return data
    return None

def _iter_score_artifacts(input_dir: Path) -> list[dict[str, Any]]:
    artifacts: list[dict[str, Any]] = []
    for path in sorted(input_dir.rglob("*.json")):
        if path.name in {"analysis-summary.json", "summary.json", "diversity-summary.json"}:
            continue
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            continue
        if not isinstance(data, dict):
            continue
        score = _score_from_artifact(data)
        if score is None:
            continue
        artifacts.append({"path": str(path), "score": score, "artifact": data})
    return artifacts

def _dominant_angle_bin(score: dict[str, Any]) -> int | None:
    bins: Counter[int] = Counter()
    instructions = score.get("instructions")
    if not isinstance(instructions, list):
        return None
    for instruction in instructions:
        if not isinstance(instruction, dict):
            continue
        start = _coord_pair(instruction.get("from"))
        end = _coord_pair(instruction.get("to"))
        if start is not None and end is not None:
            angle = math.atan2(end[1] - start[1], end[0] - start[0]) % math.pi
            bins[int((angle / math.pi) * 8) % 8] += 1
        arrangement = instruction.get("arrangement")
        if isinstance(arrangement, dict):
            path = arrangement.get("path")
            layout = arrangement.get("layout")
            if path == "diagonal":
                bins[7] += 1
            elif path == "top_to_bottom" or layout == "vertical":
                bins[2] += 1
            elif path == "left_to_right" or layout == "horizontal":
                bins[0] += 1
            elif path == "wave":
                bins[0] += 1
            elif layout == "radial":
                bins[4] += 1
    if not bins:
        return None
    return bins.most_common(1)[0][0]

def _motif_census(input_dir: Path) -> dict[str, Any]:
    counts: Counter[str] = Counter()
    examples: dict[str, list[str]] = {}
    for artifact in _iter_score_artifacts(input_dir):
        stem = Path(artifact["path"]).stem
        for signature in _motif_signatures(artifact["score"]):
            counts[signature] += 1
            examples.setdefault(signature, [])
            png = input_dir / f"{stem}.png"
            if png.exists() and len(examples[signature]) < 3:
                examples[signature].append(str(png))
    return {
        "input_dir": str(input_dir),
        "motifs": [{"signature": signature, "frequency": frequency, "thumbnail_examples": examples.get(signature, [])} for signature, frequency in counts.most_common()],
        "note": "This census is a human mirror. It is not connected to generation or suppression.",
    }

def _motif_census_from_history(items: list[dict[str, Any]], *, base_url: str) -> dict[str, Any]:
    counts: Counter[str] = Counter()
    examples: dict[str, list[dict[str, Any]]] = {}
    for item in items:
        score = item.get("score")
        if not isinstance(score, dict):
            continue
        for signature in _motif_signatures(score):
            counts[signature] += 1
            examples.setdefault(signature, [])
            item_id = str(item.get("id") or "")
            if item_id and len(examples[signature]) < 3:
                examples[signature].append({
                    "history_id": item_id,
                    "input": item.get("input"),
                    "thumbnail_url": _join_url(base_url, f"/api/history/{item_id}/svg"),
                })
    return {
        "source": "history",
        "history_count": len(items),
        "motifs": [
            {
                "signature": signature,
                "frequency": frequency,
                "thumbnail_examples": examples.get(signature, []),
            }
            for signature, frequency in counts.most_common()
        ],
        "note": "This census is a human mirror. It is not connected to generation or suppression.",
    }

# A DDL title line (DDL 27, the rule of the shared core's `chunk_title.rs`): a
# whole line of one bracketed name, 「灯台」 or "lighthouse" (or “lighthouse”),
# naming the chunk of sentences after it. It draws nothing, so the sensors
# below read a DDL without it.
_DDL_TITLE_BRACKETS = (("「", "」"), ('"', '"'), ("“", "”"))

def _ddl_title_name(line: str) -> str | None:
    text = line.strip()
    for open_, close in _DDL_TITLE_BRACKETS:
        if len(text) >= len(open_) + len(close) and text.startswith(open_) and text.endswith(close):
            inner = text[len(open_):len(text) - len(close)]
            if open_ not in inner and close not in inner and "\n" not in inner:
                return inner.strip()
    return None

def _without_ddl_titles(ddl: str | None) -> str | None:
    if not ddl:
        return ddl
    return "\n".join(line for line in ddl.split("\n") if _ddl_title_name(line) is None)

def _ddl_relation_present(ddl: str) -> bool:
    lower = ddl.lower()
    return any(marker in lower for marker in ("前の", "直前", "沿って", "触れない", "切る", "between", "along", "not touching", "cutting"))

def _ddl_unknown_terms(ddl: str) -> list[str]:
    # A conservative lexical sensor: only report unknown ASCII terms. Japanese
    # remains visible verbatim in the side-by-side table for human inspection.
    allowed = {
        "line", "lines", "circle", "circles", "ellipse", "ellipses", "triangle", "triangles",
        "square", "squares", "polygon", "arc", "black", "white", "blue", "red", "green", "gray",
        "thin", "thick", "small", "large", "horizontal", "vertical", "diagonal", "scatter", "grid",
        "place", "draw", "arrange", "fill", "solid", "dashed", "dotted", "along", "between", "not",
        "touching", "cutting", "top", "bottom", "left", "right", "center", "canvas", "with", "and",
        "from", "to", "in", "on", "of", "the", "a", "an", "one", "two", "three", "four", "five",
    }
    tokens = re.findall(r"[a-z][a-z_-]+", ddl.lower())
    return sorted({token for token in tokens if token not in allowed})

def command_ddl_compare(args: argparse.Namespace) -> int:
    directories = [Path(value) for value in args.input_dirs]
    collections = []
    for directory in directories:
        artifacts = _iter_score_artifacts(directory)
        by_key = {}
        for artifact in artifacts:
            payload = artifact["artifact"]
            key = str(payload.get("line") or Path(artifact["path"]).stem)
            by_key[key] = payload
        collections.append(by_key)
    keys = sorted(set().union(*(items.keys() for items in collections)))
    rows = []
    for key in keys:
        variants = []
        original = None
        for directory, items in zip(directories, collections):
            payload = items.get(key) or {}
            ddl = str(payload.get("ddl") or "")
            original = original or payload.get("description") or payload.get("input") or payload.get("original_description")
            drawn = _without_ddl_titles(ddl) or ""
            variants.append({
                "artifact_set": str(directory), "ddl": ddl,
                "saijiki_outside_ascii_terms": _ddl_unknown_terms(drawn),
                "relation_phrase_present": _ddl_relation_present(drawn),
            })
        rows.append({"key": key, "input": original, "variants": variants})
    report = {"artifact_sets": [str(item) for item in directories], "rows": rows, "note": "Side-by-side diagnostic only; no score or automatic winner."}
    output = Path(args.output) if args.output else Path("ddl-comparison.json")
    _write_json_file(output, report)
    _print_json(report)
    return 0

def _diversity_summary(
    input_dir: Path,
    *,
    replay: int = 0,
    replay_limit: int = 5,
    client: ApiClient | None = None,
    color_catalog: str = DEFAULT_COLOR_CATALOG_ID,
    canvas_aspect: str | None = None,
) -> dict[str, Any]:
    png_paths = sorted(path for path in input_dir.rglob("*.png") if path.name != "contact-sheet.png")
    grids = [_png_occupancy_grid(path) for path in png_paths]
    artifacts = _iter_score_artifacts(input_dir)
    primitive_counts: Counter[str] = Counter()
    color_counts: Counter[str] = Counter()
    weight_counts: Counter[str] = Counter()
    layout_counts: Counter[str] = Counter()
    path_counts: Counter[str] = Counter()
    family_counts: Counter[str] = Counter()
    angle_bins: Counter[str] = Counter()
    relation_counts: Counter[str] = Counter()
    relation_sample_count = 0
    density_counts: Counter[str] = Counter()
    for artifact in artifacts:
        score = artifact["score"]
        family_counts[_composition_family_from_score(score)] += 1
        angle_bin = _dominant_angle_bin(score)
        if angle_bin is not None:
            angle_bins[str(angle_bin)] += 1
        has_relation = False
        instructions = score.get("instructions")
        if not isinstance(instructions, list):
            continue
        for instruction in instructions:
            if not isinstance(instruction, dict):
                continue
            for key, counter in (("primitive", primitive_counts), ("color", color_counts), ("weight", weight_counts)):
                value = instruction.get(key)
                if isinstance(value, str):
                    counter[value] += 1
            relation = instruction.get("relation")
            if isinstance(relation, dict) and isinstance(relation.get("type"), str):
                relation_counts[relation["type"]] += 1
                has_relation = True
            arrangement = instruction.get("arrangement")
            if isinstance(arrangement, dict):
                layout = arrangement.get("layout")
                path = arrangement.get("path")
                density = arrangement.get("density")
                if isinstance(layout, str):
                    layout_counts[layout] += 1
                if isinstance(path, str):
                    path_counts[path] += 1
                if isinstance(density, str):
                    density_counts[density] += 1
        if has_relation:
            relation_sample_count += 1
    replay_items: list[dict[str, Any]] = []
    if replay > 1:
        if client is None:
            raise CliError("analyze --replay requires API access; log in or provide --base-url")
        for artifact in artifacts[: max(1, replay_limit)]:
            composition_vectors = _replay_vectors(
                client,
                artifact["score"],
                replay=replay,
                vary=_REPLAY_VARY_COMPOSITION,
                color_catalog=color_catalog,
                canvas_aspect=canvas_aspect,
            )
            performance_vectors = _replay_vectors(
                client,
                artifact["score"],
                replay=replay,
                vary=_REPLAY_VARY_PERFORMANCE,
                color_catalog=color_catalog,
                canvas_aspect=canvas_aspect,
            )
            replay_items.append({
                "path": artifact["path"],
                "replay_count": replay,
                "composition_distance": _mean_pair_distance(composition_vectors),
                "performance_distance": _mean_pair_distance(performance_vectors),
            })
    composition_values = [item["composition_distance"] for item in replay_items if item.get("composition_distance") is not None]
    performance_values = [item["performance_distance"] for item in replay_items if item.get("performance_distance") is not None]
    family_total = sum(family_counts.values())
    return {
        "input_dir": str(input_dir),
        "png_count": len(png_paths),
        "score_count": len(artifacts),
        "composition_distance": _mean_pair_distance(grids),
        "angle_entropy_bits": round(_entropy_bits(angle_bins), 6),
        "angle_bins": dict(sorted(angle_bins.items())),
        "vocab_entropy": {
            "primitive": _normalized_entropy(primitive_counts),
            "color": _normalized_entropy(color_counts),
            "weight": _normalized_entropy(weight_counts),
            "layout": _normalized_entropy(layout_counts),
            "path": _normalized_entropy(path_counts),
        },
        "family_counts": dict(sorted(family_counts.items())),
        "family_share_max": round(max(family_counts.values()) / family_total, 6) if family_total else None,
        "relation_counts": dict(sorted(relation_counts.items())),
        "relation_sample_count": relation_sample_count,
        "relation_sample_rate": round(relation_sample_count / len(artifacts), 6) if artifacts else None,
        "density_counts": dict(sorted(density_counts.items())),
        "replay": {
            "requested_count": replay,
            "sample_count": len(replay_items),
            "seed_note": _REPLAY_SEED_NOTE,
            "composition_divergence": round(sum(composition_values) / len(composition_values), 6) if composition_values else None,
            "performance_divergence": round(sum(performance_values) / len(performance_values), 6) if performance_values else None,
            "items": replay_items,
        },
        "score_primitive_counts": dict(sorted(primitive_counts.items())),
        "score_color_counts": dict(sorted(color_counts.items())),
    }

def _history_hash_label(item: dict[str, Any]) -> str:
    value = item.get("render_hash_short") or str(item.get("render_hash") or "")[-4:]
    return str(value).upper()

def _history_hash_matches(item: dict[str, Any], ref: str) -> bool:
    needle = ref.strip().lower().removeprefix("#")
    render_hash = str(item.get("render_hash") or "").lower()
    short_hash = str(item.get("render_hash_short") or "").lower()
    return bool(needle) and (render_hash.endswith(needle) or short_hash == needle)

def _resolve_history_hash(items: list[dict[str, Any]], ref: str) -> dict[str, Any]:
    matches = [item for item in items if _history_hash_matches(item, ref)]
    if not matches:
        raise CliError(f"history hash not found: {ref}")
    if len(matches) > 1:
        candidates = ", ".join(
            f"#{_history_hash_label(item)} {item.get('at')} {str(item.get('input') or '')[:28]}"
            for item in matches[:8]
        )
        raise CliError(f"history hash is ambiguous: {ref}. candidates: {candidates}. Use more digits.")
    return matches[0]

def _search_history(client: ApiClient, term: str, **filters: bool) -> list[dict[str, Any]]:
    """The works the server finds for one hash or work id, without the pictures.

    The search also looks inside the works' text, so the caller still applies
    its own match. An empty term would list everything, and the server refuses
    one over 200 characters; neither can name a work.
    """
    if not term or len(term) > 200:
        return []
    return _fetch_all_history(client, query=term, canvas_search=True, include_svg=False, **filters)

def _fetch_history_item_by_hash(client: ApiClient, ref: str, **filters: bool) -> dict[str, Any]:
    term = ref.strip().lower().removeprefix("#").strip()
    return _resolve_history_hash(_search_history(client, term, **filters), ref)

_WORK_ID_RE = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")

def _fetch_history_item_by_id(client: ApiClient, ref: str, *, include_svg: bool = True) -> dict[str, Any]:
    """One work, named by its UUID or by the UUID's first characters.

    The UUID is the work's own name: unlike the render hash, two saved works
    never share it and it is never rewritten. A prefix is first resolved
    against the works the server finds for it.
    """
    needle = ref.strip().lower()
    if not needle:
        raise CliError("work id is empty")
    if _WORK_ID_RE.fullmatch(needle):
        work_id = needle
    else:
        matches = [
            item for item in _search_history(client, needle)
            if str(item.get("id") or "").lower().startswith(needle)
        ]
        exact = [item for item in matches if str(item.get("id") or "").lower() == needle]
        if exact:
            matches = exact
        if not matches:
            raise CliError(f"work id not found: {ref}")
        if len(matches) > 1:
            candidates = ", ".join(
                f"{item.get('id')} {item.get('at')} {str(item.get('source_text') or item.get('input') or '')[:28]}"
                for item in matches[:8]
            )
            raise CliError(f"work id is ambiguous: {ref}. candidates: {candidates}. Use more characters.")
        work_id = str(matches[0]["id"]).lower()
    item, _ = _fetch_anchored_history_item(client, work_id, include_svg=include_svg)
    if item is None:
        raise CliError(f"work id not found: {ref}")
    return item

def _fetch_anchored_history_item(
    client: ApiClient, work_id: str, *, include_svg: bool, **filters: bool,
) -> tuple[dict[str, Any] | None, int]:
    """One work by its full id, and its position in the listing.

    There is no endpoint for one work, so the listing is asked for a page of
    one with `anchor_id`, which moves that page onto the work.
    """
    data, _ = client.request(
        "GET",
        "/api/history",
        query={"anchor_id": work_id, "limit": 1, "include_svg": None if include_svg else False, **filters},
    )
    page = data.get("items")
    if not isinstance(page, list):
        raise CliError("server returned invalid history list")
    # An anchor that is not found leaves the page at the newest work, so the
    # id is checked rather than the first item trusted.
    for item in page:
        if isinstance(item, dict) and str(item.get("id") or "").lower() == work_id.lower():
            return item, int(data.get("offset") or 0)
    return None, 0

def _fetch_history_range(client: ApiClient, from_hash: str, to_hash: str, **filters: bool) -> list[dict[str, Any]]:
    """The works from one hash to another, both included, in the listing's order.

    Pages are read by position, and a work saved or removed meanwhile moves the
    positions. So each page begins with the last work already read, and the last
    page has to end on the other end; otherwise the range is read again.
    """
    ends = [str(_fetch_history_item_by_hash(client, ref, **filters)["id"]) for ref in (from_hash, to_hash)]
    for _attempt in range(3):
        located = [_fetch_anchored_history_item(client, end, include_svg=False, **filters) for end in ends]
        (first, offset), (last, last_offset) = sorted(located, key=lambda entry: entry[1])
        if first is None or last is None:
            continue
        items = [first]
        while offset < last_offset:
            data, _ = client.request(
                "GET",
                "/api/history",
                query={"offset": offset, "limit": min(100, last_offset - offset + 1), "include_svg": False, **filters},
            )
            page = data.get("items")
            if not isinstance(page, list):
                raise CliError("server returned invalid history list")
            if len(page) < 2 or page[0]["id"] != items[-1]["id"]:
                break
            items.extend(page[1:])
            offset += len(page) - 1
        if items[-1]["id"] == last["id"]:
            return items
    raise CliError("history changed while the range was being read; run the command again")

def _select_history_items(
    items: list[dict[str, Any]],
    *,
    hashes: list[str],
    from_hash: str | None,
    to_hash: str | None,
) -> list[dict[str, Any]]:
    selected: list[dict[str, Any]] = []
    if from_hash and to_hash:
        start_index = items.index(_resolve_history_hash(items, from_hash))
        end_index = items.index(_resolve_history_hash(items, to_hash))
        lo, hi = sorted((start_index, end_index))
        selected.extend(items[lo:hi + 1])
    selected.extend(_resolve_history_hash(items, ref) for ref in hashes)
    return selected

def _fetch_all_history(
    client: ApiClient,
    *,
    starred: bool = False,
    for_revision: bool = False,
    for_share: bool = False,
    query: str | None = None,
    canvas_search: bool = False,
    include_svg: bool = True,
) -> list[dict[str, Any]]:
    items: list[dict[str, Any]] = []
    offset = 0
    limit = 100
    total = None
    while total is None or offset < total:
        data, _ = client.request(
            "GET",
            "/api/history",
            query={
                "offset": offset,
                "limit": limit,
                "q": query,
                "canvas_search": True if canvas_search else None,
                "starred": starred,
                "for_revision": for_revision,
                "for_share": for_share,
                # Sent only to withhold the pictures; None drops the key.
                "include_svg": None if include_svg else False,
            },
        )
        page = data.get("items")
        if not isinstance(page, list):
            raise CliError("server returned invalid history list")
        items.extend(item for item in page if isinstance(item, dict))
        total = int(data.get("total") or len(items))
        if not page:
            break
        offset += len(page)
    return items

def _history_export_summary(items: list[dict[str, Any]], paths: dict[str, Any]) -> dict[str, Any]:
    results: list[dict[str, Any]] = []
    evaluation_items: list[dict[str, Any]] = []
    total_elapsed = 0
    total_in = 0
    total_out = 0
    for index, item in enumerate(items, start=1):
        tokens_in = int(item.get("tokens_in") or 0)
        tokens_out = int(item.get("tokens_out") or 0)
        elapsed = int(item.get("elapsed_ms") or 0)
        total_in += tokens_in
        total_out += tokens_out
        total_elapsed += elapsed
        results.append({
            "index": index,
            "id": item.get("id"),
            "hash": item.get("render_hash"),
            "hash_short": _history_hash_label(item),
            "at": item.get("at"),
            "text": item.get("input"),
            "ddl": item.get("ddl"),
            "elapsed_ms": elapsed,
            "tokens_in": tokens_in or None,
            "tokens_out": tokens_out or None,
            "stage1_model": item.get("stage1_model"),
            "stage2_model": item.get("stage2_model"),
            "render_platform": item.get("render_platform"),
            "render_build_number": item.get("render_build_number"),
            "render_engine_id": item.get("render_engine_id"),
            "render_engine_version": item.get("render_engine_version"),
            "ddl_version": item.get("ddl_version"),
            "ddl_engine_version": item.get("ddl_engine_version"),
            "render_canvas_aspect": item.get("render_canvas_aspect"),
            "render_canvas_aspect_id": item.get("render_canvas_aspect_id"),
            "render_canvas_aspect_ratio": item.get("render_canvas_aspect_ratio"),
            "render_color_catalog_id": item.get("render_color_catalog_id") or item.get("catalog_id"),
            "render_color_catalog_name": item.get("render_color_catalog_name"),
            **_score_metrics(item.get("score")),
        })
        artifact_paths = (item.get("_export_paths") or {}) if isinstance(item.get("_export_paths"), dict) else {}
        evaluation_items.append({
            "index": index,
            "label": artifact_paths.get("label") or f"{index:03d}-{_history_hash_label(item)}",
            "id": item.get("id"),
            "hash": item.get("render_hash"),
            "hash_short": _history_hash_label(item),
            "at": item.get("at"),
            "prompt": item.get("input"),
            "ddl": item.get("ddl"),
            "score": item.get("score"),
            "stage1_model": item.get("stage1_model"),
            "stage2_model": item.get("stage2_model"),
            "render_platform": item.get("render_platform"),
            "render_build_number": item.get("render_build_number"),
            "render_engine_id": item.get("render_engine_id"),
            "render_engine_version": item.get("render_engine_version"),
            "ddl_version": item.get("ddl_version"),
            "ddl_engine_version": item.get("ddl_engine_version"),
            "render_canvas_aspect": item.get("render_canvas_aspect"),
            "render_canvas_aspect_id": item.get("render_canvas_aspect_id"),
            "render_canvas_aspect_ratio": item.get("render_canvas_aspect_ratio"),
            "render_color_catalog_id": item.get("render_color_catalog_id") or item.get("catalog_id"),
            "render_color_catalog_name": item.get("render_color_catalog_name"),
            "paths": {key: artifact_paths.get(key) for key in ("json", "svg", "png") if artifact_paths.get(key)},
        })
    aggregate_primitive: Counter[str] = Counter()
    aggregate_color: Counter[str] = Counter()
    aggregate_density: Counter[str] = Counter()
    aggregate_fade: Counter[str] = Counter()
    for result in results:
        aggregate_primitive.update(result.get("score_primitive_counts") or {})
        aggregate_color.update(result.get("score_color_counts") or {})
        aggregate_density.update(result.get("score_density_counts") or {})
        aggregate_fade.update(result.get("score_fade_counts") or {})
    return {
        "total": len(items),
        "elapsed_total_ms": total_elapsed,
        "tokens_in": total_in or None,
        "tokens_out": total_out or None,
        "render_build_numbers": sorted({str(item.get("render_build_number")) for item in items if item.get("render_build_number") is not None}),
        "render_builds": _render_builds(items),
        "score_primitive_counts": dict(sorted(aggregate_primitive.items())),
        "score_color_counts": dict(sorted(aggregate_color.items())),
        "score_density_counts": dict(sorted(aggregate_density.items())),
        "score_fade_counts": dict(sorted(aggregate_fade.items())),
        "paths": paths,
        "ai_evaluation": {
            "contact_sheet": paths.get("contact_sheet"),
            "summary_json": paths.get("summary_json"),
            "item_json_dir": paths.get("items_dir"),
            "review_focus": [
                "Compare each contact-sheet image with its prompt, DDL, score, models, build, canvas, and color catalog metadata.",
                "Assess expression, clarity, fun, motion, color use, diversity, and regressions against the intended benchmark focus.",
            ],
            "items": evaluation_items,
        },
        "results": results,
    }

def _clear_history_export_items_dir(item_dir: Path) -> None:
    if not item_dir.exists():
        return
    for path in item_dir.iterdir():
        if path.is_file() and path.suffix.lower() in {".json", ".svg", ".png"}:
            path.unlink()

def _write_history_export(
    items: list[dict[str, Any]],
    *,
    out_dir: Path,
    columns: int,
    thumb_size: int,
) -> dict[str, Any]:
    if rasterizer_backend() is None:
        raise CliError("history-export requires the inku_render core wheel for contact-sheet PNGs")

    out_dir.mkdir(parents=True, exist_ok=True)
    item_dir = out_dir / "items"
    item_dir.mkdir(parents=True, exist_ok=True)
    _clear_history_export_items_dir(item_dir)
    for index, item in enumerate(items, start=1):
        label = _history_hash_label(item) or str(index).zfill(4)
        prefix = item_dir / f"{index:03d}-{label}"
        export_item = dict(item)
        json_path = prefix.with_suffix(".json")
        svg_path = prefix.with_suffix(".svg")
        png_path = prefix.with_suffix(".png")
        export_paths = {
            "label": prefix.name,
            "json": str(json_path),
            "svg": str(svg_path),
            "png": str(png_path),
        }
        export_item["export_paths"] = export_paths
        _write_json_file(json_path, export_item)
        svg = str(item.get("svg") or "")
        svg_path.write_text(svg, encoding="utf-8")
        png_path.write_bytes(_rasterize_png(svg))
        item["_export_paths"] = export_paths
    sheet_path = out_dir / "contact-sheet.png"
    _make_contact_sheet(item_dir, sheet_path, columns=columns, thumb_size=thumb_size)
    summary_path = out_dir / "summary.json"
    paths = {
        "out_dir": str(out_dir),
        "items_dir": str(item_dir),
        "contact_sheet": str(sheet_path),
        "summary_json": str(summary_path),
        # Different backends and versions produce different pixels from one SVG.
        "png_rasterizer": rasterizer_info(),
    }
    summary = _history_export_summary(items, paths)
    _write_json_file(summary_path, summary)
    return summary

def _coord_pair(value: Any) -> tuple[float, float] | None:
    if not isinstance(value, (list, tuple)) or len(value) != 2:
        return None
    x, y = value
    if not isinstance(x, (int, float)) or not isinstance(y, (int, float)):
        return None
    return float(x), float(y)

def _instruction_center(instruction: dict[str, Any]) -> tuple[float, float] | None:
    center = _coord_pair(instruction.get("center"))
    if center is not None:
        return center
    start = _coord_pair(instruction.get("from"))
    end = _coord_pair(instruction.get("to"))
    if start is not None and end is not None:
        return ((start[0] + end[0]) / 2, (start[1] + end[1]) / 2)
    position = _coord_pair(instruction.get("position"))
    size = _coord_pair(instruction.get("size"))
    if position is not None and size is not None:
        return (position[0] + size[0] / 2, position[1] + size[1] / 2)
    return None

def _near_any(value: float, targets: tuple[float, ...], *, tolerance: float = 0.035) -> bool:
    return any(abs(value - target) <= tolerance for target in targets)

def _math_balance_markers(instructions: list[dict[str, Any]]) -> dict[str, int]:
    centers: list[tuple[float, float]] = []
    radial_fibonacci_counts = 0
    for instruction in instructions:
        center = _instruction_center(instruction)
        if center is not None:
            centers.append(center)
        arrangement = instruction.get("arrangement")
        if not isinstance(arrangement, dict):
            continue
        if arrangement.get("layout") == "radial" and arrangement.get("count") in {5, 8, 13, 21}:
            radial_fibonacci_counts += 1
        arrangement_center = _coord_pair(arrangement.get("center"))
        if arrangement_center is not None:
            centers.append(arrangement_center)

    golden_like_centers = sum(
        1
        for x, y in centers
        if _near_any(x, (0.382, 0.618)) or _near_any(y, (0.382, 0.618))
    )
    rule_of_thirds_like_centers = sum(
        1
        for x, y in centers
        if _near_any(x, (1 / 3, 2 / 3)) or _near_any(y, (1 / 3, 2 / 3))
    )
    counterweight_like_opposite_placements = 0
    for index, (x1, y1) in enumerate(centers):
        for x2, y2 in centers[index + 1:]:
            if (
                (x1 - 0.5) * (x2 - 0.5) < 0
                and (y1 - 0.5) * (y2 - 0.5) < 0
                and abs(x1 - x2) >= 0.25
                and abs(y1 - y2) >= 0.25
            ):
                counterweight_like_opposite_placements += 1

    return {
        "radial_fibonacci_counts": radial_fibonacci_counts,
        "golden_like_centers": golden_like_centers,
        "rule_of_thirds_like_centers": rule_of_thirds_like_centers,
        "counterweight_like_opposite_placements": counterweight_like_opposite_placements,
    }

def _score_quality_metrics(score: dict[str, Any], instructions: list[dict[str, Any]]) -> dict[str, Any]:
    expanded_count = 0
    preserve_space = 0
    fade_count = 0
    color_cycle_count = 0
    path_motion = 0
    varied_rotation = 0
    diagonal_or_wave = 0
    rhythm_spacing_count = 0
    visual_event = 0
    visible_colors: set[str] = set()
    weight_values: set[str] = set()
    chromatic_accent_score = 0
    filled_large = 0
    bilateral_presence = 0
    gaze_presence = 0
    object_like_hints = 0
    fallback_hints = 0
    coverage_hints = 0
    centers: list[tuple[float, float]] = []

    background = score.get("background")
    background_contrast = 0
    if isinstance(background, str) and background in COLOR_KEYS:
        visible_colors.add(background)

    presence = score.get("presence")
    if isinstance(presence, dict):
        if presence.get("symmetry") == "bilateral":
            bilateral_presence += 1
        if presence.get("gaze_pressure") not in (None, "none"):
            gaze_presence += 1

    for instruction in instructions:
        center = _instruction_center(instruction)
        if center is not None:
            centers.append(center)
        color = instruction.get("color")
        if isinstance(color, str):
            visible_colors.add(color)
            if isinstance(background, str) and background in COLOR_KEYS and color != background:
                background_contrast = 1
        weight = instruction.get("weight")
        if isinstance(weight, str):
            weight_values.add(weight)
        if instruction.get("filled") is True:
            size = _coord_pair(instruction.get("size"))
            radius = instruction.get("radius")
            if size is not None and size[0] * size[1] >= 0.10:
                filled_large += 1
            elif isinstance(radius, (int, float)) and float(radius) >= 0.22:
                filled_large += 1
        rotation = instruction.get("rotation")
        if isinstance(rotation, (int, float)) and abs(float(rotation)) >= 8:
            varied_rotation += 1
        hint = instruction.get("color_hint")
        lower_hint = ""
        if isinstance(hint, str):
            lower_hint = hint.lower()
            if "fallback from ddl" in lower_hint:
                fallback_hints += 1
            if "coverage from ddl clause" in lower_hint:
                coverage_hints += 1
            if "顔" in hint or "人型" in hint or FIGURATIVE_HINT_RE.search(lower_hint):
                object_like_hints += 1
            if any(marker in lower_hint for marker in ("visual event", "accent", "collision", "jump", "反転", "衝突")):
                visual_event += 1

        arrangement = instruction.get("arrangement")
        if isinstance(arrangement, dict):
            count = arrangement.get("count")
            expanded_count += int(count) if isinstance(count, int) and count > 0 else 1
            if arrangement.get("preserve_space") is True:
                preserve_space += 1
            if arrangement.get("fade") not in (None, "none"):
                fade_count += 1
            color_cycle = arrangement.get("color_cycle")
            if isinstance(color_cycle, list) and color_cycle:
                color_cycle_count += 1
                visible_colors.update(item for item in color_cycle if isinstance(item, str))
            path = arrangement.get("path")
            if path not in (None, "none"):
                path_motion += 1
            if path in {"diagonal", "wave", "top_to_bottom", "left_to_right", "right_half"}:
                diagonal_or_wave += 1
            if arrangement.get("rhythm_spacing") not in (None, "none"):
                rhythm_spacing_count += 1
        else:
            expanded_count += 1

        if isinstance(color, str) and color in CHROMATIC_ACCENT_COLOR_KEYS:
            accent_terms = ("accent", "interruption", "focal", "point", "punctuation", "small", "中断", "アクセント", "焦点")
            is_compact = False
            size = _coord_pair(instruction.get("size"))
            radius = instruction.get("radius")
            if instruction.get("primitive") == "line":
                is_compact = True
            elif size is not None and size[0] * size[1] <= 0.035:
                is_compact = True
            elif isinstance(radius, (int, float)) and float(radius) <= 0.12:
                is_compact = True
            if is_compact and (any(term in lower_hint for term in accent_terms) or instruction.get("filled") is True):
                chromatic_accent_score += 24
                if center is not None and (abs(center[0] - 0.5) >= 0.12 or abs(center[1] - 0.5) >= 0.12):
                    chromatic_accent_score += 12

    off_center = sum(1 for x, y in centers if abs(x - 0.5) >= 0.12 or abs(y - 0.5) >= 0.12)
    counterweights = _math_balance_markers(instructions)["counterweight_like_opposite_placements"]
    instruction_count = len(instructions)
    fallback_used = fallback_hints > 0

    negative_space_pressure = min(100, preserve_space * 18 + fade_count * 8 + min(off_center, 4) * 8 + min(counterweights, 3) * 8)
    motion_energy = min(100, path_motion * 18 + diagonal_or_wave * 12 + varied_rotation * 8 + rhythm_spacing_count * 10)
    color_resonance = min(100, max(0, len(visible_colors) - 1) * 18 + color_cycle_count * 14 + background_contrast * 18)
    if visible_colors and visible_colors <= {"white", "black", "gray"}:
        achromatic_tonal_resonance = min(
            100,
            18
            + max(0, len(visible_colors) - 1) * 18
            + preserve_space * 8
            + fade_count * 6
            + min(off_center, 3) * 6
            + min(varied_rotation, 3) * 4
            + min(len(weight_values), 3) * 6,
        )
        color_resonance = max(color_resonance, achromatic_tonal_resonance)
    if visible_colors & CHROMATIC_ACCENT_COLOR_KEYS and visible_colors - CHROMATIC_ACCENT_COLOR_KEYS <= ACHROMATIC_COLOR_KEYS:
        isolated_accent_resonance = min(
            100,
            max(0, len(visible_colors & ACHROMATIC_COLOR_KEYS)) * 12
            + min(chromatic_accent_score, 48)
            + min(off_center, 3) * 6
            + min(preserve_space, 2) * 6,
        )
        color_resonance = max(color_resonance, isolated_accent_resonance)
    visual_event_score = min(100, visual_event * 28 + min(off_center, 3) * 8 + min(counterweights, 2) * 14 + (12 if color_cycle_count else 0))
    figurative_risk = min(100, bilateral_presence * 22 + gaze_presence * 18 + object_like_hints * 25 + filled_large * 10)
    fallback_quality = None
    if fallback_used:
        fallback_quality = min(100, coverage_hints * 18 + min(len(visible_colors), 3) * 12 + min(instruction_count, 5) * 8 + preserve_space * 8)
    constraint_adherence = max(0, 100 - max(0, instruction_count - 5) * 10 - max(0, expanded_count - 160) // 4 - filled_large * 8)

    return {
        "constraint_adherence": int(constraint_adherence),
        "negative_space_pressure": int(negative_space_pressure),
        "motion_energy": int(motion_energy),
        "color_resonance": int(color_resonance),
        "visual_event": int(visual_event_score),
        "figurative_risk": int(figurative_risk),
        "fallback_quality": int(fallback_quality) if fallback_quality is not None else None,
    }

def _score_metrics(score: dict[str, Any] | None) -> dict[str, Any]:
    if not isinstance(score, dict):
        return {}
    instructions = score.get("instructions")
    if not isinstance(instructions, list):
        return {}

    primitive_counts: Counter[str] = Counter()
    color_counts: Counter[str] = Counter()
    motif_hint_counts: Counter[str] = Counter()
    density_counts: Counter[str] = Counter()
    fade_counts: Counter[str] = Counter()
    arrangement_count = 0
    expanded_count = 0
    clustered_arrangements = 0
    preserve_space_count = 0
    color_cycle_count = 0
    presence_counts: Counter[str] = Counter()
    presence_gaze_counts: Counter[str] = Counter()
    relation_counts: Counter[str] = Counter()
    relation_instruction_count = 0
    cloudform_count = 0
    cloudform_expanded_count = 0
    cloudform_context_counts: Counter[str] = Counter()

    presence = score.get("presence")
    if isinstance(presence, dict):
        kind = presence.get("kind")
        if isinstance(kind, str) and kind != "none":
            presence_counts[kind] += 1
        gaze = presence.get("gaze_pressure")
        if isinstance(gaze, str) and gaze != "none":
            presence_gaze_counts[gaze] += 1

    for instruction in instructions:
        if not isinstance(instruction, dict):
            continue
        primitive = instruction.get("primitive")
        color = instruction.get("color")
        if isinstance(primitive, str):
            primitive_counts[primitive] += 1
        if isinstance(color, str):
            color_counts[color] += 1
        hint = instruction.get("color_hint")
        if isinstance(hint, str):
            for motif in MOTIF_HINT_KEYS:
                if motif in hint:
                    motif_hint_counts[motif] += 1

        relation = instruction.get("relation")
        if isinstance(relation, dict) and isinstance(relation.get("type"), str):
            relation_counts[relation["type"]] += 1
            relation_instruction_count += 1

        arrangement = instruction.get("arrangement")
        if primitive == "cloudform":
            cloudform_count += 1
            cloudform_context_counts[
                "single"
                if not isinstance(arrangement, dict)
                else "arranged:{}".format(arrangement.get("layout", "unknown"))
            ] += 1
            if isinstance(relation, dict) and isinstance(relation.get("type"), str):
                cloudform_context_counts["relation:{}".format(relation["type"])] += 1
            surface = instruction.get("surface")
            if isinstance(surface, dict) and isinstance(surface.get("texture"), str):
                cloudform_context_counts["surface:{}".format(surface["texture"])] += 1
            if instruction.get("mode") == "carve":
                cloudform_context_counts["mode:carve"] += 1
            variation = instruction.get("variation")
            if isinstance(variation, dict) and isinstance(variation.get("quality"), str):
                cloudform_context_counts["variation:{}".format(variation["quality"])] += 1
            cloud_count = arrangement.get("count") if isinstance(arrangement, dict) else 1
            cloudform_expanded_count += cloud_count if isinstance(cloud_count, int) and cloud_count > 0 else 1
        if not isinstance(arrangement, dict):
            expanded_count += 1
            continue

        arrangement_count += 1
        count = arrangement.get("count")
        expanded_count += int(count) if isinstance(count, int) and count > 0 else 1
        density = arrangement.get("density")
        fade = arrangement.get("fade")
        if isinstance(density, str) and density != "none":
            density_counts[density] += 1
        if isinstance(fade, str) and fade != "none":
            fade_counts[fade] += 1
        if isinstance(arrangement.get("cluster_count"), int):
            clustered_arrangements += 1
        if arrangement.get("preserve_space") is True:
            preserve_space_count += 1
        color_cycle = arrangement.get("color_cycle")
        if isinstance(color_cycle, list) and color_cycle:
            color_cycle_count += 1

    quality_metrics = _score_quality_metrics(
        score,
        [instruction for instruction in instructions if isinstance(instruction, dict)],
    )
    return {
        "score_instruction_count": len(instructions),
        "score_arrangement_count": arrangement_count,
        "score_expanded_count": expanded_count,
        "score_clustered_arrangements": clustered_arrangements,
        "score_preserve_space_count": preserve_space_count,
        "score_color_cycle_count": color_cycle_count,
        "score_density_counts": dict(sorted(density_counts.items())),
        "score_fade_counts": dict(sorted(fade_counts.items())),
        "score_primitive_counts": dict(sorted(primitive_counts.items())),
        "score_color_counts": dict(sorted(color_counts.items())),
        "score_motif_hint_counts": dict(sorted(motif_hint_counts.items())),
        "score_presence_counts": dict(sorted(presence_counts.items())),
        "score_presence_gaze_counts": dict(sorted(presence_gaze_counts.items())),
        "score_relation_counts": dict(sorted(relation_counts.items())),
        "score_relation_instruction_count": relation_instruction_count,
        "score_has_relation": relation_instruction_count > 0,
        "score_cloudform_count": cloudform_count,
        "score_cloudform_expanded_count": cloudform_expanded_count,
        "score_cloudform_context_counts": dict(sorted(cloudform_context_counts.items())),
        "score_has_cloudform": cloudform_count > 0,
        "score_quality_metrics": quality_metrics,
        "math_balance_markers": _math_balance_markers([
            instruction for instruction in instructions if isinstance(instruction, dict)
        ]),
    }

def _marker_colors(text: str | None) -> list[str]:
    if not text:
        return []
    lower = text.lower()
    found = [
        color
        for color, markers in COLOR_MARKERS.items()
        if any(_marker_in_text(marker, text, lower) for marker in markers)
    ]
    return sorted(found)

def _negated_marker_colors(text: str | None) -> list[str]:
    if not text:
        return []
    lower = text.lower()
    found = [
        color
        for color, markers in NEGATED_COLOR_MARKERS.items()
        if any(_marker_in_text(marker, text, lower) for marker in markers)
    ]
    return sorted(found)

def _score_color_details(score: dict[str, Any] | None) -> dict[str, Any]:
    if not isinstance(score, dict):
        return {"score_colors": [], "score_color_cycle_colors": [], "score_color_hints": []}
    instructions = score.get("instructions")
    if not isinstance(instructions, list):
        return {"score_colors": [], "score_color_cycle_colors": [], "score_color_hints": []}

    colors: Counter[str] = Counter()
    cycle_colors: Counter[str] = Counter()
    hints: list[str] = []
    for instruction in instructions:
        if not isinstance(instruction, dict):
            continue
        color = instruction.get("color")
        if isinstance(color, str):
            colors[color] += 1
        hint = instruction.get("color_hint")
        if isinstance(hint, str) and hint:
            hints.append(hint)
        arrangement = instruction.get("arrangement")
        if isinstance(arrangement, dict):
            color_cycle = arrangement.get("color_cycle")
            if isinstance(color_cycle, list):
                for item in color_cycle:
                    if isinstance(item, str):
                        cycle_colors[item] += 1
    return {
        "score_colors": dict(sorted(colors.items())),
        "score_color_cycle_colors": dict(sorted(cycle_colors.items())),
        "score_color_hints": hints[:20],
    }

def _color_trace(
    result: dict[str, Any],
    *,
    catalog_id: str,
    catalog_data: dict[str, Any] | None = None,
    requested_text: str | None = None,
) -> dict[str, Any]:
    text = requested_text or result.get("description")
    ddl = _without_ddl_titles(result.get("ddl"))
    score = result.get("score")
    details = _score_color_details(score)
    score_colors = set(details["score_colors"])
    cycle_colors = set(details["score_color_cycle_colors"])
    score_or_cycle = score_colors | cycle_colors
    negated_colors = sorted(set(_negated_marker_colors(text)) | set(_negated_marker_colors(ddl)))
    requested_colors = sorted((set(_marker_colors(text)) | set(_marker_colors(ddl))) - set(negated_colors))
    missing = [color for color in requested_colors if color in COLOR_KEYS and color not in score_or_cycle]
    green_requested = "green" in requested_colors
    green_in_score = "green" in score_or_cycle
    warnings: list[str] = []
    if missing:
        warnings.append("requested_color_missing_in_score")
    if green_requested and not green_in_score:
        warnings.append("green_requested_but_missing_in_score")
    # The resolved colors are the catalog the work was drawn in (I-771), not the
    # one asked for; see _drawn_color_catalog.
    drawn = _drawn_color_catalog(result, catalog_id, catalog_data) if catalog_data else None
    return {
        "requested_color_catalog": catalog_id,
        "resolved_color_catalog": drawn["id"] if drawn else catalog_id,
        "resolved_palette": drawn["map"] if drawn else {},
        "text_color_markers": _marker_colors(text),
        "ddl_color_markers": _marker_colors(ddl),
        "negated_color_markers": negated_colors,
        "requested_colors": requested_colors,
        **details,
        "missing_requested_colors": missing,
        "green_requested": green_requested,
        "green_in_score": green_in_score,
        "green_rendered": green_in_score,
        "warnings": warnings,
    }

def _aggregate_color_traces(traces: list[dict[str, Any]]) -> dict[str, Any]:
    requested: Counter[str] = Counter()
    in_score: Counter[str] = Counter()
    missing: Counter[str] = Counter()
    warnings: Counter[str] = Counter()
    negated: Counter[str] = Counter()
    green_requested = 0
    green_in_score = 0
    for trace in traces:
        requested.update(trace.get("requested_colors") or [])
        in_score.update((trace.get("score_colors") or {}).keys())
        in_score.update((trace.get("score_color_cycle_colors") or {}).keys())
        missing.update(trace.get("missing_requested_colors") or [])
        warnings.update(trace.get("warnings") or [])
        negated.update(trace.get("negated_color_markers") or [])
        if trace.get("green_requested"):
            green_requested += 1
        if trace.get("green_in_score"):
            green_in_score += 1
    return {
        "requested_color_counts": dict(sorted(requested.items())),
        "score_color_presence_counts": dict(sorted(in_score.items())),
        "missing_requested_color_counts": dict(sorted(missing.items())),
        "warning_counts": dict(sorted(warnings.items())),
        "negated_color_counts": dict(sorted(negated.items())),
        "green_requested_samples": green_requested,
        "green_in_score_samples": green_in_score,
        "green_delivery_rate": (green_in_score / green_requested) if green_requested else None,
    }

def _aggregate_marker_lines(results: list[dict[str, Any]], key: str) -> dict[str, list[int]]:
    lines: dict[str, list[int]] = {}
    for result in results:
        line = int(result.get("line") or 0)
        if not line:
            continue
        markers = result.get(key)
        if not isinstance(markers, dict):
            continue
        for marker, count in markers.items():
            if isinstance(marker, str) and int(count or 0) > 0:
                lines.setdefault(marker, []).append(line)
    return dict(sorted(lines.items()))

def _aggregate_quality_metrics(results: list[dict[str, Any]]) -> dict[str, Any]:
    values: dict[str, list[int]] = {}
    fallback_values: list[int] = []
    for result in results:
        metrics = result.get("score_quality_metrics")
        if not isinstance(metrics, dict):
            continue
        for key, value in metrics.items():
            if key == "fallback_quality":
                if isinstance(value, int):
                    fallback_values.append(value)
                continue
            if isinstance(value, int):
                values.setdefault(key, []).append(value)
    averages = {
        key: round(sum(items) / len(items), 1)
        for key, items in sorted(values.items())
        if items
    }
    lows = {
        key: min(items)
        for key, items in sorted(values.items())
        if items
    }
    highs = {
        key: max(items)
        for key, items in sorted(values.items())
        if items
    }
    return {
        "average": averages,
        "min": lows,
        "max": highs,
        "fallback_quality_average": round(sum(fallback_values) / len(fallback_values), 1) if fallback_values else None,
        "fallback_quality_samples": len(fallback_values),
    }

def _paint_payload(
    args: argparse.Namespace,
    text: str,
    *,
    stage1_model: str | None = None,
    stage2_model: str | None = None,
    color_catalog: str | None = None,
) -> dict[str, Any]:
    color_catalog = (
        color_catalog
        or getattr(args, "color_catalog", None)
        or getattr(args, "catalog_id", None)
        or DEFAULT_COLOR_CATALOG_ID
    )
    payload: dict[str, Any] = {
        # The description is where the work comes from, so it is the text the
        # author typed -- nothing can be seated in its place. It decides whether
        # a plugin fires, what Stage 1.5 reads as context, the seed and the
        # language, none of which a text that did not author the work may move.
        "description": text,
        "stage1_input": text,
        "stage1_model": stage1_model if stage1_model is not None else args.stage1_model,
        "stage2_model": stage2_model if stage2_model is not None else args.stage1_model,
        "instruction_lang": args.instruction_lang,
        "ui_lang": args.ui_lang,
        "save_history": args.save_history,
        "save_artifacts": args.save_artifacts,
        "history_input": args.history_input,
        "batch_run_id": getattr(args, "batch_run_id", None),
        "batch_line_number": getattr(args, "batch_line_number", None),
        "batch_lease": getattr(args, "batch_lease", None),
        "catalog_id": color_catalog,
        "canvas_aspect": getattr(args, "canvas_aspect", None),
        "render_seed": getattr(args, "render_seed", None),
        "composition_seed": getattr(args, "composition_seed", None),
        # Layers the server has always accepted but the CLI never named. `or None`
        # matters: the filter below drops None, not False, so a bare False would be
        # sent explicitly on every run and change the request shape of every
        # existing bench.
        "sketch": bool(getattr(args, "sketch", False)) or None,
        "sketch_text": getattr(args, "sketch_text", None),
        "route": getattr(args, "route", None),
        "composition": getattr(args, "composition", None),
        "placement": getattr(args, "placement", None),
        "kotei": getattr(args, "kotei", None),
        "wild": bool(getattr(args, "wild", False)) or None,
        # None when the flag is absent, so the filter below drops the key: the
        # server must see no `limits` at all to run at its own settings.
        "limits": _limits_argument(getattr(args, "limits", None)),
        "catalog_mode": getattr(args, "catalog_mode", None),
        # Opt-in marks of one drawing (2026-12-19). Each is None until its flag is
        # written, so a bare `paint TEXT` still sends none of them.
        "auto_title": bool(getattr(args, "auto_title", False)) or None,
        "count_generation": False if getattr(args, "no_count_generation", False) else None,
        "history_display_label": getattr(args, "display_label", None),
        "lineage_parent_node_id": getattr(args, "lineage_parent_node_id", None),
        "derivation_kind": getattr(args, "derivation_kind", None),
    }
    return {k: v for k, v in payload.items() if v is not None}

def _compose_payload(
    args: argparse.Namespace,
    ddl: str,
    *,
    stage2_model: str | None = None,
    color_catalog: str | None = None,
) -> dict[str, Any]:
    color_catalog = (
        color_catalog
        or getattr(args, "color_catalog", None)
        or getattr(args, "catalog_id", None)
        or DEFAULT_COLOR_CATALOG_ID
    )
    # A work authored straight in DDL has no description, and omitting the key
    # is the same shape the web sends when it draws a new instruction sheet.
    payload: dict[str, Any] = {
        "ddl": ddl,
        "batch_run_id": getattr(args, "batch_run_id", None),
        "batch_line_number": getattr(args, "batch_line_number", None),
        "batch_lease": getattr(args, "batch_lease", None),
        "model": stage2_model if stage2_model is not None else args.stage1_model,
        "instruction_lang": args.instruction_lang,
        "ui_lang": args.ui_lang,
        "catalog_id": color_catalog,
        "canvas_aspect": getattr(args, "canvas_aspect", None),
        "render_seed": getattr(args, "render_seed", None),
        "composition_seed": getattr(args, "composition_seed", None),
        "imported_plugins": getattr(args, "imported_plugins", None) or None,
        "wild": bool(getattr(args, "wild", False)) or None,
        "limits": _limits_argument(getattr(args, "limits", None)),
    }
    return {k: v for k, v in payload.items() if v is not None}


DDL_EXPORT_SCHEMA = "inku.ddl-export.v2"


def _read_ddl_export(text: str) -> tuple[str, list[dict[str, Any]]]:
    """A v2 export gives its DDL and plugins; v1 must be exported again."""
    try:
        data = json.loads(text)
    except json.JSONDecodeError:
        return text, []
    if isinstance(data, dict) and data.get("schema") == "inku.ddl-export.v1":
        raise CliError("export this DDL again as inku.ddl-export.v2")
    if not isinstance(data, dict) or data.get("schema") != DDL_EXPORT_SCHEMA:
        return text, []
    ddl, plugins = data.get("ddl"), data.get("plugins", [])
    if not isinstance(ddl, str) or not isinstance(plugins, list) or not all(
        isinstance(item, dict) and isinstance(item.get("definition"), dict) for item in plugins
    ):
        raise CliError("the DDL export file is malformed")
    return ddl, [{"definition": item["definition"], "note": str(item.get("note") or "")} for item in plugins]


def command_reposition(args: argparse.Namespace) -> int:
    client = _configured_client(args, load_config())
    result, _ = client.request("POST", f"/api/pipeline/history/{args.work_id}/reposition",
                               data={"indices": args.index or [], "stage1_model": args.model})
    print(json.dumps(result, ensure_ascii=False))
    return 0


def command_ddl_export(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    exported, _ = client.request("GET", f"/api/pipeline/history/{args.work_id}/ddl-export")
    if not isinstance(exported, dict) or exported.get("schema") != DDL_EXPORT_SCHEMA:
        raise CliError("the server did not return a DDL export")
    body = json.dumps(exported, ensure_ascii=False, indent=2) + "\n"
    if args.output:
        Path(args.output).write_text(body, encoding="utf-8")
        print(json.dumps({"path": args.output, "plugins": len(exported.get("plugins", []))}, ensure_ascii=False))
    else:
        sys.stdout.write(body)
    return 0

def _compose_response_as_paint_result(
    result: dict[str, Any],
    *,
    ddl: str,
    input_text: str,
    elapsed_total_ms: int | None = None,
) -> dict[str, Any]:
    elapsed = int(elapsed_total_ms if elapsed_total_ms is not None else result.get("elapsed_ms") or 0)
    effective_ddl = str(result.get("ddl") or ddl)
    return {
        "description": input_text,
        "ddl": effective_ddl,
        "score": result.get("score"),
        "svg": result.get("svg"),
        # A DDL input names no drawing model (2026-12-07, the author). A DDL
        # without holes is sent to no model; compose still returns the model it
        # resolved, and a hole completion that failed leaves the safe drawing
        # of the DDL as written. Neither is a model this work was drawn with.
        "stage1_model": None,
        "stage2_model": None,
        "render_seed": result.get("render_seed"),
        "composition_seed": result.get("composition_seed"),
        "render_platform": result.get("render_platform"),
        "render_build_number": result.get("render_build_number"),
        "render_color_profile": result.get("render_color_profile"),
        "render_engine_id": result.get("render_engine_id"),
        "render_engine_version": result.get("render_engine_version"),
        "ddl_version": result.get("ddl_version"),
        "ddl_engine_version": result.get("ddl_engine_version"),
        "render_color_catalog_id": result.get("render_color_catalog_id"),
        "render_color_catalog_name": result.get("render_color_catalog_name"),
        "render_color_catalog_sub": result.get("render_color_catalog_sub"),
        "render_color_map": result.get("render_color_map"),
        "render_canvas_aspect": result.get("render_canvas_aspect"),
        "render_canvas_aspect_id": result.get("render_canvas_aspect_id"),
        "render_canvas_aspect_ratio": result.get("render_canvas_aspect_ratio"),
        "render_hash": result.get("render_hash"),
        "render_hash_short": result.get("render_hash_short"),
        "elapsed_stage1_ms": 0,
        "elapsed_stage2_ms": int(result.get("elapsed_ms") or elapsed),
        "elapsed_total_ms": elapsed,
        "tokens_in_stage1": None,
        "tokens_out_stage1": None,
        "tokens_in_stage2": result.get("tokens_in"),
        "tokens_out_stage2": result.get("tokens_out"),
        "interpret_fallback_used": False,
        "interpret_fallback_reasons": [],
        "compose_retry_count": result.get("retry_count", 0),
        "compose_retry_reasons": result.get("retry_reasons", []),
        "compose_fallback_used": result.get("fallback_used", False),
        "pipeline_diagnostics": result.get("pipeline_diagnostics"),
        "compiler_outcome": result.get("compiler_outcome"),
        "coerce_branch_counts": result.get("coerce_branch_counts"),
        "coerce_relation_input_count": result.get("coerce_relation_input_count"),
        "coerce_relation_output_count": result.get("coerce_relation_output_count"),
        "coerce_relation_dropped_count": result.get("coerce_relation_dropped_count"),
        "coerce_warnings": result.get("coerce_warnings"),
        # Shared pipeline macro resolution can still report provenance for the
        # explicit namespaced terms in a DDL-authored work.
        "plugin_provenance": result.get("plugin_provenance") or [],
        "plugin_warnings": result.get("plugin_warnings") or [],
        "catalog_id": result.get("render_color_catalog_id"),
        # /api/compose never runs Stage 0.5, so these stay empty here. They are
        # present so that a paint artifact and a ddl-mode artifact have the same
        # key set and a reader does not have to know which route wrote the file.
        **_sketch_response_summary(result),
    }

COMPOSE_FALLBACK_NONE = "none"


def _compose_fallback_value(result: dict[str, Any]) -> str:
    """What to record about Stage 2 for a work this CLI is saving.

    The saved-history compatibility shape is always a string, never absent.
    Sending nothing would store NULL, and NULL already means "this row
    predates the column" -- a sender that stays silent about a work drawn today
    makes a sound work indistinguishable from an unrecorded one.
    """
    if not result.get("compose_fallback_used"):
        return COMPOSE_FALLBACK_NONE
    reasons = result.get("compose_retry_reasons")
    if isinstance(reasons, list):
        for reason in reasons:
            if isinstance(reason, str) and reason:
                return reason
    return "stage2_fallback"


def _history_payload_from_result(
    args: argparse.Namespace,
    result: dict[str, Any],
    *,
    input_text: str,
    ddl: str,
    stage1_model: str | None,
    stage2_model: str | None,
    color_catalog: str,
    at: int | None = None,
) -> dict[str, Any]:
    payload: dict[str, Any] = {
        "input": args.history_input or input_text,
        "ddl": ddl,
        "score": result.get("score") or {},
        "svg": result.get("svg") or "",
        "at": at or int(time.time() * 1000),
        "elapsed_ms": int(result.get("elapsed_total_ms") or result.get("elapsed_ms") or 0),
        "stage1_model": stage1_model,
        "stage2_model": stage2_model,
        "tokens_in": (result.get("tokens_in_stage1") or 0) + (result.get("tokens_in_stage2") or 0) or None,
        "tokens_out": (result.get("tokens_out_stage1") or 0) + (result.get("tokens_out_stage2") or 0) or None,
        "catalog_id": color_catalog,
        "render_platform": result.get("render_platform"),
        "render_build_number": result.get("render_build_number"),
        "render_color_profile": result.get("render_color_profile"),
        "render_engine_id": result.get("render_engine_id"),
        "render_engine_version": result.get("render_engine_version"),
        "ddl_version": result.get("ddl_version"),
        "ddl_engine_version": result.get("ddl_engine_version"),
        "render_color_catalog_id": result.get("render_color_catalog_id"),
        "render_color_catalog_name": result.get("render_color_catalog_name"),
        "render_color_catalog_sub": result.get("render_color_catalog_sub"),
        "render_color_map": result.get("render_color_map"),
        "render_canvas_aspect": result.get("render_canvas_aspect"),
        "render_canvas_aspect_id": result.get("render_canvas_aspect_id"),
        "render_canvas_aspect_ratio": result.get("render_canvas_aspect_ratio"),
        "render_seed": result.get("render_seed"),
        "composition_seed": result.get("composition_seed"),
        "canvas_aspect": getattr(args, "canvas_aspect", None),
        # The CLI is a sender to /api/history too, and it was dropping all three:
        # a work it saved recorded nothing about the layer, and the server has to
        # read "no state" as "drawn before the column existed".
        "sketch_text": result.get("sketch_text"),
        "sketch_grain": result.get("sketch_grain"),
        "sketch_state": result.get("sketch_state"),
        # Stage 2's record. Written either way -- see _compose_fallback_value --
        # so the work says whether its score came from the model or from the
        # deterministic fallback.
        "compose_fallback": _compose_fallback_value(result),
        "save_artifacts": args.save_artifacts if args.save_artifacts is not None else args.save_history,
        "count_generation": True,
    }
    return {k: v for k, v in payload.items() if v is not None}

def _save_history_for_result(
    client: ApiClient,
    args: argparse.Namespace,
    result: dict[str, Any],
    *,
    input_text: str,
    ddl: str,
    stage1_model: str | None,
    stage2_model: str | None,
    color_catalog: str,
) -> dict[str, Any]:
    item, _ = client.request(
        "POST",
        "/api/history",
        data=_history_payload_from_result(
            args,
            result,
            input_text=input_text,
            ddl=ddl,
            stage1_model=stage1_model,
            stage2_model=stage2_model,
            color_catalog=color_catalog,
        ),
    )
    updated = dict(result)
    updated["history_id"] = item.get("id")
    updated["history_at"] = item.get("at")
    updated["user_generation_count"] = item.get("user_generation_count")
    for key in (
        "render_hash",
        "render_hash_short",
        "render_color_catalog_id",
        "render_color_catalog_name",
        "render_color_catalog_sub",
        "render_color_map",
        "render_canvas_aspect",
        "render_canvas_aspect_id",
        "render_canvas_aspect_ratio",
    ):
        if item.get(key) is not None:
            updated[key] = item.get(key)
    return updated

def command_login(args: argparse.Namespace) -> int:
    password = args.password or getpass.getpass("Password: ")
    existing = load_config()
    base_url = args.base_url or existing.base_url
    timeout_seconds = _resolved_timeout_seconds(args, existing)
    client = _configured_client(args, existing, login=True)
    data, response = client.request(
        "POST",
        "/api/auth/login",
        data={"username": args.username, "password": password},
        auth=False,
    )
    token = _extract_session_token(response.headers.get("set-cookie"))
    if not token:
        raise CliError("login succeeded but session cookie was not returned")
    username = data.get("user", {}).get("username") or args.username
    save_config(CliConfig(
        base_url=base_url,
        token=token,
        username=username,
        stage1_model=existing.stage1_model,
        vision_model=existing.vision_model,
        timeout_seconds=timeout_seconds,
        color_catalog=existing.color_catalog,
        ca_file=existing.ca_file,
    ))
    print(f"logged in as {username}")
    return 0

def command_logout(args: argparse.Namespace) -> int:
    config = load_config()
    if config.token:
        client = _configured_client(args, config)
        try:
            client.request("POST", "/api/auth/logout")
        except CliError:
            pass
    clear_config()
    print("logged out")
    return 0

def command_me(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    data, _ = client.request("GET", "/api/auth/me")
    _print_json(data)
    return 0

_MODEL_PURPOSE_CATALOGS = {"drawing": "drawing_catalog", "vision": "vision_catalog"}


def _offered_model_rows(catalogs: dict[str, Any], purpose: str) -> list[dict[str, Any]]:
    """The published models in the requested list, as `provider:model` with whether the Server can route it now."""
    rows: list[dict[str, Any]] = []
    for group in catalogs.get(_MODEL_PURPOSE_CATALOGS[purpose]) or []:
        for model in group.get("models") or []:
            available = model.get("routing_available")
            if available is None:
                available = model.get("enabled", True) is not False
            row: dict[str, Any] = {"ref": f"{group.get('id')}:{model.get('id')}", "available": bool(available)}
            if model.get("routing_reason"):
                row["reason"] = model["routing_reason"]
            rows.append(row)
    return rows


def _check_model_is_offered(client: ApiClient, ref: str, purpose: str) -> None:
    """Check a model before it is saved (`--stage1-model`, `--vision-model`).

    A reference the Server cannot read (`POST /api/model-references` cannot
    resolve it), or whose provider it does not know (it leaves `prov:model`
    unsplit and the whole ref is not a listed model name), is refused. A model
    that is not in `GET /api/models`, or listed as unusable now, is saved with a
    warning: that list is narrowed by the Server's developer mode, but the gate
    that draws does not look at it, so such a model may still draw. A Server
    without either route is not asked and the value is saved as it always was.
    """
    try:
        answered, _ = client.request("POST", "/api/model-references", data={"queries": [{"action": "resolve_ref", "ref": ref}]})
    except CliError as exc:
        if str(exc).startswith(("HTTP 404", "HTTP 405", "HTTP 501")):
            return
        raise
    results = answered.get("results") if isinstance(answered, dict) else None
    resolved = results[0] if isinstance(results, list) and results and isinstance(results[0], dict) else {}
    if resolved.get("outcome") == "refused":
        raise CliError(f"{ref} is not a model reference this Server can read; nothing was saved (see `inku-cli models --list`)")
    provider, model = resolved.get("provider"), resolved.get("model")
    if not provider or not model:
        raise CliError(f"{ref} is not a model reference this Server can read; nothing was saved (see `inku-cli models --list`)")
    try:
        catalogs, _ = client.request("GET", "/api/models")
    except CliError as exc:
        if str(exc).startswith(("HTTP 404", "HTTP 405", "HTTP 501")):
            return
        raise
    if not isinstance(catalogs, dict):
        return
    prefix = ref.partition(":")[0]
    if prefix and ":" in ref and model == ref:
        # The Server splits `provider:model` only when it knows that provider (developer-only,
        # custom and sign-in providers included), so an unsplit ref has a prefix it does not know.
        # It may still be a bare model name that holds a `:` (`llama3.2:3b`) and is listed.
        listed = {m.get("id") for key in _MODEL_PURPOSE_CATALOGS.values() for group in catalogs.get(key) or []
                  for m in group.get("models") or []}
        if ref not in listed:
            raise CliError(f"{ref}: this Server does not know the provider {prefix}; nothing was saved (see `inku-cli models --list`)")
    for row in _offered_model_rows(catalogs, purpose):
        if row["ref"] == f"{provider}:{model}":
            if not row["available"]:
                reason = f" ({row['reason']})" if row.get("reason") else ""
                print(f"warning: {ref} is listed but cannot be used for {purpose} now{reason}; saved anyway, and the Server may refuse it when drawing", file=sys.stderr)
            return
    print(f"warning: {ref} is not in the models this Server lists for {purpose}; saved anyway, and the Server may refuse it when drawing", file=sys.stderr)


def command_models(args: argparse.Namespace) -> int:
    if args.purpose and not args.list:
        raise CliError("--purpose goes with --list")
    config = load_config()
    timeout_seconds = _resolved_timeout_seconds(args, config)
    client = _configured_client(args, config)
    catalog_data = _fetch_color_catalogs(client)
    if args.stage1_model is not None:
        _check_model_is_offered(client, args.stage1_model, "drawing")
    if args.vision_model is not None:
        _check_model_is_offered(client, args.vision_model, "vision")
    if (
        args.stage1_model is not None
        or args.vision_model is not None
        or args.timeout_seconds is not None
        or args.color_catalog is not None
    ):
        color_catalog = args.color_catalog if args.color_catalog is not None else config.color_catalog
        if color_catalog is not None:
            _catalog_by_id(catalog_data, color_catalog)
        config = CliConfig(
            base_url=args.base_url or config.base_url,
            token=config.token,
            username=config.username,
            stage1_model=args.stage1_model if args.stage1_model is not None else config.stage1_model,
            vision_model=args.vision_model if args.vision_model is not None else config.vision_model,
            timeout_seconds=timeout_seconds,
            color_catalog=color_catalog,
            ca_file=config.ca_file,
        )
        save_config(config)
    data = {
        "base_url": args.base_url or config.base_url,
        "username": config.username,
        "timeout_seconds": config.timeout_seconds or DEFAULT_REQUEST_TIMEOUT_SECONDS,
        "color_catalog": config.color_catalog or catalog_data["default_catalog_id"],
        "available_color_catalogs": list(_catalog_choices(catalog_data)),
        "vision_model": config.vision_model,
        "vision_model_display": _display_model(config.vision_model),
        **_model_summary(
            config.stage1_model,
            config.stage1_model,
        ),
    }
    if args.list:
        catalogs, _ = client.request("GET", "/api/models")
        purposes = [args.purpose] if args.purpose else list(_MODEL_PURPOSE_CATALOGS)
        data["offered_models"] = {purpose: _offered_model_rows(catalogs, purpose) for purpose in purposes}
    _print_json(data)
    return 0

PIPELINE_POLL_SECONDS = 0.5


def _image_flag_conflicts(args: argparse.Namespace) -> list[str]:
    """The paint flags an image run has no place for.

    The web image tab draws without a description, a sketch or the wild
    performance, and with the Vision model alone, so none of these can be
    passed on; refusing them says so instead of dropping them unseen.
    """
    conflicts = []
    if args.text or args.file:
        conflicts.append("a description (TEXT or --file)")
    if args.input_mode != "paint":
        conflicts.append("--input-mode")
    for flag, value in (
        ("--sketch", args.sketch),
        ("--sketch-text", args.sketch_text),
        ("--route", args.route),
        ("--composition", args.composition),
        ("--placement", getattr(args, "placement", None)),
        ("--kotei", getattr(args, "kotei", None)),
        ("--wild", args.wild),
        ("--stage1-model", args.stage1_model),
        ("--parent", getattr(args, "parent", None)),
        ("--derivation-kind", getattr(args, "derivation_kind", None)),
        ("--auto-title", getattr(args, "auto_title", False)),
        ("--no-count-generation", getattr(args, "no_count_generation", False)),
        ("--display-label", getattr(args, "display_label", None)),
        ("--composition-form", getattr(args, "composition_form", None)),
        ("--main-law", getattr(args, "main_law", None)),
        ("--thesis", getattr(args, "thesis", None)),
    ):
        if value:
            conflicts.append(flag)
    return conflicts


def _paint_idempotency_headers(args: argparse.Namespace, *, batch: bool) -> dict[str, str] | None:
    """The `Idempotency-Key` for one /api/paint send, or None when nothing is saved.

    The server stores a key only for a run that saves history, and answers a
    resend of the same key with the work it saved, so a run that is sent again
    (the batch's final retry after a server timeout) cannot save the same
    description twice. A run without --save-history stores nothing, so it
    carries no key and its request stays as it was.
    """
    if not getattr(args, "save_history", False):
        return None
    if batch:
        seed = getattr(args, "composition_seed", None)
        key = f"{args.batch_run_id}-{args.batch_line_number}-{seed if seed is not None else 0}"
    else:
        key = str(uuid.uuid4())
    return {"Idempotency-Key": key}


def _flag_conflicts(args: argparse.Namespace) -> list[str]:
    """Check paint/batch flag combinations before anything is sent.

    Only the combination the server also refuses is refused here (a description
    run with `--placement words` outside `--route read_and_draw`, which the
    server answers with `invalid_authoring_options`), so the author learns it
    before the wait. Combinations that run today with some flags silently unused
    are not refused -- that would stop existing bench scripts -- but each is
    named on standard error. The request bodies are not touched either way.
    """
    ddl_input = getattr(args, "input_mode", "paint") == "ddl"
    route = getattr(args, "route", None)
    if not ddl_input and getattr(args, "placement", None) == "words" and route != "read_and_draw":
        raise CliError(
            "--placement words needs --route read_and_draw: the server refuses words placement on the stages route "
            "(--placement numbers works on both)"
        )
    warnings: list[str] = []
    if ddl_input:
        ignored = [
            flag
            for flag, value in (
                ("--route", route),
                ("--composition", getattr(args, "composition", None)),
                ("--kotei", getattr(args, "kotei", None)),
                ("--sketch", getattr(args, "sketch", False)),
                ("--sketch-text", getattr(args, "sketch_text", None)),
                ("--catalog-mode", getattr(args, "catalog_mode", None)),
                ("--placement", getattr(args, "placement", None)),
                ("--auto-title", getattr(args, "auto_title", False)),
                ("--no-count-generation", getattr(args, "no_count_generation", False)),
                ("--display-label", getattr(args, "display_label", None)),
            )
            if value
        ]
        if ignored:
            warnings.append(
                f"{', '.join(ignored)} {'has' if len(ignored) == 1 else 'have'} no effect with --input-mode ddl "
                "(the DDL is compiled as written); sending without it"
            )
    elif route != "read_and_draw":
        ignored = [
            flag
            for flag in ("--composition", "--kotei")
            if getattr(args, flag[2:], None) == "on"
        ]
        if ignored:
            warnings.append(
                f"{', '.join(ignored)} on {'has' if len(ignored) == 1 else 'have'} no effect without --route read_and_draw; "
                "the server ignores it"
            )
    for message in warnings:
        print(f"warning: {message}", file=sys.stderr)
    return warnings


def _check_new_flags(args: argparse.Namespace) -> None:
    """Refuse the opt-in flags (2026-12-19) that cannot work together or alone.

    Everything here concerns a flag the author wrote; a run naming none of them
    passes through untouched.
    """
    defaults = getattr(args, "defaults", "none")
    like = getattr(args, "like", None)
    parent = getattr(args, "parent", None)
    kind = getattr(args, "derivation_kind", None)
    if defaults == "web" and like:
        raise CliError("--defaults web and --like cannot be combined: both fill the unwritten flags, from two different places")
    if getattr(args, "input_mode", "paint") == "ddl":
        for flag, used in (("--defaults", defaults == "web"), ("--like", like), ("--parent", parent), ("--derivation-kind", kind)):
            if used:
                raise CliError(f"{flag} has no place with --input-mode ddl (the DDL is compiled as written)")
    form, law, thesis = (getattr(args, name, None) for name in ("composition_form", "main_law", "thesis"))
    if form or law or thesis is not None:
        if getattr(args, "input_mode", "paint") == "ddl":
            raise CliError("--composition-form, --main-law and --thesis have no place with --input-mode ddl")
        if thesis is not None:
            if form or law:
                raise CliError("--thesis cannot be combined with --composition-form or --main-law: a thesis stands for the whole composition")
            if not 1 <= len(thesis.strip()) <= COMPOSITION_THESIS_MAX:
                raise CliError(f"--thesis must be one sentence of 1 to {COMPOSITION_THESIS_MAX} characters")
    if parent and (form or law or thesis is not None):
        raise CliError(
            "--composition-form, --main-law and --thesis go without --parent: the pipeline run they use has no "
            "guard for a parent whose DDL holds the work. To draw a child of a work, use `paint --parent` without them"
        )
    if kind and not parent:
        raise CliError("--derivation-kind needs --parent")
    if parent and not args.save_history:
        raise CliError("--parent needs --save-history: the server records a lineage only for a saved work")
    if getattr(args, "note", None) is not None and not args.save_history:
        raise CliError("--note needs --save-history: the note is written on the saved work")
    if getattr(args, "auto_title", False):
        if not args.save_history:
            print("warning: --auto-title has no effect without --save-history", file=sys.stderr)
        elif parent:
            print("warning: --auto-title has no effect with --parent: a child takes its parent's title", file=sys.stderr)


def _draw_defaults_tab(args: argparse.Namespace, *, batch: bool) -> str:
    """The Web input tab whose drawing choices a run adopts."""
    if batch:
        return "batch_text"
    return "image" if getattr(args, "image", None) else "describe"


def _fetch_draw_defaults(client: ApiClient, tab: str) -> dict[str, Any]:
    """The signed-in user's drawing defaults of one tab (`GET /api/auth/me`)."""
    me, _ = client.request("GET", "/api/auth/me")
    settings = me.get("model_settings") if isinstance(me, dict) else None
    defaults = settings.get("draw_defaults") if isinstance(settings, dict) else None
    options = defaults.get(tab) if isinstance(defaults, dict) else None
    if not isinstance(options, dict):
        raise CliError(
            "--defaults web: the Server does not return draw_defaults for this account (an older Server?); "
            "update the Server, or leave --defaults out and write the flags"
        )
    return options


def _fill_from_draw_options(args: argparse.Namespace, options: dict[str, Any], tab: str) -> None:
    """Write into `args` each drawing choice the author did not write.

    A flag written on the command line always wins. The unwritten ones take the
    Web's value, with the Web's own rules: process words (`kotei`) are not filled
    for a child, and nothing that only `--route read_and_draw` reads (composition,
    kotei, placement) is filled for the stages route, which the Server refuses
    for words placement.
    """
    def unset(name: str) -> bool:
        return getattr(args, name, None) is None

    image = tab in ("image", "batch_image")
    if not image:
        route = options.get("route")
        if unset("route") and route in ("stages", "read_and_draw"):
            args.route = route
        read_and_draw = args.route == "read_and_draw"
        if unset("composition") and read_and_draw and options.get("composition") in ("on", "off"):
            args.composition = options["composition"]
        if not args.sketch and options.get("sketch") == "on":
            args.sketch = True
        if (
            unset("kotei") and read_and_draw and not getattr(args, "lineage_parent_node_id", None)
            and options.get("kotei") in ("on", "off")
        ):
            args.kotei = options["kotei"]
        if unset("placement") and read_and_draw and options.get("placement") in ("numbers", "words"):
            args.placement = options["placement"]
        if not args.wild and options.get("wild") == "on":
            args.wild = True
    models = options.get("models") if isinstance(options.get("models"), dict) else {}
    if image:
        if unset("vision_model") and models.get("vision"):
            args.vision_model = models["vision"]
    elif unset("stage1_model") and models.get("stage1"):
        args.stage1_model = models["stage1"]
    catalog = options.get("catalog") if isinstance(options.get("catalog"), dict) else {}
    if unset("color_catalog") and unset("catalog_id") and catalog.get("id"):
        args.color_catalog = catalog["id"]
    if unset("catalog_mode") and catalog.get("mode") in ("fixed", "auto", "random"):
        args.catalog_mode = catalog["mode"]
    canvas = options.get("canvas_aspect")
    if unset("canvas_aspect") and isinstance(canvas, str) and canvas and not (image and canvas == "image"):
        args.canvas_aspect = canvas


def _resolve_draw_choices(client: ApiClient, args: argparse.Namespace, *, batch: bool) -> None:
    """Resolve `--parent`, then `--defaults web` or `--like` into the flags they stand for."""
    parent = getattr(args, "parent", None)
    if parent:
        item = _fetch_history_item_by_id(client, parent, include_svg=False)
        node = item.get("lineage_node_id")
        if not node:
            raise CliError(f"work {parent} has no lineage node to draw a child of")
        args.lineage_parent_node_id = node
    tab = _draw_defaults_tab(args, batch=batch)
    if getattr(args, "defaults", "none") == "web":
        _fill_from_draw_options(args, _fetch_draw_defaults(client, tab), tab)
    elif getattr(args, "like", None):
        item = _fetch_history_item_by_id(client, args.like, include_svg=False)
        answer, _ = client.request(
            "POST", "/api/auth/me/draw-options/for-tab",
            data={"options": item.get("draw_options") or {}, "tab": tab},
        )
        options = answer.get("options") if isinstance(answer, dict) else None
        if not isinstance(options, dict):
            raise CliError("the Server returned no drawing choices for --like")
        _fill_from_draw_options(args, options, tab)


def _uses_draw_choices(args: argparse.Namespace) -> bool:
    return bool(
        getattr(args, "defaults", "none") == "web" or getattr(args, "like", None) or getattr(args, "parent", None)
    )


def _set_star_and_note(
    client: ApiClient, work_id: str, *, star: bool | None, note: str | None, current: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Star and note of one work.

    `/star` takes `starred` with a default of false, so a body that carries only
    the note would take the star off. A note alone therefore reads the work's
    present star and sends it back with the note.
    """
    body: dict[str, Any] = {}
    if star is None:
        item = current if current is not None else _fetch_history_item_by_id(client, work_id, include_svg=False)
        body["starred"] = bool(item.get("starred"))
    else:
        body["starred"] = star
    if note is not None:
        body["note"] = note
    data, _ = client.request("PATCH", f"/api/history/{urllib.parse.quote(work_id, safe='')}/star", data=body)
    return data


def _note_saved_work(client: ApiClient, args: argparse.Namespace, result: dict[str, Any]) -> None:
    """Write `--note` on the work a run saved; the work stays saved if this fails."""
    note = getattr(args, "note", None)
    work_id = result.get("history_id")
    if note is None or not work_id:
        return
    try:
        _set_star_and_note(client, str(work_id), star=None, note=note)
    except CliError as exc:
        print(f"warning: the work {work_id} was saved but its --note was not written: {exc}", file=sys.stderr)


def _writes_composition_choice(args: argparse.Namespace) -> bool:
    """Whether the author named a composition form, a main law or a thesis."""
    return bool(
        getattr(args, "composition_form", None) or getattr(args, "main_law", None)
        or getattr(args, "thesis", None) is not None
    )


def _check_composition_route(args: argparse.Namespace) -> None:
    """The composition choices only exist on `read_and_draw` with `composition on`.

    Looked at after `--defaults web` has filled the unwritten flags, so a Web
    setting that has both is enough. The Server refuses the same combination
    with `invalid_authoring_options`.
    """
    if _writes_composition_choice(args) and not (
        getattr(args, "route", None) == "read_and_draw" and getattr(args, "composition", None) == "on"
    ):
        raise CliError(
            "--composition-form, --main-law and --thesis need --route read_and_draw and --composition on "
            "(--defaults web supplies them when your Web settings have both)"
        )


#: How /api/paint's body keys are named among the run options of a pipeline run
#: (the table the Server's own paint uses, pipeline_compat._options).
_PAINT_KEYS_AS_RUN_OPTIONS = (
    "stage1_model", "stage2_model", "instruction_lang", "ui_lang", "catalog_id", "catalog_mode", "canvas_aspect",
    "render_seed", "composition_seed", "wild", "route", "composition", "placement", "kotei", "history_input",
    "history_display_label", "batch_line_number", "batch_run_id", "lineage_parent_node_id", "derivation_kind",
    "save_artifacts", "count_generation", "auto_title", "limits", "sketch_text",
)


def _description_run_options(args: argparse.Namespace, payload: dict[str, Any], headers: dict[str, str] | None) -> dict[str, Any]:
    """The run options that carry the same drawing /api/paint would, plus the composition choices."""
    options = {key: payload[key] for key in _PAINT_KEYS_AS_RUN_OPTIONS if payload.get(key) is not None}
    if payload.get("sketch") is True and "sketch_text" not in options:
        options["sketch"] = "on"
    options["save_history"] = bool(payload.get("save_history"))
    if headers:
        options["request_idempotency_key"] = headers["Idempotency-Key"]
    if getattr(args, "composition_form", None):
        options["composition_form"] = args.composition_form
    if getattr(args, "main_law", None):
        options["composition_main_law"] = args.main_law
    if getattr(args, "thesis", None) is not None:
        options["composition_thesis"] = args.thesis.strip()
        options["composition_thesis_source"] = "author"
    return options


def _settle_pipeline_run(client: ApiClient, view: dict[str, Any]) -> dict[str, Any]:
    """Wait for a started run and draw its saved score, as the web does when nothing stops it."""
    view = _await_pipeline(client, view)
    phase = (view.get("phase") or {}).get("tag")
    if (
        (view.get("delivery") or {}).get("score")
        and not view.get("result")
        and phase != "awaiting_patch_approval"
        and not view.get("image_failure")
    ):
        view = _await_pipeline(client, _pipeline_command(client, view, {"tag": "perform"}))
    return view


def _discard_unsaved_run(client: ApiClient, view: dict[str, Any]) -> None:
    """A run that saves no work is dropped at the Server once its drawing is read."""
    execution = urllib.parse.quote(str(view["execution_id"]), safe="")
    try:
        client.request("POST", f"/api/pipeline/executions/{execution}/discard",
                       data={"revision": view.get("authority", {}).get("revision")})
    except CliError:
        pass


def _paint_through_pipeline(
    client: ApiClient, args: argparse.Namespace, payload: dict[str, Any], headers: dict[str, str] | None,
    started: list[dict[str, Any]],
) -> dict[str, Any]:
    """Draw a description the way the Web does when it names a composition: as a pipeline run.

    /api/paint has no key for the form, the main law or the thesis; they are
    options of `POST /api/pipeline/variations`. The drawing that comes back has
    the shape /api/paint answers with (that route is this run, settled).
    """
    options = _description_run_options(args, payload, headers)
    body: dict[str, Any] = {"kind": "description", "text": payload["description"], "options": options}
    if options.get("canvas_aspect"):
        body["canvas_aspect"] = options["canvas_aspect"]
    view, _ = client.request("POST", "/api/pipeline/variations", data=body)
    started.append(view)
    view = _settle_pipeline_run(client, view)
    result = _image_run_result(view, run_name="paint run")
    if not options["save_history"]:
        _discard_unsaved_run(client, view)
    return result


def _image_pipeline_options(
    args: argparse.Namespace,
    *,
    vision_model: str | None,
    color_catalog: str,
) -> dict[str, Any]:
    # The options the web image tab sends (state.svelte.ts submitImage): the
    # DDL uses --instruction-lang; auto follows --ui-lang or falls back to Japanese.
    # The paper is fitted to the image
    # and there is no sketch or wild performance. The server saves a pipeline
    # work unless told not to, so `save_history` is always named.
    options: dict[str, Any] = {
        "stage1_model": vision_model,
        "stage2_model": vision_model,
        "sketch": "off",
        "wild": False,
        "instruction_lang": args.instruction_lang,
        "ui_lang": args.ui_lang,
        "catalog_id": color_catalog,
        "catalog_mode": args.catalog_mode,
        "canvas_fit": "contain",
        "render_seed": args.render_seed,
        "composition_seed": args.composition_seed,
        "limits": _limits_argument(args.limits),
        "save_history": bool(args.save_history),
        "save_artifacts": args.save_artifacts,
        "history_input": args.history_input,
    }
    return {k: v for k, v in options.items() if v is not None}


def _await_pipeline(client: ApiClient, view: dict[str, Any]) -> dict[str, Any]:
    while view.get("busy"):
        time.sleep(PIPELINE_POLL_SECONDS)
        view, _ = client.request("GET", f"/api/pipeline/variations/{urllib.parse.quote(str(view['variation_id']), safe='')}")
    return view


def _pipeline_command(client: ApiClient, view: dict[str, Any], command: dict[str, Any]) -> dict[str, Any]:
    execution = urllib.parse.quote(str(view["execution_id"]), safe="")
    updated, _ = client.request("POST", f"/api/pipeline/executions/{execution}/commands", data=command)
    return updated


def _run_image_pipeline(
    client: ApiClient,
    image: bytes,
    *,
    provenance: str,
    canvas_format_id: str,
    options: dict[str, Any],
    started: list[dict[str, Any]],
) -> tuple[dict[str, Any], dict[str, Any]]:
    """Draw from an image the way the web image tab does; `started` receives the run.

    The server keeps the image in memory only, until the run takes it.
    """
    prepared, _ = client.request("POST", "/api/pipeline/images", content=image)
    canvas_aspect = prepared["nearest_format_id"] if canvas_format_id == "image" else canvas_format_id
    view, _ = client.request("POST", "/api/pipeline/variations", data={
        "kind": "image",
        "text": provenance,
        "image_id": prepared["image_id"],
        "canvas_format_id": canvas_format_id,
        "options": {**options, "canvas_aspect": canvas_aspect},
    })
    started.append(view)
    return prepared, _settle_pipeline_run(client, view)


def _image_run_result(view: dict[str, Any], *, run_name: str = "image run") -> dict[str, Any]:
    """The drawing of a finished image run, or the reason there is none.

    As in the web image tab, the run failed when it says `image_failure` or its
    phase is `failed`. `provider_failure` alone is not a failure: it stays on a
    run whose request was sent again and then answered, and only says why the
    run stopped when the phase has failed.
    """
    run = f"{run_name} {view.get('variation_id')}"
    # An image run is taken up in the Web; a description run has `execution`.
    take_up = (
        "open it in the web UI" if run_name == "image run"
        else f"continue with `inku-cli execution show {view.get('variation_id')}`"
    )
    for failure in (view.get("image_failure"), view.get("current_render_refusal")):
        if isinstance(failure, dict):
            raise CliError(f"{run} failed: {failure.get('code')}: {failure.get('message') or ''}".rstrip(": "))
    phase = view.get("phase") or {}
    if phase.get("tag") == "failed":
        reason = phase.get("reason") or "failed"
        provider = view.get("provider_failure")
        if isinstance(provider, dict):
            chatgpt = provider.get("chatgpt") if isinstance(provider.get("chatgpt"), dict) else {}
            said = [str(value) for value in (provider.get("failure"), provider.get("detail"), chatgpt.get("code")) if value]
            reason += f" ({provider.get('stage')}: {', '.join(said)})"
        raise CliError(f"{run} failed: {reason}")
    if phase.get("tag") == "awaiting_patch_approval":
        raise CliError(f"{run} waits for a patch approval; {take_up}")
    result = view.get("result")
    if not isinstance(result, dict) or not result.get("svg"):
        raise CliError(f"{run} finished without a drawing ({phase.get('tag') or 'unknown'})"
                       + ("" if run_name == "image run" else f"; {take_up}"))
    return result


def _command_paint_image(args: argparse.Namespace) -> int:
    conflicts = _image_flag_conflicts(args)
    if conflicts:
        raise CliError(f"--image cannot be combined with {', '.join(conflicts)}")
    # The same refusals as a description run for the opt-in flags (--note without --save-history,
    # --defaults with --like, ...).
    _check_new_flags(args)
    if args.provenance is not None and args.provenance_file:
        raise CliError("give the provenance with --provenance or --provenance-file, not both")
    config = load_config()
    client = _configured_client(args, config)
    _resolve_draw_choices(client, args, batch=False)
    # Without a Vision model here the models are left out of the run and the
    # Server takes the Vision model of your Web settings; if it has none either,
    # it refuses with image_model_not_vision, which is shown as it says it.
    vision_model = args.vision_model or config.vision_model
    image_path = Path(args.image)
    try:
        image = image_path.read_bytes()
    except OSError as exc:
        raise CliError(f"failed to read the image: {image_path}") from exc
    if args.provenance_file:
        provenance = _read_text_argument(None, args.provenance_file)
    else:
        provenance = (args.provenance or "").strip()
    timeout_seconds = _resolved_timeout_seconds(args, config)
    started_at = int(time.time() * 1000)
    catalog_data = _fetch_color_catalogs(client)
    color_catalog = _resolved_color_catalog(args, config, catalog_data)
    print(f"Vision model: {_display_model(vision_model)}", file=sys.stderr)
    _print_color_catalog_summary(color_catalog, catalog_data, args)
    started: list[dict[str, Any]] = []
    try:
        prepared, view = _run_with_progress(
            "drawing from the image",
            lambda: _run_image_pipeline(
                client,
                image,
                provenance=provenance,
                canvas_format_id=args.canvas_aspect or "image",
                options=_image_pipeline_options(args, vision_model=vision_model, color_catalog=color_catalog),
                started=started,
            ),
            enabled=not args.no_progress,
        )
    except KeyboardInterrupt:
        # The run goes on at the server after the CLI stops; stop it there too.
        if started:
            try:
                _pipeline_command(client, started[-1], {"tag": "cancel"})
            except CliError:
                pass
        raise
    result = _image_run_result(view)
    _print_drawn_color_catalog(color_catalog, catalog_data, result)
    _report_left_out_sentences(result)
    _note_saved_work(client, args, result)
    if not args.save_history:
        _discard_unsaved_run(client, view)
    prefix = args.prefix or f"inku-{started_at}"
    output_result = _result_with_svg_profile(client, result, svg_profile=args.svg_profile, color_catalog=color_catalog)
    paths = _write_paint_outputs(output_result, out_dir=Path(args.out_dir) if args.out_dir else None, prefix=prefix, png=args.png)
    summary = {
        "input_mode": "image",
        "image": str(image_path),
        "image_size": {
            "original": [prepared.get("original_width"), prepared.get("original_height")],
            "sent": [prepared.get("width"), prepared.get("height")],
        },
        "provenance": result.get("image_provenance", provenance),
        "vision_model": vision_model,
        "vision_model_display": _display_model(vision_model),
        "variation_id": view.get("variation_id"),
        "timeout_seconds": timeout_seconds,
        "svg_profile": args.svg_profile,
        **_color_catalog_summary(color_catalog, catalog_data, result),
        **_render_response_summary(result),
        "history_id": result.get("history_id"),
        "elapsed_total_ms": result.get("elapsed_total_ms"),
        "elapsed_image_ms": result.get("elapsed_image_ms"),
        **_score_metrics(result.get("score")),
        "paths": paths,
    }
    _print_json({**output_result, **summary} if args.full_json else summary)
    return 0


def command_paint(args: argparse.Namespace) -> int:
    if args.image:
        return _command_paint_image(args)
    if args.provenance is not None or args.provenance_file or args.vision_model:
        raise CliError("--provenance, --provenance-file and --vision-model are for --image")
    _check_new_flags(args)
    if not _uses_draw_choices(args):
        _flag_conflicts(args)
    config = load_config()
    timeout_seconds = _resolved_timeout_seconds(args, config)
    client = _configured_client(args, config)
    if _uses_draw_choices(args):
        _resolve_draw_choices(client, args, batch=False)
        _flag_conflicts(args)
    _check_composition_route(args)
    text = _read_text_argument(args.text, args.file)
    started = int(time.time() * 1000)
    stage1_model = _resolved_stage1_model(args, config)
    stage2_model = _resolved_stage2_model(args, config)
    catalog_data = _fetch_color_catalogs(client)
    color_catalog = _resolved_color_catalog(args, config, catalog_data)
    input_mode = getattr(args, "input_mode", "paint")
    # A DDL input names no drawing model: it is not printed, saved or summarized,
    # though compose is still sent the configured one (holes, model check).
    if input_mode != "ddl":
        _print_model_summary(
            stage1_model,
            stage2_model,
        )
    _print_color_catalog_summary(color_catalog, catalog_data, args)
    if input_mode == "ddl":
        # An exported DDL file carries the plugin definitions its DDL names.
        text, args.imported_plugins = _read_ddl_export(text)
        input_text = text
        raw_result, _ = _run_with_progress(
            "drawing from DDL",
            lambda: client.request("POST", "/api/compose", data=_compose_payload(
                args,
                text,
                stage2_model=stage2_model,
                color_catalog=color_catalog,
            )),
            enabled=not args.no_progress,
        )
        result = _compose_response_as_paint_result(
            raw_result,
            ddl=text,
            input_text=input_text,
        )
        if args.save_history:
            result = _save_history_for_result(
                client,
                args,
                result,
                input_text=input_text,
                ddl=str(result.get("ddl") or text),
                stage1_model=None,
                stage2_model=None,
                color_catalog=color_catalog,
            )
    else:
        paint_headers = _paint_idempotency_headers(args, batch=False)
        paint_body = _paint_payload(
            args,
            text,
            stage1_model=stage1_model,
            stage2_model=stage2_model,
            color_catalog=color_catalog,
        )
        if _writes_composition_choice(args):
            # Only a pipeline run takes these; the drawing comes back as /api/paint's does.
            started_runs: list[dict[str, Any]] = []
            try:
                result = _run_with_progress(
                    "drawing",
                    lambda: _paint_through_pipeline(client, args, paint_body, paint_headers, started_runs),
                    enabled=not args.no_progress,
                )
            except KeyboardInterrupt:
                # The run goes on at the Server after the CLI stops; stop it there too.
                if started_runs:
                    try:
                        _pipeline_command(client, started_runs[-1], {"tag": "cancel"})
                    except CliError:
                        pass
                raise
        else:
            result, _ = _run_with_progress(
                "drawing",
                lambda: client.request("POST", "/api/paint", data=paint_body, headers=paint_headers),
                enabled=not args.no_progress,
            )
    _print_drawn_color_catalog(color_catalog, catalog_data, result)
    _report_left_out_sentences(result)
    _note_saved_work(client, args, result)
    prefix = args.prefix or f"inku-{started}"
    output_result = _result_with_svg_profile(client, result, svg_profile=args.svg_profile, color_catalog=color_catalog)
    paths = _write_paint_outputs(output_result, out_dir=Path(args.out_dir) if args.out_dir else None, prefix=prefix, png=args.png)
    summary = {
        "text": result.get("description"),
        "input_mode": input_mode,
        **_model_summary(
            None if input_mode == "ddl" else stage1_model,
            None if input_mode == "ddl" else stage2_model,
        ),
        "timeout_seconds": timeout_seconds,
        "svg_profile": args.svg_profile,
        **_color_catalog_summary(color_catalog, catalog_data, result),
        **_render_response_summary(result),
        "color_trace": _color_trace(result, catalog_id=color_catalog, catalog_data=catalog_data, requested_text=text),
        "history_id": result.get("history_id"),
        "elapsed_total_ms": result.get("elapsed_total_ms"),
        "tokens_in": (result.get("tokens_in_stage1") or 0) + (result.get("tokens_in_stage2") or 0) or None,
        "tokens_out": (result.get("tokens_out_stage1") or 0) + (result.get("tokens_out_stage2") or 0) or None,
        "interpret_fallback_used": result.get("interpret_fallback_used", False),
        "interpret_fallback_reasons": result.get("interpret_fallback_reasons", []),
        "compose_retry_count": result.get("compose_retry_count", 0),
        "compose_retry_reasons": result.get("compose_retry_reasons", []),
        "compose_fallback_used": result.get("compose_fallback_used", False),
        **_sketch_response_summary(result),
        **_score_metrics(result.get("score")),
        "paths": paths,
    }
    if args.full_json:
        _print_json({
            **output_result,
            "input_mode": input_mode,
            **_model_summary(
                None if input_mode == "ddl" else stage1_model,
                None if input_mode == "ddl" else stage2_model,
            ),
            "timeout_seconds": timeout_seconds,
            **_color_catalog_summary(color_catalog, catalog_data, result),
            **_render_response_summary(result),
            "color_trace": _color_trace(result, catalog_id=color_catalog, catalog_data=catalog_data, requested_text=text),
            "paths": paths,
        })
    else:
        _print_json(summary)
    return 0

def _http_502_count(failures: list[dict[str, Any]]) -> int:
    return sum(str(item.get("message") or "").count("HTTP 502") for item in failures)

class _BatchLease:
    def __init__(self, client: ApiClient, run_id: str, total: int):
        self.client, self.run_id, self.total = client, run_id, total
        self.completed = 0
        self.done = threading.Event()
        self.lost = threading.Event()
        try:
            data, _ = client.request("POST", "/api/pipeline/batches", data={
                "run_id": run_id, "kind": "cli", "total": total, "prompt": "", "conditions": {},
            })
        except CliError as error:
            if str(error).startswith("HTTP 404:"):
                self.lease = None
                return
            raise
        self.lease = data.get("lease")
        if not isinstance(self.lease, str):
            raise CliError("server returned an invalid batch lease")
        self.thread = threading.Thread(target=self._heartbeat, daemon=True)
        self.thread.start()

    def _send(self, state: str) -> None:
        if self.lease:
            self.client.request("POST", f"/api/pipeline/batches/{self.run_id}/heartbeat",
                                data={"lease": self.lease, "completed": self.completed, "state": state})

    def _heartbeat(self) -> None:
        while not self.done.wait(15):
            try:
                self._send("running")
            except CliError as error:
                if str(error).startswith("HTTP 409:"):
                    self.lost.set()
                    return

    def refresh(self) -> None:
        if self.lost.is_set():
            raise CliError("batch lease was taken over")
        self._send("running")

    def finish(self, state: str) -> None:
        self.done.set()
        if self.lease:
            self.thread.join(timeout=2)
            try:
                self._send(state)
            except CliError as error:
                print(f"batch status could not be closed: {error}", file=sys.stderr)


def command_batch(args: argparse.Namespace) -> int:
    args._batch_tracker = None
    state = "interrupted"
    try:
        result = _command_batch(args)
        state = "completed" if result == 0 else "interrupted"
        return result
    except KeyboardInterrupt:
        state = "stopped"
        raise
    finally:
        if args._batch_tracker is not None:
            args._batch_tracker.finish(state)


def _command_batch(args: argparse.Namespace) -> int:
    _check_new_flags(args)
    if not _uses_draw_choices(args):
        _flag_conflicts(args)
    config = load_config()
    timeout_seconds = _resolved_timeout_seconds(args, config)
    client = _configured_client(args, config)
    if _uses_draw_choices(args):
        _resolve_draw_choices(client, args, batch=True)
        _flag_conflicts(args)
    raw = _read_text_argument(None, args.file)
    lines = [line.strip() for line in raw.splitlines() if line.strip()]
    if getattr(args, "input_mode", "paint") == "ddl":
        # Each line is one DDL; a title line names no sentence of its own (DDL 27).
        lines = [line for line in lines if _ddl_title_name(line) is None]
    if not lines:
        raise CliError("batch input contains no non-empty lines")
    args.batch_run_id = uuid.uuid4().hex
    out_dir = Path(args.out_dir) if args.out_dir else None
    results: list[dict[str, Any]] = []
    failures: list[dict[str, Any]] = []
    total_in = 0
    total_out = 0
    total_elapsed = 0
    stage1_model = _resolved_stage1_model(args, config)
    stage2_model = _resolved_stage2_model(args, config)
    catalog_data = _fetch_color_catalogs(client)
    color_catalog = _resolved_color_catalog(args, config, catalog_data)
    input_mode = getattr(args, "input_mode", "paint")
    # A DDL input names no drawing model: it is not printed, saved or summarized,
    # though compose is still sent the configured one (holes, model check).
    if input_mode != "ddl":
        _print_model_summary(
            stage1_model,
            stage2_model,
        )
    _print_color_catalog_summary(color_catalog, catalog_data, args)
    composition_count = max(1, int(getattr(args, "composition_count", 1) or 1))
    tracker = _BatchLease(client, args.batch_run_id, len(lines) * composition_count)
    args._batch_tracker = tracker
    args.batch_lease = tracker.lease
    completed_items: set[tuple[int, int | None]] = set()
    pending_timeout_retries: list[tuple[int, str, int | None]] = []
    result_index_by_line: dict[tuple[int, int | None], int] = {}

    def process_line(index: int, line: str, *, retry_timeout: bool = False) -> dict[str, Any]:
        args.batch_line_number = index
        tracker.refresh()
        progress_label = (
            f"retrying timeout {index}/{len(lines)}"
            if retry_timeout
            else f"drawing {index}/{len(lines)}"
        )
        if input_mode == "ddl":
            input_text = line
            raw_result, _ = _run_with_progress(
                f"{progress_label} from DDL",
                lambda line=line: client.request("POST", "/api/compose", data=_compose_payload(
                    args,
                    line,
                    stage2_model=stage2_model,
                    color_catalog=color_catalog,
                )),
                enabled=not args.no_progress,
            )
            result = _compose_response_as_paint_result(
                raw_result,
                ddl=line,
                input_text=input_text,
            )
            if args.save_history:
                result = _save_history_for_result(
                    client,
                    args,
                    result,
                    input_text=input_text,
                    ddl=str(result.get("ddl") or line),
                    stage1_model=None,
                    stage2_model=None,
                    color_catalog=color_catalog,
                )
        else:
            # Fixed before the send, so the final retry of this line and
            # composition seed carries the same key as its first send.
            paint_headers = _paint_idempotency_headers(args, batch=True)
            result, _ = _run_with_progress(
                progress_label,
                lambda line=line: client.request("POST", "/api/paint", data=_paint_payload(
                    args,
                    line,
                    stage1_model=stage1_model,
                    stage2_model=stage2_model,
                    color_catalog=color_catalog,
                ), headers=paint_headers),
                enabled=not args.no_progress,
            )
        _report_left_out_sentences(result)
        _note_saved_work(client, args, result)
        current_composition_seed = getattr(args, "composition_seed", None)
        if composition_count > 1:
            prefix = f"{args.prefix}-{index:03d}-v{current_composition_seed}" if args.prefix else f"inku-batch-{index:03d}-v{current_composition_seed}"
        else:
            prefix = f"{args.prefix}-{index:03d}" if args.prefix else f"inku-batch-{index:03d}"
        output_result = _result_with_svg_profile(client, result, svg_profile=args.svg_profile, color_catalog=color_catalog)
        paths = _write_paint_outputs(output_result, out_dir=out_dir, prefix=prefix, png=args.png)
        tokens_in = (result.get("tokens_in_stage1") or 0) + (result.get("tokens_in_stage2") or 0)
        tokens_out = (result.get("tokens_out_stage1") or 0) + (result.get("tokens_out_stage2") or 0)
        elapsed = int(result.get("elapsed_total_ms") or 0)
        entry = {
            "line": index,
            "text": result.get("description"),
            "input_mode": input_mode,
            **_model_summary(
                None if input_mode == "ddl" else stage1_model,
                None if input_mode == "ddl" else stage2_model,
            ),
            "timeout_seconds": timeout_seconds,
            **_color_catalog_summary(color_catalog, catalog_data, result),
            **_render_response_summary(result),
            "color_trace": _color_trace(result, catalog_id=color_catalog, catalog_data=catalog_data, requested_text=line),
            "history_id": result.get("history_id"),
            "svg_profile": args.svg_profile,
            "composition_seed": result.get("composition_seed"),
            "elapsed_total_ms": elapsed,
            "tokens_in": tokens_in or None,
            "tokens_out": tokens_out or None,
            "interpret_fallback_used": result.get("interpret_fallback_used", False),
            "interpret_fallback_reasons": result.get("interpret_fallback_reasons", []),
            "compose_retry_count": result.get("compose_retry_count", 0),
            "compose_retry_reasons": result.get("compose_retry_reasons", []),
            "compose_fallback_used": result.get("compose_fallback_used", False),
            **_sketch_response_summary(result),
            **_score_metrics(result.get("score")),
            "paths": paths,
        }
        timeout_reasons = _server_timeout_reasons(entry)
        if timeout_reasons:
            entry["server_timeout_reasons"] = timeout_reasons
            entry["server_timeout_retry_attempted"] = retry_timeout
        completed_items.add((index, current_composition_seed))
        tracker.completed = len(completed_items)
        return entry

    work_items = [(index, line, composition_index if composition_count > 1 else getattr(args, "composition_seed", None)) for index, line in enumerate(lines, start=1) for composition_index in range(composition_count)]
    for ordinal, (index, line, composition_seed) in enumerate(work_items, start=1):
        previous_composition_seed = getattr(args, "composition_seed", None)
        args.composition_seed = composition_seed
        try:
            entry = process_line(index, line)
            key = (index, composition_seed)
            result_index_by_line[key] = len(results)
            results.append(entry)
            timeout_reasons = entry.get("server_timeout_reasons") or []
            if timeout_reasons:
                pending_timeout_retries.append((index, line, composition_seed))
                print(
                    f"{ordinal}/{len(work_items)} server timeout ({', '.join(timeout_reasons)}); queued final retry",
                    file=sys.stderr,
                )
            print(f"{ordinal}/{len(work_items)} ok line {index} {entry['elapsed_total_ms']}ms", file=sys.stderr)
        except CliError as exc:
            failures.append({"line": index, "text": line, "composition_seed": composition_seed, "message": str(exc)})
            print(f"{ordinal}/{len(work_items)} failed line {index}: {exc}", file=sys.stderr)
            if not args.continue_on_error:
                args.composition_seed = previous_composition_seed
                break
        finally:
            args.composition_seed = previous_composition_seed
    if pending_timeout_retries:
        print(f"server timeout final retry: {len(pending_timeout_retries)} item(s)", file=sys.stderr)
    for index, line, composition_seed in pending_timeout_retries:
        previous_composition_seed = getattr(args, "composition_seed", None)
        args.composition_seed = composition_seed
        try:
            retry_entry = process_line(index, line, retry_timeout=True)
            original_result_index = result_index_by_line.get((index, composition_seed))
            if original_result_index is not None:
                results[original_result_index] = retry_entry
            else:
                results.append(retry_entry)
            timeout_reasons = retry_entry.get("server_timeout_reasons") or []
            if timeout_reasons:
                print(
                    f"{index}/{len(lines)} final retry still server timeout ({', '.join(timeout_reasons)}); using fallback result",
                    file=sys.stderr,
                )
            else:
                print(f"{index}/{len(lines)} final retry ok {retry_entry['elapsed_total_ms']}ms", file=sys.stderr)
        except CliError as exc:
            failures.append({"line": index, "text": line, "composition_seed": composition_seed, "message": f"final retry failed: {exc}"})
            print(f"{index}/{len(lines)} final retry failed: {exc}", file=sys.stderr)
        finally:
            args.composition_seed = previous_composition_seed

    total_in = sum(int(result.get("tokens_in") or 0) for result in results)
    total_out = sum(int(result.get("tokens_out") or 0) for result in results)
    total_elapsed = sum(int(result.get("elapsed_total_ms") or 0) for result in results)
    aggregate_density: Counter[str] = Counter()
    aggregate_fade: Counter[str] = Counter()
    aggregate_primitive: Counter[str] = Counter()
    aggregate_color: Counter[str] = Counter()
    aggregate_motif_hints: Counter[str] = Counter()
    aggregate_presence: Counter[str] = Counter()
    aggregate_presence_gaze: Counter[str] = Counter()
    aggregate_relation: Counter[str] = Counter()
    aggregate_relation_samples = 0
    aggregate_relation_instructions = 0
    aggregate_cloudform_samples = 0
    aggregate_cloudform_instructions = 0
    aggregate_cloudform_expanded = 0
    aggregate_cloudform_contexts: Counter[str] = Counter()
    aggregate_coerce_relation_input = 0
    aggregate_coerce_relation_output = 0
    aggregate_coerce_relation_dropped = 0
    aggregate_coerce_branches: Counter[str] = Counter()
    aggregate_coerce_branch_samples: Counter[str] = Counter()
    aggregate_clustered = 0
    aggregate_preserve_space = 0
    aggregate_color_cycle = 0
    aggregate_expanded = 0
    aggregate_math_balance: Counter[str] = Counter()
    color_traces: list[dict[str, Any]] = []
    for result in results:
        aggregate_density.update(result.get("score_density_counts") or {})
        aggregate_fade.update(result.get("score_fade_counts") or {})
        aggregate_primitive.update(result.get("score_primitive_counts") or {})
        aggregate_color.update(result.get("score_color_counts") or {})
        aggregate_motif_hints.update(result.get("score_motif_hint_counts") or {})
        aggregate_presence.update(result.get("score_presence_counts") or {})
        aggregate_presence_gaze.update(result.get("score_presence_gaze_counts") or {})
        aggregate_relation.update(result.get("score_relation_counts") or {})
        aggregate_relation_instructions += int(result.get("score_relation_instruction_count") or 0)
        if result.get("score_has_relation"):
            aggregate_relation_samples += 1
        aggregate_cloudform_instructions += int(result.get("score_cloudform_count") or 0)
        aggregate_cloudform_expanded += int(result.get("score_cloudform_expanded_count") or 0)
        aggregate_cloudform_contexts.update(result.get("score_cloudform_context_counts") or {})
        if result.get("score_has_cloudform"):
            aggregate_cloudform_samples += 1
        aggregate_coerce_relation_input += int(result.get("coerce_relation_input_count") or 0)
        aggregate_coerce_relation_output += int(result.get("coerce_relation_output_count") or 0)
        aggregate_coerce_relation_dropped += int(result.get("coerce_relation_dropped_count") or 0)
        branch_counts = result.get("coerce_branch_counts") or {}
        aggregate_coerce_branches.update(branch_counts)
        for branch_name, branch_count in branch_counts.items():
            aggregate_coerce_branch_samples.setdefault(branch_name, 0)
            if int(branch_count or 0) > 0:
                aggregate_coerce_branch_samples[branch_name] += 1
        aggregate_math_balance.update(result.get("math_balance_markers") or {})
        aggregate_clustered += int(result.get("score_clustered_arrangements") or 0)
        aggregate_preserve_space += int(result.get("score_preserve_space_count") or 0)
        aggregate_color_cycle += int(result.get("score_color_cycle_count") or 0)
        aggregate_expanded += int(result.get("score_expanded_count") or 0)
        trace = result.get("color_trace")
        if isinstance(trace, dict):
            color_traces.append(trace)

    summary = {
        "success": len(results),
        "failed": len(failures),
        "total": len(work_items),
        "prompt_total": len(lines),
        "composition_count": composition_count,
        "input_mode": input_mode,
        **_model_summary(
            None if input_mode == "ddl" else stage1_model,
            None if input_mode == "ddl" else stage2_model,
        ),
        "timeout_seconds": timeout_seconds,
        "svg_profile": args.svg_profile,
        **_color_catalog_summary(color_catalog, catalog_data),
        "render_build_numbers": sorted({
            str(result["render_build_number"])
            for result in results
            if result.get("render_build_number") is not None
        }),
        "render_builds": _render_builds(results),
        "render_color_catalog_id": results[0].get("render_color_catalog_id") if results else None,
        "render_color_catalog_name": results[0].get("render_color_catalog_name") if results else None,
        "render_color_catalog_sub": results[0].get("render_color_catalog_sub") if results else None,
        "render_color_map": results[0].get("render_color_map") if results else None,
        "color_trace": _aggregate_color_traces(color_traces),
        "elapsed_total_ms": total_elapsed,
        "tokens_in": total_in or None,
        "tokens_out": total_out or None,
        "http_502_count": _http_502_count(failures),
        "score_expanded_count": aggregate_expanded or None,
        "score_clustered_arrangements": aggregate_clustered,
        "score_preserve_space_count": aggregate_preserve_space,
        "score_color_cycle_count": aggregate_color_cycle,
        "score_density_counts": dict(sorted(aggregate_density.items())),
        "score_fade_counts": dict(sorted(aggregate_fade.items())),
        "score_primitive_counts": dict(sorted(aggregate_primitive.items())),
        "score_color_counts": dict(sorted(aggregate_color.items())),
        "score_motif_hint_counts": dict(sorted(aggregate_motif_hints.items())),
        "score_motif_hint_lines": _aggregate_marker_lines(results, "score_motif_hint_counts"),
        "score_presence_counts": dict(sorted(aggregate_presence.items())),
        "score_presence_gaze_counts": dict(sorted(aggregate_presence_gaze.items())),
        "score_presence_lines": _aggregate_marker_lines(results, "score_presence_counts"),
        "score_relation_counts": dict(sorted(aggregate_relation.items())),
        "score_cloudform_instruction_count": aggregate_cloudform_instructions,
        "score_cloudform_expanded_count": aggregate_cloudform_expanded,
        "score_cloudform_sample_count": aggregate_cloudform_samples,
        "score_cloudform_sample_rate": round(aggregate_cloudform_samples / len(results), 6) if results else 0.0,
        "score_cloudform_context_counts": dict(sorted(aggregate_cloudform_contexts.items())),
        "score_relation_instruction_count": aggregate_relation_instructions,
        "score_relation_sample_count": aggregate_relation_samples,
        "score_relation_sample_rate": round(aggregate_relation_samples / len(results), 6) if results else None,
        "score_relation_lines": _aggregate_marker_lines(results, "score_relation_counts"),
        "coerce_relation_input_count": aggregate_coerce_relation_input,
        "coerce_relation_output_count": aggregate_coerce_relation_output,
        "coerce_relation_dropped_count": aggregate_coerce_relation_dropped,
        "coerce_relation_drop_rate": (
            round(aggregate_coerce_relation_dropped / aggregate_coerce_relation_input, 6)
            if aggregate_coerce_relation_input
            else None
        ),
"coerce_branch_counts": dict(sorted(aggregate_coerce_branches.items())),
"coerce_branch_sample_counts": dict(sorted(aggregate_coerce_branch_samples.items())),
"coerce_branch_sample_rates": {
    key: round(value / len(results), 6)
    for key, value in sorted(aggregate_coerce_branch_samples.items())
} if results else {},
"coerce_removal_candidates": [
    key for key in sorted(aggregate_coerce_branches)
    if aggregate_coerce_branch_samples.get(key, 0) <= 1
],
        "coerce_warning_lines": [
            int(result["line"])
            for result in results
            if result.get("coerce_warnings") and result.get("line")
        ],
        "math_balance_markers": dict(sorted(aggregate_math_balance.items())),
        "math_balance_marker_lines": _aggregate_marker_lines(results, "math_balance_markers"),
        "score_quality_metrics": _aggregate_quality_metrics(results),
        "server_timeout_samples": [
            int(result["line"])
            for result in results
            if result.get("server_timeout_reasons") and result.get("line")
        ],
        "server_timeout_retry_attempted_samples": [
            int(result["line"])
            for result in results
            if result.get("server_timeout_retry_attempted") and result.get("line")
        ],
        "review_sets": _review_sets(results),
        "batch_run_id": args.batch_run_id,
        "results": results,
        "failures": failures,
    }
    summary_path = Path(args.summary_json) if args.summary_json else (out_dir / "analysis-summary.json" if out_dir else None)
    if summary_path is not None:
        _write_json_file(summary_path, summary)
        print(f"summary: {summary_path}", file=sys.stderr)
    _print_json(summary)
    return 1 if failures else 0

def command_contact_sheet(args: argparse.Namespace) -> int:
    input_dir = Path(args.input_dir)
    output_path = Path(args.output) if args.output else input_dir / "contact-sheet.png"
    _make_contact_sheet(input_dir, output_path, columns=args.columns, thumb_size=args.thumb_size, order=args.order)
    print(str(output_path))
    return 0

def command_rasterize(args: argparse.Namespace) -> int:
    """Burn a directory of SVGs. The rule for how one is burned is not here.

    It is `inku_analysis.rasterize_batch`, because the development server -- eight
    times faster at this than the Mac -- carries only what its two services need
    and `cli/` is not there. A second copy of the rule written here would be the
    fifth one, after the four that grew in `cli/out2/`.
    """
    try:
        report = rasterize_dir(
            Path(args.input_dir),
            Path(args.output_dir),
            width=args.width,
            workers=args.workers,
        )
    except NotADirectoryError as exc:
        raise CliError(str(exc)) from exc
    for failure in report.failed:
        print(f"UNRESOLVED {failure.source}: {failure.reason}", file=sys.stderr)
    _print_json(
        {
            "output_dir": str(args.output_dir),
            "attempted": report.attempted,
            "written": report.succeeded,
            "failed": report.failures,
            # Absent measurements, not zeros: named so a dropped population is
            # readable from the artifact and not only from the terminal.
            "unresolved": [
                {"source": str(failure.source), "reason": failure.reason}
                for failure in report.failed
            ],
            "rasterizer": rasterizer_info(),
        }
    )
    return 1 if report.failed else 0

def command_measure_raster(args: argparse.Namespace) -> int:
    """Count a directory of PNGs. The rule for how one is counted is not here.

    It is `inku_analysis.raster_metrics`, for the same reason `rasterize` keeps
    its rule out of this file: the counting rule already had eight copies under
    `cli/out2/`, four of them halving the image before counting. A ninth written
    here would be one more place for the ruler to drift.
    """
    try:
        report = measure_dir(Path(args.input_dir))
    except NotADirectoryError as exc:
        raise CliError(str(exc)) from exc
    out_path = Path(args.output) if args.output else Path(args.input_dir) / "raster-metrics.json"
    _write_json_file(out_path, report)
    for failure in report["unresolved"]:
        print(f"UNRESOLVED {failure['source']}: {failure['reason']}", file=sys.stderr)
    print(f"metrics: {out_path}", file=sys.stderr)
    _print_json(report)
    return 1 if report["unresolved"] else 0

def command_analyze(args: argparse.Namespace) -> int:
    if args.census and args.history:
        if args.input_dir:
            raise CliError("INPUT_DIR cannot be combined with --history")
        config = load_config()
        client = _configured_client(args, config)
        summary = _motif_census_from_history(
            # The census reads Scores, which the listing keeps without the pictures.
            _fetch_all_history(client, include_svg=False),
            base_url=client.base_url,
        )
        if args.output:
            _write_json_file(Path(args.output), summary)
        _print_json(summary)
        return 0
    if not args.input_dir:
        raise CliError("INPUT_DIR is required unless --census --history is used")
    input_dir = Path(args.input_dir)
    if not input_dir.exists() or not input_dir.is_dir():
        raise CliError(f"input directory not found: {input_dir}")
    if args.census:
        summary = _motif_census(input_dir)
        output_path = Path(args.output) if args.output else input_dir / "motif-census.json"
        _write_json_file(output_path, summary)
        _print_json(summary)
        return 0
    if args.history:
        raise CliError("--history requires --census")
    if not args.diversity:
        raise CliError("choose --diversity or --census")
    config = load_config()
    client = None
    catalog_data = None
    color_catalog = getattr(args, "color_catalog", None) or DEFAULT_COLOR_CATALOG_ID
    if args.replay and args.replay > 1:
        client = _configured_client(args, config)
        catalog_data = _fetch_color_catalogs(client)
        color_catalog = _resolved_color_catalog(args, config, catalog_data)
    summary = _diversity_summary(
        input_dir,
        replay=max(0, int(args.replay or 0)),
        replay_limit=max(1, int(args.replay_limit or 5)),
        client=client,
        color_catalog=color_catalog,
        canvas_aspect=args.canvas_aspect,
    )
    output_path = Path(args.output) if args.output else input_dir / "diversity-summary.json"
    _write_json_file(output_path, summary)
    print(f"summary: {output_path}", file=sys.stderr)
    _print_json(summary)
    return 0

def _limits_argument(pairs: list[str] | None) -> dict[str, int] | None:
    """Read `key=value` limit overrides into the shape the API takes.

    None and an empty list are the same answer -- no override -- because the
    request must carry no `limits` key at all for the work's own recorded limits
    to decide. An empty dict would read as "override with nothing", and the
    server would then bound it against today's settings.
    """
    if not pairs:
        return None
    limits: dict[str, int] = {}
    for pair in pairs:
        name, separator, raw = pair.partition("=")
        if not separator:
            raise CliError(f"--limits takes key=value pairs, not {pair!r}")
        try:
            limits[name.strip()] = int(raw)
        except ValueError as exc:
            raise CliError(f"--limits value for {name.strip()} must be a whole number") from exc
    return limits


def command_render_local(args: argparse.Namespace) -> int:
    from .local_render import LocalRenderError, render_local

    try:
        result = render_local(args)
    except LocalRenderError as exc:
        raise CliError(str(exc)) from exc
    _print_json(result)
    return 0


def command_render_score(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    raw = _read_text_argument(args.score, args.file)
    try:
        score = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise CliError("score must be valid JSON") from exc
    if not isinstance(score, dict):
        raise CliError("score JSON must be an object")
    ddl_text = getattr(args, "ddl_text", None)
    ddl_file = getattr(args, "ddl_file", None)
    if ddl_text is not None and ddl_file is not None:
        raise CliError("--ddl-text and --ddl-file cannot be used together")
    ddl = (
        _read_text_argument(ddl_text, ddl_file)
        if ddl_text is not None or ddl_file is not None
        else None
    )
    from_work = getattr(args, "from_work", None)
    # Without --from-work the CLI names the catalog, as it always has. With it
    # the work names it, and asking for one here would only be able to fail:
    # the id a work carries may have been renamed or retired since, and
    # _resolved_color_catalog refuses anything not in today's list.
    color_catalog = None if from_work else _resolved_color_catalog(args, config, _fetch_color_catalogs(client))
    if from_work and (args.color_catalog or args.catalog_id):
        raise CliError("--from-work draws in the work's own colors; do not also name a catalog")
    request_data = {
        "score": score,
        "work_id": from_work,
        "limits": _limits_argument(getattr(args, "limits", None)),
        "catalog_id": color_catalog,
        "svg_profile": args.svg_profile,
        "render_seed": args.render_seed,
        # Since render engine 23 this seed decides placement, so the request and
        # the metadata returned by the server must name the same value.
        "composition_seed": args.composition_seed,
    }
    if args.canvas_aspect:
        request_data["canvas_aspect"] = args.canvas_aspect
    # Left out, the Server keeps the Score's own paper (the CLI used to send `square`).
    if getattr(args, "wild", False):
        # Written only when asked: the Server's default is off, and with
        # --from-work this run's choice wins over the work's own render_wild.
        request_data["wild"] = True
    if ddl is not None:
        request_data["ddl"] = ddl
    try:
        rendered, _ = client.request("POST", "/api/render-score", data=request_data)
    except CliError as exc:
        raise CliError(f"the server must answer POST /api/render-score: {exc}") from exc
    if not isinstance(rendered, dict):
        raise CliError("/api/render-score did not return an object")
    required = (
        "score",
        "svg",
        "render_hash",
        "render_hash_short",
        "render_build_number",
        "render_engine_id",
        "render_engine_version",
        "ddl_version",
        "ddl_engine_version",
        "render_color_catalog_id",
        "render_color_source",
        "render_canvas_aspect",
        "render_canvas_aspect_id",
        "render_canvas_aspect_ratio",
        "render_seed",
    )
    missing = [key for key in required if rendered.get(key) is None]
    if missing:
        raise CliError(f"/api/render-score did not report {', '.join(missing)}")
    result = {
        "status": "ok",
        "score": rendered["score"],
        "svg": rendered["svg"],
        "render_hash": rendered["render_hash"],
        "render_hash_short": rendered["render_hash_short"],
        "render_platform": rendered.get("render_platform"),
        "render_build_number": rendered["render_build_number"],
        "render_engine_id": rendered["render_engine_id"],
        "render_engine_version": rendered["render_engine_version"],
        "ddl_version": rendered["ddl_version"],
        "ddl_engine_version": rendered["ddl_engine_version"],
        "render_color_catalog_id": rendered["render_color_catalog_id"],
        "render_color_source": rendered["render_color_source"],
        # Which limits drew this, where they came from, and which of them took
        # effect. Without the middle key `render_limits` cannot say whether a
        # --from-work redraw replayed the work's own ceiling or ran at today's.
        "render_limits": rendered.get("render_limits"),
        "render_limits_source": rendered.get("render_limits_source"),
        "render_limit_notes": rendered.get("render_limit_notes"),
        "work_id": from_work,
        "render_canvas_aspect": rendered["render_canvas_aspect"],
        "render_canvas_aspect_id": rendered["render_canvas_aspect_id"],
        "render_canvas_aspect_ratio": rendered["render_canvas_aspect_ratio"],
        "render_seed": rendered["render_seed"],
        "composition_seed": rendered.get("composition_seed"),
        "svg_profile": args.svg_profile,
    }
    paths = _write_paint_outputs(result, out_dir=Path(args.out_dir) if args.out_dir else None, prefix=args.prefix or "score", png=args.png)
    result["paths"] = paths
    _print_json(result if args.full_json else {key: value for key, value in result.items() if key not in {"svg", "score"}})
    return 0


def _saved_work(client: ApiClient, work_id: str) -> dict[str, Any]:
    """The saved work's own row, read through its lineage.

    There is no route that returns one work by id; the lineage route answers
    with the work's node, whose history carries its Score, lineage node and the
    engine version it was drawn with.
    """
    lineage, _ = client.request(
        "GET",
        f"/api/history/{urllib.parse.quote(work_id, safe='')}/lineage",
        query={"descendant_depth": 0, "node_limit": 1},
    )
    nodes = lineage.get("nodes") if isinstance(lineage, dict) else None
    for node in nodes or []:
        history = node.get("history") if isinstance(node, dict) else None
        if isinstance(history, dict) and history.get("id") == work_id:
            return history
    raise CliError(f"the server did not return the saved work {work_id}")


def command_replay(args: argparse.Namespace) -> int:
    """Draw a saved work again with today's engine, as the web's Replay does.

    The server draws from the work's own saved Score and recorded conditions
    (`replay_saved_work`), so nothing the CLI holds decides the picture. With
    --save-child the drawing is saved as the work's child the way the web's
    "save the redraw as a child" does; the server draws it once more and
    refuses if it no longer matches the hashes reported here.
    """
    config = load_config()
    client = _configured_client(args, config)
    work = _saved_work(client, args.work_id)
    if not isinstance(work.get("score"), dict):
        raise CliError("the saved work has no Score to replay")
    try:
        rendered, _ = _send_when_render_free(lambda: client.request(
            "POST",
            "/api/render-score",
            data={
                # The server replaces this with the work's own Score; the
                # request model still requires one.
                "score": work["score"],
                "work_id": work["id"],
                "replay_saved_work": True,
            },
        ))
    except CliError as exc:
        raise CliError(f"the server must answer POST /api/render-score: {exc}") from exc
    if not isinstance(rendered, dict):
        raise CliError("/api/render-score did not return an object")
    required = ("score", "svg", "render_hash", "svg_sha256", "render_engine_version")
    missing = [key for key in required if rendered.get(key) is None]
    if missing:
        raise CliError(f"/api/render-score did not report {', '.join(missing)}")
    saved_svg = work.get("svg")
    if not saved_svg:
        raw, _ = client.request_raw("GET", f"/api/history/{urllib.parse.quote(work['id'], safe='')}/svg")
        saved_svg = raw.decode("utf-8")
    saved_svg_sha256 = hashlib.sha256(saved_svg.encode("utf-8")).hexdigest()
    recorded_version = work.get("render_engine_version")
    result: dict[str, Any] = {
        "status": "ok",
        "work_id": work["id"],
        "recorded_render_engine_version": recorded_version,
        "render_engine_version": rendered["render_engine_version"],
        "version_changed": recorded_version != rendered["render_engine_version"],
        # A work that recorded no seed is drawn with the provisional zero; it
        # does not reproduce the performance it was saved with.
        "provisional_render_seed": work.get("render_seed") is None,
        "render_hash": rendered["render_hash"],
        "svg_sha256": rendered["svg_sha256"],
        "saved_svg_sha256": saved_svg_sha256,
        "svg_equal": rendered["svg_sha256"] == saved_svg_sha256,
        "score": rendered["score"],
        "svg": rendered["svg"],
    }
    paths: dict[str, Any] = {}
    if args.out_dir:
        out_dir = Path(args.out_dir)
        out_dir.mkdir(parents=True, exist_ok=True)
        prefix = args.prefix or "replay"
        saved_path = out_dir / f"{prefix}-saved.svg"
        saved_path.write_text(saved_svg, encoding="utf-8")
        paths["saved_svg"] = str(saved_path)
        replay_paths = _write_paint_outputs(
            {key: value for key, value in result.items() if key != "paths"},
            out_dir=out_dir,
            prefix=f"{prefix}-replay",
            png=args.png,
        )
        paths.update({f"replay_{key}": value for key, value in replay_paths.items()})
    result["paths"] = paths
    if args.save_child:
        if not work.get("lineage_node_id"):
            raise CliError("the saved work has no lineage node to hang a child on")
        saved, _ = client.request(
            "POST",
            "/api/history",
            data={
                # The server draws the child again from the work and keeps its
                # own Score and SVG; these only satisfy the request model.
                "score": rendered["score"],
                "svg": rendered["svg"],
                "at": int(time.time() * 1000),
                "input": work.get("input") or "",
                "count_generation": False,
                "lineage_parent_node_id": work["lineage_node_id"],
                "derivation_kind": "replay",
                "replay_work_id": work["id"],
                "replay_render_hash": rendered["render_hash"],
                "replay_svg_sha256": rendered["svg_sha256"],
            },
            headers={"Idempotency-Key": str(uuid.uuid4())},
        )
        if not isinstance(saved, dict) or not saved.get("id"):
            raise CliError("/api/history did not return the saved child")
        result["child_id"] = saved["id"]
        result["child_lineage_node_id"] = saved.get("lineage_node_id")
    _print_json(result if args.full_json else {key: value for key, value in result.items() if key not in {"svg", "score"}})
    return 0


def command_demo_instruction(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    data, _ = client.request(
        "POST",
        "/api/demo/instruction",
        data={
            "seed_phrase": args.seed_phrase,
            "model": args.model,
            "instruction_lang": args.instruction_lang,
            "ui_lang": args.ui_lang,
        },
    )
    print(data["instruction"])
    return 0

def command_history(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    data, _ = client.request(
        "GET",
        "/api/history",
        query={
            "offset": args.offset,
            "limit": args.limit,
            "q": args.query,
            "starred": args.starred,
            "for_revision": args.for_revision,
            "for_share": args.for_share,
            # Written only when the flag is: a listing without them is the
            # request it always was.
            "trashed": True if getattr(args, "list_trashed", False) else None,
            "batch_run_id": getattr(args, "list_batch_run_id", None),
            "model": getattr(args, "list_model", None) or None,
            # Sent either way rather than only when it is false: a sender that
            # writes nothing is a sender nothing tests, and what it receives is
            # then decided by the server's default alone.
            "include_svg": not args.no_svg,
        },
    )
    _print_json(data)
    return 0

def command_history_state(args: argparse.Namespace) -> int:
    """Ask whether the listing changed, without fetching the listing.

    The web client polls this every twelve seconds and fetches the works only
    when one of the three numbers moves. `--bytes` wraps the answer in its own
    measured size, because "is it small" is a claim about the wire and cannot be
    read off a formatted body.
    """
    config = load_config()
    client = _configured_client(args, config)
    raw, _ = client.request_raw("GET", "/api/history/state")
    state = json.loads(raw.decode("utf-8")) if raw else {}
    _print_json({"bytes": len(raw), "state": state} if args.bytes else state)
    return 0

def command_unread_words(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    path = "/api/admin/unread-words" if args.all_users else "/api/feedback/unread-words"
    if args.all_pages and args.all_users:
        raise CliError("--all-pages is available for the current user only")
    data, _ = client.request("GET", path, query={"limit": args.limit})
    if args.all_pages:
        seen = {item["word"] for item in data}
        if len(seen) != len(data):
            raise CliError("unread-words returned duplicate entries")
        while len(data) and len(data) % args.limit == 0:
            page, _ = client.request("GET", path, query={"limit": args.limit, "offset": len(data)})
            if not isinstance(page, list) or any(item.get("word") in seen for item in page):
                raise CliError("unread-words pagination did not advance; the server may not support offset")
            seen.update(item["word"] for item in page)
            data.extend(page)
            if len(page) < args.limit:
                break
    _print_json({
        "scope": "all_users" if args.all_users else "current_user",
        "words": data,
        "note": "Candidate ledger only. Vocabulary promotion is decided by a human after bilingual review.",
    })
    return 0

def command_history_export(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    if bool(args.from_hash) != bool(args.to_hash):
        raise CliError("--from and --to must be used together")
    hashes = args.hashes or []
    if not hashes and not args.from_hash:
        raise CliError("no history hashes were specified")
    filters = {"starred": args.starred, "for_revision": args.for_revision, "for_share": args.for_share}
    # The hashes are matched without the pictures; only the chosen works are
    # then read whole, one by one, because the contact sheet needs their SVG.
    if args.query:
        # The server takes one search term, so with --query the filtered
        # listing is read and the hashes are matched here.
        chosen = _select_history_items(
            _fetch_all_history(client, query=args.query, include_svg=False, **filters),
            hashes=hashes,
            from_hash=args.from_hash,
            to_hash=args.to_hash,
        )
    else:
        chosen = _fetch_history_range(client, args.from_hash, args.to_hash, **filters) if args.from_hash else []
        chosen += [_fetch_history_item_by_hash(client, ref, **filters) for ref in hashes]
    # A work named twice is exported once, where it first appeared.
    work_ids = dict.fromkeys(str(item["id"]) for item in chosen)
    selected = [_fetch_history_item_by_id(client, work_id) for work_id in work_ids]
    summary = _write_history_export(
        selected,
        out_dir=Path(args.out_dir),
        columns=args.columns,
        thumb_size=args.thumb_size,
    )
    _print_json(summary)
    return 0


def command_export_animation(args: argparse.Namespace) -> int:
    single = len(args.work_ids) == 1
    if single and args.pattern:
        raise CliError("--pattern needs several works")
    if not single and (args.no_ddl or args.replay):
        raise CliError("--no-ddl and --replay need a single work")
    out = Path(args.out)
    fmt = args.format or {".gif": "gif", ".png": "apng", ".apng": "apng"}.get(out.suffix.lower())
    if not fmt:
        raise CliError("use --format or an output ending in .gif, .png or .apng")

    client = _configured_client(args, load_config())
    ids = [_fetch_history_item_by_id(client, ref, include_svg=False)["id"] for ref in args.work_ids]
    if len(set(ids)) != len(ids):
        raise CliError("duplicate work ID: give each work only once")
    payload: dict[str, Any] = {"ids": ids, "format": fmt}
    for key, value in (("height_px", args.height), ("hold_seconds", args.hold),
                       ("pattern", args.pattern), ("replay", args.replay)):
        if value is not None:
            payload[key] = value
    if args.no_ddl:
        payload["show_ddl"] = False
    raw, response = _send_when_render_free(lambda: client.request_raw(
        "POST", "/api/history/export-animation", data=payload, headers={"Accept": f"image/{fmt}"}
    ))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(raw)
    result = {"ids": ids, "path": str(out), "bytes": len(raw), "format": fmt}
    if single:
        result["matches_saved_svg"] = response.headers.get("X-Inku-Matches-Saved-Svg")
        result["compile_outcome"] = response.headers.get("X-Inku-Compile-Outcome")
    _print_json(result)
    return 0


def command_export_card(args: argparse.Namespace) -> int:
    """Ask the server to typeset one work as a shareable sheet and save the PNG.

    The card is composed server-side, so what comes back here is the same sheet
    the web export produces; the CLI adds nothing to it but the destination.
    """
    config = load_config()
    client = _configured_client(args, config)
    # Only the work's id goes to the server, so no picture is read here.
    if _WORK_ID_RE.fullmatch(args.work.strip().lower()):
        item = _fetch_history_item_by_id(client, args.work, include_svg=False)
    else:
        item = _fetch_history_item_by_hash(client, args.work)
    payload = {
        "id": item["id"],
        "seal": not args.no_seal,
        "watermark": watermark_settings_from_args(args),
    }
    if getattr(args, "include_title", False):
        payload["include_title"] = True
    if getattr(args, "include_date", False):
        payload["include_date"] = True
    if getattr(args, "include_model", False):
        payload["include_model"] = True
    raw, _ = client.request_raw(
        "POST", "/api/history/export-card", data=payload, headers={"Accept": "image/png"}
    )
    out = Path(args.out)
    # A trailing separator means a directory even when it does not exist yet.
    # Testing `is_dir()` alone silently writes a FILE named `cards` for
    # `--out cards/`, and a second card then overwrites the first.
    if args.out.endswith(("/", os.sep)) or out.is_dir():
        out.mkdir(parents=True, exist_ok=True)
        out = out / f"inku-card-{_history_hash_label(item)}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(raw)
    _print_json(
        {
            "id": item["id"],
            "hash": _history_hash_label(item),
            "seal": not args.no_seal,
            "include_title": bool(getattr(args, "include_title", False)),
            "include_date": bool(getattr(args, "include_date", False)),
            "include_model": bool(getattr(args, "include_model", False)),
            "path": str(out),
            "bytes": len(raw),
        }
    )
    return 0


_MAX_WORKPACK_BYTES = 256 * 1024 * 1024


def _workpack_multipart(path: Path) -> tuple[bytes, dict[str, str]]:
    """Read a bounded pack and form a single multipart file part."""
    try:
        with path.open("rb") as source:
            content = source.read(_MAX_WORKPACK_BYTES + 1)
    except OSError as exc:
        raise CliError(f"cannot read work pack {path}: {exc}") from exc
    if len(content) > _MAX_WORKPACK_BYTES:
        raise CliError("Work pack exceeds 256 MiB")
    boundary = f"inku-{uuid.uuid4().hex}"
    body = (f"--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; "
            f"filename=\"work.inkupack\"\r\nContent-Type: application/x-ndjson\r\n\r\n").encode()
    body += content + f"\r\n--{boundary}--\r\n".encode()
    return body, {"Content-Type": f"multipart/form-data; boundary={boundary}"}


def command_onpu(args: argparse.Namespace) -> int:
    client = _configured_client(args, load_config())
    work_id = urllib.parse.quote(args.work, safe="")
    raw, _ = client.request_raw("GET", f"/api/history/{work_id}/onpu")
    out = Path(args.out)
    try:
        out.write_bytes(raw)
    except OSError as exc:
        raise CliError(f"cannot write Onpu {out}: {exc}") from exc
    return 0


def command_workpack_export(args: argparse.Namespace) -> int:
    client = _configured_client(args, load_config())
    items = [_fetch_history_item_by_id(client, ref, include_svg=False) for ref in args.work_ids]
    ids = [item["id"] for item in items]
    raw, _ = client.request_raw("POST", "/api/history/export-workpack", data={"ids": ids},
                                headers={"Accept": "application/x-ndjson"})
    out = Path(args.out)
    if args.out.endswith(("/", os.sep)) or out.is_dir():
        if len(items) == 1:
            stamp = datetime.fromtimestamp(items[0]["at"] / 1000).strftime("%Y%m%d-%H%M")
            name = f"inku-{items[0]['id'][:12]}-{stamp}.inkupack"
        else:
            name = f"inku-works-{datetime.now().strftime('%Y%m%d-%H%M')}.inkupack"
        out = out / name
    try:
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(raw)
    except OSError as exc:
        raise CliError(f"cannot write work pack {out}: {exc}") from exc
    _print_json({"ids": ids, "path": str(out), "bytes": len(raw)})
    return 0


def command_workpack_upload(args: argparse.Namespace) -> int:
    body, headers = _workpack_multipart(Path(args.file))
    client = _configured_client(args, load_config())
    endpoint = "/api/history/import-workpack" + ("/plan" if args.workpack_action == "plan" else "")
    answer, _ = client.request("POST", endpoint, content=body, headers=headers)
    _print_json(answer)
    return 0


_SVG_VIEWBOX_RE = re.compile(r"<svg\b[^>]*?\bviewBox\s*=\s*[\"']\s*[-\d.eE+]+[\s,]+[-\d.eE+]+[\s,]+([\d.eE+]+)[\s,]+([\d.eE+]+)")

def _svg_long_edge_size(svg: str, long_edge: int) -> dict[str, int]:
    """The width or height to rasterize at so the longer side is `long_edge`.

    Only one is returned; the rasterizer scales the other to keep the aspect.
    An SVG without a readable viewBox is sized by its width.
    """
    match = _SVG_VIEWBOX_RE.search(svg)
    if match:
        width, height = float(match.group(1)), float(match.group(2))
        if height > width:
            return {"height": long_edge}
    return {"width": long_edge}

def command_history_show(args: argparse.Namespace) -> int:
    """Print one work's description, DDL and JSON Score, named by its UUID."""
    config = load_config()
    client = _configured_client(args, config)
    item = _fetch_history_item_by_id(client, args.item_id, include_svg=False)
    # The author's own words; works saved before source_text was stored fall
    # back to input, as the history listing does.
    description = item.get("source_text") or item.get("input") or ""
    if args.part == "description":
        print(description)
    elif args.part == "ddl":
        print(item.get("ddl") or "")
    elif args.part == "score":
        _print_json(item.get("score"))
    elif args.part == "draw-options":
        _print_json(item.get("draw_options") or {})
    elif args.part == "caption":
        seed = item.get("render_seed")
        _print_json({
            "id": item.get("id"),
            "title": item.get("title"),
            "description": item.get("source_text") or item.get("input"),
            "models": {"stage1": item.get("stage1_model"), "stage2": item.get("stage2_model")},
            "color_catalog": {"id": item.get("render_color_catalog_id"), "name": item.get("render_color_catalog_name")},
            "render_seed": str(seed) if seed is not None else None,
            "render_engine_version": item.get("render_engine_version"),
            "ddl_version": item.get("ddl_version"),
            "render_build_number": item.get("render_build_number"),
            "canvas_aspect": item.get("render_canvas_aspect_id") or item.get("render_canvas_aspect"),
        })
    else:
        _print_json(
            {
                "id": item.get("id"),
                "at": item.get("at"),
                "description": description,
                "ddl": item.get("ddl"),
                "score": item.get("score"),
                "draw_options": item.get("draw_options") or {},
            }
        )
    return 0


def command_history_mark(args: argparse.Namespace) -> int:
    """Star, note, revision mark, title and share mark of one work, in one command."""
    if (
        args.star is None and args.note is None and args.for_revision is None
        and args.title is None and args.for_share is None
    ):
        raise CliError("nothing to set: give --star/--no-star, --note, --for-revision/--no-for-revision, --title or --for-share/--no-for-share")
    if args.share_group_id is not None and args.for_share is None:
        raise CliError("--share-group-id goes with --for-share or --no-for-share")
    config = load_config()
    client = _configured_client(args, config)
    item = _fetch_history_item_by_id(client, args.item_id, include_svg=False)
    work_id = str(item["id"])
    path = f"/api/history/{urllib.parse.quote(work_id, safe='')}"
    answers: dict[str, Any] = {"id": work_id}
    if args.star is not None or args.note is not None:
        answers["star"] = _set_star_and_note(client, work_id, star=args.star, note=args.note, current=item)
    if args.for_revision is not None:
        answers["for_revision"], _ = client.request("PATCH", f"{path}/for-revision", data={"for_revision": args.for_revision})
    if args.title is not None:
        # An empty string removes the title, as the Server says.
        answers["title"], _ = client.request("PATCH", f"{path}/title", data={"title": args.title})
    if args.for_share is not None:
        body: dict[str, Any] = {"for_share": args.for_share}
        if args.share_group_id is not None:
            body["share_group_id"] = args.share_group_id
        answers["for_share"], _ = client.request("PATCH", f"{path}/for-share", data=body)
    _print_json(answers)
    return 0


def command_execution(args: argparse.Namespace) -> int:
    """Take up a run that stopped for the author (the 409 of paint and batch) from the command line.

    These are the pipeline calls the Web's own buttons make, one per command:
    the CLI adds nothing to them, so the revision and the proposal digest are
    the ones the author read in `execution show`.
    """
    config = load_config()
    client = _configured_client(args, config)
    action = args.execution_action
    if action == "show":
        view, _ = client.request("GET", f"/api/pipeline/variations/{urllib.parse.quote(args.variation_id, safe='')}")
    else:
        execution = urllib.parse.quote(args.execution_id, safe="")
        if action == "approve":
            command = {"tag": "approve_patch", "expected_revision": args.revision, "proposal_digest": args.digest}
        elif action == "decline":
            command = {"tag": "decline_patch", "proposal_digest": args.digest}
        elif action == "perform":
            command = {"tag": "perform"}
        elif action == "cancel":
            command = {"tag": "cancel"}
        else:
            try:
                source = Path(args.file).read_text(encoding="utf-8") if args.file != "-" else sys.stdin.read()
            except OSError as exc:
                raise CliError(f"failed to read the DDL file: {args.file}") from exc
            view, _ = client.request(
                "POST", f"/api/pipeline/executions/{execution}/author-ddl",
                data={"expected_revision": args.revision, "source": source},
            )
            command = None
        if command is not None:
            view, _ = client.request("POST", f"/api/pipeline/executions/{execution}/commands", data=command)
    if args.wait and isinstance(view, dict) and view.get("variation_id"):
        view = _await_pipeline(client, view)
    _print_json(view)
    return 0


def command_history_trash(args: argparse.Namespace) -> int:
    """Move works to the trash, or back; a trashed work is not in the listing, so full ids are sent as written."""
    config = load_config()
    client = _configured_client(args, config)
    route = "trash" if args.history_action == "trash" else "restore"
    data, _ = client.request("POST", f"/api/history/{route}", data={"ids": list(args.item_ids)})
    _print_json(data)
    return 0

def command_history_png(args: argparse.Namespace) -> int:
    """Write one work's drawing alone as a PNG to look at, named by its UUID.

    The SVG is the one saved with the work, the same picture the canvas shows.
    """
    if args.size < 64:
        raise CliError("--size must be at least 64")
    config = load_config()
    client = _configured_client(args, config)
    item = _fetch_history_item_by_id(client, args.item_id)
    svg = str(item.get("svg") or "")
    if not svg.strip():
        raise CliError(f"work {item.get('id')} has no saved SVG")
    wm_settings = watermark_settings_from_args(args)
    wm_context = {
        "render_hash": item.get("render_hash"),
        "work_id": item.get("id"),
        "created_at_ms": item.get("at"),
        "export_kind": "png",
    }
    render_svg = svg
    raster_kwargs: dict[str, Any] = _svg_long_edge_size(svg, args.size)
    try:
        if wm_settings.get("enabled") and wm_settings.get("visible"):
            render_svg, _, _ = apply_svg_watermark(
                render_svg, settings=wm_settings, context=wm_context, allow_visible=True
            )
            font_files = _bundled_watermark_font_files()
            if font_files:
                raster_kwargs["font_files"] = font_files
            else:
                print(
                    "warning: bundled NotoSerifJP-Variable.ttf not found; visible watermark text may not render",
                    file=sys.stderr,
                )
        png = _rasterize_png(render_svg, **raster_kwargs)
        png, _, _ = apply_png_watermark(png, settings=wm_settings, context=wm_context)
    except (ModuleNotFoundError, RasterizerUnavailable) as exc:
        raise CliError("PNG watermarking requires the inku_render core wheel") from exc
    except ValueError as exc:
        raise CliError(f"watermark failed: {exc}") from exc
    out = Path(args.out)
    # A trailing separator means a directory even when it does not exist yet,
    # as for export-card.
    if args.out.endswith(("/", os.sep)) or out.is_dir():
        out.mkdir(parents=True, exist_ok=True)
        out = out / f"{item['id']}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(png)
    _print_json(
        {
            "id": item.get("id"),
            "path": str(out),
            "long_edge": args.size,
            "bytes": len(png),
            # Different backends and versions produce different pixels from one SVG.
            "png_rasterizer": rasterizer_info(),
        }
    )
    return 0


def command_watermark_inspect(args: argparse.Namespace) -> int:
    """Read and verify an inku electronic watermark from an SVG or PNG file."""
    path = Path(args.path)
    if not path.is_file():
        raise CliError(f"file not found: {path}")
    max_bytes = 64 * 1024 * 1024
    if path.stat().st_size > max_bytes:
        raise CliError(f"file exceeds {max_bytes} byte limit: {path}")
    raw = path.read_bytes()
    try:
        if raw[:8] == b"\x89PNG\r\n\x1a\n":
            info = read_watermark(png=raw)
        else:
            info = read_watermark(svg=raw.decode("utf-8", errors="replace"))
    except ModuleNotFoundError as exc:
        raise CliError("watermark-inspect requires the inku_render core wheel") from exc
    except ValueError as exc:
        raise CliError(f"watermark-inspect failed: {exc}") from exc
    _print_json({"path": str(path), **info})
    return 0


def _fetch_lineage(client: ApiClient, ref: str, depth: int, limit: int) -> dict[str, Any]:
    """The lineage of a work ID, or of a lineage node ID."""
    query = {"descendant_depth": depth, "node_limit": limit}
    try:
        data, _ = client.request("GET", f"/api/history/{ref}/lineage", query=query)
    except CliError:
        data, _ = client.request("GET", f"/api/lineage/{ref}", query=query)
    return data


def command_lineage(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    if args.lineage_cmd == "show":
        try:
            data = _fetch_lineage(client, args.item_id, args.depth, args.limit)
        except CliError:
            if _WORK_ID_RE.fullmatch(args.item_id.strip().lower()):
                raise
            # The first characters of a work's UUID: name the work in full.
            work_id = _fetch_history_item_by_id(client, args.item_id, include_svg=False)["id"]
            data = _fetch_lineage(client, work_id, args.depth, args.limit)
        if args.json:
            _print_json(data)
        else:
            focus_id = data.get("focus_node_id")
            nodes = {n["id"]: n for n in data.get("nodes", [])}
            edges_by_parent = {}
            edges_by_child = {}
            for edge in data.get("edges", []):
                edges_by_parent.setdefault(edge["parent_node_id"], []).append(edge)
                edges_by_child[edge["child_node_id"]] = edge
            
            roots = [n for n in nodes.values() if n["id"] not in edges_by_child]
            
            def print_tree(node_id, indent=0):
                node = nodes.get(node_id)
                if not node:
                    return
                is_focus = "[Displayed]" if node_id == focus_id else ""
                edge = edges_by_child.get(node_id)
                op = f"({edge['derivation_kind']})" if edge else "(Root)"
                text = ""
                if node.get("history"):
                    text = node["history"].get("source_text") or node["history"].get("input") or ""
                elif node.get("redacted") == "not_permitted":
                    # Checked before the tombstone branch and labelled apart from
                    # it: a withheld node is not deleted, and printing both as
                    # [Deleted] would tell the reader to stop asking for one they
                    # could still be given.
                    text = "[Private]"
                elif node.get("state") == "tombstone" or node.get("redacted") == "deleted":
                    text = "[Deleted]"
                
                work_id = (node.get("history") or {}).get("id")
                work = f" work={work_id[:8]}" if work_id else ""
                print("  " * indent + f"- {op} {node_id[:8]}{work} {is_focus} : {text}")
                for child_edge in sorted(edges_by_parent.get(node_id, []), key=lambda e: e.get("at", 0)):
                    print_tree(child_edge["child_node_id"], indent + 1)

            print("Work lineage:")
            for root in roots:
                print_tree(root["id"])
    return 0


def command_colophon(args: argparse.Namespace) -> int:
    import uuid

    config = load_config()
    client = _configured_client(args, config)
    node_id = args.target
    try:
        lineage, _ = client.request("GET", f"/api/history/{args.target}/lineage", query={"descendant_depth": 0})
        node_id = str(lineage["focus_node_id"])
    except CliError:
        pass
    vision_model = args.vision_model or args.model or config.vision_model
    payload = {"language": args.language, "save": not args.dry_run}
    if vision_model:
        payload["model"] = vision_model
    data, _ = client.request(
        "POST",
        f"/api/lineage/{node_id}/colophon",
        data=payload,
        headers={"Idempotency-Key": str(uuid.uuid4())},
    )
    if args.output:
        Path(args.output).write_text(str(data.get("body") or "") + "\n", encoding="utf-8")
    if args.json:
        _print_json(data)
    else:
        print(data.get("body") or "")
        if data.get("warnings"):
            print("\nWarnings: " + ", ".join(data["warnings"]), file=sys.stderr)
    return 0


# What `refine --kind` is called on the command line, and what the server calls
# it. The flag's choices are short verbs; `LINEAGE_DERIVATION_KINDS` names the
# same kinds differently, and sending a flag value straight through is refused.
# A touch alone and another reading are no longer refinements (removed
# 2026-10-14, the author); the server still keeps `touch_change` and
# `reinterpretation` for the works refined that way before. Both kinds draw
# from the parent's saved DDL, as the web does (the author, 2026-10-14).
_DERIVATION_KIND_BY_REFINE_KIND = {
    "layout": "layout_change",
    "color": "catalog_change",
    "arrangement": "color_arrangement_change",
    "ground": "ground_change",
    "tool": "tool_change",
    "fit": "canvas_fit",
}

# The kinds the Server draws from the saved work by its id (plan, then render);
# their derivation record comes back with the drawing and is saved as it is.
_VARIANT_REFINE_KINDS = ("arrangement", "ground", "tool", "fit")


def _variant_flag_checks(args: argparse.Namespace) -> None:
    """Each variant flag belongs to one kind; a flag on another kind is refused."""
    kind = args.kind
    own = {
        "--index": (args.index is not None, ("arrangement", "tool")),
        "--list": (args.list, ("arrangement", "ground", "tool")),
        "--material": (args.material is not None, ("ground",)),
        "--mode": (args.mode is not None, ("tool",)),
        "--tool": (bool(args.tool), ("tool",)),
        "--canvas-aspect": (args.canvas_aspect is not None, ("fit",)),
        "--wild": (args.wild, ("arrangement", "ground", "tool")),
    }
    for flag, (used, kinds) in own.items():
        if used and kind not in kinds:
            raise CliError(f"{flag} does not go with --kind {kind}")
    if kind == "fit" and args.canvas_aspect is None:
        raise CliError("--kind fit needs --canvas-aspect ID (the paper to fit the work into)")
    if kind == "ground" and args.material is None and not args.list:
        raise CliError("--kind ground needs --material NAME; --list shows the grounds")
    if kind == "tool" and args.tool and args.index is not None:
        raise CliError("--tool and --index both choose the tools; give one")
    if args.all_tools is not None and (args.tool or args.index is not None or args.list or args.mode == "per_sentence"):
        raise CliError("--all-tools cannot be combined with --tool, --index, --list or --mode per_sentence")


def _variant_plan(client: ApiClient, work_id: str, args: argparse.Namespace) -> dict[str, Any]:
    if args.kind == "arrangement":
        plan, _ = client.request("POST", "/api/color-arrangements/plan", data={"work_id": work_id, "cursor": 0})
    elif args.kind == "ground":
        plan, _ = client.request("POST", "/api/ground-variants/plan", data={"work_id": work_id})
    else:
        plan, _ = client.request(
            "POST", "/api/tool-variants/plan", data={"work_id": work_id, "mode": args.mode or "uniform"}
        )
    return plan


def _render_variant(client: ApiClient, path: str, body: dict[str, Any]) -> dict[str, Any]:
    data, _ = _send_when_render_free(lambda: client.request("POST", path, data=body))
    return data


def _refine_variant(client: ApiClient, target: dict[str, Any], args: argparse.Namespace) -> tuple[dict[str, Any], dict[str, Any]]:
    """Draw a saved work with one thing changed, as the Web's refinement does.

    The Server draws it and answers with the derivation record, which the child
    is saved with as it came: the CLI writes none of its keys.
    """
    work_id = str(target["id"])
    wild = {"wild": True} if args.wild else {}
    if args.kind == "fit":
        data = _render_variant(client, "/api/render-canvas-fit", {"work_id": work_id, "canvas_aspect": args.canvas_aspect})
    elif args.kind == "ground":
        data = _render_variant(client, "/api/render-ground-variant", {"work_id": work_id, "material": args.material, **wild})
    elif args.kind == "arrangement":
        index = args.index
        if index is None:
            entries = _variant_plan(client, work_id, args).get("entries") or []
            if not entries:
                raise CliError("the Server lists no color arrangement for this work")
            index = entries[0]["index"]
        data = _render_variant(client, "/api/render-color-arrangement", {"work_id": work_id, "index": index, **wild})
    else:
        mode = args.mode or "uniform"
        if args.tool:
            tools = _key_value_pairs(args.tool, option="--tool")
        elif args.all_tools is not None:
            plan = _variant_plan(client, work_id, args)
            names = {word: key for key, labels in plan["tools"].items()
                     for word in (key, labels["ja"], labels["en"])}
            if args.all_tools not in names:
                raise CliError(f"unknown tool {args.all_tools!r}. Available tools: {', '.join(names)}")
            tools = {str(sentence["index"]): names[args.all_tools] for sentence in plan["sentences"]}
        else:
            entries = _variant_plan(client, work_id, args).get("entries") or []
            index = args.index or 0
            if index >= len(entries):
                raise CliError(f"the Server lists {len(entries)} tool change(s) for this work; --index {index} is not one of them")
            tools = entries[index]["tools"]
        data = _render_variant(client, "/api/render-tool-variant", {"work_id": work_id, "mode": mode, "tools": tools, **wild})
    data.setdefault("ddl", target.get("ddl"))
    metadata = data.get("derivation_metadata")
    return data, metadata if isinstance(metadata, dict) else {}


def _fresh_seed(taken: set[Any]) -> int:
    """A layout seed the parent did not use."""
    import secrets
    while True:
        seed = secrets.randbelow(2**31 - 1) + 1
        if seed not in taken:
            return seed


def _refine_from_saved_instructions(client: ApiClient, target: dict[str, Any], kind: str) -> tuple[dict[str, Any], dict[str, Any]]:
    """Draw a refinement the way the web does: from the parent's saved DDL.

    Neither kind reads the description again (the author, 2026-10-14). A layout
    keeps the instructions and chooses their ranges again under a new
    composition seed (`/api/compose`, principled); a color draws the parent's
    saved Score in another catalog (`/api/render-score`). The description and
    the sketch prose are carried as they were, so a work its edited DDL holds is
    refined like any other. Returns the drawing and its derivation metadata.
    """
    ddl = str(target.get("ddl") or "")
    if not ddl.strip():
        raise CliError(f"history item {target.get('id')} has no saved DDL to refine")
    source = str(target.get("source_text") or target.get("input") or "")
    aspect = target.get("render_canvas_aspect_id") or target.get("render_canvas_aspect")
    common: dict[str, Any] = {
        "ddl": ddl,
        "canvas_aspect": aspect,
        "render_seed": target.get("render_seed"),
        "wild": target.get("render_wild") is True,
    }
    if kind == "layout":
        seed = _fresh_seed({target.get("composition_seed"), target.get("render_seed")})
        prose = str(target.get("sketch_text") or "").strip()
        data, _ = client.request("POST", "/api/compose", data={
            **common,
            "description": source,
            **({"sketch_text": prose} if prose else {}),
            "instruction_lang": target.get("instruction_lang_resolved") or target.get("instruction_lang_requested") or "auto",
            "catalog_id": target.get("render_color_catalog_id"),
            "composition_seed": seed,
            "recompose_mode": "principled",
            "work_id": target.get("id"),
            "lineage_parent_node_id": target.get("lineage_node_id"),
        })
        reason = (data.get("recomposition") or {}).get("reason")
        if reason in {"missing_placement_record", "no_eligible_placement"}:
            raise CliError(f"Layout unchanged: {reason}")
        data.setdefault("ddl", ddl)
        data.setdefault("composition_seed", seed)
        return data, {"composition_seed": seed, "recompose_mode": "principled"}
    score = target.get("score")
    if not isinstance(score, dict):
        raise CliError(f"history item {target.get('id')} has no saved Score to recolor")
    current = target.get("render_color_catalog_id")
    others = sorted(key for key in _fetch_color_catalogs(client)["catalogs"] if key != current)
    if not others:
        raise CliError("the server offers no other color catalog")
    import secrets
    catalog_id = others[secrets.randbelow(len(others))]
    data, _ = client.request("POST", "/api/render-score", data={
        **common,
        "score": score,
        "input": source,
        "composition_seed": target.get("composition_seed"),
        "catalog_id": catalog_id,
    })
    data.setdefault("ddl", ddl)
    return data, _catalog_change_metadata(current, catalog_id)


def _catalog_change_metadata(catalog_id_from: Any, catalog_id_to: str) -> dict[str, Any]:
    """Both catalogs, as every host records a catalog change (fixtures/refinement-metadata-cases.json)."""
    return {"catalog_id_from": catalog_id_from, "catalog_id_to": catalog_id_to}


def _refinement_history_body(
    target: dict[str, Any], data: dict[str, Any], kind: str, metadata: dict[str, Any], *, wild: bool = False,
) -> dict[str, Any]:
    """The child as the web saves it: the parent's words, the drawn DDL and Score.

    `wild` is this run's `--wild`. For arrangement, ground and tool the Server draws the child
    again from the saved work when it is saved, and it takes `render_wild` from this body, so it
    is exactly what the author wrote (the drawing and the saved child then agree). A fit takes
    the parent's value at the Server; layout and color keep the parent's, as before.
    """
    source = str(target.get("source_text") or target.get("input") or "")
    aspect = data.get("render_canvas_aspect_id") or target.get("render_canvas_aspect_id") or target.get("render_canvas_aspect")
    body = {
        "input": source,
        "source_text": source,
        "ddl": data.get("ddl") or target.get("ddl"),
        "ddl_source_origin": target.get("ddl_source_origin"),
        "score": data.get("score"),
        "at": int(time.time() * 1000),
        "stage1_model": target.get("stage1_model"),
        "stage2_model": data.get("stage2_model") or target.get("stage2_model"),
        "catalog_id": data.get("render_color_catalog_id") or target.get("render_color_catalog_id"),
        "canvas_aspect": aspect,
        "render_canvas_aspect_id": aspect,
        "render_seed": data.get("render_seed", target.get("render_seed")),
        "composition_seed": data.get("composition_seed", target.get("composition_seed")),
        "instruction_lang_requested": target.get("instruction_lang_requested"),
        "instruction_lang_resolved": target.get("instruction_lang_resolved"),
        "sketch_text": target.get("sketch_text"),
        "sketch_grain": target.get("sketch_grain"),
        "save_artifacts": True,
        "lineage_parent_node_id": target.get("lineage_node_id"),
        "derivation_kind": _DERIVATION_KIND_BY_REFINE_KIND[kind],
        "derivation_metadata": metadata,
    }
    for key in ("render_color_catalog_id", "render_color_catalog_name", "render_color_catalog_sub",
                "render_color_map", "render_engine_id", "render_engine_version", "render_build_number",
                "render_color_profile", "render_canvas_aspect_ratio"):
        if data.get(key) is not None:
            body[key] = data[key]
    if kind in ("arrangement", "ground", "tool"):
        if wild:
            body["render_wild"] = True
    elif target.get("render_wild") is True:
        body["render_wild"] = True
    return body


def command_refine(args: argparse.Namespace) -> int:
    import uuid
    config = load_config()
    client = _configured_client(args, config)
    if args.refine_cmd == "perform":
        if args.all_tools is not None and args.kind != "tool":
            raise CliError("--all-tools needs --kind tool")
        if args.kind in _VARIANT_REFINE_KINDS:
            _variant_flag_checks(args)
        elif any((args.index is not None, args.list, args.material, args.mode, args.tool, args.canvas_aspect, args.wild)):
            raise CliError(f"--index, --list, --material, --mode, --tool, --canvas-aspect and --wild go with --kind arrangement, ground, tool or fit, not {args.kind}")
        # One work by its id (the listing keeps the Score without the picture,
        # which is all a refinement reads). A work shared BY someone else is not
        # in the caller's listing, so the lineage route answers for it: it
        # resolves exactly one work and answers for anything the caller may read,
        # without which a lineage could never cross owners from the command line.
        try:
            target = _fetch_history_item_by_id(client, args.item_id, include_svg=False)
        except CliError:
            lineage, _ = client.request(
                "GET", f"/api/history/{args.item_id}/lineage", query={"descendant_depth": 0}
            )
            focus = str(lineage.get("focus_node_id") or "")
            target = next(
                (node.get("history") for node in lineage.get("nodes", []) if node["id"] == focus),
                None,
            )
            if not target:
                raise CliError(f"history item {args.item_id} not found")

        parent_node_id = target.get("lineage_node_id")
        if not parent_node_id:
            raise CliError(f"lineage node ID is missing on item {args.item_id}")
        if args.kind in _VARIANT_REFINE_KINDS:
            if args.list:
                _print_json(_variant_plan(client, str(target["id"]), args))
                return 0
            data, metadata = _refine_variant(client, target, args)
        else:
            data, metadata = _refine_from_saved_instructions(client, target, args.kind)
        if args.save_history:
            saved, _ = client.request(
                "POST", "/api/history", data=_refinement_history_body(target, data, args.kind, metadata, wild=bool(getattr(args, "wild", False)))
            )
            data = {**data, "history_id": saved.get("id"), "lineage_node_id": saved.get("lineage_node_id")}
        
        if args.out_dir:
            out_dir = Path(args.out_dir)
            out_dir.mkdir(parents=True, exist_ok=True)
            stem = f"refine-{args.kind}-{data.get('render_hash_short', 'item')}"
            _write_json_file(out_dir / f"{stem}.json", data)
            (out_dir / f"{stem}.svg").write_text(data["svg"], encoding="utf-8")
            print(f"Saved: {out_dir}/{stem}.[json|svg]")
            if args.save_history and data.get("history_id"):
                print(f"history_id: {data['history_id']}")
            if args.png:
                try:
                    (out_dir / f"{stem}.png").write_bytes(_rasterize_png(data["svg"]))
                except RasterizerUnavailable:
                    pass
        else:
            _print_json(data)

    elif args.refine_cmd == "save":
        try:
            score = json.loads(Path(args.file).read_text(encoding="utf-8"))
        except Exception as exc:
            raise CliError(f"failed to read score file: {args.file}") from exc
        
        svg = ""
        if args.svg_file:
            try:
                svg = Path(args.svg_file).read_text(encoding="utf-8")
            except Exception as exc:
                raise CliError(f"failed to read svg file: {args.svg_file}") from exc
        
        params = {
            "id": str(uuid.uuid4()),
            "user_id": "",
            "at": int(time.time() * 1000),
            "input": args.input_text,
            "ddl": args.ddl_text or "",
            "score": score,
            "svg": svg,
            "lineage_parent_node_id": args.parent_node_id,
            # Through the same map `perform` uses. This sent `args.kind`
            # unchanged, so every `refine save` was refused with "invalid
            # lineage derivation kind" -- the four choices the flag offers are
            # none of the names the server accepts, so no value worked and the
            # subcommand had never once succeeded.
            "derivation_kind": _DERIVATION_KIND_BY_REFINE_KIND[args.kind],
        }
        data, _ = client.request("POST", "/api/history", data=params)
        _print_json(data)
    return 0


#: The paint flags `inspect` takes (the same flags, copied from paint's own parser).
INSPECT_PAINT_FLAGS = (
    "--route", "--composition", "--placement", "--sketch", "--catalog-mode", "--color-catalog", "--catalog-id",
    "--canvas-aspect", "--instruction-lang", "--ui-lang", "--defaults", "--render-seed", "--composition-seed",
)


def _copy_paint_flags(target: argparse.ArgumentParser, flags: tuple[str, ...]) -> None:
    scratch = argparse.ArgumentParser(add_help=False)
    _add_paint_args(scratch)
    for action in scratch._actions:
        if set(action.option_strings) & set(flags):
            target._add_action(action)


def _inspect_writes_paint_flags(args: argparse.Namespace) -> bool:
    """Whether any copied paint flag was written (its own default does not count)."""
    return (
        args.instruction_lang != "auto"
        or args.defaults != "none"
        or any(
            getattr(args, flag[2:].replace("-", "_"), None) not in (None, False)
            for flag in INSPECT_PAINT_FLAGS if flag not in ("--instruction-lang", "--defaults")
        )
    )


def command_inspect(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    models = [m.strip() for m in args.models.split(",") if m.strip()]
    if not models:
        raise CliError("at least one model is required for inspection")
    with_paint_flags = _inspect_writes_paint_flags(args)
    if with_paint_flags:
        # The run is never saved or counted; the other flags are paint's own.
        args.save_history = False
        args.save_artifacts = None
        args.history_input = None
        args.wild = False
        args.stage1_model = None
        _check_new_flags(args)
        if _uses_draw_choices(args):
            _resolve_draw_choices(client, args, batch=False)
        _flag_conflicts(args)
        
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    
    results = {}
    for model in models:
        print(f"Running inspection with model: {model}...")
        params = {
            "description": args.text,
            "stage1_model": model,
            "stage2_model": model,
            "save_history": False,
            "count_generation": False,
        }
        if with_paint_flags:
            params = {
                **_paint_payload(args, args.text, stage1_model=model, stage2_model=model, color_catalog=config.color_catalog),
                "save_history": False,
                "count_generation": False,
            }
        try:
            data, _ = client.request("POST", "/api/paint", data=params)
            results[model] = {
                "success": True,
                "ddl": data.get("ddl"),
                "render_hash": data.get("render_hash_short"),
            }
            safe_model_name = model.replace("/", "_").replace(":", "_")
            _write_json_file(out_dir / f"inspect-{safe_model_name}.json", data)
            (out_dir / f"inspect-{safe_model_name}.svg").write_text(data["svg"], encoding="utf-8")
            
            if args.png:
                try:
                    (out_dir / f"inspect-{safe_model_name}.png").write_bytes(_rasterize_png(data["svg"]))
                except RasterizerUnavailable:
                    pass
        except Exception as exc:
            print(f"Model {model} failed: {exc}", file=sys.stderr)
            results[model] = {"success": False, "error": str(exc)}
            
    _write_json_file(out_dir / "inspection-summary.json", results)
    _print_json(results)
    return 0


def command_review(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    if args.review_cmd == "unread":
        # The server reads `words` (a list) and drops unknown keys; a lone
        # `word` key was dropped, and nothing was recorded.
        params = {
            "words": [args.word],
            "context": args.context,
        }
        data, _ = client.request("POST", "/api/feedback/unread-words", data=params)
        _print_json({
            "ok": True,
            "word": args.word,
            "context": args.context,
            "message": "Unread word successfully reported to server."
        })
    return 0


def _key_value_pairs(values: list[str], *, option: str) -> dict[str, str]:
    parsed: dict[str, str] = {}
    for value in values:
        key, separator, item_value = value.partition("=")
        key = key.strip()
        if not separator or not key:
            raise CliError(f"{option} values must use KEY=VALUE")
        parsed[key] = item_value
    return parsed


def _api_json_body(args: argparse.Namespace) -> Any:
    if args.data is not None and args.file is not None:
        raise CliError("--data and --file are mutually exclusive")
    if args.file is not None:
        raw = sys.stdin.read() if args.file == "-" else Path(args.file).read_text(encoding="utf-8")
    else:
        raw = args.data
    if raw is None:
        return None
    try:
        return json.loads(raw)
    except json.JSONDecodeError as exc:
        raise CliError(f"invalid JSON request body: {exc}") from exc
def command_user(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    if args.user_action == "list":
        data, _ = client.request("GET", "/api/users")
        _print_json(data)
    elif args.user_action == "create":
        body = {
            "username": args.username,
            "email": args.email,
            "password": args.password,
            # argparse's append action cannot carry a list default without
            # appending to it, so the default is resolved here instead.
            "permission_groups": args.permission_group or ["users"],
        }
        if args.group_id:
            body["group_id"] = args.group_id
        data, _ = client.request("POST", "/api/users", data=body)
        _print_json(data)
    elif args.user_action == "update":
        body = {}
        if args.username:
            body["username"] = args.username
        if args.email:
            body["email"] = args.email
        if args.password:
            body["password"] = args.password
        if args.permission_group:
            body["permission_groups"] = args.permission_group
        if args.group_id:
            body["group_id"] = args.group_id
        data, _ = client.request("PATCH", f"/api/users/{args.user_id}", data=body)
        _print_json(data)
    elif args.user_action == "delete":
        query = {"cascade": "true" if args.cascade else "false"}
        data, _ = client.request("DELETE", f"/api/users/{args.user_id}", query=query)
        _print_json(data)
    return 0


def command_history_share(args: argparse.Namespace) -> int:
    """Read and change one work's guest list.

    `share` and `unshare` read the list first and send it back whole, because
    PUT replaces it. Sending only the entry being added would silently revoke
    everyone else.
    """
    config = load_config()
    client = _configured_client(args, config)
    if args.history_action == "peers":
        # Sharing needs an id, and only a member manager may read /api/users.
        # This answers with the caller's own organisation, which is who they
        # are likely to be sharing with anyway.
        data, _ = client.request("GET", "/api/auth/me/group-peers")
        _print_json(data)
        return 0
    path = f"/api/history/{args.item_id}/acl"
    if args.history_action == "acl":
        data, _ = client.request("GET", path)
        _print_json(data)
        return 0

    subject_type, subject_id = ("user", args.to_user) if args.to_user else ("org_group", args.to_group)
    current, _ = client.request("GET", path)
    entries = [
        {
            "subject_type": entry["subject_type"],
            "subject_id": entry["subject_id"],
            "permission": entry["permission"],
        }
        for entry in current
        if not (entry["subject_type"] == subject_type and entry["subject_id"] == subject_id)
    ]
    if args.history_action == "share":
        entries.append(
            {"subject_type": subject_type, "subject_id": subject_id, "permission": args.permission}
        )
    data, _ = client.request("PUT", path, data={"entries": entries})
    _print_json(data)
    return 0


def command_single_user(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    if args.single_user_action == "show":
        data, _ = client.request("GET", "/api/settings/single-user")
    else:
        data, _ = client.request(
            "PUT", "/api/settings/single-user", data={"user_id": args.user_id}
        )
    _print_json(data)
    return 0


def command_group(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    if args.group_action == "list":
        data, _ = client.request("GET", "/api/user-groups")
        _print_json(data)
    elif args.group_action == "create":
        body = {"name": args.name}
        data, _ = client.request("POST", "/api/user-groups", data=body)
        _print_json(data)
    elif args.group_action == "update":
        body = {"name": args.name}
        data, _ = client.request("PATCH", f"/api/user-groups/{args.group_id}", data=body)
        _print_json(data)
    elif args.group_action == "delete":
        data, _ = client.request("DELETE", f"/api/user-groups/{args.group_id}")
        _print_json(data)
    return 0


def command_config(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    if args.config_action == "show":
        settings, _ = client.request("GET", "/api/settings/status")
        try:
            auth_config, _ = client.request("GET", "/api/auth/config")
        except Exception:
            auth_config = {}
        combined = {
            "database": settings.get("database"),
            "db_backup": settings.get("db_backup"),
            "log_retention": settings.get("log_retention"),
            "output_save": settings.get("output_save"),
            "render_limits": settings.get("render_limits"),
            "auth_settings": auth_config
        }
        _print_json(combined)
    elif args.config_action == "update":
        if args.local_auth is not None:
            body = {"local_enabled": args.local_auth == "true"}
            auth_res, _ = client.request("PUT", "/api/auth/config", data=body)
            print("Authentication config updated:")
            _print_json(auth_res)

        if args.backup_interval is not None or args.backup_generations is not None:
            settings, _ = client.request("GET", "/api/settings/status")
            current_backup = settings.get("db_backup", {})
            interval = args.backup_interval if args.backup_interval is not None else current_backup.get("interval_days", 7)
            generations = args.backup_generations if args.backup_generations is not None else current_backup.get("max_generations", 5)
            body = {
                "interval_days": interval,
                "max_generations": generations
            }
            backup_res, _ = client.request("PUT", "/api/settings/db-backup", data=body)
            print("Database backup settings updated:")
            _print_json(backup_res)

        if args.log_retention_days is not None or args.log_retention_enabled is not None or args.log_compress is not None:
            settings, _ = client.request("GET", "/api/settings/status")
            current_log = settings.get("log_retention", {})
            enabled = args.log_retention_enabled == "true" if args.log_retention_enabled is not None else current_log.get("enabled", True)
            days = args.log_retention_days if args.log_retention_days is not None else current_log.get("retention_days", 90)
            rotate = current_log.get("rotate", "daily")
            compress = args.log_compress == "true" if args.log_compress is not None else current_log.get("compress", True)
            body = {
                "enabled": enabled,
                "retention_days": days,
                "rotate": rotate,
                "compress": compress
            }
            log_res, _ = client.request("PUT", "/api/settings/log-retention", data=body)
            print("Log retention settings updated:")
            _print_json(log_res)

        # The server merges a partial body over what is stored and rounds the
        # result, so only the flags that were given are sent. What comes back is
        # what took effect, which is not always what was asked for.
        limit_body = {
            name: getattr(args, "limit_" + name)
            for name in RENDER_LIMIT_FIELDS
            if getattr(args, "limit_" + name, None) is not None
        }
        svg_mib = getattr(args, "limit_" + SVG_LIMIT_FIELD, None)
        if svg_mib is not None:
            low, high = SVG_LIMIT_MIB_RANGE
            if not low <= svg_mib <= high:
                raise CliError(f"--limit-max-generated-svg-mib must be from {low} to {high} (MiB)")
            limit_body[SVG_LIMIT_FIELD] = svg_mib
        if args.limits_reset:
            limit_body = {"reset_to_defaults": True}
        if limit_body:
            limit_res, _ = client.request("PUT", "/api/settings/limits", data=limit_body)
            print("Render limit settings updated:")
            _print_json(limit_res)
    return 0


def command_api(args: argparse.Namespace) -> int:
    path = args.path if args.path.startswith("/") else f"/{args.path}"
    if path != "/health" and not path.startswith("/api/"):
        raise CliError("path must be /health or start with /api/")
    config = load_config()
    client = _configured_client(args, config)
    raw, response = client.request_raw(
        args.method,
        path,
        data=_api_json_body(args),
        query=_key_value_pairs(args.query, option="--query"),
        auth=not args.no_auth,
        headers=_key_value_pairs(args.header, option="--header"),
    )
    if args.output:
        output_path = Path(args.output)
        output_path.parent.mkdir(parents=True, exist_ok=True)
        output_path.write_bytes(raw)
        print(output_path)
        return 0
    content_type = response.headers.get("content-type", "")
    if "json" in content_type:
        try:
            _print_json(json.loads(raw.decode("utf-8")) if raw else {})
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise CliError("server declared JSON but returned an invalid body") from exc
    else:
        text_value = raw.decode("utf-8")
        sys.stdout.write(text_value)
        if text_value and not text_value.endswith("\n"):
            sys.stdout.write("\n")
    return 0


PLUGIN_PACKAGE_SCHEMA = "inku.plugin-package.v2"
MACRO_DEFINITION_SCHEMA = "inku.macro-definition.v2"
PLUGIN_PREVIEW_SEEDS = (1, 2, 3, 4)


@dataclass
class _PreviewSource:
    """What `plugin preview` draws: the definitions to import and the DDL to draw them with."""

    plugins: list[dict[str, Any]]
    examples: list[tuple[str, str]]  # (label, DDL), one per word in the chosen language
    ddl: str | None = None  # the DDL an export file carries


def _read_plugin_json(path: Path) -> Any:
    """A plugin file's JSON: a package.json, a definition or an export file, or package.json in a zip."""
    try:
        if path.suffix.lower() == ".zip":
            with zipfile.ZipFile(path) as archive:
                text = archive.read("package.json").decode("utf-8")
        else:
            text = path.read_text(encoding="utf-8")
        return json.loads(text)
    except KeyError as exc:
        raise CliError("the zip has no package.json at its top") from exc
    except (OSError, UnicodeError, json.JSONDecodeError, ValueError) as exc:
        raise CliError(f"cannot read plugin file: {exc}") from exc


def _primary_name_call(definition: dict[str, Any], lang: str) -> str:
    """The call a word without an example is drawn with: its primary name in braces.

    An object is placed like a square, so its bare name draws nothing
    (missing_place_action); it is placed instead.
    """
    names = (definition.get("names") or {}).get(lang) or []
    if not names:
        raise CliError(f"{definition.get('id', 'a definition')} has no {lang} name")
    if definition.get("kind") == "object":
        return f"｛{names[0]}｝を置く。" if lang == "ja" else f"Place {{{names[0]}}}."
    return f"｛{names[0]}｝。" if lang == "ja" else f"{{{names[0]}}}."


def _plugin_preview_source(path: Path, lang: str) -> _PreviewSource:
    data = _read_plugin_json(path)
    schema = data.get("schema") if isinstance(data, dict) else None
    if schema in ("inku.plugin-package.v1", "inku.macro-definition.v1", "inku.ddl-export.v1"):
        raise CliError("v1 plugin files are not read; rewrite the file as v2 (PLUGIN §5)")
    other = "en" if lang == "ja" else "ja"
    if schema == PLUGIN_PACKAGE_SCHEMA:
        words = data.get("words")
        if not isinstance(words, list) or not all(isinstance(w, dict) and isinstance(w.get("definition"), dict) for w in words):
            raise CliError("the plugin package has no readable words")
        plugins, examples = [], []
        for word in words:
            definition = word["definition"]
            note = word.get(f"note_{lang}") or word.get(f"note_{other}") or ""
            plugins.append({"definition": definition, "note": str(note)})
            example = word.get(f"example_{lang}") or _primary_name_call(definition, lang)
            examples.append((str(definition.get("id") or "word"), str(example)))
        return _PreviewSource(plugins, examples)
    if schema == MACRO_DEFINITION_SCHEMA:
        return _PreviewSource([{"definition": data, "note": ""}],
                              [(str(data.get("id") or "word"), _primary_name_call(data, lang))])
    if schema == DDL_EXPORT_SCHEMA:
        ddl, plugins = _read_ddl_export(json.dumps(data))
        return _PreviewSource(plugins, [], ddl=ddl)
    raise CliError(f"not a v2 plugin package, definition or DDL export: {schema!r}")


def _preview_diagnostics(result: dict[str, Any]) -> list[str]:
    """The reasons a drawing reports, from the shared pipeline and the renderer."""
    found = result.get("pipeline_diagnostics") or {}
    entries = []
    for key in ("upstream_diagnostics", "downstream_diagnostics", "resource_omissions", "relation_omissions"):
        entries += found.get(key) or []
    entries += (found.get("render_diagnostics") or {}).get("diagnostics") or []
    reasons = []
    for entry in entries:
        reason = entry.get("reason") if isinstance(entry, dict) else entry
        if isinstance(reason, dict):
            reason = reason.get("type") or reason.get("kind") or json.dumps(reason, ensure_ascii=False)
        reasons.append(str(reason or entry))
    return reasons


def _preview_figures(row: dict[str, Any]) -> str:
    inner = row.get("object_figures") or 0
    return f"{row['figures']} figures" + (f", {inner} in objects" if inner else "")


def _preview_slug(label: str) -> str:
    return re.sub(r"[^A-Za-z0-9_-]+", "-", label).strip("-") or "ddl"


def _write_preview_index(out_dir: Path, rows: list[dict[str, Any]]) -> Path:
    """One HTML page that shows every drawing beside its DDL, seed, figure count and diagnostics."""
    cells = []
    for row in rows:
        picture = (f'<img src="{html.escape(row["svg"])}" alt="">' if row.get("svg")
                   else '<div class="failed">not drawn</div>')
        notes = "".join(f"<li>{html.escape(reason)}</li>" for reason in row["diagnostics"])
        cells.append(
            f'<figure>{picture}<figcaption><pre>{html.escape(row["ddl"])}</pre>'
            f'seed {row["seed"]} · {html.escape(_preview_figures(row))}'
            f'{"<ul>" + notes + "</ul>" if notes else ""}'
            f'{"<p class=failed>" + html.escape(row["error"]) + "</p>" if row.get("error") else ""}'
            "</figcaption></figure>"
        )
    page = (
        "<!doctype html><meta charset=utf-8><title>plugin preview</title>"
        "<style>body{font:13px sans-serif;margin:12px;display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:12px}"
        "figure{margin:0}img{width:100%;border:1px solid #ccc;background:#fff}pre{white-space:pre-wrap;margin:4px 0}"
        "ul{color:#b03030;margin:4px 0;padding-left:18px}.failed{color:#b03030}"
        "div.failed{aspect-ratio:1;border:1px solid #ccc;display:grid;place-items:center}</style>"
        + "".join(cells)
    )
    path = out_dir / "index.html"
    path.write_text(page, encoding="utf-8")
    return path


def command_plugin_preview(args: argparse.Namespace) -> int:
    """Draw a plugin file's words without installing them, as a work drawn from an imported export would."""
    source = _plugin_preview_source(Path(args.file), args.lang)
    if args.ddl or args.ddl_file:
        cases = [("ddl", _read_text_argument(args.ddl, args.ddl_file))]
    elif source.ddl is not None:
        cases = [("ddl", source.ddl)]
    else:
        cases = source.examples
    if args.before:
        cases = [(label, f"{args.before.rstrip()}\n{ddl}") for label, ddl in cases]
    seeds = args.seed or list(PLUGIN_PREVIEW_SEEDS)
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    config = load_config()
    client = _configured_client(args, config)
    rows, failed = [], 0
    for number, (label, ddl) in enumerate(cases, start=1):
        for seed in seeds:
            payload = {"ddl": ddl, "imported_plugins": source.plugins, "composition_seed": seed}
            if args.canvas_aspect:
                payload["canvas_aspect"] = args.canvas_aspect
            if args.color_catalog:
                payload["catalog_id"] = args.color_catalog
            row: dict[str, Any] = {"label": label, "ddl": ddl, "seed": seed, "figures": 0, "object_figures": 0,
                                   "diagnostics": []}
            try:
                result, _ = client.request("POST", "/api/compose", data=payload)
            except CliError as exc:
                if "not logged in" in str(exc):
                    raise
                row["error"] = str(exc)
                failed += 1
            else:
                score = result.get("score") or {}
                row["figures"] = len(score.get("instructions") or [])
                # An object's content counts toward the work's figure limit too (PLUGIN §8).
                row["object_figures"] = sum(len((template.get("body") or {}).get("instructions") or [])
                                            for template in score.get("object_templates") or [])
                row["diagnostics"] = _preview_diagnostics(result)
                stem = f"{number:02d}-{_preview_slug(label)}-s{seed}"
                svg = result.get("svg") or ""
                if svg:
                    (out_dir / f"{stem}.svg").write_text(svg, encoding="utf-8")
                    row["svg"] = f"{stem}.svg"
                    if args.png:
                        (out_dir / f"{stem}.png").write_bytes(_rasterize_png(svg))
                else:
                    row["error"] = "the response had no SVG"
                    failed += 1
            rows.append(row)
            state = "failed" if row.get("error") else ("diagnostics" if row["diagnostics"] else "ok")
            detail = row.get("error") or ", ".join(row["diagnostics"])
            print(f"{label}\tseed {seed}\t{state}\t{_preview_figures(row)}" + (f"\t{detail}" if detail else ""))
    index = _write_preview_index(out_dir, rows)
    print(f"{len(rows)} drawings, {failed} failed: {index}")
    noted = any(row["diagnostics"] for row in rows)
    return 1 if failed or (args.strict and noted) else 0


def command_plugin(args: argparse.Namespace) -> int:
    if args.plugin_action == "preview":
        return command_plugin_preview(args)
    config = load_config()
    client = _configured_client(args, config)
    if args.plugin_action == "list":
        data, _ = client.request("GET", "/api/plugins")
    elif args.plugin_action == "validate":
        path = Path(args.file)
        try:
            if path.suffix.lower() == ".zip":
                upload = {"archive": base64.b64encode(path.read_bytes()).decode("ascii")}
            else:
                upload = {"document": path.read_text(encoding="utf-8")}
        except (OSError, UnicodeError) as exc:
            raise CliError(f"cannot read plugin package: {exc}") from exc
        data, _ = client.request("POST", "/api/plugins/packages/validate", data=upload)
    else:
        raise CliError("unknown plugin action")
    _print_json(data)
    return 0


def command_reference(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    if args.json:
        data, _ = client.request("GET", "/api/reference", query={"format": "json"})
        text = json.dumps(data, ensure_ascii=False, indent=2)
    else:
        text = client.request_text("GET", "/api/reference", query={"format": "md"})
    if args.output:
        payload = text if text.endswith("\n") else text + "\n"
        Path(args.output).write_text(payload, encoding="utf-8")
        print(f"wrote {args.output}")
    else:
        print(text)
    return 0


def command_version(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    server_info: dict[str, Any] | None = None
    try:
        server_info, _ = client.request("GET", "/api/info", auth=False)
    except CliError:
        server_info = None
    _print_json({
        "cli": {
            "name": "inku-cli",
            "version": _cli_version(),
            "app_version": _app_version(),
            "build_number": _cli_build_number(),
        },
        "server": server_info,
    })
    return 0

def _add_watermark_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument(
        "--no-watermark",
        action="store_true",
        help="omit the core electronic watermark metadata on export",
    )
    parser.add_argument(
        "--watermark-visible",
        action="store_true",
        help="also draw a subtle corner signature on the exported picture",
    )
    parser.add_argument(
        "--watermark-author",
        help="optional author name to include in the watermark",
    )
    parser.add_argument(
        "--watermark-include-work-id",
        action="store_true",
        help="include the instance work UUID in the watermark payload (off by default)",
    )
    parser.add_argument(
        "--watermark-include-created-at",
        action="store_true",
        help="include the saved UTC timestamp in the watermark payload (off by default)",
    )
    parser.add_argument(
        "--watermark-include-export-kind",
        action="store_true",
        help="include the export kind label in the watermark payload (off by default)",
    )


def _add_common_server_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--base-url", default=None, help=f"inku API base URL (default: the saved URL, or {DEFAULT_BASE_URL})")
    parser.add_argument(
        "--timeout-seconds",
        type=int,
        default=None,
        help=f"HTTP timeout in seconds (default: the saved value, or {DEFAULT_REQUEST_TIMEOUT_SECONDS})",
    )

def _add_paint_args(parser: argparse.ArgumentParser, *, batch: bool = False) -> None:
    _add_common_server_args(parser)
    if batch:
        parser.add_argument("--file", "-f", required=True, help="UTF-8 text file; one description per non-empty line, or '-'")
    else:
        parser.add_argument("text", nargs="?", help="the description to draw")
        parser.add_argument("--file", "-f", help="read the description from a UTF-8 file, or '-'")
        parser.add_argument(
            "--image",
            metavar="PATH",
            help="draw from this image instead of a description, as the web image tab does: the DDL language follows --instruction-lang (auto uses --ui-lang or Japanese), and the paper follows the image unless --canvas-aspect names one; the server holds the image in memory only and never saves it",
        )
        parser.add_argument(
            "--provenance",
            metavar="TEXT",
            help="with --image: the source note of the image (where it came from), kept with the work apart from the description and never sent to the models",
        )
        parser.add_argument("--provenance-file", metavar="PATH", help="with --image: read the source note from a UTF-8 file, or '-'")
        parser.add_argument("--vision-model", help="with --image: the Vision model that writes the DDL (default: the CLI Vision setting; without one, the Server uses your Vision model from the Web settings)")
    parser.add_argument("--out-dir", "-o", help="directory for JSON/SVG/PNG outputs")
    parser.add_argument("--prefix", help="output filename prefix")
    parser.add_argument("--png", action="store_true", help="also render PNG output when --out-dir is set")
    parser.add_argument("--svg-profile", choices=SVG_PROFILES, default="display", help="SVG output profile for saved files; editable targets SVG-native editors, compat is a filter-free flat vector fallback, live keeps editable's groups with the display appearance for performing the work in time")
    parser.add_argument(
        "--input-mode",
        choices=["paint", "ddl"],
        default="paint",
        help="paint: a natural-language description through Stage 1; ddl: normalized DDL directly through Stage 2/render (batch: each line is one DDL, and a title line is skipped)",
    )
    parser.add_argument("--stage1-model", help="model for both stages; default: the model saved by models")
    parser.add_argument(
        "--history-input",
        help="input text recorded for this work in history when it is saved, in place of the description; the description still draws the work. In batch, the same text is used for every line",
    )
    parser.add_argument("--catalog-id", help="color catalog id (legacy alias)")
    parser.add_argument("--color-catalog", help="server color catalog id for renderer and benchmark tracing")
    parser.add_argument("--canvas-aspect", metavar="ID", help="canvas shape id, one of the ids GET /api/pipeline/canvas-formats lists (for example square, golden, a4, wide); the Server refuses an id it does not know (unknown_canvas_format). With --image: the paper, instead of the one nearest the image")
    parser.add_argument("--render-seed", type=int, help="renderer performance seed for reproducible replay")
    parser.add_argument("--composition-seed", type=int, help="seed for where the marks are placed; without it the placement follows --render-seed")
    # Spelled straight from the server request keys (`sketch_text` -> `--sketch-text`).
    # These layers have always been accepted by /api/paint; the CLI simply never named
    # them, so every run so far took the server default rather than a chosen one.
    parser.add_argument(
        "--sketch",
        action="store_true",
        help="run the sketch before Stage 1: it supplements the extent of place and the seasonal or time-of-day light beside the description; the Server default is off. The Web UI uses the user's saved settings, which are on for a new user, so pass --defaults web (or --sketch) to draw the same way",
    )
    parser.add_argument(
        "--sketch-text",
        help="use this sketch text as it stands instead of asking for one (replay of a saved or hand-edited sketch)",
    )
    parser.add_argument(
        "--route",
        choices=["stages", "read_and_draw"],
        help="how a description is drawn: stages (the Server's default) or read_and_draw (read from the speaker's eye, written as DDL and corrected once beside its drawing; the Web UI's default for a new user, which --defaults web takes); with read_and_draw, --sketch reads the description first and --sketch-text is an edited reading",
    )
    parser.add_argument(
        "--composition",
        choices=["off", "on"],
        help="with --route read_and_draw only: on first decides a composition and laws from the description (and its reading), then writes, measures and corrects the DDL toward them, and chooses its colors before the commit; off (the Server's default) draws read and draw as before. The Web UI's default for a new user is on, which --defaults web takes",
    )
    parser.add_argument(
        "--placement", choices=["numbers", "words"],
        help="with --route read_and_draw: write positions as words with coordinates (default) or numbers alone; words is refused with --route stages (and has no effect with --input-mode ddl), numbers is accepted on both",
    )
    parser.add_argument(
        "--kotei",
        choices=["off", "on"],
        help="with --route read_and_draw only: on gives the writer three words for how a thing is made (scraped, reserved, restated) and says when to use them; off (the Server's default; the Web UI's default for a new user is also off) draws as before",
    )
    parser.add_argument(
        "--wild",
        action="store_true",
        help="remove the amplitude ceiling on the stroke performance for prose or DDL input, letting the renderer swing further",
    )
    parser.add_argument(
        "--limits",
        metavar="KEY=VALUE",
        nargs="+",
        help=(
            "draw prose or DDL under these limits instead of the server's settings, e.g. "
            "--limits max_expanded_primitives=200 max_instructions=32. Each "
            "value is capped at today's setting, so this can only draw less"
        ),
    )
    parser.add_argument(
        "--catalog-mode",
        choices=["fixed", "auto", "random"],
        help="how the color catalog is chosen: fixed (use --color-catalog), auto (the server reads the description and picks), random (draw one other than --color-catalog; it belongs to refinement, not to an ordinary paint)",
    )
    parser.add_argument(
        "--instruction-lang",
        default="auto",
        choices=["auto", "ja", "en"],
        help="language of the instructions (normalized DDL); auto follows the language of the description",
    )
    parser.add_argument(
        "--ui-lang",
        help="your interface language, such as ja or en; used when --instruction-lang is auto and the description does not decide it, and saved with the work",
    )
    parser.add_argument("--save-history", action="store_true", help="add the drawing to the server's history database as a work; without it no work is saved (a paint still counts toward the generation counter)")
    parser.add_argument(
        "--save-artifacts",
        action=argparse.BooleanOptionalAction,
        default=None,
        help="write the output files (SVG, JSON, PNG) to server storage when the work is saved; --no-save-artifacts writes none. Omitted, the server's default (to write them) applies",
    )
    parser.add_argument(
        "--defaults",
        choices=["none", "web"],
        default="none",
        help="none (default): send only the flags you write; web: fill every flag you did not write from your Web drawing defaults (Settings, per input tab; read from GET /api/auth/me), so the work is drawn as the Web would draw it. A flag you write always wins; --route stages gets no --placement, --composition or --kotei, and a child (--parent) gets no --kotei. An older Server that does not return the defaults is refused",
    )
    parser.add_argument(
        "--like",
        metavar="WORK_ID",
        help="fill the flags you did not write from the drawing choices recorded on this saved work, as the Web does when a work is opened (cannot be combined with --defaults web). `inku-cli history show WORK_ID --part draw-options` prints them",
    )
    parser.add_argument("--auto-title", action="store_true", help="give a new saved work a title written from its description (your Web setting auto_title); with --save-history and no --parent. Not sent unless written")
    parser.add_argument("--no-count-generation", action="store_true", help="do not add this drawing to your generation counter. Not sent unless written (the Server counts)")
    parser.add_argument("--display-label", metavar="TEXT", help="a label shown for the saved work in the history, such as a batch number or demo. Not sent unless written")
    parser.add_argument(
        "--note",
        metavar="TEXT",
        help="write this note on the saved work after it is saved (needs --save-history); the star is left as it is. For runs an AI drives from start to finish, such as the `test data` note",
    )
    if not batch:
        parser.add_argument(
            "--composition-form",
            choices=COMPOSITION_FORMS,
            help="draw in this composition form (with --route read_and_draw and --composition on, which --defaults web can supply). Runs the drawing as a pipeline run, as the Web's \"change the composition and laws\" does; not sent unless written",
        )
        parser.add_argument(
            "--main-law",
            choices=COMPOSITION_MAIN_LAWS,
            help="draw under this main law, B1 to B10, B12, B15 or C1 to C6 (same conditions as --composition-form; may be combined with it)",
        )
        parser.add_argument(
            "--thesis",
            metavar="TEXT",
            help="fix the composition by this one sentence of 1 to 400 characters, written by you (same conditions as --composition-form; cannot be combined with --composition-form or --main-law)",
        )
        parser.add_argument("--parent", metavar="WORK_ID", help="draw the work as a child of this saved work (needs --save-history); a parent whose DDL holds the work is refused with 409 description_locked, which is shown as the Server says it")
        parser.add_argument(
            "--derivation-kind",
            choices=["description_edit", "model_comparison", "language_comparison", "canvas_aspect_change"],
            help="with --parent: how the child derives from the parent. Omitted, the Server records description_edit",
        )
    parser.add_argument("--no-progress", action="store_true", help="disable elapsed-time progress animation")
    if batch:
        parser.add_argument(
            "--continue-on-error",
            action="store_true",
            help="keep going when a line fails and list the failures in the summary; without it, the batch stops at the first failure. The exit code is 1 when any line failed",
        )
        parser.add_argument("--summary-json", help="write batch summary JSON to this path (default: OUT_DIR/analysis-summary.json when --out-dir is given)")
        parser.add_argument("--composition-count", type=int, default=1, help="draw N works per description with placement seeds 0 to N-1; overrides --composition-seed when N > 1")
    else:
        parser.add_argument("--full-json", action="store_true", help="print the full paint response")

def command_activity(args: argparse.Namespace) -> int:
    config = load_config()
    client = _configured_client(args, config)
    data, _ = client.request("GET", "/api/pipeline/activity", query={"all_users": "true"} if args.all else None)
    _print_json(data)
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="inku-cli", description="Control an inku API server from the command line")
    subparsers = parser.add_subparsers(dest="command", required=True)

    login = subparsers.add_parser("login", help="log in and store an API session")
    _add_common_server_args(login)
    login.add_argument("--username", "-u", required=True, help="account name to log in as")
    login.add_argument("--password", "-p", help="account password; if omitted, it is asked for without echoing")
    login.set_defaults(func=command_login)

    logout = subparsers.add_parser("logout", help="log out and remove the stored config file (session and saved CLI settings)")
    _add_common_server_args(logout)
    logout.set_defaults(func=command_logout)

    me = subparsers.add_parser("me", help="show the current logged-in user")
    _add_common_server_args(me)
    me.set_defaults(func=command_me)

    activity = subparsers.add_parser("activity", help="show pipeline executions, batches and render slots")
    _add_common_server_args(activity)
    activity.add_argument("--all", action="store_true", help="show all users and render-slot count (administrator only)")
    activity.set_defaults(func=command_activity)

    models = subparsers.add_parser("models", help="show or set CLI default LLM and Vision models (the saved model is used by paint and batch, and its Vision model by paint --image and colophon; other commands take a flag or the Server's default)")
    _add_common_server_args(models)
    models.add_argument("--stage1-model", help="save the default model, used for Stage 1 and Stage 2 by paint and batch (inspect names its models with --models; other commands take a flag or the Server's default). Checked with the Server first: an unreadable reference or an unknown provider is not saved, and a model missing from the list is saved with a warning")
    models.add_argument("--vision-model", help="save the default Vision model, used by paint --image and colophon when --vision-model is not written (without one, the Server uses your Vision model from the Web settings). Checked with the Server as --stage1-model is")
    models.add_argument("--color-catalog", help="save the default server color catalog (used by paint, batch, render-score without --from-work, analyze --replay, and inspect with paint flags)")
    models.add_argument("--list", action="store_true", help="also print the models this Server offers you (provider:model, and whether it can be used now), from GET /api/models")
    models.add_argument("--purpose", choices=sorted(_MODEL_PURPOSE_CATALOGS), help="with --list: show one of the two selections, which share the same published models")
    models.set_defaults(func=command_models)

    paint = subparsers.add_parser("paint", help="generate one drawing")
    _add_paint_args(paint)
    paint.set_defaults(func=command_paint)

    batch = subparsers.add_parser("batch", help="generate drawings from a prompt list")
    _add_paint_args(batch, batch=True)
    batch.set_defaults(func=command_batch)

    contact_sheet = subparsers.add_parser("contact-sheet", help="create a contact sheet from PNG files in a directory")
    contact_sheet.add_argument("input_dir", help="directory containing PNG outputs")
    contact_sheet.add_argument("--output", "-o", help="output PNG path (default: INPUT_DIR/contact-sheet.png)")
    contact_sheet.add_argument("--columns", type=int, default=5, help="thumbnails per row, at least 1 (default: 5)")
    contact_sheet.add_argument("--thumb-size", type=int, default=220, help="width and height of each thumbnail box in pixels, at least 64 (default: 220)")
    contact_sheet.add_argument(
        "--order",
        choices=["name", "similarity"],
        default="name",
        help="name sorts by file name; similarity starts with the first by name and puts next the picture whose composition is nearest to the last one, read from the Score JSON in INPUT_DIR (default: name)",
    )
    contact_sheet.set_defaults(func=command_contact_sheet)

    rasterize = subparsers.add_parser("rasterize", help="rasterize a directory of SVG files to PNG")
    rasterize.add_argument("--in", dest="input_dir", required=True, help="directory to read .svg files from")
    rasterize.add_argument("--out", dest="output_dir", required=True, help="directory to write .png files to, created if absent")
    rasterize.add_argument("--width", type=int, help="render at this pixel width instead of the width each SVG declares")
    rasterize.add_argument("--workers", type=int, default=1, help="rasterize this many files at once; each file still gets its own process")
    rasterize.set_defaults(func=command_rasterize)

    measure_raster = subparsers.add_parser(
        "measure-raster",
        help="count the ink of PNG files at the width they already have",
        description=(
            "Count every PNG in a directory at the width it already has; it is never "
            "shrunk before counting. Shrinking blends thin marks into the paper, so a "
            "change that thins the marks would read as no change and a change that "
            "thickens them as larger than it is. There is no width or scale flag: to "
            "read a record made at another width, burn at that width with `rasterize "
            "--width` and count the result."
        ),
    )
    measure_raster.add_argument("--in", dest="input_dir", required=True, help="directory to read .png files from")
    measure_raster.add_argument(
        "--out",
        dest="output",
        help="JSON report path (default: INPUT_DIR/raster-metrics.json)",
    )
    # No width, scale or shrink flag, and none may be added: a picture is
    # measured at the width it was burned at, and the width is chosen when it is
    # burned (`rasterize --width`), never when it is counted. Reading an older
    # record at 380px means burning at 380px first.
    measure_raster.set_defaults(func=command_measure_raster)

    analyze = subparsers.add_parser("analyze", help="analyze generated PNG/JSON outputs")
    _add_common_server_args(analyze)
    analyze.add_argument("input_dir", nargs="?", help="directory containing PNG and JSON outputs")
    analyze.add_argument("--diversity", action="store_true", help="compute diversity metrics and write diversity-summary.json")
    analyze.add_argument("--census", action="store_true", help="report frequent mechanical motif signatures with thumbnail examples; with --diversity too, only the census runs")
    analyze.add_argument("--history", action="store_true", help="run --census over the current user history instead of a directory")
    analyze.add_argument(
        "--output",
        "-o",
        help="summary JSON path (default: INPUT_DIR/diversity-summary.json with --diversity, INPUT_DIR/motif-census.json with --census; with --census --history it is written only when given)",
    )
    analyze.add_argument("--replay", type=int, default=0, help="render each sampled score 2N times (N must be at least 2; smaller values skip replay; needs a signed-in session): N varying composition_seed (composition_distance) and N varying render_seed (performance_distance), each pinning the other seed at 1. Needs Pillow and the inku_render core wheel")
    analyze.add_argument("--replay-limit", type=int, default=5, help="maximum score artifacts to replay")
    analyze.add_argument("--canvas-aspect", choices=CANVAS_ASPECTS, default="square", help="canvas shape for the --replay renders (default: square)")
    analyze.add_argument("--catalog-id", help="color catalog id (legacy alias)")
    analyze.add_argument("--color-catalog", help="server color catalog id for replay rendering")
    analyze.set_defaults(func=command_analyze)

    ddl_compare = subparsers.add_parser("ddl-compare", help="compare normalized DDL artifacts side by side")
    ddl_compare.add_argument("input_dirs", nargs="+", help="two or more artifact directories")
    ddl_compare.add_argument("--output", "-o", help="report JSON path (default: ddl-comparison.json in the current directory)")
    ddl_compare.set_defaults(func=command_ddl_compare)

    reposition = subparsers.add_parser("reposition", help="place quoted phrases again in a child work")
    _add_common_server_args(reposition)
    reposition.add_argument("work_id", help="the saved work (history id)")
    reposition.add_argument("--index", action="append", type=int, help="zero-based phrase index, repeatable (default: all)")
    reposition.add_argument("--model", help="drawing model to use for placement")
    reposition.set_defaults(func=command_reposition)

    ddl_export = subparsers.add_parser(
        "ddl-export",
        help="export a saved work's DDL with the plugin definitions it names (read back with paint --input-mode ddl --file)",
    )
    _add_common_server_args(ddl_export)
    ddl_export.add_argument("work_id", help="the saved work (history id)")
    ddl_export.add_argument("--output", "-o", help="write the export to this file instead of standard output, and print its path and the number of definitions")
    ddl_export.set_defaults(func=command_ddl_export)

    render_score = subparsers.add_parser("render-score", help="render a Score JSON object without Stage 1 or Stage 2")
    _add_common_server_args(render_score)
    render_score.add_argument("score", nargs="?", help="Score JSON text")
    render_score.add_argument("--file", "-f", help="read Score JSON from a file, or '-'")
    render_score.add_argument(
        "--ddl-text",
        help="attach DDL provenance to the request; the saved Score is rendered as-is, without DDL-driven repair",
    )
    render_score.add_argument(
        "--ddl-file",
        metavar="PATH",
        help="read DDL provenance from a file, or '-' for standard input; does not repair the Score",
    )
    render_score.add_argument("--out-dir", "-o", help="directory for JSON/SVG/PNG outputs")
    render_score.add_argument("--prefix", help="output filename prefix")
    render_score.add_argument("--png", action="store_true", help="also render PNG output when --out-dir is set")
    render_score.add_argument("--svg-profile", choices=SVG_PROFILES, default="display", help="SVG output profile for saved files; editable targets SVG-native editors, compat is a filter-free flat vector fallback, live keeps editable's groups with the display appearance for performing the work in time")
    render_score.add_argument("--canvas-aspect", help="canvas shape id, such as square, a4 or wide (default: the Score's own paper; with --from-work, the paper the work was drawn on)")
    render_score.add_argument("--wild", action="store_true", help="unleash the stroke performance (removes the amplitude ceiling). Not sent unless written (the Server's default is off); without it, a work drawn wild is drawn with the ceiling, with --from-work too")
    render_score.add_argument("--render-seed", type=int, help="renderer performance seed for reproducible replay")
    render_score.add_argument("--composition-seed", type=int, help="seed for where the marks are placed; without it the placement follows --render-seed")
    render_score.add_argument("--catalog-id", help="color catalog id (legacy alias)")
    render_score.add_argument("--color-catalog", help="server color catalog id")
    render_score.add_argument(
        "--from-work",
        metavar="WORK_ID",
        help="draw in the colors that work was drawn in, not in today's definition of its catalog; a renamed or retired catalog still draws. Not with --color-catalog or --catalog-id",
    )
    render_score.add_argument(
        "--limits",
        metavar="KEY=VALUE",
        nargs="+",
        help=(
            "draw under these limits instead of the server's settings, e.g. "
            "--limits represented_count_max=60 max_expanded_primitives=200. Each "
            "value is capped at today's setting, so this can only draw less; "
            "with --from-work it drops all of the work's own recorded limits, and the ones you leave out take their defaults"
        ),
    )
    render_score.add_argument("--full-json", action="store_true", help="print SVG and Score as well")
    render_score.set_defaults(func=command_render_score)

    replay = subparsers.add_parser(
        "replay",
        help="draw a saved work again with today's engine and compare it with the saved picture, as the web's Replay does",
    )
    _add_common_server_args(replay)
    replay.add_argument("work_id", help="the saved work (history id)")
    replay.add_argument("--out-dir", "-o", help="directory for <prefix>-saved.svg and the <prefix>-replay JSON/SVG/PNG")
    replay.add_argument("--prefix", help="output filename prefix (default: replay)")
    replay.add_argument("--png", action="store_true", help="also render the replay as PNG when --out-dir is set")
    replay.add_argument(
        "--save-child",
        action="store_true",
        help="save the replay as the work's child, as the web's \"save the redraw as a child\" does; it does not count as a generation",
    )
    replay.add_argument("--full-json", action="store_true", help="print SVG and Score as well")
    replay.set_defaults(func=command_replay)

    render_local = subparsers.add_parser(
        "render-local",
        help="test a checkout's core by rendering Score locally, without a server",
        description=(
            "Testing tool: build the chosen checkout's core offline and render SVG "
            "without contacting a server. Build output goes under that checkout's core/target. The pinned Rust toolchain and dependencies "
            "must already be installed. Print output paths, hashes, timings and "
            "core provenance as JSON."
        ),
    )
    local_input = render_local.add_mutually_exclusive_group(required=True)
    local_input.add_argument("--from-work-file", metavar="PATH", help="history-export item JSON; inherit recorded conditions and compare its saved SVG")
    local_input.add_argument("--file", "-f", metavar="PATH", help="read Score JSON from this file")
    render_local.add_argument("--core-root", metavar="PATH", help="product checkout or git-archive directory (default: the checkout containing this CLI)")
    render_local.add_argument("--output", "-o", metavar="SVG_PATH", required=True, help="write the rendered SVG here")
    render_local.add_argument("--color-map", metavar="PATH", help="JSON object mapping color names to hex values; defaults to the work's map or core's defaults")
    render_local.add_argument("--catalog-id", help="catalog identity recorded in the render options; does not fetch a catalog")
    render_local.add_argument("--render-seed", type=int, help="renderer performance seed; inherits the work's seed")
    render_local.add_argument("--composition-seed", type=int, help="placement seed; defaults to following the performance seed")
    render_local.add_argument("--canvas-aspect", help="core canvas registry id; inherits the work's performed aspect, otherwise square")
    render_local.add_argument("--canvas-height", type=int, help="canvas height in pixels; default: the selected checkout's base canvas height (1000 today); with --from-work-file and no --canvas-aspect, the saved SVG size is inherited unless this is given")
    render_local.add_argument("--svg-profile", choices=SVG_PROFILES, help="SVG output profile; inherits the work's profile, otherwise display")
    render_local.add_argument("--wild", action=argparse.BooleanOptionalAction, default=None, help="wild performance; inherits the work, otherwise disabled")
    render_local.add_argument("--limits", metavar="KEY=VALUE", nargs="+", help="replay caps: max_expanded_primitives, max_expanded_per_instruction, max_instructions, schema_count_max; bounded by the Score's resource policy")
    render_local.add_argument("--png", metavar="PNG_PATH", help="also rasterize with the same core and write PNG here")
    render_local.add_argument("--compare-svg", metavar="PATH", help="also compare bytes with this SVG file")
    render_local.set_defaults(func=command_render_local)

    demo = subparsers.add_parser("demo-instruction", help="generate one demo prompt from a seed phrase")
    _add_common_server_args(demo)
    demo.add_argument("seed_phrase", help="phrase the demo prompt is generated from")
    demo.add_argument("--model", help="model that writes the demo prompt (default: the server's Stage 1 model)")
    demo.add_argument(
        "--instruction-lang",
        default="auto",
        choices=["auto", "ja", "en"],
        help="language of the instruction: auto (from the seed phrase, else --ui-lang), ja or en (default: auto)",
    )
    demo.add_argument("--ui-lang", help="your interface language, such as ja or en; the fallback for auto when the seed phrase does not decide it")
    demo.set_defaults(func=command_demo_instruction)

    history = subparsers.add_parser("history", help="list history items")
    _add_common_server_args(history)
    history.add_argument("--offset", type=int, default=0, help="works to skip before the first one listed (default: 0)")
    history.add_argument("--limit", type=int, default=20, help="works to list, from 1 to 100 (default: 20)")
    history.add_argument("--query", "-q", help="text to search the works for, up to 200 characters")
    history.add_argument("--starred", action="store_true", help="list only starred works")
    history.add_argument("--for-revision", action="store_true", help="list only works marked for revision")
    history.add_argument(
        "--for-share",
        action="store_true",
        help="list only the works whose owner opened them to an organisation group",
    )
    history.add_argument(
        "--no-svg",
        action="store_true",
        help="leave each work's drawing out of the listing; the items come back with svg empty",
    )
    history.add_argument(
        "--batch-run-id",
        dest="list_batch_run_id",
        metavar="ID",
        help="list only your own works of this batch run (the batch summary prints its batch_run_id)",
    )
    history.add_argument(
        "--trashed",
        dest="list_trashed",
        action="store_true",
        help="list the works in the trash instead of the live works",
    )
    history.add_argument(
        "--model",
        dest="list_model",
        action="append",
        metavar="MODEL",
        help="list only the works whose instruction or drawing step used this model, written as the work recorded it (e.g. chatgpt:gpt-6.2-sol); repeat the flag for several, a work that used any of them is listed",
    )
    history.set_defaults(func=command_history, history_action=None)

    # Optional on purpose (no `required=True`): `history` was a flat listing
    # command long before it had subcommands, and `inku-cli history --limit 20`
    # has to keep working exactly as it did.
    history_sub = history.add_subparsers(dest="history_action")

    history_share = history_sub.add_parser(
        "share", help="let another member see or change one work"
    )
    history_share.add_argument("item_id", help="the work to share")
    share_target = history_share.add_mutually_exclusive_group(required=True)
    share_target.add_argument("--to-user", help="user ID to share it with")
    share_target.add_argument("--to-group", help="organisation group ID to share it with")
    history_share.add_argument(
        "--permission",
        choices=("read", "write"),
        default="read",
        help="read lets them open it; write also lets them star, note, title, mark for refinement, trash and delete it",
    )

    history_unshare = history_sub.add_parser(
        "unshare", help="take one member's access to a work away again"
    )
    history_unshare.add_argument("item_id", help="the work to stop sharing")
    unshare_target = history_unshare.add_mutually_exclusive_group(required=True)
    unshare_target.add_argument("--to-user", help="user ID to remove")
    unshare_target.add_argument("--to-group", help="organisation group ID to remove")

    history_acl = history_sub.add_parser("acl", help="show who else may see or change one work")
    history_acl.add_argument("item_id", help="the work to inspect")

    history_peers = history_sub.add_parser(
        "peers", help="list the members of your own organisation, to share a work with"
    )

    history_state = history_sub.add_parser(
        "state",
        help="how many works there are and which is newest, without sending any of them",
    )
    history_state.add_argument(
        "--bytes",
        action="store_true",
        help="wrap the answer in the size of the response it arrived in, to check it stays small",
    )
    history_state.set_defaults(func=command_history_state)

    history_show = history_sub.add_parser(
        "show",
        help="print one work's description, DDL and JSON Score, named by its UUID",
    )
    history_show.add_argument(
        "item_id",
        help="the work's UUID, or its first characters (the first 8 are shown in the web history); an ambiguous prefix is refused",
    )
    history_show.add_argument(
        "--part",
        choices=("all", "description", "ddl", "score", "draw-options", "caption"),
        default="all",
        help="all prints one JSON object with id, at, description, ddl, score and draw_options (default); "
        "description and ddl print that text alone; score prints the JSON Score alone; "
        "draw-options prints the drawing choices recorded on the work (null for a choice it did not record). "
        "caption prints the title, description and drawing details for a caption as JSON",
    )
    history_show.set_defaults(func=command_history_show)

    history_mark = history_sub.add_parser(
        "mark",
        help="star, note, mark for revision, title or share one work, named by its UUID",
    )
    history_mark.add_argument("item_id", help="the work's UUID, or its first characters; an ambiguous prefix is refused")
    history_mark.add_argument("--star", action=argparse.BooleanOptionalAction, default=None, help="star the work (--no-star removes the star). Omitted, the star is left as it is, also when --note is given")
    history_mark.add_argument("--note", help="the work's note, up to 240 characters (the rest is cut off); an empty string clears it. For works an AI drew from start to finish, such as the `test data` note")
    history_mark.add_argument("--for-revision", action=argparse.BooleanOptionalAction, default=None, help="mark the work for revision (--no-for-revision clears it)")
    history_mark.add_argument("--title", help="the work's title, one line of up to 100 characters; an empty string removes it")
    history_mark.add_argument("--for-share", action=argparse.BooleanOptionalAction, default=None, help="open the work to a user group (--no-for-share closes it)")
    history_mark.add_argument("--share-group-id", help="with --for-share: the user group to open it to (default: the one the work has, or your own)")
    history_mark.set_defaults(func=command_history_mark)

    for action, summary in (("trash", "move works to the trash"), ("restore", "move trashed works back to the history")):
        history_bin = history_sub.add_parser(action, help=f"{summary}, named by their full UUIDs")
        history_bin.add_argument("item_ids", nargs="+", metavar="WORK_ID", help="full UUIDs; ids the Server does not find for you are skipped and not counted. Deleting for good stays with `api`")
        history_bin.set_defaults(func=command_history_trash)

    history_png = history_sub.add_parser(
        "png",
        help="write one work's drawing alone as a PNG to look at, named by its UUID",
    )
    history_png.add_argument(
        "item_id",
        help="the work's UUID, or its first characters (the first 8 are shown in the web history); an ambiguous prefix is refused",
    )
    history_png.add_argument(
        "--out",
        "-o",
        required=True,
        help="destination PNG path, or a directory to write <UUID>.png inside",
    )
    history_png.add_argument(
        "--size",
        type=int,
        default=1024,
        help="pixels on the longer side, at least 64 (default: 1024)",
    )
    _add_watermark_args(history_png)
    history_png.set_defaults(func=command_history_png)

    # No _add_common_server_args here: `history` itself already carries them,
    # so the server flags go before the subcommand, as they do for `user`,
    # `group` and `lineage`.
    for parser_ in (history_share, history_unshare, history_acl, history_peers):
        parser_.set_defaults(func=command_history_share)

    unread_words = subparsers.add_parser("unread-words", help="report words the interpreter could not confidently read")
    _add_common_server_args(unread_words)
    unread_words.add_argument("--all", dest="all_users", action="store_true", help="admin-only aggregate across users")
    unread_words.add_argument("--all-pages", action="store_true", help="fetch all pages of the current user's unread words; requires server pagination support; not with --all")
    unread_words.add_argument("--limit", type=int, default=100, help="entries to list, from 1 to 500 (default: 100); with --all, up to 2000")
    unread_words.set_defaults(func=command_unread_words)

    history_export = subparsers.add_parser("history-export", help="export history items by hash for benchmark review")
    _add_common_server_args(history_export)
    history_export.add_argument("hashes", nargs="*", help="individual history hash suffixes (4 or more characters recommended; a shorter one is refused when it is ambiguous)")
    history_export.add_argument("--from", dest="from_hash", help="start hash suffix for an inclusive history-order range; written together with --to")
    history_export.add_argument("--to", dest="to_hash", help="end hash suffix for an inclusive history-order range; written together with --from")
    history_export.add_argument("--out-dir", "-o", required=True, help="output directory: contact-sheet.png, summary.json and, in items/, each work's JSON, SVG and PNG. The .json, .svg and .png files already in items/ are deleted first")
    history_export.add_argument("--columns", type=int, default=5, help="thumbnails per row, at least 1 (default: 5)")
    history_export.add_argument("--thumb-size", type=int, default=220, help="width and height of each thumbnail box in pixels, at least 64 (default: 220)")
    history_export.add_argument("--query", "-q", help="filter history before resolving hashes")
    history_export.add_argument("--starred", action="store_true", help="filter history to starred items before resolving hashes")
    history_export.add_argument(
        "--for-revision",
        action="store_true",
        help="filter history to items marked for revision before resolving hashes",
    )
    history_export.add_argument(
        "--for-share",
        action="store_true",
        help="filter history to items opened to an organisation group before resolving hashes",
    )
    history_export.set_defaults(func=command_history_export)

    export_card = subparsers.add_parser(
        "export-card",
        help="write one work as a shareable card: the picture in its own shape, with the headnote and seal under it",
    )
    _add_common_server_args(export_card)
    export_card.add_argument("work", metavar="HASH_OR_UUID", help="history hash suffix of the work (4 or more characters recommended; a shorter one is refused when it is ambiguous), or its full UUID")
    export_card.add_argument(
        "--out",
        "-o",
        required=True,
        help="destination PNG path, or a directory to name the file inside",
    )
    export_card.add_argument(
        "--no-seal",
        action="store_true",
        help="leave the small `inku` mark off the sheet; it is printed by default",
    )
    export_card.add_argument(
        "--include-title",
        action="store_true",
        help="include the work's title above the headnote when present (off by default)",
    )
    export_card.add_argument(
        "--include-date",
        action="store_true",
        help="include the work's date in the card footer metadata (off by default)",
    )
    export_card.add_argument(
        "--include-model",
        action="store_true",
        help="include the model name in the card footer metadata (off by default)",
    )
    _add_watermark_args(export_card)
    export_card.set_defaults(func=command_export_card)

    animation = subparsers.add_parser("export-animation", help="animate one work line by line or several works in order")
    _add_common_server_args(animation)
    animation.add_argument("work_ids", nargs="+", metavar="WORK_ID", help="distinct work UUIDs or unique prefixes, in playback order")
    animation.add_argument("-o", "--out", required=True, metavar="PATH", help="output file")
    animation.add_argument("--format", choices=("gif", "apng"), help="default from .gif, .png or .apng")
    animation.add_argument("--height", type=int, metavar="PX", help="frame height in pixels (64 to 12000)")
    animation.add_argument("--hold", type=float, metavar="SECONDS", help="time per frame (0.1 to 30 seconds)")
    animation.add_argument("--pattern", choices=("cut", "crossfade", "fade_white", "slide"), help="transition between works (several works only)")
    animation.add_argument("--no-ddl", action="store_true", help="hide the DDL (one work only)")
    animation.add_argument("--replay", choices=("restart", "reverse", "once"), help="playback mode (one work only)")
    animation.set_defaults(func=command_export_animation)

    watermark_inspect = subparsers.add_parser(
        "watermark-inspect",
        help="read and verify the inku electronic watermark embedded in an SVG or PNG file (up to 64 MiB; needs the inku_render core wheel)",
    )
    watermark_inspect.add_argument("path", help="path to an SVG or PNG file")
    watermark_inspect.set_defaults(func=command_watermark_inspect)

    api_command = subparsers.add_parser(
        "api",
        help="call any public inku HTTP API endpoint with the stored session",
    )
    _add_common_server_args(api_command)
    api_command.add_argument(
        "method",
        type=str.upper,
        choices=["GET", "POST", "PUT", "PATCH", "DELETE"],
        help="HTTP method: GET, POST, PUT, PATCH or DELETE (case does not matter)",
    )
    api_command.add_argument("path", help="relative endpoint path, for example /api/lineage/NODE_ID")
    api_command.add_argument("--data", help="JSON request body")
    api_command.add_argument("--file", "-f", help="read JSON request body from a UTF-8 file, or '-'")
    api_command.add_argument("--query", action="append", default=[], metavar="KEY=VALUE", help="query-string parameter as KEY=VALUE; repeat for more")
    api_command.add_argument("--header", action="append", default=[], metavar="KEY=VALUE", help="request header as KEY=VALUE; repeat for more")
    api_command.add_argument("--no-auth", action="store_true", help="omit the stored session for public endpoints")
    api_command.add_argument("--output", "-o", help="write the raw response body to a file")
    api_command.set_defaults(func=command_api)

    plugin_cmd = subparsers.add_parser("plugin", help="inspect and validate DDL plugin packages")
    _add_common_server_args(plugin_cmd)
    plugin_sub = plugin_cmd.add_subparsers(dest="plugin_action", required=True)
    plugin_sub.add_parser("list", help="list loaded and rejected plugin packages")
    plugin_validate = plugin_sub.add_parser("validate", help="validate a local v2 plugin package on the server")
    plugin_validate.add_argument("file", help="UTF-8 package.json or package zip")
    plugin_preview = plugin_sub.add_parser(
        "preview",
        help="draw a local plugin file's words without installing them",
        description=(
            "Draw a v2 plugin package (JSON or zip), a single v2 definition or a v2 DDL export "
            "through /api/compose with its definitions imported for the drawing only, as loading an "
            "export file does. Without --ddl each word's example in --lang is drawn (an export file's "
            "own DDL for an export). Each drawing is written as SVG, with index.html beside them."
        ),
    )
    plugin_preview.add_argument("file", help="package.json, package zip, a definition JSON or a DDL export JSON")
    plugin_preview.add_argument("--ddl", help="DDL to draw instead of the examples")
    plugin_preview.add_argument("--ddl-file", help="read the DDL to draw from a UTF-8 file, or '-'")
    plugin_preview.add_argument("--before", help="DDL put before each drawing's DDL, such as a ground (和紙。)")
    plugin_preview.add_argument("--lang", choices=["ja", "en"], default="ja", help="language of the examples and notes (default: ja)")
    plugin_preview.add_argument(
        "--seed", type=int, action="append", metavar="SEED",
        help="composition seed; repeat for more (default: 1 2 3 4)",
    )
    plugin_preview.add_argument("--out-dir", default="plugin-preview", help="directory for the SVGs and index.html (default: plugin-preview)")
    plugin_preview.add_argument("--png", action="store_true", help="also write each drawing as PNG")
    plugin_preview.add_argument("--canvas-aspect", help="canvas aspect id for the drawings")
    plugin_preview.add_argument("--color-catalog", help="color catalog id for the drawings")
    plugin_preview.add_argument("--strict", action="store_true", help="also exit 1 when any drawing reports diagnostics (a drawing that cannot be made always does)")
    plugin_cmd.set_defaults(func=command_plugin)

    reference_cmd = subparsers.add_parser(
        "reference", help="dump implementation vocabulary and constant tables (read-only mirror)"
    )
    _add_common_server_args(reference_cmd)
    reference_format = reference_cmd.add_mutually_exclusive_group()
    reference_format.add_argument("--md", action="store_true", help="Markdown output (default)")
    reference_format.add_argument("--json", action="store_true", help="JSON output")
    reference_cmd.add_argument("--output", "-o", help="write to FILE instead of stdout")
    reference_cmd.set_defaults(func=command_reference)

    version_cmd = subparsers.add_parser("version", help="show CLI and server version/build information")
    _add_common_server_args(version_cmd)
    version_cmd.set_defaults(func=command_version)

    onpu = subparsers.add_parser("onpu", help="export a saved work's Onpu JSON")
    _add_common_server_args(onpu)
    onpu.add_argument("--work", required=True, help="saved work ID, in full")
    onpu.add_argument("--out", required=True, help="destination JSON file")
    onpu.set_defaults(func=command_onpu)

    workpack = subparsers.add_parser("workpack", help="export, preview or import a work pack")
    _add_common_server_args(workpack)
    workpack_sub = workpack.add_subparsers(dest="workpack_action", required=True)
    workpack_export = workpack_sub.add_parser("export", help="export works to a work pack")
    workpack_export.add_argument("work_ids", nargs="+", metavar="WORK_ID", help="work IDs or unique prefixes")
    workpack_export.add_argument("--out", "-o", required=True, help="destination file or directory")
    workpack_export.set_defaults(func=command_workpack_export)
    for action in ("plan", "import"):
        upload = workpack_sub.add_parser(action, help="preview an import" if action == "plan" else "import a work pack")
        upload.add_argument("file", metavar="FILE", help="work pack to upload")
        upload.set_defaults(func=command_workpack_upload)

    # lineage
    lineage = subparsers.add_parser("lineage", help="show or control the lineage of a work")
    _add_common_server_args(lineage)
    lineage_sub = lineage.add_subparsers(dest="lineage_cmd", required=True)
    
    lineage_show = lineage_sub.add_parser("show", help="show lineage nodes and the first eight characters of visible work IDs")
    lineage_show.add_argument("item_id", help="work ID (or its first characters) or lineage node ID")
    lineage_show.add_argument("--depth", type=int, default=2, help="descendant search depth")
    lineage_show.add_argument("--limit", type=int, default=200, help="largest number of lineage nodes to read, 1 to 200, counted outward from the work's node and including it (default 200)")
    lineage_show.add_argument("--json", action="store_true", help="output raw JSON")
    
    lineage_show.set_defaults(func=command_lineage)

    colophon = subparsers.add_parser("colophon", help="recite one root-to-target lineage branch as an append-only reading")
    _add_common_server_args(colophon)
    colophon.add_argument("target", help="history item ID or lineage node ID")
    colophon.add_argument("--vision-model", help="Vision reader model (defaults to CLI/server Vision setting)")
    colophon.add_argument("--model", help="compatibility alias for --vision-model")
    colophon.add_argument("--language", choices=("ja", "en"), default="ja", help="language of the colophon text: ja (default) or en")
    colophon.add_argument("--dry-run", action="store_true", help="generate and print without saving")
    colophon.add_argument("--json", action="store_true", help="print the complete response as JSON")
    colophon.add_argument("--output", "-o", help="also write the recitation body to a UTF-8 file")
    colophon.set_defaults(func=command_colophon)

    # execution: take up a run that stopped for the author
    execution = subparsers.add_parser(
        "execution",
        help="continue a run after a 409 from paint or batch, or a render capacity 503 with an execution ID",
    )
    _add_common_server_args(execution)
    execution_sub = execution.add_subparsers(dest="execution_action", required=True)

    def add_execution_command(name: str, help_text: str, *, by_variation: bool = False) -> argparse.ArgumentParser:
        command = execution_sub.add_parser(name, help=help_text)
        if by_variation:
            command.add_argument("variation_id", help="the run's variation_id (printed with a 409 or a resumable 503)")
        else:
            command.add_argument("execution_id", help="the run's execution_id (printed with a 409 or a resumable 503)")
        command.add_argument("--wait", action="store_true", help="after the command, poll until the run is no longer busy and print that view")
        command.set_defaults(func=command_execution)
        return command

    add_execution_command("show", "print the run's view: phase, authority.revision, the proposal and its proposal_digest, the result", by_variation=True)
    execution_approve = add_execution_command("approve", "adopt the proposed patch")
    execution_approve.add_argument("--revision", required=True, help="authority.revision you read, kept as the decimal string")
    execution_approve.add_argument("--digest", required=True, help="the proposal's proposal_digest you read")
    execution_decline = add_execution_command("decline", "decline the proposed patch and keep the DDL as it is")
    execution_decline.add_argument("--digest", required=True, help="the proposal's proposal_digest you read")
    execution_edit = add_execution_command("edit", "commit a DDL you edited; a changed run may start a new variation, which the printed view names")
    execution_edit.add_argument("--revision", required=True, help="authority.revision you read, kept as the decimal string")
    execution_edit.add_argument("--file", required=True, help="the whole DDL as UTF-8 text, or '-'")
    add_execution_command("perform", "draw the saved score (when the view is score_ready with a delivery)")
    add_execution_command("cancel", "cancel the run")

    # refine
    refine = subparsers.add_parser("refine", help="refine an existing work")
    _add_common_server_args(refine)
    refine_sub = refine.add_subparsers(dest="refine_cmd", required=True, metavar="{perform,save}")

    def add_refine_perform_arguments(command: argparse.ArgumentParser) -> None:
        command.add_argument("item_id", help="target history item ID to refine")
        command.add_argument(
            "--kind",
            choices=("layout", "color", "arrangement", "ground", "tool", "fit"),
            required=True,
            help="what to change: layout (placement seed), color (another catalog), arrangement (another arrangement of the work's colors; --index, --list), ground (another ground; --material, --list), tool (the tools of the sentences; --mode, --tool, --all-tools, --index, --list), fit (fit the work onto another paper; --canvas-aspect). The last four are drawn by the Server from the saved work and saved with the derivation record it returns",
        )
        command.add_argument("--index", type=int, help="with --kind arrangement: the arrangement's index in the plan (default: the first; stable between calls). With --kind tool: which of the plan's tool changes (default: the first) -- but the Server plans tool changes with a new seed at every call, so the same --index is another change each time; look with --list and pass the tools you saw with --tool IDX=WORD")
        command.add_argument("--list", action="store_true", help="with --kind arrangement, ground or tool: print the Server's plan and draw nothing")
        command.add_argument("--material", help="with --kind ground: the ground to draw on, as --list names it")
        command.add_argument("--mode", choices=("uniform", "per_sentence"), help="with --kind tool: uniform (one tool for every sentence, default) or per_sentence")
        command.add_argument("--all-tools", metavar="WORD", help="with --kind tool: use one tool for every sentence by key, Japanese or English name. Incompatible with --tool, --index, --mode per_sentence and --list")
        command.add_argument("--tool", action="append", metavar="IDX=WORD", help="with --kind tool: the tool word for the sentence at instruction index IDX, repeatable; without --tool or --all-tools the plan's change is used")
        command.add_argument("--canvas-aspect", metavar="ID", help="with --kind fit, which needs it: the paper to fit the work into")
        command.add_argument("--wild", action="store_true", help="with --kind arrangement, ground or tool: remove the amplitude ceiling of the stroke performance. Not sent unless written (the Server's default is off, also for a work drawn wild); the saved child is drawn again with the same choice")
        command.add_argument("--save-history", action="store_true", default=True, help="automatically save the result to history")
        command.add_argument("--no-save", dest="save_history", action="store_false", help="do not save the result to history")
        command.add_argument("-o", "--out-dir", help="save outputs (svg/json) to this directory")
        command.add_argument("--png", action="store_true", help="also write a PNG to --out-dir; without --out-dir it does nothing")
        command.set_defaults(func=command_refine)

    refine_perform = refine_sub.add_parser("perform", help="perform a refinement from an existing work")
    add_refine_perform_arguments(refine_perform)
    refine_save = refine_sub.add_parser("save", help="save a candidate score into history connected to a parent")
    refine_save.add_argument("parent_node_id", help="parent lineage node ID")
    refine_save.add_argument("--kind", choices=("layout", "color"), required=True, help="derivation kind: layout or color. arrangement, ground, tool and fit need the derivation record the Server returns when it draws them, so `refine perform --kind` saves those")
    refine_save.add_argument("--file", required=True, help="path to Score JSON file")
    refine_save.add_argument("--svg-file", help="path to SVG file")
    refine_save.add_argument("--input-text", required=True, help="original user text")
    refine_save.add_argument("--ddl-text", help="normalized DDL text")

    refine_save.set_defaults(func=command_refine)

    # inspect
    inspect_cmd = subparsers.add_parser("inspect", help="run several models one after another on the same description and compare their DDL and drawings")
    _add_common_server_args(inspect_cmd)
    inspect_cmd.add_argument("text", help="input text to translate and draw")
    inspect_cmd.add_argument("--models", required=True, help="comma-separated list of models to inspect")
    inspect_cmd.add_argument("-o", "--out-dir", required=True, help="directory to save comparison files")
    inspect_cmd.add_argument("--png", action="store_true", help="generate PNG renderings")
    # The same flags as paint, so the comparison can be made under the conditions of a real drawing.
    # Without any of them the request is the one inspect has always sent.
    _copy_paint_flags(inspect_cmd, INSPECT_PAINT_FLAGS)
    inspect_cmd.set_defaults(func=command_inspect)

    # review
    review = subparsers.add_parser("review", help="submit unread-word feedback")
    _add_common_server_args(review)
    review_sub = review.add_subparsers(dest="review_cmd", required=True)
    
    review_unread = review_sub.add_parser("unread", help="submit an unread word feedback to server")
    review_unread.add_argument("word", help="the word that failed interpretation")
    review_unread.add_argument("--context", required=True, help="surrounding sentence or prompt context")
    
    review_unread.set_defaults(func=command_review)

    # user
    user_cmd = subparsers.add_parser("user", help="manage user accounts")
    _add_common_server_args(user_cmd)
    user_sub = user_cmd.add_subparsers(dest="user_action", required=True)

    user_list = user_sub.add_parser("list", help="list user accounts")

    user_create = user_sub.add_parser("create", help="create a user account")
    user_create.add_argument("username", help="new username")
    user_create.add_argument("email", help="email address")
    user_create.add_argument("password", help="password (min 8 chars)")
    user_create.add_argument(
        "--permission-group",
        action="append",
        choices=("users", "leaders", "admins"),
        help="what the new member may do; repeat to grant several (default: users)",
    )
    user_create.add_argument("--group-id", help="assign to a group ID")

    user_update = user_sub.add_parser("update", help="update a user account")
    user_update.add_argument("user_id", help="target user ID")
    user_update.add_argument("--username", help="update username")
    user_update.add_argument("--email", help="update email")
    user_update.add_argument("--password", help="update password. Works only when an administrator changes another account; any other change needs the current password, which this command cannot send")
    user_update.add_argument(
        "--permission-group",
        action="append",
        choices=("users", "leaders", "admins"),
        help="replace what the member may do; repeat to grant several",
    )
    user_update.add_argument("--group-id", help="update group ID")

    user_delete = user_sub.add_parser("delete", help="delete a user account")
    user_delete.add_argument("user_id", help="target user ID")
    user_delete.add_argument("--cascade", action="store_true", help="also delete the account's generation history; without it, an account that has history is refused with 409")

    user_list.set_defaults(func=command_user)
    user_create.set_defaults(func=command_user)
    user_update.set_defaults(func=command_user)
    user_delete.set_defaults(func=command_user)

    # single-user
    single_user_cmd = subparsers.add_parser(
        "single-user", help="show or move the account this server opens as"
    )
    _add_common_server_args(single_user_cmd)
    single_user_sub = single_user_cmd.add_subparsers(dest="single_user_action", required=True)

    single_user_show = single_user_sub.add_parser(
        "show", help="show which account the app opens as, and who else could"
    )
    single_user_set = single_user_sub.add_parser(
        "set", help="hand the server to another account from the next automatic login on"
    )
    single_user_set.add_argument(
        "user_id", help="the account to open as; it must hold the admins permission group"
    )
    single_user_show.set_defaults(func=command_single_user)
    single_user_set.set_defaults(func=command_single_user)

    # group
    group_cmd = subparsers.add_parser("group", help="manage user groups")
    _add_common_server_args(group_cmd)
    group_sub = group_cmd.add_subparsers(dest="group_action", required=True)

    group_list = group_sub.add_parser("list", help="list user groups")

    group_create = group_sub.add_parser("create", help="create a user group")
    group_create.add_argument("name", help="new group name")

    group_update = group_sub.add_parser("update", help="update a user group")
    group_update.add_argument("group_id", help="target group ID")
    group_update.add_argument("name", help="new name")

    group_delete = group_sub.add_parser("delete", help="delete a user group (refused while accounts belong to it)")
    group_delete.add_argument("group_id", help="target group ID")

    group_list.set_defaults(func=command_group)
    group_create.set_defaults(func=command_group)
    group_update.set_defaults(func=command_group)
    group_delete.set_defaults(func=command_group)

    # config
    config_cmd = subparsers.add_parser("config", help="manage system settings")
    _add_common_server_args(config_cmd)
    config_sub = config_cmd.add_subparsers(dest="config_action", required=True)

    config_show = config_sub.add_parser("show", help="show current system configurations")

    config_update = config_sub.add_parser("update", help="update system configurations")
    config_update.add_argument("--local-auth", choices=("true", "false"), help="local sign-in cannot be turned off; only true is accepted (false is refused with 409)")
    config_update.add_argument("--backup-interval", type=int, help="DB backup interval in days")
    config_update.add_argument("--backup-generations", type=int, help="DB backup retention generations")
    config_update.add_argument("--log-retention-days", type=int, help="log retention days")
    config_update.add_argument("--log-retention-enabled", choices=("true", "false"), help="enable/disable log retention")
    config_update.add_argument("--log-compress", choices=("true", "false"), help="compress log files")
    # The shared pipeline maps four settings to compiler resource ceilings.
    # Retired representation settings remain available for saved-work compatibility.
    limits_group = config_update.add_argument_group(
        "render limits",
        "Resource ceilings for the shared compiler, recorded on each work. "
        "The four current ceilings (max_expanded_primitives, max_expanded_per_instruction, "
        "max_instructions, schema_count_max) are enforced on the work; the legacy five are "
        "kept for saved works and do not rewrite counts.",
    )
    limits_group.add_argument(
        "--limit-max-expanded-primitives",
        type=int,
        help="maximum primitive marks per work; a sentence that would pass it is drawn up to the number that still fits when it is a plain repeated figure, and left out otherwise",
    )
    limits_group.add_argument(
        "--limit-max-expanded-per-instruction",
        type=int,
        help="maximum primitive marks per template, bounded by the per-work ceiling",
    )
    limits_group.add_argument(
        "--limit-max-instructions",
        type=int,
        help="maximum object templates per work; a compiler resource ceiling",
    )
    limits_group.add_argument(
        "--limit-literal-count-threshold",
        type=int,
        help="legacy literal-count threshold; does not replace counts with bands in the current pipeline",
    )
    limits_group.add_argument(
        "--limit-represented-count-min",
        type=int,
        help="legacy lower representation bound, retained for saved-work compatibility",
    )
    limits_group.add_argument(
        "--limit-represented-count-max",
        type=int,
        help="legacy upper representation bound; normalized against the literal threshold",
    )
    limits_group.add_argument(
        "--limit-ddl-count-max",
        type=int,
        help="legacy description-count bound; not a count-rewriting rule in the current pipeline",
    )
    limits_group.add_argument(
        "--limit-ddl-count-max-grid",
        type=int,
        help="legacy grid-count bound, retained for saved-work compatibility",
    )
    limits_group.add_argument(
        "--limit-schema-count-max",
        type=int,
        help="largest count one arrangement may draw (default 2000); the number in the DDL text is not changed",
    )
    limits_group.add_argument(
        "--limit-max-generated-svg-mib",
        type=int,
        help="largest SVG a fresh render may produce, in MiB, from 1 to 32 (default 12). A safety ceiling for saving new works: it is not a mark budget, is not recorded on works, and paint --limits does not take it",
    )
    limits_group.add_argument(
        "--limits-reset",
        action="store_true",
        help="put every render limit back to its default, ignoring the other --limit-* flags",
    )

    config_show.set_defaults(func=command_config)
    config_update.set_defaults(func=command_config)

    return parser

def _check_png_output(args: argparse.Namespace) -> None:
    # render-local rasterizes with the checkout's own binary.
    if args.func is command_render_local:
        return
    # A drawing may already be saved by the time its output files are written.
    if getattr(args, "png", False) and rasterizer_backend() is None:
        raise CliError("PNG output requires the inku_render core wheel")


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        _check_png_output(args)
        return int(args.func(args) or 0)
    except CliError as exc:
        print(f"inku-cli: {exc}", file=sys.stderr)
        return 2

if __name__ == "__main__":
    raise SystemExit(main())
