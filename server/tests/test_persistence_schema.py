from __future__ import annotations

import ast
import hashlib
import json
from pathlib import Path

from sqlalchemy import create_engine, inspect
from sqlalchemy.dialects import sqlite
from sqlalchemy.schema import CreateIndex, CreateTable


SERVER_ROOT = Path(__file__).resolve().parents[1]
DB_PATH = SERVER_ROOT / "src" / "inku_server" / "db.py"
OWNER_PATH = SERVER_ROOT / "src" / "inku_server" / "persistence" / "schema.py"
SCHEMA_MODEL_NAMES = (
    "Base",
    "HistoryRow",
    "VariationAuthorityRow",
    "VariationAuthorityActionRow",
    "PipelineCandidateExecutionRow",
    "ProviderObservationRow",
    "CoerceTraceCatalogRow",
    "LineageNodeRow",
    "LineageEdgeRow",
    "OkugakiRow",
    "HistoryAclRow",
    "UnreadWordRow",
    "UserGroupRow",
    "UserAccountRow",
    "PermissionGroupRow",
    "UserPermissionGroupRow",
    "UserSessionRow",
    "ExternalIdentityRow",
    "AppSettingRow",
)
DB_COMPAT_MODEL_NAMES = tuple(
    name
    for name in SCHEMA_MODEL_NAMES
    if name
    not in {
        "AppSettingRow",
        "VariationAuthorityRow",
        "VariationAuthorityActionRow",
        "PipelineCandidateExecutionRow",
        "ProviderObservationRow",
        "PipelineHistoryLinkRow",
    }
)
AUTHORING_TABLE_NAMES = {
    "variation_authority",
    "variation_authority_actions",
    "pipeline_candidate_executions",
    "provider_observations",
    "pipeline_history_links",
    "saved_context_bodies",
    "saved_context_body_refs",
}
EXPECTED_TABLE_NAMES = {
    "history",
    "coerce_trace_catalogs",
    "lineage_nodes",
    "lineage_edges",
    "okugaki",
    "history_acl",
    "unread_words",
    "user_groups",
    "user_accounts",
    "permission_groups",
    "user_permission_groups",
    "user_sessions",
    "external_identities",
    "app_settings",
    *AUTHORING_TABLE_NAMES,
}
# Registry v7 adds recorded drawing options; fresh databases also include the listing indexes.
# Registry v8 adds the work title (2026-11-28).
# Registry v12 adds the process words (P9, 2026-12-06).
# Registry v13 adds the device that drew a work (2026-12-07).
# Registry v14 adds the two indexes the library's model filter reads (2026-12-08).
# Registry v15 indexes the resolved description language and trash state.
SINGLE_DDL_SCHEMA_SHA256 = "a9b454f17f260f9909f5b388916b6d3833fa1aa29a264ec9d26a6841945e93d7"


def _compiled_schema_payload(base, *, excluded_tables: set[str] | None = None) -> bytes:
    payload = []
    for table in base.metadata.tables.values():
        if table.name in (excluded_tables or set()):
            continue
        indexes = [
            str(CreateIndex(index).compile(dialect=sqlite.dialect()))
            for index in sorted(table.indexes, key=lambda item: item.name or "")
        ]
        payload.append(
            [table.name, str(CreateTable(table).compile(dialect=sqlite.dialect())), indexes]
        )
    return json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode()


def test_orm_schema_has_one_persistence_owner_and_creates_the_same_tables():
    assert OWNER_PATH.is_file(), "persistence.schema must own the ORM declarations"

    inline_classes = {
        node.name
        for node in ast.parse(DB_PATH.read_text()).body
        if isinstance(node, ast.ClassDef)
    }
    assert inline_classes.isdisjoint(SCHEMA_MODEL_NAMES)

    from inku_server import db
    from inku_server.persistence import schema

    for name in SCHEMA_MODEL_NAMES:
        assert hasattr(schema, name)
    for name in DB_COMPAT_MODEL_NAMES:
        assert getattr(db, name) is getattr(schema, name)
    assert not hasattr(db, "AppSettingRow")
    assert db.Base.metadata is schema.Base.metadata
    assert (
        hashlib.sha256(
            _compiled_schema_payload(
                schema.Base,
                excluded_tables=AUTHORING_TABLE_NAMES,
            )
        ).hexdigest()
        == SINGLE_DDL_SCHEMA_SHA256
    )

    engine = create_engine("sqlite:///:memory:", future=True)
    try:
        schema.Base.metadata.create_all(engine)
        assert set(inspect(engine).get_table_names()) == EXPECTED_TABLE_NAMES
    finally:
        engine.dispose()
