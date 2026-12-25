"""Native gate: things of a saved work's picture are moved by hand and saved as a child (/grab, /grab/save)."""

import json
import uuid
from concurrent.futures import ThreadPoolExecutor
from types import SimpleNamespace

import pytest
from fastapi.testclient import TestClient

from inku_server import db
from inku_server.api import app
from inku_server.color_catalogs import color_catalogs, render_color_map_for_catalog
from inku_server.persistence.schema import (
    HistoryRow, LineageEdgeRow, LineageNodeRow, PipelineHistoryLinkRow, VariationAuthorityActionRow, VariationAuthorityRow,
)
from inku_server.persistence.variation_authority import AUTHORITY_PROTOCOL, VariationAuthorityStore, _core_value_digest
from inku_server.pipeline_candidate import CandidateExecution, CandidateHostError, PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.pipeline_product import ProductPipelineEffects
from inku_server.saved_work import saved_work

# The wave and the moon stand in ranges; the rock is where the laws placed it.
WAVE = "上半分（横0〜1、縦0〜1/2）に、白の水彩の線を3個並べる。"
ROCK = "画面の横0.7、縦0.7の位置に、灰の細いガッシュの幅0.06、高さ0.12の楕円を1個置く。"
MOON = "左下（横0〜1/3、縦2/3〜1）に、黄の太いチョークの円を1個置く。"
SOURCE = f"背景を青で埋める。\n{WAVE}\n{ROCK}\n{MOON}"
COMPOSITION = {"state": "used", "things": [1, 2, 3], "answer": {
    "thesis": "海が岩を抱く。", "form": "bands", "main_law": "B1", "laws": {}, "reason": "", "things": [
    {"thing": 1, "what": "海", "role": "main", "kind": "object", "quote": "大海の"},
    {"thing": 2, "what": "岩", "role": "sub", "kind": "object", "quote": "磯"},
    {"thing": 3, "what": "月", "role": "sub", "kind": "object", "quote": ""},
]}}
LAWS = {"schema": "inku.laws-layers.v1", "layers": [{"sentences": [ROCK], "kind": "laws", "laws": ["B1"]}]}
IMAGE_RECORD = {
    "image": {"sent": {"media_type": "image/jpeg", "width": 80, "height": 60, "sha256": "a" * 64, "byte_len": 512},
              "original_width": 800, "original_height": 600},
    "declared_ratio": {"width_units": 4, "height_units": 3}, "nearest_format_id": "a4_landscape",
    "rounds": [{"stage": "write_image_ddl", "prompt_id": "inku.image-ddl-prompt.v1", "prompt_digest": "b" * 64,
                "problems": 0, "instructions": 1}],
    "before_review": "墨で円を描く。",
    "drawing": {"media_type": "image/png", "width": 1024, "height": 768, "sha256": "c" * 64, "byte_len": 1024},
}
DIAGNOSTICS = {"upstream_diagnostics": [], "downstream_diagnostics": [], "resource_omissions": [],
               "relation_omissions": [], "render_diagnostics": None, "resource_execution": None}


@pytest.fixture
def world(monkeypatch):
    """Two accounts and an administrator, and a client that never reaches a model."""
    from inku_server.api_core import common, rendering

    monkeypatch.setattr(rendering, "_submit_thumbnail_build", lambda _item: None)
    monkeypatch.setattr(rendering, "_submit_history_artifact_save", lambda _item: None)
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"grab-{suffix}")
    users, tokens = {}, {}
    for name, permission in (("owner", "users"), ("other", "users"), ("admin", "admins")):
        users[name] = db.add_user(username=f"grab-{name}-{suffix}", email=f"grab-{name}-{suffix}@example.test",
                                  password="password-123", permission_groups=[permission], group_id=group["id"])
        tokens[name] = db.create_session(users[name]["id"])
    client = TestClient(app)

    def post(path, body, *, who="owner", key=None):
        headers = {"Authorization": f"Bearer {tokens[who]}", **({"Idempotency-Key": key} if key else {})}
        return client.post(path, json=body, headers=headers)

    def grab(work, body=None, **kwargs):
        return post(f"/api/history/{work['id']}/grab", body or {}, **kwargs)

    def save(work, moves, *, key=None, **kwargs):
        return post(f"/api/history/{work['id']}/grab/save", {"moves": moves}, key=key or str(uuid.uuid4()), **kwargs)

    try:
        yield SimpleNamespace(owner=users["owner"], other=users["other"], client=client, tokens=tokens,
                              store=VariationAuthorityStore(db.engine), post=post, grab=grab, save=save)
    finally:
        for token in tokens.values():
            db.delete_session(token)
        for user in users.values():
            db.delete_user(user["id"], cascade=True)
        db.delete_user_group(group["id"])


