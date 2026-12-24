"""Contract 2: the listing carries a picture of the work, not the work.

GET /api/history used to return every listed work's whole SVG -- 23.5 MB and
1.8 s for the 21 works the strip shows, most of it spent escaping 22 million
characters into one JSON document. These are the gates for the thumbnail store
that replaces it.

The one thing that must not happen is the picture changing. A thumbnail is a
rasterization of the SVG the work has been holding since it was saved: the
engine is not run, so a work drawn by engine 2 becomes a PNG of the engine 2
picture and not of what engine 29 would draw from the same Score today.
"""

from __future__ import annotations

import ast
import pathlib
import struct
import threading
import time
import uuid

import pytest
from fastapi.testclient import TestClient

from inku_server import db
from inku_server import thumbs_db
from inku_server.api import app
from inku_server.api_core import thumbnails

client = TestClient(app)


SQUARE_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000">'
    '<rect width="1000" height="1000" fill="#8d7f73"/></svg>'
)
WIDE_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2160 919">'
    '<rect width="2160" height="919" fill="#8d7f73"/></svg>'
)
#: A picture no Score in these tests could produce, used to tell "rasterized the
#: stored SVG" apart from "drew the work again".
IMPOSTOR_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000">'
    '<rect width="1000" height="1000" fill="#ff0000"/></svg>'
)


def png_size(png: bytes) -> tuple[int, int]:
    """Width and height out of the IHDR chunk."""
    assert png[:8] == b"\x89PNG\r\n\x1a\n"
    width, height = struct.unpack(">II", png[16:24])
    return width, height


def rasterize(svg: str, width: int) -> bytes:
    from inku_analysis.rasterizer import svg_to_png

    return svg_to_png(svg, width=width)


def _auth_headers(user: dict) -> tuple[dict[str, str], str]:
    token = db.create_session(user["id"])
    return {"Authorization": f"Bearer {token}"}, token


def _make_user(prefix: str, permission_groups: list[str] | None = None):
    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"{prefix}-{suffix}")
    user = db.add_user(
        username=f"{prefix}-{suffix}",
        email=f"{prefix}-{suffix}@example.test",
        password="password-123",
        permission_groups=permission_groups or ["users"],
        group_id=group["id"],
    )
    headers, token = _auth_headers(user)
    return user, group, headers, token


@pytest.fixture
def owner():
    user, group, headers, token = _make_user("thumb-owner")
    yield user, headers
    db.delete_session(token)
    db.delete_user(user["id"], cascade=True)
    db.delete_user_group(group["id"])


@pytest.fixture
def stranger():
    user, group, headers, token = _make_user("thumb-stranger")
    yield user, headers
    db.delete_session(token)
    db.delete_user(user["id"], cascade=True)
    db.delete_user_group(group["id"])


@pytest.fixture
def admin_headers():
    user, group, headers, token = _make_user("thumb-admin", ["admins"])
    yield headers
    db.delete_session(token)
    db.delete_user(user["id"], cascade=True)
    db.delete_user_group(group["id"])


def save_work(user: dict, svg: str = SQUARE_SVG) -> dict:
    """A stored work, without going through the render path."""
    return db.add_item({
        "id": str(uuid.uuid4()),
        "user_id": user["id"],
        "input": "thumbnail gate",
        "ddl": None,
        "score": {"instructions": []},
        "svg": svg,
        "at": int(time.time() * 1000),
    })


def bake_for(item: dict, scale: int = 1) -> bool:
    png = thumbnails.bake(item["svg"], scale)
    if png is None:
        return False
    thumbs_db.put_thumb(item["id"], scale, png, item.get("render_hash"))
    return True


@pytest.fixture(autouse=True)
def _thumb_store():
    thumbs_db.init_thumbs_db()
    yield


# ── T-1 ─────────────────────────────────────────────────────────────────────
def test_the_thumbnail_is_the_stored_picture_and_baking_is_repeatable(owner):
    user, _ = owner
    item = save_work(user)

    # The stored SVG is replaced with one that no Score here could draw. An
    # implementation that re-rendered from the Score would produce the original
    # picture; rasterizing is the only way to arrive at this one.
    with db.engine.begin() as conn:
        from sqlalchemy import text

        conn.execute(
            text("UPDATE history SET svg = :svg WHERE id = :id"),
            {"svg": IMPOSTOR_SVG, "id": item["id"]},
        )
    stored = db.history_svgs([item["id"]])[item["id"]]
    assert stored == IMPOSTOR_SVG

    first = thumbnails.bake(stored, 1)
    second = thumbnails.bake(stored, 1)
    assert first == second, "the same SVG must rasterize to the same bytes"
    assert first == rasterize(IMPOSTOR_SVG, 256)


