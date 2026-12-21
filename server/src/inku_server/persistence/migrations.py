"""Versioned, fail-closed startup coordination for the canonical SQLite DB."""

from __future__ import annotations

import hashlib
import json
import re
import time
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path

from sqlalchemy import text
from sqlalchemy.engine import Connection, Engine
from sqlalchemy.exc import OperationalError

from .backup import SQLiteSnapshot, create_sqlite_snapshot
from .invariants import require_integrity
from .schema import MODEL_VALUE_INDEXES, model_value_sql


class MigrationStateError(RuntimeError):
    """The database is not a recognized, safely migratable state."""


class MigrationExecutionError(MigrationStateError):
    """A migration failed after a verified safety snapshot was retained."""

    def __init__(self, snapshot: SQLiteSnapshot) -> None:
        super().__init__("migration failed after the safety snapshot completed")
        self.snapshot = snapshot


_PREVIOUS_MIGRATION_VERSION = 2
_PREVIOUS_MIGRATION_NAME = "candidate_authoring_sidecars"
_PREVIOUS_MIGRATION_MANIFEST = (
    "create-current-metadata-v1", "history-column-and-index-transforms-v1",
    "permission-and-owner-transforms-v1", "history-identity-and-lineage-transform-v1",
    "history-fts5-trigram-v1", "pk-and-canonical-history-invariants-v1",
    "variation-authority-and-action-sidecars-v1", "pipeline-candidate-execution-snapshots-v1",
    "pipeline-performance-history-links-v2",
)
_PREVIOUS_MIGRATION_CHECKSUM = hashlib.sha256(
    json.dumps(
        _PREVIOUS_MIGRATION_MANIFEST, separators=(",", ":")
    ).encode("utf-8")
).hexdigest()

_V1_MIGRATION_VERSION = 1
_V1_MIGRATION_NAME = "legacy_baseline"
_V1_MIGRATION_MANIFEST = (
    "create-current-metadata-v1", "history-column-and-index-transforms-v1",
    "permission-and-owner-transforms-v1", "history-identity-and-lineage-transform-v1",
    "history-fts5-trigram-v1", "pk-and-canonical-history-invariants-v1",
)
_V1_MIGRATION_CHECKSUM = hashlib.sha256(
    json.dumps(_V1_MIGRATION_MANIFEST, separators=(",", ":")).encode("utf-8")
).hexdigest()

LEGACY_V3_VERSION = 3
LEGACY_V3_NAME = "developer_provider_observations"
_V3_MIGRATION_MANIFEST = (
    *_PREVIOUS_MIGRATION_MANIFEST,
    "developer-provider-observations-v1",
)
LEGACY_V3_CHECKSUM = hashlib.sha256(
    json.dumps(_V3_MIGRATION_MANIFEST, separators=(",", ":")).encode("utf-8")
).hexdigest()

SINGLE_DDL_VERSION = 4
SINGLE_DDL_NAME = "single_history_ddl"
_SINGLE_DDL_MANIFEST = (
    *_V3_MIGRATION_MANIFEST, "ddl-priority-unicode-white-space-v1",
    "legacy-expanded-source-origin-v1", "drop-expanded-ddl-v1",
    "all-persistent-values-rowid-link-and-fts-invariants-v1",
)
SINGLE_DDL_CHECKSUM = hashlib.sha256(
    json.dumps(_SINGLE_DDL_MANIFEST, separators=(",", ":")).encode("utf-8")
).hexdigest()