def _drawn_work(world, *, origin="user_authored_ddl", authority="ddl_authoritative", records=None, image=None):
    """A work the shared core drew, saved with its context as a run saves it."""
    owner = world.owner["id"]
    binding = PipelineBinding()
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    options = {"instruction_lang": "ja", "catalog_id": "default", "render_seed": 77, "composition_seed": 17}
    config, context = effects.prepare(owner, "direct_ddl", SOURCE, options, None)
    context.update(description="大海の磯", committed_description="大海の磯", derivation_kind="new")
    run = CandidateExecution(binding, world.store, owner_id=owner, config=config, context=context,
                             provider=lambda _action: pytest.fail("no model is asked"))
    run.start_new({"tag": "direct_ddl", "source": SOURCE, "laws_layers": LAWS})
    run.run_effect()
    snapshot = run.snapshot()
    assert snapshot["phase"]["tag"] == "score_ready"
    row = {"id": str(uuid.uuid4()), "user_id": owner, "at": 1, "input": "大海の磯", "ddl": snapshot["document"]["source"],
           "score": snapshot["delivery"]["score"], "render_color_map": render_color_map_for_catalog("default"),
           "render_color_catalog_id": "default", "instruction_lang_resolved": "ja", "stage1_model": "recorded-model",
           "render_seed": 77, "composition_seed": 17, "render_canvas_aspect_id": "square", "title": "磯",
           "draw_route": "read_and_draw", "image_ddl": image}
    from inku_server.pipeline_runtime import get_service
    drawn = get_service().replay_for(owner, {"score": row["score"], "render_seed": 77, "composition_seed": 17,
                                             "canvas_aspect": "square"}, row)
    parent = db.add_item({**row, **drawn})
    built = world.store.build_history_context(snapshot=snapshot, context=context, pipeline_diagnostics=DIAGNOSTICS)
    changed = saved_work({"action": "derive", "parent": built["bytes"], "changes": {
        "authority": {**json.loads(built["bytes"])["authority"], "origin": origin, "authority": authority},
        **({"records": records} if records else {})}})
    assert changed["outcome"] == "ok", changed
    world.store.link_history(owner, parent["id"], changed["variation_id"], changed["revision"], changed["ddl_digest"],
                             snapshot={}, context={}, pipeline_diagnostics={}, built_context=changed)
    with db.SessionLocal.begin() as session:
        session.query(VariationAuthorityRow).filter_by(owner_id=owner, variation_id=changed["variation_id"]).update(
            {"origin": origin, "authority": authority})
    return db.get_items(owner, [parent["id"]])[0]


def _described_work(world):
    """A work drawn from its words, with the composition record that names its things."""
    return _drawn_work(world, origin="stage1_generated", authority="description_authoritative",
                       records={"description_ddl": {"description": "大海の磯", "reading_state": "off", "composition": COMPOSITION}})


def _colored(world, work, index=0):
    """A child drawn from its parent without a run: it has no saved context."""
    answer = world.post("/api/history", {
        "input": "", "score": {}, "at": 2, "save_artifacts": False, "lineage_parent_node_id": work["lineage_node_id"],
        "derivation_kind": "color_arrangement_change", "derivation_metadata": {"color_arrangement_index": index}})
    assert answer.status_code == 200, answer.text
    return db.get_items(world.owner["id"], [answer.json()["id"]])[0]


def _stored(world):
    """How many rows of each kind a save writes."""
    with db.SessionLocal() as session:
        return [session.query(row).filter(owner == world.owner["id"]).count() for row, owner in (
            (HistoryRow, HistoryRow.user_id), (LineageNodeRow, LineageNodeRow.user_id),
            (LineageEdgeRow, LineageEdgeRow.user_id), (VariationAuthorityRow, VariationAuthorityRow.owner_id),
            (VariationAuthorityActionRow, VariationAuthorityActionRow.owner_id),
            (PipelineHistoryLinkRow, PipelineHistoryLinkRow.owner_id))]