def test_baking_never_runs_the_engine(owner, monkeypatch):
    user, _ = owner
    item = save_work(user, IMPOSTOR_SVG)

    def refuse(*args, **kwargs):
        raise AssertionError("the engine was run to make a thumbnail")

    monkeypatch.setattr("inku_server.renderer.render", refuse)
    monkeypatch.setattr("inku_server.api_core.rendering._render_score_svg", refuse)

    assert bake_for(item)
    row = thumbs_db.get_thumb(item["id"], 1)
    assert row is not None
    assert row["png"] == rasterize(IMPOSTOR_SVG, 256)


# ── T-2 ─────────────────────────────────────────────────────────────────────
@pytest.mark.parametrize(
    "svg,view_w,view_h",
    [(SQUARE_SVG, 1000, 1000), (WIDE_SVG, 2160, 919)],
)
def test_the_thumbnail_keeps_the_works_proportions(svg, view_w, view_h):
    width, height = png_size(thumbnails.bake(svg, 1))
    assert width == 256
    # Only the width is given to the rasterizer, so the height follows the
    # viewBox. Rounding is to the nearest pixel, hence the tolerance of one.
    assert abs(height - round(256 * view_h / view_w)) <= 1
    assert height != width or view_h == view_w


# ── T-3 ─────────────────────────────────────────────────────────────────────
def test_scale_one_is_256_and_scale_two_is_512():
    assert thumbs_db.width_for_scale(1) == 256
    assert thumbs_db.width_for_scale(2) == 512
    assert png_size(thumbnails.bake(SQUARE_SVG, 1))[0] == 256
    assert png_size(thumbnails.bake(SQUARE_SVG, 2))[0] == 512


# ── T-4 / T-219 ─────────────────────────────────────────────────────────────
def test_saving_a_work_does_not_wait_for_its_thumbnail(owner, monkeypatch):
    """Baking measured 0.50 s a work. A save must not have grown by that.

    ⚠ The slow bake is arranged on `inku_analysis.rasterizer.svg_to_png`, which
    is what crosses to the pool, and not on `thumbnails.bake`, which the save
    path stopped calling with I-284. Patching the old name goes on passing --
    and passes without ever making a bake slow, because "the save was quick" is
    also true when no bake happened. `bakes` is what keeps this from measuring
    nothing.

    ⚠ And `bakes` counts only the thumbnail's own width. A save rasterizes
    twice through this one function: the thumbnail at 256 px and, when output
    saving is on -- which it is in a fresh database -- the artifact copy at
    2,160 px. Counting both left this gate green with the thumbnail baking in a
    child that the arrangement never reached, which is the exact blindness the
    paragraph above is about.
    """
    import inku_analysis.rasterizer as rasterizer

    user, headers = owner
    slow = 1.0
    thumbnail_width = thumbs_db.width_for_scale(1)
    bakes: list[float] = []
    real_svg_to_png = rasterizer.svg_to_png

    def slow_bake(svg, *args, **kwargs):
        started = time.monotonic()
        time.sleep(slow)
        png = real_svg_to_png(svg, *args, **kwargs)
        if kwargs.get("width") == thumbnail_width:
            bakes.append(time.monotonic() - started)
        return png

    monkeypatch.setattr(rasterizer, "svg_to_png", slow_bake)

    started = time.monotonic()
    response = client.post(
        "/api/history",
        headers=headers,
        json={"input": "a slow bake", "ddl": None, "score": {"instructions": []}, "at": int(time.time() * 1000)},
    )
    elapsed = time.monotonic() - started

    assert response.status_code == 200
    assert elapsed < slow / 2, f"the save waited {elapsed:.2f}s for a {slow:.2f}s bake"

    deadline = time.monotonic() + slow * 10
    while not bakes and time.monotonic() < deadline:
        time.sleep(0.02)
    assert bakes, "no bake was made slow: the arrangement never reached the thing that bakes"
    assert bakes[0] >= slow, f"the bake took {bakes[0]:.2f}s, so the save was not racing one"