IMAGE_VERSION = 5
IMAGE_NAME = "image_input_provenance"
_IMAGE_MANIFEST = (*_SINGLE_DDL_MANIFEST, "nullable-image-provenance-and-ddl-record-v1")
IMAGE_CHECKSUM = hashlib.sha256(
    json.dumps(_IMAGE_MANIFEST, separators=(",", ":")).encode("utf-8")
).hexdigest()
_V6_VERSION = 6
_V6_NAME = "all_works_in_history"
_V6_MANIFEST = (*_IMAGE_MANIFEST, "lineage-only-to-normal-v1")
_V6_CHECKSUM = hashlib.sha256(
    json.dumps(_V6_MANIFEST, separators=(",", ":")).encode("utf-8")
).hexdigest()
_V7_VERSION = 7
_V7_NAME = "draw_options_history"
_V7_MANIFEST = (*_V6_MANIFEST, "draw-options-request-columns-v1")
_V7_CHECKSUM = hashlib.sha256(
    json.dumps(_V7_MANIFEST, separators=(",", ":")).encode("utf-8")
).hexdigest()
_V8_VERSION = 8
_V8_NAME = "work_title_history"
_V8_MANIFEST = (*_V7_MANIFEST, "work-title-column-v1")
_V8_CHECKSUM = hashlib.sha256(
    json.dumps(_V8_MANIFEST, separators=(",", ":")).encode("utf-8")
).hexdigest()
_V9_VERSION = 9
_V9_NAME = "history_search_text"
_V9_MANIFEST = (*_V8_MANIFEST, "versioned-history-search-text-v1")
_V9_CHECKSUM = hashlib.sha256(json.dumps(_V9_MANIFEST, separators=(",", ":")).encode("utf-8")).hexdigest()
_V10_VERSION = 10
_V10_NAME = "remove_legacy_history_fts"
_V10_MANIFEST = (*_V9_MANIFEST, "remove-legacy-history-fts-v1")
_V10_CHECKSUM = hashlib.sha256(json.dumps(_V10_MANIFEST, separators=(",", ":")).encode("utf-8")).hexdigest()
_V11_VERSION = 11
_V11_NAME = "saved_context_bodies"
_V11_MANIFEST = (*_V10_MANIFEST, "saved-context-bodies-v1")
_V11_CHECKSUM = hashlib.sha256(json.dumps(_V11_MANIFEST, separators=(",", ":")).encode("utf-8")).hexdigest()
_V12_VERSION = 12
_V12_NAME = "kotei_history"
_V12_MANIFEST = (*_V11_MANIFEST, "kotei-request-column-v1")
_V12_CHECKSUM = hashlib.sha256(json.dumps(_V12_MANIFEST, separators=(",", ":")).encode("utf-8")).hexdigest()
_V13_VERSION = 13
_V13_NAME = "render_platform_history"
_V13_MANIFEST = (*_V12_MANIFEST, "render-platform-column-and-server-backfill-v1")
_V13_CHECKSUM = hashlib.sha256(json.dumps(_V13_MANIFEST, separators=(",", ":")).encode("utf-8")).hexdigest()
_V14_VERSION = 14
_V14_NAME = "history_model_indexes"
_V14_MANIFEST = (*_V13_MANIFEST, "history-model-value-indexes-v1")
_V14_CHECKSUM = hashlib.sha256(json.dumps(_V14_MANIFEST, separators=(",", ":")).encode("utf-8")).hexdigest()
MIGRATION_VERSION = 15
MIGRATION_NAME = "history_instruction_language"
_MIGRATION_MANIFEST = (*_V14_MANIFEST, "history-instruction-language-backfill-and-index-v1")
MIGRATION_CHECKSUM = hashlib.sha256(json.dumps(_MIGRATION_MANIFEST, separators=(",", ":")).encode("utf-8")).hexdigest()
IMAGE_HISTORY_COLUMNS = ("image_provenance", "image_ddl")
DRAW_OPTIONS_HISTORY_COLUMNS = ("draw_route", "sketch_requested", "composition_requested")
TITLE_HISTORY_COLUMNS = ("title",)
# The process words a work from a description was drawn with (P9, 2026-12-06):
# registry v12. Kept apart from DRAW_OPTIONS_HISTORY_COLUMNS, which v7 adds and
# every start checks, so a v11 database is upgraded rather than refused.
KOTEI_HISTORY_COLUMNS = ("kotei_requested",)
# The device that drew a work (2026-12-07): registry v13. render_build_number
# is older; only this column is added.
RENDER_PLATFORM_HISTORY_COLUMNS = ("render_platform",)
# Run once, inside the v13 upgrade and never at a later start: a work with a
# build number was drawn by this Server, because an import wrote no build
# number before v13. After v13 an imported work may carry a build without a
# device, and filling it again would name the wrong device.
RENDER_PLATFORM_BACKFILL_SQL = (
    "UPDATE history SET render_platform = 'server' "
    "WHERE render_platform IS NULL AND render_build_number IS NOT NULL AND render_build_number <> ''"
)
# The library's model filter and its counts (2026-12-08): registry v14 adds two
# indexes on each work's model value (schema.model_value_sql), with `trashed`.
# The two model columns sit after the SVG, so a table read walks each drawing's
# overflow pages; on 7,439 works on SQLite 3.37.2 a filtered page took 0.46 s
# and the counts 0.69 s, against 0.01-0.02 s from these indexes. Unlike the
# listing indexes that a current database may lack (11-28 review D6), these
# come with the registry row, so every current database holds them and a start
# checks them. No row or column changes.
MODEL_INDEX_SQL = tuple(
    f"CREATE INDEX IF NOT EXISTS {name} ON history ({model_value_sql(column)}, trashed)"
    for name, column in MODEL_VALUE_INDEXES
)

_REGISTRY_DDL = """
CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    checksum TEXT NOT NULL,
    applied_at INTEGER NOT NULL
)
"""
_EXCLUDED_PREFIXES = ("sqlite_", "history_fts", "history_search")
PRODUCTION_STAGE0_FINGERPRINT = "ae5bc3143a1e18c5b6b6f0aeb90254bacd009c052e58b7283f68f81c7f906b6f"
RELEASE_COMPOSE_STAGE0_FINGERPRINT = (
    "00182358802ef2a7b522dfff3263eae850d676eb7fc90d10bd0c27d23275de6c"
)