def _thing(answer, sentence):
    return next(unit for unit in answer["units"] if unit["text"] == sentence)


PARENTS = {
    "words": _described_work,
    "image": lambda world: _drawn_work(world, origin="stage1_generated", records={"image_ddl": IMAGE_RECORD}, image=IMAGE_RECORD),
    "held": _drawn_work,
    "unlinked": lambda world: _colored(world, _described_work(world)),
}


@pytest.mark.parametrize("parent_of", PARENTS.values(), ids=PARENTS)
@pytest.mark.parametrize("deleted", [False, True], ids=["parent kept", "parent deleted"])
def test_things_are_moved_saved_and_refined_further(world, parent_of, deleted):
    owner = world.owner["id"]
    parent = parent_of(world)
    linked = world.store.read_linked_history(owner, parent["id"])
    before = _stored(world)

    # Entering: the saved picture's things, and the one under the pointer (on the rock's line).
    entered = world.grab(parent)
    assert entered.status_code == 200, entered.text
    entered = entered.json()
    assert entered["moves"] == [] and entered["layers"] is entered["svg"] is entered["picked"] is None
    wave, rock, moon = (_thing(entered, text) for text in (WAVE, ROCK, MOON))
    named = parent.get("description_ddl") or parent.get("composition_inherited")
    assert [unit["title"] for unit in (wave, rock, moon)] == (["大海の", "磯", "月"] if named else [None] * 3)
    _, top, right, bottom = rock["alone"]["box"]
    pointed = world.grab(parent, {"point": [right, (top + bottom) / 2]}).json()
    assert pointed["picked"] == rock["id"] and pointed["units"] == entered["units"]
    assert world.grab(parent, {"point": [0.55, 0.95], "reach": 0.01}).json()["picked"] is None

    # Holding: three parts of the picture as it is now.
    held = world.grab(parent, {"draw": {"layers": rock["alone"]["instructions"]}}).json()
    assert held["layers"]["below"].startswith("<svg") and held["layers"]["held"].startswith("<svg")

    # Letting go: past the edge the thing stops at it, and the answer can be sent again.
    moved = world.grab(parent, {"moves": [{"lines": moon["alone"]["lines"], "dx": 0.9, "dy": 0}], "draw": "whole"}).json()
    assert moved["moves"][0]["dx"] == pytest.approx(moon["alone"]["dx"][1], abs=1e-3)
    placed = world.grab(parent, {"moves": [*moved["moves"], {
        "lines": wave["alone"]["lines"], "at": "center", "about": wave["alone"]["lines"]}], "draw": "whole"}).json()
    assert [unit["id"] for unit in placed["units"]] == [unit["id"] for unit in entered["units"]]
    assert all(set(move) == {"lines", "dx", "dy"} for move in placed["moves"])
    again = world.grab(parent, {"moves": placed["moves"], "draw": "whole"}).json()
    assert again == placed and placed["svg"] != moved["svg"]
    assert _stored(world) == before

    # Saving: the picture that was shown, held by its instructions.
    answer = world.save(parent, placed["moves"])
    assert answer.status_code == 200, answer.text
    child = answer.json()
    assert child["svg"] == placed["svg"] and child["derivation_kind"] == "layout_change"
    assert child["lineage_parent_node_id"] == parent["lineage_node_id"]
    assert [(move["dx"], move["dy"]) for move in child["derivation_metadata"]["moves"]] == [
        (move["dx"], move["dy"]) for move in placed["moves"]]
    assert child["description_locked"] is True and "description_ddl" not in child
    for key in ("input", "title", "stage1_model", "render_seed", "composition_seed", "render_color_map",
                "render_canvas_aspect_id", "image_ddl"):
        assert str(child.get(key)) == str(parent.get(key)), key
    # Only what was held moved.
    touched = {*wave["alone"]["instructions"], *moon["alone"]["instructions"]}
    pairs = list(zip(parent["score"]["instructions"], child["score"]["instructions"], strict=True))
    assert {index for index, (old, new) in enumerate(pairs) if old != new} == touched
    assert db.get_items(owner, [parent["id"]])[0]["score"] == parent["score"]

    saved = world.store.read_linked_history(owner, child["id"])
    written = [after - count for after, count in zip(_stored(world), before, strict=True)]
    if linked is None:
        assert saved is None and written == [1, 1, 1, 0, 0, 0]
        assert child["derivation_metadata"]["laws_layers"] == LAWS
    else:
        assert written == [1, 1, 1, 1, 1, 1]
        kept = json.loads(linked.usable_context_bytes)
        context = json.loads(saved.usable_context_bytes)
        with db.SessionLocal() as session:
            row = session.query(VariationAuthorityRow).filter_by(owner_id=owner, variation_id=saved.variation_id).one()
            acknowledged = session.query(VariationAuthorityActionRow).filter_by(
                owner_id=owner, variation_id=saved.variation_id).one()
            assert row.authority == "ddl_authoritative" and row.source == child["ddl"]
            assert row.origin == ("user_authored_ddl" if parent["description_locked"] is False else kept["authority"]["origin"])
            assert row.parent_variation_id == linked.variation_id
            assert row.revision == acknowledged.revision == saved.revision == "1"
            state = {key: context["authority"][key] for key in ("protocol_version", "revision", "origin", "authority")}
            assert row.authority_digest == acknowledged.authority_digest == _core_value_digest(AUTHORITY_PROTOCOL, state)
        assert context["laws_layers"] == LAWS and context.get("image_ddl") == kept.get("image_ddl")
        assert context.get("description_ddl") is None

    # It goes on from there: moved again, another color arrangement, another touch,
    # another layout, edited instructions, and drawn again. All of it without the
    # parent too, of whose authoring only an empty row stays.
    if deleted:
        assert db.delete_items(owner, [parent["id"]]) == 1
        if linked is not None:
            with db.SessionLocal() as session:
                row = session.query(VariationAuthorityRow).filter_by(owner_id=owner, variation_id=linked.variation_id).one()
                assert (row.source, row.description, row.document_json) == ("", "", "{}")
    further = world.grab(child).json()
    second = world.save(child, [{"lines": _thing(further, ROCK)["alone"]["lines"], "dx": 0.1, "dy": 0.1}])
    assert second.status_code == 200, second.text
    assert second.json()["description_locked"] is True
    recolored = _colored(world, child, 1)
    assert recolored["description_locked"] is True and recolored["ddl"] == child["ddl"]
    touched_child = world.post("/api/history", {
        "input": "", "score": {}, "at": 3, "save_artifacts": False, "lineage_parent_node_id": child["lineage_node_id"],
        "derivation_kind": "tool_change", "derivation_metadata": {"tool_mode": "per_sentence", "tools": {"0": "chalk"}}})
    assert touched_child.status_code == 200, touched_child.text
    assert db.history_description_locked(touched_child.json()["id"])
    laid = world.post("/api/compose", {"work_id": child["id"], "ddl": child["ddl"], "recompose_mode": "principled"})
    assert laid.status_code == 200, laid.text
    # The rock the laws placed stays: the child keeps the parent's record of it.
    assert laid.json()["recomposition"]["outcome"] == "recomposed", laid.json()["recomposition"]
    assert ROCK in laid.json()["ddl"]
    edited = world.post("/api/compose", {"work_id": child["id"], "ddl": child["ddl"].replace("灰の", "黒の")})
    assert edited.status_code == 200 and "黒の" in edited.json()["ddl"], edited.text
    preview = world.post("/api/render-score", {"work_id": child["id"], "score": child["score"], "replay_saved_work": True})
    assert preview.status_code == 200 and preview.json()["svg"] == child["svg"], preview.text
    redrawn = world.post("/api/history", {
        "input": "", "score": {}, "at": 4, "save_artifacts": False, "lineage_parent_node_id": child["lineage_node_id"],
        "derivation_kind": "replay", "replay_work_id": child["id"], "replay_render_hash": preview.json()["render_hash"],
        "replay_svg_sha256": preview.json()["svg_sha256"]})
    assert redrawn.status_code == 200, redrawn.text
    assert db.history_description_locked(redrawn.json()["id"])