# ── T-5 ─────────────────────────────────────────────────────────────────────
def test_the_thumbnail_is_served_as_a_png_that_may_be_cached(owner):
    user, headers = owner
    item = save_work(user)
    bake_for(item)

    response = client.get(f"/api/history/{item['id']}/thumb", headers=headers)
    assert response.status_code == 200
    assert response.headers["content-type"] == "image/png"
    assert response.content == rasterize(SQUARE_SVG, 256)
    etag = response.headers["etag"]
    assert etag
    assert "immutable" in response.headers["cache-control"]

    again = client.get(
        f"/api/history/{item['id']}/thumb",
        headers={**headers, "If-None-Match": etag},
    )
    assert again.status_code == 304
    assert again.headers["etag"] == etag

    # The ETag names the picture, so the two sizes of one work do not share one.
    bake_for(item, 2)
    hidpi = client.get(f"/api/history/{item['id']}/thumb?scale=2", headers=headers)
    assert hidpi.status_code == 200
    assert hidpi.headers["etag"] != etag


# ── T-6 ─────────────────────────────────────────────────────────────────────
def test_a_work_with_no_thumbnail_answers_404(owner):
    user, headers = owner
    item = save_work(user)

    response = client.get(f"/api/history/{item['id']}/thumb", headers=headers)
    assert response.status_code == 404
    assert response.content != b""


# ── T-7 ─────────────────────────────────────────────────────────────────────
def test_a_strangers_work_is_not_reachable(owner, stranger):
    user, _ = owner
    _, stranger_headers = stranger
    item = save_work(user)
    bake_for(item)

    response = client.get(f"/api/history/{item['id']}/thumb", headers=stranger_headers)
    # 404 rather than 403, the same answer the rest of the history group gives:
    # saying "forbidden" would confirm the work exists.
    assert response.status_code == 404


@pytest.mark.parametrize("trashed", [False, True])
def test_thumbnail_access_check_does_not_materialize_the_work(owner, monkeypatch, trashed):
    """One thumbnail reads only the permission column, never SVG or Score."""
    from sqlalchemy import event

    user, headers = owner
    item = save_work(user)
    # A response needs stored bytes, not a rasterizer. Keeping this check off
    # the image path lets it run in the local focused API lane.
    thumbs_db.put_thumb(item["id"], 1, b"png", item.get("render_hash"))
    if trashed:
        db.trash_items(user["id"], [item["id"]])

    def materialize_work(*_args, **_kwargs):
        raise AssertionError("thumbnail access read the complete history work")

    monkeypatch.setattr(db, "get_items", materialize_work)

    statements: list[str] = []

    def capture(_conn, _cursor, statement, _parameters, _context, _executemany):
        statements.append(statement)

    event.listen(db.engine, "before_cursor_execute", capture)
    try:
        response = client.get(f"/api/history/{item['id']}/thumb", headers=headers)
    finally:
        event.remove(db.engine, "before_cursor_execute", capture)

    assert response.status_code == 200
    history_selects = [statement for statement in statements if "FROM history" in statement]
    assert len(history_selects) == 1
    selected = history_selects[0].split("FROM history", 1)[0]
    assert "history.svg" not in selected
    assert "history.score" not in selected


