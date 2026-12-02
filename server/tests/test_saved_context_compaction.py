import hashlib
import json
import sqlite3
from pathlib import Path
from types import SimpleNamespace

import pytest
from sqlalchemy import create_engine, event, select
from sqlalchemy.orm import Session

from inku_server.persistence.saved_context_bodies import bodies_for_links, compact, prune_unreferenced, write_bodies
from inku_server.persistence.schema import Base, HistoryRow, PipelineHistoryLinkRow, SavedContextBodyRefRow, SavedContextBodyRow
from inku_server.persistence.variation_authority import _read_saved_context
from inku_server.saved_work import saved_work
from inku_server.workpack_saved_work import export_refinement


FIXTURE = Path(__file__).resolve().parents[2] / "persistence/fixtures/saved-context/v2-compact.request.json"


def test_workpack_import_with_definitions_then_export(tmp_path):
    from inku_server.workpack_saved_work import import_work

    request = json.loads((FIXTURE.parent / "import-mac-b409.request.json").read_text())
    history = request["history"]
    engine = create_engine(f"sqlite:///{tmp_path / 'workpack.db'}")
    Base.metadata.create_all(engine)
    with Session(engine) as session, session.begin():
        work = HistoryRow(id="imported", user_id="owner", at=history["at"], input=history["input"],
                          score="{}", svg="", ddl=history["ddl"])
        session.add(work)
        session.flush()
        import_work(session, work, history, request["refinement"], request["render_defaults"])
        link = session.query(PipelineHistoryLinkRow).one()
        bodies = bodies_for_links(session, [("owner", "imported")])[("owner", "imported")]
        assert len(bodies) > 0
        result = export_refinement(work, link, bodies)
        assert result is not None
        assert result["config"]["definitions"] == request["refinement"]["config"]["definitions"]
        assert result["config"]["catalogs"] == []
    engine.dispose()


def test_saved_context_drives_plugin_calls_and_ddl_export(monkeypatch):
    from inku_server import macro_catalog
    from inku_server.pipeline_api import PipelineService, PluginCallsBody
    from inku_server.pipeline_candidate import PipelineBinding
    from inku_server.persistence.variation_authority import LegacyHistoryRecord

    raw = json.loads(FIXTURE.read_text())["bytes"]
    original = json.loads(raw)
    stored = compact(raw)
    row = {"fork_context_bytes": stored["bytes"].encode(), "fork_context_digest": stored["digest"],
           "variation_id": original["variation_id"], "revision": original["revision"],
           "ddl_digest": original["ddl_digest"], "bodies": stored["bodies"]}
    _, _, usable = _read_saved_context(row)
    source = original["document"]["source"]
    history = LegacyHistoryRecord(history_id="work", description="", source=source, score_json="{}",
                                  svg="", authority="ddl_authoritative", metadata={"instruction_lang_resolved": "ja"})
    linked = SimpleNamespace(history=history, usable_context_bytes=usable)
    service = PipelineService.__new__(PipelineService)
    service.binding = PipelineBinding()
    service.store = SimpleNamespace(read_linked_history=lambda *_: linked)
    service.config_for = lambda *_: {"definitions": [], "macro_summaries": [],
                                    "prompt_limits": {"max_catalog_entries": 64}}
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "packages", lambda: ())
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "is_enabled", lambda _: True)
    body = PluginCallsBody(source=source, history_id="work", language="ja")
    v2_calls, v2_export = service.plugin_calls("owner", body), service.ddl_export("owner", "work")
    linked.usable_context_bytes = raw.encode()
    assert service.plugin_calls("owner", body) == v2_calls
    assert service.ddl_export("owner", "work") == v2_export