def test_what_cannot_be_moved_is_refused_with_its_reason(world):
    work = _described_work(world)
    rock = _thing(world.grab(work).json(), ROCK)["alone"]
    lines, before = rock["lines"], _stored(world)

    def refused(answer, reason, move=None):
        assert answer.status_code == 422, answer.text
        detail = answer.json()["detail"]
        assert (detail["code"], detail["reason"], detail["move"]) == ("grab_refused", reason, move), detail

    right = {"lines": lines, "dx": 0.1, "dy": 0}
    # Someone else's work, also for an administrator, who can read it.
    for who in ("other", "admin"):
        assert world.grab(work, who=who).status_code == 404
        assert world.save(work, [right], who=who).status_code == 404
    assert world.client.get(f"/api/history/{work['id']}/svg",
                            headers={"Authorization": f"Bearer {world.tokens['admin']}"}).status_code == 200
    # The lineage marks it as the listing does, and says nothing else new.
    seen = {who: world.client.get(f"/api/lineage/{work['lineage_node_id']}", headers={
        "Authorization": f"Bearer {world.tokens[who]}"}).json()["nodes"][0]["history"] for who in ("owner", "admin")}
    assert "shared" not in seen["owner"] and seen["admin"] == {**seen["owner"], "shared": True}

    # A move that is none, one of a line the instructions do not have, and moves that come back.
    refused(world.grab(work, {"moves": [right, {"lines": lines, "dx": 0, "dy": 0}]}), "unchanged", 1)
    refused(world.save(work, [{"lines": lines, "dx": 0, "dy": 0}]), "unchanged", 0)
    refused(world.grab(work, {"moves": [{"lines": [99], "dx": 0.1, "dy": 0}]}), "invalid_request", 0)
    refused(world.save(work, [right, {**right, "dx": -0.1}]), "unchanged")
    refused(world.grab(work, {"draw": {"layers": [99]}}), "invalid_layers")

    # What a caller may send is bounded, and is never a picture.
    for body in ({"moves": [right] * 33}, {"moves": [{**right, "dx": 5}]}, {"reach": 2}, {"point": [9, 0]},
                 {"svg": "<svg/>"}, {"score": {}},
                 {"moves": [{"lines": lines, "at": "center", "about": lines}, right]}):
        assert world.grab(work, body).status_code == 422, body
    assert world.post(f"/api/history/{work['id']}/grab/save", {"moves": [right]}).status_code == 422
    assert world.save(work, []).status_code == 422
    assert world.save(work, [{"lines": lines, "at": "center", "about": lines}]).status_code == 422

    # Works that have nothing to move from.
    for values, reason in (({"trashed": 1}, "trashed"), ({"render_seed": None}, "no_seed"),
                           ({"ddl": ""}, "no_ddl"), ({"score": '{"version": "0.9.0", "instructions": []}'}, "old_score")):
        with db.SessionLocal.begin() as session:
            row = session.get(HistoryRow, work["id"])
            kept = {name: getattr(row, name) for name in values}
            for name, value in values.items():
                setattr(row, name, value)
        refused(world.grab(work), reason)
        refused(world.save(work, [right]), reason)
        with db.SessionLocal.begin() as session:
            for name, value in kept.items():
                setattr(session.get(HistoryRow, work["id"]), name, value)
    # Colors that cannot be read are refused the same way by both.
    with db.SessionLocal.begin() as session:
        row = session.get(HistoryRow, work["id"])
        colors, row.render_color_map, row.render_color_catalog_id = row.render_color_map, None, "none-such"
    refused(world.grab(work), "unknown_color_catalog")
    refused(world.save(work, [right]), "unknown_color_catalog")
    with db.SessionLocal.begin() as session:
        row = session.get(HistoryRow, work["id"])
        row.render_color_map, row.render_color_catalog_id = colors, "default"
    fitted = world.post("/api/history", {
        "input": "", "score": {}, "at": 2, "save_artifacts": False, "lineage_parent_node_id": work["lineage_node_id"],
        "derivation_kind": "canvas_fit", "derivation_metadata": {"to_canvas_aspect": "hd_monitor"}})
    assert fitted.status_code == 200, fitted.text
    refused(world.grab(fitted.json()), "fitted")
    refused(world.save(fitted.json(), [right]), "fitted", 0)
    assert _stored(world)[3:] == before[3:]