# Exact fixture fingerprints are added only when a supported init_db fixture is
# characterized. Partial schemas used to test a transform helper do not belong
# here. The production Stage 0 fingerprint is the first accepted legacy shape.
ACCEPTED_LEGACY_STATES: dict[tuple[str, str], str] = {
    (PRODUCTION_STAGE0_FINGERPRINT, "complete"): "production-stage0",
    (RELEASE_COMPOSE_STAGE0_FINGERPRINT, "complete"): "release-compose-stage0",
    (
        "929e05c6a0b86201b4d3fd607469e38329a8858943c64185e6f4cf9fab8c8790",
        "complete",
    ): "local-development-stage0",
    (
        "c5f965b2309bea96288c56b78dd8e67dd2ab80f277b1479d34afe51c0f012e52",
        "complete",
    ): "fixture-current-without-registry",
    (
        "01f03f2602e5a98c8fa2129195e0243db1375054cfeedd28265260a0d6d27737",
        "absent",
    ): "fixture-v175",
    (
        "4e431e35915f5cf7673ca888a0e66b9f4b8ac25257a84b83274652fa85e05236",
        "absent",
    ): "fixture-pre-compose-fallback",
    (
        "74b85c989bf1166378c4b6719244607e70bf30969ec3a08ffb1a5498abccbff2",
        "absent",
    ): "fixture-pre-sketch-state",
    (
        "1b6d862a48016f52de9cdbe8965393336fbf71b87f6334965a887432587237a2",
        "absent",
    ): "fixture-pre-share",
}

_FTS_TABLES = {
    "history_fts",
    "history_fts_config",
    "history_fts_data",
    "history_fts_docsize",
    "history_fts_idx",
}
_FTS_TRIGGERS = {"history_fts_ai", "history_fts_ad", "history_fts_au"}
_FTS_SCHEMA_DIGESTS = {
    "79f29c365a5035187af3be772e32ae0cb083fb3216d19e9471dcbfd255ed4d1f",
}


@dataclass(frozen=True)
class MigrationOutcome:
    """Bounded startup evidence; paths are retained only for local recovery."""

    mode: str
    fts_enabled: bool
    fingerprint_name: str | None = None
    snapshot: SQLiteSnapshot | None = None
    normalized_works: int = 0
    normalized_nodes: int = 0
    render_platform_backfilled: int = 0


@dataclass(frozen=True)
class MigrationBaselineCallbacks:
    """Own the callbacks that create and seed the startup baseline.

    The legacy transforms are not here: startup only creates or confirms a
    current database, and an old database is restored through the frozen
    ``legacy_restore`` path, which builds its own callbacks (11-28 review C2).
    """

    metadata: object
    session_factory: Callable[..., object]
    ensure_default_user_group: Callable[[object], object]
    ensure_permission_groups: Callable[[object], object]
    ensure_bootstrap_admin: Callable[[object], object]

    def create_schema(self, connection) -> None:
        self.metadata.create_all(bind=connection)

    def seed_fresh(self, connection) -> None:
        """Seed only rows required by a new, already-current database."""
        with self.session_factory(
            bind=connection,
            autocommit=False,
            autoflush=False,
        ) as session:
            self.ensure_default_user_group(session)
            self.ensure_permission_groups(session)
            self.ensure_bootstrap_admin(session)
            session.flush()


@dataclass(frozen=True)
class RenamedCatalogNameplateMigrator:
    """Point the display column at the id a renamed catalog answers to today.

    Only `catalog_id` moves. `render_color_catalog_id` is the id the work was
    DRAWN with, and the renderer hashes it into the seed that assigns each
    chromatic work color, so rewriting it would repaint the work out of its own
    unchanged snapshot -- the very silence this whole change exists to end
    (author's ruling 2026-08-09). `render_color_map` is never touched by
    anything here.

    Idempotent: after the first pass no row matches an old id any more.
    """

    renamed_catalog_ids: Mapping[str, str]
    text_fn: Callable[[str], object]

    def migrate(self, connection) -> None:
        for old_id, new_id in self.renamed_catalog_ids.items():
            try:
                connection.execute(
                    self.text_fn(
                        "UPDATE history SET catalog_id = :new_id WHERE catalog_id = :old_id"
                    ),
                    {"new_id": new_id, "old_id": old_id},
                )
            except Exception as exc:  # noqa: BLE001
                raise RuntimeError(
                    f"failed to migrate renamed color catalog nameplate: {old_id} -> {new_id}"
                ) from exc


@dataclass(frozen=True)
class LegacyHistoryFtsInstaller:
    """Install legacy history FTS only when its external content is usable.

    Focused transform fixtures can predate columns that the historical init_db
    baseline always had. They exercise the column transform only; creating an
    unusable external-content FTS table would leave a partial installation for
    the next startup to reject.
    """

    required_columns: frozenset[str]
    inspect_fn: Callable[[object], object]
    install_fn: Callable[..., bool]

    def install(self, connection) -> bool:
        history_columns = {
            column["name"]
            for column in self.inspect_fn(connection).get_columns("history")
        }
        if not self.required_columns <= history_columns:
            return False
        return self.install_fn(connection, rebuild=True)


