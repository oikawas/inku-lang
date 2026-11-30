"""The Server's three host boundaries read the shared C2 fixtures."""

import json
from pathlib import Path

from sqlalchemy.orm import sessionmaker

from inku_server import provider_wire
from inku_server.persistence.engine import SQLitePragmas, create_sqlite_engine
from inku_server.persistence.lineage import _lineage_window
from inku_server.persistence.schema import HistoryRow
from inku_server.persistence.search import HistorySearchService

FIXTURES = Path(__file__).resolve().parents[2] / "persistence" / "fixtures"


def fixture(name):
    return json.loads((FIXTURES / name).read_text(encoding="utf-8"))


def test_provider_failure_fixture():
    for case in fixture("provider-failure-cases.json")["cases"]:
        answer = provider_wire.classify_attempt_failure(case["event"])
        assert {key: answer[key] for key in case["expected"]} == case["expected"], case["name"]


def test_lineage_window_fixture():
    data = fixture("lineage-window-cases.json")
    for case in data["cases"]:
        answer = _lineage_window(case["focus"], data["edges"], case["descendant_depth"],
                                 case["node_limit"], case["path_only"])
        assert answer["nodes"] == case["nodes"], case["name"]
        assert [edge["id"] for edge in answer["edges"]] == case["edge_ids"], case["name"]
        assert answer["truncated"] == case["truncated"], case["name"]


def test_search_fixture_through_sqlite(tmp_path):
    engine = create_sqlite_engine(f"sqlite:///{tmp_path / 'search.db'}", setting="test", pragmas=SQLitePragmas())
    HistoryRow.__table__.create(engine)
    sessions = sessionmaker(bind=engine)
    data = fixture("library-search-cases.json")
    with sessions.begin() as session:
        for item in data["items"]:
            session.add(HistoryRow(id=item["id"], user_id="reader", at=1, input=item["description"],
                ddl=item["ddl"], render_hash=item["render_hash"], stage1_model=item["stage1_model"],
                stage2_model=item["stage2_model"], catalog_id=item["color_catalog_id"],
                render_canvas_aspect=item["canvas_aspect"], note=item["annotation_note"], score="{}", svg=""))
        session.add(HistoryRow(id="hidden", user_id="other", at=2, input="朝の海", score="{}", svg=""))
    service = HistorySearchService(fts_enabled=True, dialect_name="sqlite", session_factory=sessions,
        actor_of=lambda user_id: {"id": user_id}, readable_by=lambda actor, owner, _: owner == actor["id"],
        readable_sql=lambda *_: ("1=1", {}), rows_to_dicts_with_lineage=lambda session, rows, actor, **_: [{"id": row.id} for row in rows])
    try:
        for case in data["cases"]:
            rows, total = service.list_items("reader", query_text=case["query"])
            assert sorted(row["id"] for row in rows) == case["ids"], case["query"]
            assert total == len(case["ids"])
        with sessions.begin() as session:
            session.add(HistoryRow(id="different-source", user_id="reader", at=3,
                input="original phrase", source_text="edited phrase", score="{}", svg=""))
        assert [row["id"] for row in service.list_items("reader", query_text="original phrase")[0]] == ["different-source"]
        assert service.list_items("reader", query_text="edited phrase")[1] == 0
    finally:
        engine.dispose()