def test_one_key_saves_one_work_and_a_failed_save_leaves_nothing(world, monkeypatch):
    work = _described_work(world)
    lines = _thing(world.grab(work).json(), ROCK)["alone"]["lines"]
    right, down = {"lines": lines, "dx": 0.1, "dy": 0}, {"lines": lines, "dx": 0, "dy": 0.1}

    # The work came from a batch; what is made from it does not stand in the run's place.
    with db.SessionLocal.begin() as session:
        row = session.get(HistoryRow, work["id"])
        row.batch_run_id, row.batch_line_number = "run-1", 8

    before = _stored(world)
    with monkeypatch.context() as patch:
        # The link is the last row written.
        patch.setattr(VariationAuthorityStore, "link_history", lambda *args, **kwargs: (_ for _ in ()).throw(RuntimeError("disk")))
        with pytest.raises(RuntimeError, match="disk"):
            world.save(work, [right], key="grab-once")
    assert _stored(world) == before

    first = world.save(work, [right], key="grab-once")
    assert first.status_code == 200, first.text
    assert first.json().get("batch_run_id") is None and first.json().get("batch_line_number") is None
    saved = _stored(world)
    assert saved == [count + 1 for count in before]
    assert world.save(work, [right], key="grab-once").json() == first.json()
    other = world.save(work, [down], key="grab-once")
    assert other.status_code == 409 and other.json()["detail"]["code"] == "idempotency_conflict"
    # A second save that comes while the first is written finds the first one's work.
    from inku_server.api_core.routers import history
    look, looked = history._grab_saved_before, []

    def late(*args):
        looked.append(args)
        return None if len(looked) == 1 else look(*args)

    monkeypatch.setattr(history, "_grab_saved_before", late)
    assert world.save(work, [right], key="grab-once").json() == first.json() and len(looked) == 2
    assert _stored(world) == saved