def _canonical_schema_objects(connection: Connection) -> list[dict[str, str]]:
    rows = connection.exec_driver_sql(
        "SELECT type, name, tbl_name, sql FROM sqlite_master "
        "WHERE type IN ('table', 'index', 'trigger', 'view') ORDER BY type, name"
    ).mappings()
    normalized: list[dict[str, str]] = []
    for row in rows:
        name = str(row["name"])
        if name.startswith(_EXCLUDED_PREFIXES):
            continue
        normalized.append(
            {
                "type": str(row["type"]).lower(),
                "name": name,
                "table": str(row["tbl_name"]),
                "sql": re.sub(r"\s+", " ", str(row["sql"] or "")).strip(),
            }
        )
    return sorted(normalized, key=lambda item: (item["type"], item["name"], item["table"]))


def schema_fingerprint(connection: Connection) -> str:
    """Return the I-370 canonical legacy schema digest."""
    payload = json.dumps(
        _canonical_schema_objects(connection),
        ensure_ascii=False,
        separators=(",", ":"),
        sort_keys=True,
    ).encode("utf-8")
    return hashlib.sha256(payload).hexdigest()


def history_fts_state(connection: Connection) -> str:
    """Classify the optional FTS installation without repairing partial state."""
    rows = connection.exec_driver_sql(
        "SELECT type, name, tbl_name, sql FROM sqlite_master WHERE name LIKE 'history_fts%'"
    ).mappings().all()
    tables = {str(row["name"]) for row in rows if row["type"] == "table"}
    triggers = {str(row["name"]) for row in rows if row["type"] == "trigger"}
    if not tables and not triggers:
        return "absent"
    normalized = sorted(
        (
            {
                "type": str(row["type"]).lower(),
                "name": str(row["name"]),
                "table": str(row["tbl_name"]),
                "sql": re.sub(r"\s+", " ", str(row["sql"] or "")).strip(),
            }
            for row in rows
        ),
        key=lambda item: (item["type"], item["name"], item["table"]),
    )
    digest = hashlib.sha256(
        json.dumps(
            normalized,
            ensure_ascii=False,
            separators=(",", ":"),
            sort_keys=True,
        ).encode("utf-8")
    ).hexdigest()
    if (
        tables == _FTS_TABLES
        and triggers == _FTS_TRIGGERS
        and digest in _FTS_SCHEMA_DIGESTS
    ):
        return "complete"
    return "partial"


def _create_registry(connection: Connection) -> None:
    connection.exec_driver_sql(_REGISTRY_DDL)


def _record_baseline(connection: Connection, version: int = MIGRATION_VERSION,
                     name: str = MIGRATION_NAME, checksum: str = MIGRATION_CHECKSUM) -> None:
    connection.execute(
        text(
            "INSERT INTO schema_migrations(version, name, checksum, applied_at) "
            "VALUES (:version, :name, :checksum, :applied_at)"
        ),
        {
            "version": version,
            "name": name,
            "checksum": checksum,
            "applied_at": int(time.time() * 1000),
        },
    )


def _require_single_ddl_schema(connection: Connection) -> None:
    columns = {row[1]: row for row in connection.exec_driver_sql("PRAGMA table_info(history)")}
    if "expanded_ddl" in columns or not {"ddl", "ddl_source_origin"} <= columns.keys():
        raise MigrationStateError("registry and single-DDL physical schema disagree")
    for name in ("ddl", "ddl_source_origin"):
        if columns[name][3] or columns[name][2].upper() != "TEXT":
            raise MigrationStateError("single-DDL fields must be nullable TEXT")


def _require_image_history_schema(connection: Connection) -> None:
    columns = {row[1]: row for row in connection.exec_driver_sql("PRAGMA table_info(history)")}
    if not set(IMAGE_HISTORY_COLUMNS) <= columns.keys():
        raise MigrationStateError("registry and image history physical schema disagree")
    for name in IMAGE_HISTORY_COLUMNS:
        if columns[name][3] or columns[name][2].upper() != "TEXT" or columns[name][4] is not None:
            raise MigrationStateError("image history fields must be nullable TEXT without a default")


def _require_draw_options_history_schema(connection: Connection) -> None:
    columns = {row[1]: row for row in connection.exec_driver_sql("PRAGMA table_info(history)")}
    if not set(DRAW_OPTIONS_HISTORY_COLUMNS) <= columns.keys():
        raise MigrationStateError("registry and draw options history schema disagree")
    for name in DRAW_OPTIONS_HISTORY_COLUMNS:
        if columns[name][3] or columns[name][2].upper() != "VARCHAR" or columns[name][4] is not None:
            raise MigrationStateError("draw options fields must be nullable VARCHAR without a default")