def test_thumbnail_visibility_keeps_shared_and_trashed_rules(owner, stranger):
    """The lightweight check follows both live and trash listings, including shares."""
    user, owner_headers = owner
    stranger_user, stranger_headers = stranger
    item = save_work(user)
    thumbs_db.put_thumb(item["id"], 1, b"png", item.get("render_hash"))

    picture = client.get(f"/api/history/{item['id']}/thumb", headers=owner_headers)
    assert picture.status_code == 200
    cached_owner = {**owner_headers, "If-None-Match": picture.headers["etag"]}
    cached_stranger = {**stranger_headers, "If-None-Match": picture.headers["etag"]}
    assert client.get(f"/api/history/{item['id']}/thumb", headers=cached_owner).status_code == 304
    assert client.get(f"/api/history/{item['id']}/thumb", headers=stranger_headers).status_code == 404
    assert client.get(f"/api/history/{item['id']}/thumb", headers=cached_stranger).status_code == 404
    db.trash_items(user["id"], [item["id"]])
    assert item["id"] in [work["id"] for work in db.list_items(user["id"], trashed=True)[0]]
    assert item["id"] not in [work["id"] for work in db.list_items(stranger_user["id"], trashed=True)[0]]
    assert client.get(f"/api/history/{item['id']}/thumb", headers=owner_headers).status_code == 200
    assert client.get(f"/api/history/{item['id']}/thumb", headers=cached_owner).status_code == 304
    assert client.get(f"/api/history/{item['id']}/thumb", headers=stranger_headers).status_code == 404
    assert client.get(f"/api/history/{item['id']}/thumb", headers=cached_stranger).status_code == 404

    db.restore_items(user["id"], [item["id"]])
    db.grant_history_acl(user["id"], item["id"], "user", stranger_user["id"], "read")
    assert client.get(f"/api/history/{item['id']}/thumb", headers=stranger_headers).status_code == 200

    db.trash_items(user["id"], [item["id"]])
    assert item["id"] in [work["id"] for work in db.list_items(stranger_user["id"], trashed=True)[0]]
    assert client.get(f"/api/history/{item['id']}/thumb", headers=stranger_headers).status_code == 200

    assert db.delete_items(user["id"], [item["id"]], require_trashed=True) == 1
    # Even a stale thumbnail left behind must not make a deleted work visible.
    thumbs_db.put_thumb(item["id"], 1, b"png", item.get("render_hash"))
    try:
        assert client.get(f"/api/history/{item['id']}/thumb", headers=owner_headers).status_code == 404
        assert client.get(f"/api/history/{item['id']}/thumb", headers=stranger_headers).status_code == 404
    finally:
        thumbs_db.delete_for_history([item["id"]])


def test_the_thumbnail_needs_a_session_at_all(owner):
    user, _ = owner
    item = save_work(user)
    bake_for(item)

    assert client.get(f"/api/history/{item['id']}/thumb").status_code == 401


# ── T-8 ─────────────────────────────────────────────────────────────────────
def test_a_thumbnail_baked_from_a_different_svg_is_stale(owner):
    user, _ = owner
    item = save_work(user)
    bake_for(item)
    assert not [t for t in thumbnails.stale_targets((1,)) if t[0] == item["id"]]

    # The work's SVG moves on; the stored thumbnail was baked from the old one.
    thumbs_db.put_thumb(item["id"], 1, b"stale bytes", "a-different-hash")
    stale = [t for t in thumbnails.stale_targets((1,)) if t[0] == item["id"]]
    assert stale, "a thumbnail whose source hash disagrees must be rebuilt"

    thumbs_db.delete_for_history([item["id"]])
    missing = [t for t in thumbnails.stale_targets((1,)) if t[0] == item["id"]]
    assert missing, "a work with no thumbnail at all must be rebuilt"


def test_a_permanent_delete_takes_its_thumbnail_and_a_rebuild_prunes_what_is_left(owner):
    user, _ = owner
    item = save_work(user)
    bake_for(item)
    assert thumbs_db.get_thumb(item["id"], 1) is not None

    db.trash_items(user["id"], [item["id"]])
    assert db.delete_items(user["id"], [item["id"]], require_trashed=True) == 1
    assert thumbs_db.get_thumb(item["id"], 1) is None

    # What an earlier build, or a failed second step, left behind.
    thumbs_db.put_thumb("a-work-that-is-gone", 1, b"orphan", "hash")
    assert thumbnails.prune_orphans() >= 1
    assert thumbs_db.get_thumb("a-work-that-is-gone", 1) is None


# ── T-9 ─────────────────────────────────────────────────────────────────────
def test_the_old_thumbnail_is_served_while_it_is_being_rebuilt(owner, monkeypatch, rebuild_in_process):
    user, headers = owner
    item = save_work(user)
    bake_for(item)
    original = thumbs_db.get_thumb(item["id"], 1)["png"]
    # Make it stale so the rebuild has something to do for this work.
    thumbs_db.put_thumb(item["id"], 1, original, "a-different-hash")

    holding = threading.Event()
    released = threading.Event()

    # The rebuild rasterizes in child processes now, which monkeypatch cannot
    # reach; the rebuild_in_process fixture runs it here so this bake can be
    # held open. Bind the real one first -- `rasterize` below looks the name up
    # at call time, so calling it after the patch would call this back.
    from inku_analysis import rasterizer

    real_svg_to_png = rasterizer.svg_to_png

    def blocking_bake(svg, *, width=None, height=None):
        holding.set()
        released.wait(timeout=10)
        return real_svg_to_png(svg, width=width, height=height)

    monkeypatch.setattr(rasterizer, "svg_to_png", blocking_bake)
    # Only this work. What is being watched is that a rebuild replaces rather
    # than clears, which one work shows; enumerating every work in the test
    # database would bake all of them behind a blocking rasterizer.
    monkeypatch.setattr(
        thumbnails._db, "history_render_hashes", lambda: [(item["id"], item["render_hash"])]
    )
    # The parallelism is the stored setting's now, not the caller's.
    db.update_thumbnail_settings(db.get_thumbnail_settings()['hidpi'], 1)
    thumbnails.start_rebuild()
    assert holding.wait(timeout=10), "the rebuild never started baking"

    try:
        during = client.get(f"/api/history/{item['id']}/thumb", headers=headers)
        assert during.status_code == 200, "a rebuild must not blank a thumbnail"
        assert during.content == original
    finally:
        released.set()
        for _ in range(100):
            if not thumbnails.rebuild_progress()["running"]:
                break
            time.sleep(0.05)

    after = client.get(f"/api/history/{item['id']}/thumb", headers=headers)
    assert after.status_code == 200
    assert thumbs_db.get_thumb(item["id"], 1)["source_render_hash"] == item["render_hash"]