def test_a_save_whose_work_is_in_the_trash_or_deleted_says_so(world, monkeypatch):
    from inku_server.pipeline_runtime import get_service

    owner = world.owner["id"]
    work = _described_work(world)
    moves = [{"lines": _thing(world.grab(work).json(), ROCK)["alone"]["lines"], "dx": 0.1, "dy": 0}]
    first = world.save(work, moves, key="grab-trashed").json()
    assert db.trash_items(owner, [first["id"]]) == 1
    before = _stored(world)
    again = world.save(work, moves, key="grab-trashed")
    assert (again.status_code, again.json()["detail"]["reason"]) == (422, "saved_trashed")
    assert _stored(world) == before

    # The parent is deleted for good while the save draws.
    service = get_service()
    draw = service.replay_for

    def deleted_meanwhile(*args):
        drawn = draw(*args)
        assert db.delete_items(owner, [work["id"]]) == 1
        return drawn

    # A fault of the server is not a refusal of the work.
    def broken(*_args):
        raise CandidateHostError("invalid_render_boundary")

    with monkeypatch.context() as patch:
        patch.setattr(service, "replay_for", broken)
        for answer in (world.grab(work, {"draw": "whole"}), world.save(work, moves)):
            assert (answer.status_code, answer.json()["detail"]["code"]) == (500, "invalid_render_boundary")

    monkeypatch.setattr(service, "replay_for", deleted_meanwhile)
    assert world.save(work, moves).status_code == 404
    with db.SessionLocal() as session:
        assert [row.id for row in session.query(HistoryRow).filter_by(user_id=owner)] == [first["id"]]
        assert session.query(PipelineHistoryLinkRow).filter_by(owner_id=owner).count() == 1


def test_a_wild_work_stays_wild_and_two_saves_at_once_make_one_work(world):
    work = _described_work(world)
    tame = world.grab(work, {"draw": "whole"}).json()["svg"]
    with db.SessionLocal.begin() as session:
        session.get(HistoryRow, work["id"]).render_wild = "1"
    lines = _thing(world.grab(work).json(), ROCK)["alone"]["lines"]
    shown = world.grab(work, {"moves": [{"lines": lines, "dx": 0.1, "dy": 0}], "draw": "whole"}).json()
    assert world.grab(work, {"draw": "whole"}).json()["svg"] != tame
    before = _stored(world)
    with ThreadPoolExecutor(2) as pool:
        answers = list(pool.map(lambda _: world.save(work, shown["moves"], key="grab-twice"), range(2)))
    assert [answer.status_code for answer in answers] == [200, 200], [answer.text[:200] for answer in answers]
    child = answers[0].json()
    assert child == answers[1].json() and child["render_wild"] is True and child["svg"] == shown["svg"]
    assert _stored(world) == [count + 1 for count in before]