def _require_title_history_schema(connection: Connection) -> None:
    columns = {row[1]: row for row in connection.exec_driver_sql("PRAGMA table_info(history)")}
    if not set(TITLE_HISTORY_COLUMNS) <= columns.keys():
        raise MigrationStateError("registry and work title history schema disagree")
    for name in TITLE_HISTORY_COLUMNS:
        if columns[name][3] or columns[name][2].upper() != "TEXT" or columns[name][4] is not None:
            raise MigrationStateError("the work title must be nullable TEXT without a default")


def _require_kotei_history_schema(connection: Connection) -> None:
    columns = {row[1]: row for row in connection.exec_driver_sql("PRAGMA table_info(history)")}
    if not set(KOTEI_HISTORY_COLUMNS) <= columns.keys():
        raise MigrationStateError("registry and process words history schema disagree")
    for name in KOTEI_HISTORY_COLUMNS:
        if columns[name][3] or columns[name][2].upper() != "VARCHAR" or columns[name][4] is not None:
            raise MigrationStateError("the process words field must be nullable VARCHAR without a default")


def _require_render_platform_history_schema(connection: Connection) -> None:
    columns = {row[1]: row for row in connection.exec_driver_sql("PRAGMA table_info(history)")}
    if not set(RENDER_PLATFORM_HISTORY_COLUMNS) <= columns.keys():
        raise MigrationStateError("registry and render platform history schema disagree")
    for name in RENDER_PLATFORM_HISTORY_COLUMNS:
        if columns[name][3] or columns[name][2].upper() != "VARCHAR" or columns[name][4] is not None:
            raise MigrationStateError("the render platform field must be nullable VARCHAR without a default")


def _require_model_index(connection: Connection) -> None:
    for name, column in MODEL_VALUE_INDEXES:
        keys = [(row[1], row[2]) for row in connection.exec_driver_sql(f'PRAGMA index_xinfo("{name}")') if row[5]]
        sql = connection.exec_driver_sql(
            "SELECT sql FROM sqlite_master WHERE type = 'index' AND tbl_name = 'history' AND name = ?", (name,)
        ).scalar()
        if len(keys) != 2 or keys[0] != (-2, None) or keys[1][1] != "trashed" or not sql or model_value_sql(column) not in sql:
            raise MigrationStateError("registry and history model index disagree")


def _require_language_index(connection: Connection) -> None:
    columns = [row[2] for row in connection.exec_driver_sql('PRAGMA index_info("ix_history_instruction_lang_trashed")')]
    if columns != ["instruction_lang_resolved", "trashed"]:
        raise MigrationStateError("registry and history language index disagree")


def _backfill_instruction_language(connection: Connection) -> int:
    from ..language_support.registry import resolve_instruction_lang

    rows = connection.exec_driver_sql(
        "SELECT id, source_text, instruction_lang_requested FROM history WHERE instruction_lang_resolved IS NULL"
    ).all()
    values = [(requested if requested in ('ja', 'en') else resolve_instruction_lang(source or '', 'auto'), row_id)
              for row_id, source, requested in rows]
    if values:
        connection.exec_driver_sql(
            "UPDATE history SET instruction_lang_resolved = ? WHERE id = ? AND instruction_lang_resolved IS NULL", values
        )
    return len(values)


def _verify_registry(connection: Connection) -> str:
    rows = connection.exec_driver_sql(
        "SELECT version, name, checksum FROM schema_migrations ORDER BY version"
    ).fetchall()
    current = [(MIGRATION_VERSION, MIGRATION_NAME, MIGRATION_CHECKSUM)]
    v14 = [(_V14_VERSION, _V14_NAME, _V14_CHECKSUM)]
    v13 = [(_V13_VERSION, _V13_NAME, _V13_CHECKSUM)]
    v12 = [(_V12_VERSION, _V12_NAME, _V12_CHECKSUM)]
    v11 = [(_V11_VERSION, _V11_NAME, _V11_CHECKSUM)]
    v10 = [(_V10_VERSION, _V10_NAME, _V10_CHECKSUM)]
    v9 = [(_V9_VERSION, _V9_NAME, _V9_CHECKSUM)]
    v8 = [(_V8_VERSION, _V8_NAME, _V8_CHECKSUM)]
    v7 = [(_V7_VERSION, _V7_NAME, _V7_CHECKSUM)]
    v6 = [(_V6_VERSION, _V6_NAME, _V6_CHECKSUM)]
    image = [(IMAGE_VERSION, IMAGE_NAME, IMAGE_CHECKSUM)]
    single_ddl = [(SINGLE_DDL_VERSION, SINGLE_DDL_NAME, SINGLE_DDL_CHECKSUM)]
    v3 = [(LEGACY_V3_VERSION, LEGACY_V3_NAME, LEGACY_V3_CHECKSUM)]
    previous = [
        (
            _PREVIOUS_MIGRATION_VERSION,
            _PREVIOUS_MIGRATION_NAME,
            _PREVIOUS_MIGRATION_CHECKSUM,
        )
    ]
    v1 = [(_V1_MIGRATION_VERSION, _V1_MIGRATION_NAME, _V1_MIGRATION_CHECKSUM)]
    prefixes = ([], single_ddl, v3, v3 + single_ddl)
    older = [prefix + suffix + prior + before for prefix in prefixes for suffix in ([], image)
             for prior in ([], v6) for before in ([], v7)]
    prior_v10 = [v10, v9 + v10] + [base + v8 + v9 + v10 for base in older]
    prior_v11 = [v11] + [base + v11 for base in prior_v10]
    prior_v12 = [v12] + [base + v12 for base in prior_v11]
    prior_v13 = [v13] + [base + v13 for base in prior_v12]
    prior_v14 = [v14] + [base + v14 for base in prior_v13]
    if rows == current or any(rows == base + current for base in prior_v14):
        return "current"
    if rows in prior_v14:
        return "v14"
    if rows in prior_v13:
        return "v13"
    if rows in prior_v12:
        return "v12"
    if rows in prior_v11:
        return "v11"
    if rows in prior_v10:
        return "v10"
    if rows == v9 or any(rows == base + v8 + v9 for base in older):
        return "v9"
    if any(rows == base + v8 for base in older):
        return "v8"
    if any(rows == prefix + suffix + prior + v7 for prefix in prefixes for suffix in ([], image) for prior in ([], v6)):
        return "v7"
    if any(rows == prefix + suffix + v6 for prefix in prefixes for suffix in ([], image)):
        return "v6"
    if any(rows == prefix + image for prefix in prefixes):
        return "image"
    if rows in (single_ddl, v3 + single_ddl):
        return "single_ddl"
    if rows == v3:
        return "v3"
    if rows == previous:
        return "previous"
    if rows == v1:
        return "v1"
    raise MigrationStateError(
        "schema_migrations does not match a reviewed baseline"
    )