# ── T-10 ────────────────────────────────────────────────────────────────────
def test_hidpi_adds_the_second_size_and_turning_it_off_removes_only_that(owner, admin_headers):
    user, _ = owner
    item = save_work(user)

    assert thumbnails.active_scales() == (1,)
    db.update_thumbnail_settings(True, db.get_thumbnail_settings()['workers'])
    assert thumbnails.active_scales() == (1, 2)

    bake_for(item, 1)
    bake_for(item, 2)
    assert thumbs_db.get_thumb(item["id"], 2) is not None
    # The second size has to actually be larger, or HiDPI is a switch that
    # doubles the stored bytes and changes nothing on screen.
    one = png_size(thumbs_db.get_thumb(item["id"], 1)["png"])
    two = png_size(thumbs_db.get_thumb(item["id"], 2)["png"])
    assert two[0] == one[0] * 2 and two[1] == one[1] * 2

    off = client.put("/api/settings/thumbnails", headers=admin_headers, json={"hidpi": False})
    assert off.status_code == 200
    assert off.json()["hidpi"] is False
    assert thumbs_db.get_thumb(item["id"], 2) is None, "turning HiDPI off must drop scale 2"
    assert thumbs_db.get_thumb(item["id"], 1) is not None, "scale 1 is what the listing draws"


# ── T-11 ────────────────────────────────────────────────────────────────────
def test_losing_the_thumbnail_store_leaves_the_canonical_db_whole(owner):
    user, headers = owner
    item = save_work(user, IMPOSTOR_SVG)
    bake_for(item)

    # What "delete thumbs.db" amounts to for a store that is already open.
    thumbs_db.Base.metadata.drop_all(thumbs_db.engine)
    thumbs_db.init_thumbs_db()

    listing = client.get("/api/history?limit=10", headers=headers)
    assert listing.status_code == 200
    mine = [it for it in listing.json()["items"] if it["id"] == item["id"]]
    assert mine, "the work is still listed"
    assert mine[0]["svg"] == IMPOSTOR_SVG, "and the listing can still draw it itself"
    assert client.get(f"/api/history/{item['id']}/thumb", headers=headers).status_code == 404


# ── T-13 ────────────────────────────────────────────────────────────────────
def test_the_listing_still_carries_the_drawings_by_default(owner):
    user, headers = owner
    item = save_work(user, IMPOSTOR_SVG)

    listing = client.get("/api/history?limit=10", headers=headers)
    assert listing.status_code == 200
    mine = [it for it in listing.json()["items"] if it["id"] == item["id"]]
    assert mine and mine[0]["svg"] == IMPOSTOR_SVG, (
        "a caller that writes nothing must get what it always got"
    )


# ── T-14 ────────────────────────────────────────────────────────────────────
def test_asking_without_the_drawings_empties_the_key_but_keeps_it(owner):
    user, headers = owner
    item = save_work(user, IMPOSTOR_SVG)

    listing = client.get("/api/history?limit=10&include_svg=false", headers=headers)
    assert listing.status_code == 200
    mine = [it for it in listing.json()["items"] if it["id"] == item["id"]]
    assert mine
    # The key stays. Removing it would make "no picture asked for" and "a server
    # too old to have been asked" the same shape on the wire.
    assert "svg" in mine[0]
    assert mine[0]["svg"] == ""

    # Nothing else about the work is withheld: the client still needs the
    # metadata to draw the listing and to name the thumbnail's source.
    assert mine[0]["id"] == item["id"]
    assert "render_hash" in mine[0]


