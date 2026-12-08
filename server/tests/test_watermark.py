"""Tests for server electronic watermark endpoints and core integration."""

from __future__ import annotations

import base64

from fastapi.testclient import TestClient

from inku_server import api as api_module
from inku_server.watermark import read_watermark, watermark_defaults

SAMPLE_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200">'
    '<rect width="200" height="200" fill="#fbfaf7"/></svg>'
)


def _setup_client() -> tuple[TestClient, str, str]:
    client = TestClient(api_module.app)
    resp = client.post(
        "/api/auth/login",
        json={"username": "admin", "password": "test-admin-password"},
    )
    assert resp.status_code == 200, resp.text
    saved = client.post(
        "/api/history",
        json={
            "input": "spring breeze",
            "source_text": "spring breeze",
            "at": 1733659200000,
            "svg": SAMPLE_SVG,
            "score": {"schema_version": "0.10.0", "instructions": []},
            "render_seed": 42,
        },
    )
    assert saved.status_code == 200, saved.text
    body = saved.json()
    return client, body["id"], body["svg"]


def test_watermark_defaults_are_privacy_safe() -> None:
    defaults = watermark_defaults()
    assert defaults["enabled"] is True
    assert defaults["include_render_hash"] is True
    assert defaults["include_work_id"] is False
    assert defaults["include_created_at"] is False
    assert defaults["include_export_kind"] is False
    assert defaults["author"] == ""
    assert defaults["visible"] is False


def test_export_svg_card_chunks_and_read_roundtrip() -> None:
    client, work_id, canonical_svg = _setup_client()

    # GET /svg keeps canonical SVG byte-identical with no watermark
    raw_resp = client.get(f"/api/history/{work_id}/svg")
    assert raw_resp.status_code == 200
    assert raw_resp.text == canonical_svg
    assert read_watermark(svg=raw_resp.text)["found"] is False

    # POST /api/history/export-svg with defaults excludes instance-identifying fields
    default_svg = client.post(
        "/api/history/export-svg",
        json={"id": work_id, "profile": "display"},
    )
    assert default_svg.status_code == 200
    info = read_watermark(svg=default_svg.text)
    assert info["found"] is True
    assert info["valid"] is True
    assert info["payload"]["render_hash"].startswith("rh3:")
    assert "work_id" not in info["payload"]
    assert "created_at" not in info["payload"]
    assert "export_kind" not in info["payload"]
    assert "author" not in info["payload"]
    assert info["visible"] is False

    # POST /api/history/export-svg with opt-in fields, visible mark, and regex-special description (\1, \d)
    custom_wm = {
        "enabled": True,
        "include_render_hash": True,
        "include_work_id": True,
        "include_created_at": True,
        "include_export_kind": True,
        "author": "Oikawa",
        "visible": True,
    }
    svg_with_desc = '<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><desc>old</desc><rect/></svg>'
    desc_export = client.post(
        "/api/history/export-svg",
        json={"svg": svg_with_desc, "profile": "display", "description": r"backref \1 and \d", "watermark": custom_wm},
    )
    assert desc_export.status_code == 200
    assert r"<desc>backref \1 and \d</desc>" in desc_export.text

    svg_export = client.post(
        "/api/history/export-svg",
        json={"id": work_id, "profile": "display", "watermark": custom_wm},
    )
    assert svg_export.status_code == 200
    read_via_api = client.post(
        "/api/history/watermark-read",
        json={"svg": svg_export.text},
    )
    assert read_via_api.status_code == 200
    body = read_via_api.json()
    assert body["found"] is True
    assert body["valid"] is True
    assert body["visible"] is True
    assert body["payload"]["work_id"] == work_id
    assert body["payload"]["author"] == "Oikawa"
    assert body["payload"]["export_kind"] == "svg"
    assert "created_at" in body["payload"]

    # POST /api/history/export-card carries watermark by default, and respects enabled=False
    card_on = client.post("/api/history/export-card", json={"id": work_id})
    assert card_on.status_code == 200
    card_info = read_watermark(png=card_on.content)
    assert card_info["found"] is True
    assert card_info["valid"] is True

    card_off = client.post(
        "/api/history/export-card",
        json={"id": work_id, "watermark": {"enabled": False}},
    )
    assert card_off.status_code == 200
    assert read_watermark(png=card_off.content)["found"] is False

    # POST /api/history/watermark-chunks returns raw PNG chunks that splice after IHDR
    chunks_resp = client.post(
        "/api/history/watermark-chunks",
        json={
            "export_kind": "contact_sheet",
            "watermark": {"enabled": True, "include_export_kind": True},
        },
    )
    assert chunks_resp.status_code == 200
    chunks_body = chunks_resp.json()
    assert chunks_body["applied"] is True
    chunks = base64.b64decode(chunks_body["chunks_base64"])
    ihdr_len = int.from_bytes(card_off.content[8:12], "big")
    insert_at = 8 + 12 + ihdr_len
    spliced_sheet = card_off.content[:insert_at] + chunks + card_off.content[insert_at:]
    sheet_info = read_watermark(png=spliced_sheet)
    assert sheet_info["found"] is True
    assert sheet_info["valid"] is True
    assert sheet_info["payload"]["export_kind"] == "contact_sheet"

    # Bounds on WatermarkChunksBody return 422 instead of 500
    bad_ts = client.post(
        "/api/history/watermark-chunks",
        json={"created_at_ms": 10**25},
    )
    assert bad_ts.status_code == 422
    bad_hash = client.post(
        "/api/history/watermark-chunks",
        json={"render_hash": "x" * 200},
    )
    assert bad_hash.status_code == 422

    # Reject providing both id and svg on export-svg, and unknown id on watermark-chunks
    both_id_svg = client.post(
        "/api/history/export-svg",
        json={"id": work_id, "svg": SAMPLE_SVG},
    )
    assert both_id_svg.status_code == 400
    missing_id_chunks = client.post(
        "/api/history/watermark-chunks",
        json={"id": "00000000-0000-0000-0000-000000000000"},
    )
    assert missing_id_chunks.status_code == 404

    # Lone UTF-16 surrogates return 400 rather than 500
    surrogate_resp = client.post(
        "/api/history/watermark-chunks",
        content=b'{"watermark":{"author":"\\ud800"}}',
        headers={"Content-Type": "application/json"},
    )
    assert surrogate_resp.status_code == 400