def test_body_storage_read_export_and_shared_deletion(tmp_path):
    raw = json.loads(FIXTURE.read_text())["bytes"]
    original = json.loads(raw)
    stored = compact(raw)
    engine = create_engine(f"sqlite:///{tmp_path / 'contexts.db'}")
    event.listen(engine, "connect", lambda dbapi, _: dbapi.execute("PRAGMA foreign_keys=ON"))
    Base.metadata.create_all(engine)
    with engine.begin() as conn:
        for history_id in ("one", "two"):
            conn.execute(PipelineHistoryLinkRow.__table__.insert().values(
                owner_id="owner", history_id=history_id, variation_id=original["variation_id"],
                revision=original["revision"], ddl_digest=original["ddl_digest"],
                fork_context_bytes=stored["bytes"].encode(), fork_context_digest=stored["digest"]))
            write_bodies(conn, "owner", history_id, stored["bodies"])
        bodies = bodies_for_links(conn, [("owner", "one"), ("owner", "two")])
        row = dict(conn.execute(select(PipelineHistoryLinkRow).where(PipelineHistoryLinkRow.history_id == "one")).mappings().one())
        projected, _, usable = _read_saved_context({**row, "bodies": bodies[("owner", "one")]})
        original["config"]["catalogs"] = []
        assert json.loads(usable) == original
        assert projected["config"] == original["config"]
        work = SimpleNamespace(id="one", ddl=original["document"]["source"], catalog_mode=None, draw_route=None, ui_lang=None)
        link = SimpleNamespace(**row)
        expected = saved_work({"action": "export_refinement", "bytes": usable.decode(),
            "history": {"id": "one", "catalog_mode": None, "draw_route": None, "ui_lang": None}})
        assert export_refinement(work, link, bodies[("owner", "one")]) == expected.get("record")
        with pytest.raises(ValueError, match="definition_missing"):
            export_refinement(work, link, [])
        with pytest.raises(Exception):
            conn.execute(SavedContextBodyRow.__table__.delete())
        conn.execute(PipelineHistoryLinkRow.__table__.delete().where(PipelineHistoryLinkRow.history_id == "one"))
        prune_unreferenced(conn)
        assert conn.execute(select(SavedContextBodyRow)).all()
        assert conn.execute(select(SavedContextBodyRefRow)).all()
        conn.execute(PipelineHistoryLinkRow.__table__.delete().where(PipelineHistoryLinkRow.history_id == "two"))
        prune_unreferenced(conn)
        assert not conn.execute(select(SavedContextBodyRow)).all()
    engine.dispose()


def test_compaction_refusal_rolls_back_and_requires_v1_marker(tmp_path):
    from inku_server.persistence.saved_context_compaction import migrate

    raw = json.loads(FIXTURE.read_text())["bytes"].encode()
    context = json.loads(raw)
    path = tmp_path / "migration.db"
    engine = create_engine(f"sqlite:///{path}")
    Base.metadata.create_all(engine)
    with engine.begin() as conn:
        conn.exec_driver_sql("CREATE TABLE schema_migrations(version INTEGER)")
        conn.exec_driver_sql("INSERT INTO schema_migrations VALUES(11)")
        conn.execute(HistoryRow.__table__.insert().values(id="one", user_id="owner", at=1,
                     input="", score="{}", svg="", ddl=context["document"]["source"]))
        conn.execute(PipelineHistoryLinkRow.__table__.insert().values(owner_id="owner", history_id="one",
            variation_id=context["variation_id"], revision=context["revision"], ddl_digest=context["ddl_digest"],
            fork_context_bytes=raw, fork_context_digest="bad"))
    engine.dispose()
    with sqlite3.connect(path) as conn:
        with pytest.raises(ValueError, match="v1_required"):
            migrate(conn)
        conn.execute("INSERT INTO app_settings(key,value,at) VALUES('saved_work_context_v1','{}',0)")
        conn.commit()
        with pytest.raises(ValueError, match="migration_refused"):
            migrate(conn)
        assert conn.execute("SELECT fork_context_bytes FROM pipeline_history_links").fetchone()[0] == raw
        assert conn.execute("SELECT count(*) FROM saved_context_bodies").fetchone()[0] == 0
        assert not conn.execute("SELECT 1 FROM app_settings WHERE key='saved_work_context_v2'").fetchone()
        conn.execute("UPDATE pipeline_history_links SET fork_context_digest=?", (hashlib.sha256(raw).hexdigest(),))
        conn.commit()
        assert migrate(conn)["migrated"] == 1