def test_the_listing_shrinks_by_the_weight_of_the_drawings(owner):
    user, headers = owner
    for _ in range(3):
        save_work(user, IMPOSTOR_SVG)

    with_svg = client.get("/api/history?limit=100", headers=headers)
    without = client.get("/api/history?limit=100&include_svg=false", headers=headers)
    assert with_svg.status_code == 200 and without.status_code == 200
    assert len(without.content) < len(with_svg.content), (
        "the flag has to actually take the pictures off the wire"
    )


# ── T-15 ────────────────────────────────────────────────────────────────────
# The command line reads the listing's `svg` and writes it to a file, then
# rasterizes that file (`cli.py`, the export path). An empty string is not an
# error there: it writes a 0-byte drawing and a blank PNG and reports success.
# So the senders that never name `include_svg` are the ones that would break in
# silence, and what protects them is the server's default -- which is exactly
# what this pair of assertions binds together.
#
# Keyed to the DIRECTORY, matching `test_cli_sender_census.py`: `cli/` is not on
# the pentala sync path, so the whole tree is absent on the deployed server.
CLI_TREE = pathlib.Path(__file__).resolve().parents[2] / "cli"
CLI_SOURCE = CLI_TREE / "src/inku_cli/cli.py"

cli_tree_only = pytest.mark.skipif(
    not CLI_TREE.is_dir(),
    reason="cli/ is not synced to the server; this gate runs where the tree exists",
)


def _may_be_none(value: ast.expr) -> bool:
    """True for a literal None, or a conditional with a literal None branch."""
    if isinstance(value, ast.Constant):
        return value.value is None
    if isinstance(value, ast.IfExp):
        return _may_be_none(value.body) or _may_be_none(value.orelse)
    return False


def _history_senders() -> list[set[str]]:
    """The literal query keys of every `GET /api/history` call in the CLI.

    Read as text and parsed with `ast` rather than imported: the CLI lives in
    its own virtualenv, and what is being checked is which literal keys each
    sender names.

    A key whose value can be a literal `None` is not counted: ApiClient drops
    None-valued query entries, so such a key never reaches the wire and is the
    same as not sending it.
    """
    tree = ast.parse(CLI_SOURCE.read_text(encoding="utf-8"))
    senders: list[set[str]] = []
    for node in ast.walk(tree):
        if not isinstance(node, ast.Call):
            continue
        func = node.func
        if not (isinstance(func, ast.Attribute) and func.attr == "request"):
            continue
        args = [a for a in node.args if isinstance(a, ast.Constant)]
        if len(args) < 2 or args[0].value != "GET" or args[1].value != "/api/history":
            continue
        query = next(
            (kw.value for kw in node.keywords if kw.arg == "query"),
            None,
        )
        keys: set[str] = set()
        if isinstance(query, ast.Dict):
            keys = {
                k.value
                for k, v in zip(query.keys, query.values)
                if isinstance(k, ast.Constant) and not _may_be_none(v)
            }
        senders.append(keys)
    return senders


@cli_tree_only
def test_the_command_line_still_receives_the_drawings_it_never_asks_for(owner):
    user, headers = owner
    item = save_work(user, IMPOSTOR_SVG)

    senders = _history_senders()
    assert senders, "found no GET /api/history sender in the CLI; the parse is wrong"
    # A None value is dropped by ApiClient, so it is the same as not sending the key;
    # _history_senders already leaves such keys out.
    quiet = [keys for keys in senders if "include_svg" not in keys]
    # If this ever becomes empty the gate has stopped measuring anything, and the
    # census below is where the change has to be argued instead.
    assert quiet, (
        "every CLI sender now names include_svg; this gate is vacuous -- move it "
        "or state which sender is relied upon to stay quiet"
    )

    # What a quiet sender puts on the wire, and what it must get back.
    listing = client.get("/api/history?limit=100", headers=headers)
    assert listing.status_code == 200
    mine = [it for it in listing.json()["items"] if it["id"] == item["id"]]
    assert mine and mine[0]["svg"] == IMPOSTOR_SVG, (
        f"{len(quiet)} CLI sender(s) name no include_svg and would write an empty "
        "drawing without saying so"
    )