def install_history_fts(connection: Connection, *, rebuild: bool) -> bool:
    """Install the canonical FTS objects, optionally indexing legacy rows once."""
    state = history_fts_state(connection)
    if state == "partial":
        raise MigrationStateError("history FTS objects are internally inconsistent")
    if state == "complete":
        if rebuild:
            connection.exec_driver_sql("INSERT INTO history_fts(history_fts) VALUES ('rebuild')")
        return True
    try:
        connection.exec_driver_sql(
            "CREATE VIRTUAL TABLE history_fts USING fts5("
            "input, ddl, stage1_model, stage2_model, catalog_id, "
            "content='history', content_rowid='rowid', tokenize='trigram')"
        )
    except OperationalError as exc:
        # FTS is optional only when SQLite lacks the module. Lock, I/O, and
        # corruption failures must abort startup rather than disable search.
        if "no such module: fts5" in str(exc.orig).lower():
            return False
        raise MigrationStateError("history FTS table creation failed") from exc
    except Exception as exc:
        raise MigrationStateError("history FTS table creation failed") from exc
    trigger_sql = (
        """CREATE TRIGGER history_fts_ai AFTER INSERT ON history BEGIN
        INSERT INTO history_fts(rowid, input, ddl, stage1_model, stage2_model, catalog_id)
        VALUES (new.rowid, new.input, new.ddl, new.stage1_model, new.stage2_model, new.catalog_id);
        END""",
        """CREATE TRIGGER history_fts_ad AFTER DELETE ON history BEGIN
        INSERT INTO history_fts(history_fts, rowid, input, ddl, stage1_model, stage2_model, catalog_id)
        VALUES ('delete', old.rowid, old.input, old.ddl, old.stage1_model, old.stage2_model, old.catalog_id);
        END""",
        """CREATE TRIGGER history_fts_au AFTER UPDATE OF input, ddl, stage1_model, stage2_model, catalog_id ON history BEGIN
        INSERT INTO history_fts(history_fts, rowid, input, ddl, stage1_model, stage2_model, catalog_id)
        VALUES ('delete', old.rowid, old.input, old.ddl, old.stage1_model, old.stage2_model, old.catalog_id);
        INSERT INTO history_fts(rowid, input, ddl, stage1_model, stage2_model, catalog_id)
        VALUES (new.rowid, new.input, new.ddl, new.stage1_model, new.stage2_model, new.catalog_id);
        END""",
    )
    try:
        for statement in trigger_sql:
            connection.exec_driver_sql(statement)
        if rebuild:
            connection.exec_driver_sql("INSERT INTO history_fts(history_fts) VALUES ('rebuild')")
    except Exception as exc:
        raise MigrationStateError("history FTS installation failed after table creation") from exc
    return True


def _user_tables(connection: Connection) -> set[str]:
    return {
        str(row[0])
        for row in connection.exec_driver_sql(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"
        )
    }


def _begin_immediate(connection: Connection) -> None:
    connection.exec_driver_sql("BEGIN IMMEDIATE")


