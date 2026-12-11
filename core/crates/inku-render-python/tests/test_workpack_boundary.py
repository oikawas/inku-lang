import json
from pathlib import Path

from inku_render import (
    pipeline_workpack_encode_line,
    pipeline_workpack_plan,
    pipeline_workpack_read_line,
)


def test_workpack_byte_facades_share_record_identity_and_order():
    counts = dict(history=0, lineage_node=0, lineage_edge=0, annotation=1, colophon=0)
    producer = dict(host="fixture", app_version="1", build=1, schema_version=11)
    header = pipeline_workpack_encode_line(json.dumps({
        "kind": "header", "exported_at": 123, "producer": producer, "counts": counts,
    }).encode())
    assert header["error"] is None
    assert json.loads(pipeline_workpack_read_line(header["line"], line_number=1)) == {
        "outcome": "header", "format_version": 1, "counts": {**counts, "refinement": 0}, "producer": producer,
    }
    result = pipeline_workpack_encode_line(json.dumps({
        "kind": "annotation", "record": {"history_id": "a", "note": " 文 / ", "for_revision": 1},
    }).encode())
    assert result == {
        "line": '{"for_revision":1,"history_id":"a","kind":"annotation","note":"文 /"}'.encode(),
        "error": None,
    }
    row = json.loads(pipeline_workpack_read_line(result["line"], line_number=2))
    assert row.pop("outcome") == "record"
    assert row == {"kind": "annotation", "key": "a", "identity": {"history_id": "a"}}
    plan = pipeline_workpack_plan(json.dumps({
        "action": "plan", "counts": counts, "records": [row], "existing": {},
    }).encode())
    assert json.loads(plan) == {
        "outcome": "ok", "works": [], "edges": [], "annotations": [], "colophons": [],
        "node_roots": {}, "refinements": [], "skipped": 0, "skipped_trashed": 0, "restored_edges": [],
    }


def test_refinement_fixture_passes_through_workpack_byte_facades():
    fixture = Path(__file__).resolve().parents[4] / "persistence/fixtures/workpack-refinement.inkupack"
    records = []
    for number, line in enumerate(fixture.read_bytes().splitlines(), 1):
        result = json.loads(pipeline_workpack_read_line(line, line_number=number))
        payload = json.loads(line)
        if number == 1:
            counts = result["counts"]
            request = {"kind": "header", **{key: payload[key] for key in ("counts", "producer", "exported_at")}}
        else:
            assert result.pop("outcome") == "record"
            if result["kind"] == "refinement":
                assert result["identity"] == {
                    "history_id": payload["history_id"], "saijiki": payload.get("saijiki"),
                }
            records.append(result)
            request = {"kind": payload.pop("kind"), "record": payload}
        assert pipeline_workpack_encode_line(json.dumps(request).encode()) == {"line": line, "error": None}
    result = json.loads(pipeline_workpack_plan(json.dumps({
        "action": "plan", "counts": counts, "records": records, "existing": {"works": ["work-1"]},
    }).encode()))
    assert result["works"] == ["work-0", "work-2"]
    assert result["refinements"] == ["work-2"]