def test_a_moved_work_keeps_its_colors_and_stays_held_without_its_parent(world):
    """A child drawn from its parent without a run has no saved context: its edge alone says it was moved."""
    parent = _described_work(world)
    other = next(entry["id"] for entry in color_catalogs() if entry["id"] != "default")
    recolored = world.post("/api/history", {
        "input": "大海の磯", "ddl": parent["ddl"], "score": parent["score"], "at": 2, "save_artifacts": False,
        "render_seed": 77, "composition_seed": 17, "catalog_id": other, "canvas_aspect": "square",
        "lineage_parent_node_id": parent["lineage_node_id"], "derivation_kind": "catalog_change",
        "derivation_metadata": {"catalog_id_from": "default", "catalog_id_to": other}})
    assert recolored.status_code == 200, recolored.text
    rearranged = _colored(world, parent)
    for work in (recolored.json(), rearranged):
        lines = _thing(world.grab(work).json(), ROCK)["alone"]["lines"]
        answer = world.save(work, [{"lines": lines, "dx": 0.1, "dy": 0}])
        assert answer.status_code == 200, answer.text
        child = answer.json()
        for key in ("render_color_map", "render_color_catalog_id", "catalog_id"):
            assert child.get(key) == work.get(key), key
        assert child["render_color_map"] != parent["render_color_map"] or work is rearranged
        again = _colored(world, child, 1)
        assert again["description_locked"] is True and not db.history_description_locked(work["id"])
        moves = child["derivation_metadata"]["moves"]
        assert db.delete_items(world.owner["id"], [work["id"]]) == 1
        left = db.get_items(world.owner["id"], [child["id"]])[0]
        assert left["description_locked"] is True and db.history_description_locked(again["id"])
        with db.SessionLocal() as session:
            edge = session.query(LineageEdgeRow).filter_by(child_node_id=child["lineage_node_id"]).one()
            assert json.loads(edge.metadata_json) == {"moves": moves, "laws_layers": LAWS}
        # The moved work goes too: the color child stays held, with its own record of the laws.
        assert db.delete_items(world.owner["id"], [child["id"]]) == 1
        with db.SessionLocal() as session:
            edge = session.query(LineageEdgeRow).filter_by(child_node_id=child["lineage_node_id"]).one()
            assert edge.metadata_json == "{}"
        again = db.get_items(world.owner["id"], [again["id"]])[0]
        assert again["description_locked"] is True and again["derivation_metadata"] == {"description_locked": True, "laws_layers": LAWS}


def test_a_moved_work_goes_through_a_work_pack(world):
    work = _described_work(world)
    lines = _thing(world.grab(work).json(), ROCK)["alone"]["lines"]
    child = world.save(work, [{"lines": lines, "dx": 0.1, "dy": 0}]).json()
    colored = _colored(world, child, 1)
    pack = world.post("/api/history/export-workpack", {"ids": [work["id"], child["id"], colored["id"]]})
    assert pack.status_code == 200, pack.text
    # The color child stays and keeps the mark until its parent is back.
    assert db.delete_items(world.owner["id"], [work["id"], child["id"]]) == 2
    taken = world.client.post("/api/history/import-workpack", headers={"Authorization": f"Bearer {world.tokens['owner']}"},
                              files={"file": ("works.inkupack", pack.content, "application/x-ndjson")})
    assert taken.status_code == 200 and taken.json()["count"] == 2, taken.text
    read = db.get_items(world.owner["id"], [child["id"]])[0]
    assert read["description_locked"] is True and read["derivation_metadata"] == child["derivation_metadata"]
    assert (read["svg"], read["ddl"], read["score"]) == (child["svg"], child["ddl"], child["score"])
    assert world.grab(read).status_code == 200
    kept = db.get_items(world.owner["id"], [colored["id"]])[0]
    assert kept["description_locked"] is True and kept["derivation_metadata"] == colored["derivation_metadata"]