def _require_history_search_schema(connection: Connection) -> None:
    columns = {row[1]: row for row in connection.exec_driver_sql("PRAGMA table_info(history_search)")}
    if set(columns) != {"id", "history_id", "rule_version", "text"}:
        raise MigrationStateError("registry and history search schema disagree")
    if columns["id"][5] != 1 or any(not columns[name][3] for name in ("history_id", "rule_version", "text")):
        raise MigrationStateError("invalid history search column constraints")
    unique = any(row[2] and [col[2] for col in connection.exec_driver_sql(f'PRAGMA index_info("{row[1]}")')] == ["history_id"]
                 for row in connection.exec_driver_sql("PRAGMA index_list(history_search)"))
    triggers = {row[0] for row in connection.exec_driver_sql("SELECT name FROM sqlite_master WHERE type='trigger' AND tbl_name='history' AND name LIKE 'history_search_invalidate_%'")}
    if not unique or triggers != {"history_search_invalidate_update", "history_search_invalidate_delete"}:
        raise MigrationStateError("invalid history search indexes or triggers")


def _remove_history_fts(connection: Connection) -> None:
    state = history_fts_state(connection)
    if state == "partial":
        raise MigrationStateError("history FTS objects are internally inconsistent")
    if state == "complete":
        for name in sorted(_FTS_TRIGGERS):
            connection.exec_driver_sql(f'DROP TRIGGER "{name}"')
        connection.exec_driver_sql("DROP TABLE history_fts")


def _upgrade_history(*, engine: Engine, database_path: Path | None,
                     fts_enabled: bool, previous_state: str) -> MigrationOutcome:
    if database_path is None:
        raise MigrationStateError("an existing in-memory database cannot be snapshotted")
    snapshot = create_sqlite_snapshot(database_path, database_path.parent / "migration-backups" /
                                      f"{database_path.stem}-pre-v{MIGRATION_VERSION}-{time.time_ns()}.db")
    with engine.connect() as connection:
        _begin_immediate(connection)
        try:
            if _verify_registry(connection) != previous_state:
                raise MigrationStateError("registered schema changed before writer lock")
            _require_single_ddl_schema(connection)
            if previous_state == "single_ddl":
                columns = {row[1] for row in connection.exec_driver_sql("PRAGMA table_info(history)")}
                if set(IMAGE_HISTORY_COLUMNS) & columns:
                    raise MigrationStateError("v4 registry contains a partial image history schema")
                for name in IMAGE_HISTORY_COLUMNS:
                    connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} TEXT")
            _require_image_history_schema(connection)
            works = nodes = 0
            if previous_state not in ("v6", "v7", "v8", "v9", "v10", "v11", "v12", "v13", "v14"):
                works = connection.exec_driver_sql("UPDATE history SET history_visibility = 'normal' WHERE history_visibility = 'lineage_only'").rowcount
                nodes = connection.exec_driver_sql("UPDATE lineage_nodes SET state = 'active' WHERE state = 'lineage_only'").rowcount
            columns = {row[1] for row in connection.exec_driver_sql("PRAGMA table_info(history)")}
            if previous_state not in ("v7", "v8", "v9", "v10", "v11", "v12", "v13", "v14"):
                if set(DRAW_OPTIONS_HISTORY_COLUMNS) & columns:
                    raise MigrationStateError("older registry contains draw options history columns")
                for name in DRAW_OPTIONS_HISTORY_COLUMNS:
                    connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} VARCHAR")
            _require_draw_options_history_schema(connection)
            if previous_state not in ("v8", "v9", "v10", "v11", "v12", "v13", "v14"):
                if set(TITLE_HISTORY_COLUMNS) & columns:
                    raise MigrationStateError("older registry contains the work title column")
                for name in TITLE_HISTORY_COLUMNS:
                    connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} TEXT")
                _record_baseline(connection, _V8_VERSION, _V8_NAME, _V8_CHECKSUM)
            _require_title_history_schema(connection)
            from . import history_search_index
            if previous_state not in ("v9", "v10", "v11", "v12", "v13", "v14"):
                history_search_index.install_schema(connection)
                history_search_index.reconcile(connection)
                _record_baseline(connection, _V9_VERSION, _V9_NAME, _V9_CHECKSUM)
            else:
                _require_history_search_schema(connection)
                history_search_index.refresh_update_trigger(connection)
                history_search_index.reconcile(connection)
            _remove_history_fts(connection)
            if previous_state not in ("v10", "v11", "v12", "v13", "v14"):
                _record_baseline(connection, _V10_VERSION, _V10_NAME, _V10_CHECKSUM)
            if previous_state not in ("v11", "v12", "v13", "v14"):
                from .schema import SavedContextBodyRow, SavedContextBodyRefRow
                SavedContextBodyRow.__table__.create(connection)
                SavedContextBodyRefRow.__table__.create(connection)
                _record_baseline(connection, _V11_VERSION, _V11_NAME, _V11_CHECKSUM)
            if previous_state not in ("v12", "v13", "v14"):
                if set(KOTEI_HISTORY_COLUMNS) & columns:
                    raise MigrationStateError("older registry contains the process words column")
                for name in KOTEI_HISTORY_COLUMNS:
                    connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} VARCHAR")
                _record_baseline(connection, _V12_VERSION, _V12_NAME, _V12_CHECKSUM)
            _require_kotei_history_schema(connection)
            backfilled = 0
            if previous_state not in ("v13", "v14"):
                if set(RENDER_PLATFORM_HISTORY_COLUMNS) & columns:
                    raise MigrationStateError("older registry contains the render platform column")
                for name in RENDER_PLATFORM_HISTORY_COLUMNS:
                    connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} VARCHAR")
                if "render_build_number" in columns:
                    backfilled = connection.exec_driver_sql(RENDER_PLATFORM_BACKFILL_SQL).rowcount
                _record_baseline(connection, _V13_VERSION, _V13_NAME, _V13_CHECKSUM)
            _require_render_platform_history_schema(connection)
            if previous_state == "v14":
                _require_model_index(connection)
            else:
                for ddl in MODEL_INDEX_SQL:
                    connection.exec_driver_sql(ddl)
            _require_model_index(connection)
            if previous_state != "v14":
                _record_baseline(connection, _V14_VERSION, _V14_NAME, _V14_CHECKSUM)
            _backfill_instruction_language(connection)
            connection.exec_driver_sql("CREATE INDEX IF NOT EXISTS ix_history_instruction_lang_trashed ON history (instruction_lang_resolved, trashed)")
            _require_language_index(connection)
            require_integrity(connection)
            _record_baseline(connection)
            connection.commit()
        except Exception as exc:
            connection.rollback()
            raise MigrationExecutionError(snapshot) from exc
    return MigrationOutcome(mode="registered_upgrade", fts_enabled=False,
                            fingerprint_name=previous_state, snapshot=snapshot,
                            normalized_works=works, normalized_nodes=nodes,
                            render_platform_backfilled=backfilled)


def ensure_current_schema(
    *,
    engine: Engine,
    database_path: Path | None,
    create_schema: Callable[[Connection], None],
    seed_fresh: Callable[[Connection], None],
) -> MigrationOutcome:
    """Create or verify current storage; add nullable image fields to v4.

    Historical upgrades belong to ``legacy_v3_migrations`` and the isolated restore entry.
    """
    with engine.connect() as connection:
        tables = _user_tables(connection)
        if not tables:
            _begin_immediate(connection)
            try:
                create_schema(connection)
                _create_registry(connection)
                seed_fresh(connection)
                from . import history_search_index
                history_search_index.install_schema(connection)
                history_search_index.reconcile(connection)
                _require_single_ddl_schema(connection)
                _require_image_history_schema(connection)
                _require_draw_options_history_schema(connection)
                _require_title_history_schema(connection)
                _require_kotei_history_schema(connection)
                _require_render_platform_history_schema(connection)
                _require_model_index(connection)
                _require_language_index(connection)
                _require_history_search_schema(connection)
                require_integrity(connection)
                _record_baseline(connection)
                connection.commit()
            except Exception:
                connection.rollback()
                raise
            return MigrationOutcome(mode="fresh", fts_enabled=False)

        if "schema_migrations" in tables:
            registry_state = _verify_registry(connection)
            state = history_fts_state(connection)
            if state == "partial":
                raise MigrationStateError("history FTS objects are internally inconsistent")
            if registry_state == "current":
                from . import history_search_index
                _require_single_ddl_schema(connection)
                _require_image_history_schema(connection)
                _require_draw_options_history_schema(connection)
                _require_title_history_schema(connection)
                _require_kotei_history_schema(connection)
                _require_render_platform_history_schema(connection)
                _require_model_index(connection)
                _require_language_index(connection)
                _require_history_search_schema(connection)
                history_search_index.refresh_update_trigger(connection)
                if state != "absent":
                    raise MigrationStateError("legacy history FTS remains after v10")
                history_search_index.reconcile(connection)
                connection.commit()
                return MigrationOutcome(
                    mode="current", fts_enabled=False
                )
            if registry_state in ("single_ddl", "image", "v6", "v7", "v8", "v9", "v10", "v11", "v12", "v13", "v14"):
                _require_single_ddl_schema(connection)
                return _upgrade_history(engine=engine, database_path=database_path,
                                        fts_enabled=state == "complete", previous_state=registry_state)
            raise MigrationStateError(
                "manual history DDL migration required; use migrate_history_ddl.py "
                "on a verified copy before starting this release"
            )
        else:
            fingerprint = schema_fingerprint(connection)
            fts_state = history_fts_state(connection)
            if fts_state == "partial":
                raise MigrationStateError(
                    "history FTS objects are internally inconsistent"
                )
            fingerprint_name = ACCEPTED_LEGACY_STATES.get(
                (fingerprint, fts_state)
            )
            if fingerprint_name is None:
                raise MigrationStateError(
                    "unrecognized pre-registry SQLite schema: "
                    f"fingerprint={fingerprint} fts={fts_state}"
                )
            require_integrity(connection)
            raise MigrationStateError(
                "manual legacy restoration and history DDL migration required; "
                "restore an isolated copy before starting this release"
            )
