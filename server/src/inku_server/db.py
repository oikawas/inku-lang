"""Canonical SQLite models, queries, and compatibility façade."""
from __future__ import annotations

import json
import logging
import os
import secrets
import threading
import time
import uuid
from collections.abc import Callable
from contextlib import nullcontext
from pathlib import Path

from sqlalchemy import inspect, text
from sqlalchemy.orm import Session, sessionmaker

from .color_catalogs import RENAMED_COLOR_CATALOG_IDS
from .description_labels import description_group_key
from .identity import description_hash, render_hash
from .limits import normalize_render_limit_settings
from .plugins import canvas_aspect_ratio_for_aspect, normalize_canvas_aspect_id
from .persistence import accounts as _accounts
from .persistence.backup import (
    DB_BACKUP_DEFAULT_SETTINGS as _DB_BACKUP_DEFAULT_SETTINGS,  # noqa: F401
    DB_BACKUP_LIST_LIMIT as _DB_BACKUP_LIST_LIMIT,
    DB_BACKUP_SETTINGS_KEY as _DB_BACKUP_SETTINGS_KEY,  # noqa: F401
    BackupService as _BackupService,
)
from .persistence import feedback as _feedback
from .persistence import groups as _groups
from .persistence import history as _history
from .persistence.model_filter import HistoryModelCounter as _HistoryModelCounter, ModelFilter
from .persistence import lineage as _lineage
from .persistence import legacy_schema as _legacy_schema
from .persistence import migrations as _migrations
from .persistence import access as _access
from .persistence import okugaki as _okugaki
from .persistence import sessions as _sessions
from .persistence import settings as _settings
from .persistence import variation_authority as _variation_authority
from .persistence import engine as _persistence_engine
from .persistence.config import CANONICAL_DB_ENV, PERSISTENCE_CONFIG, sqlite_database_path
from .persistence.engine import CANONICAL_SQLITE_PRAGMAS, create_sqlite_engine
from .persistence.legacy_schema import (
    HISTORY_COLUMN_MIGRATIONS as _HISTORY_COLUMN_MIGRATIONS,
    HISTORY_INDEX_MIGRATIONS as _HISTORY_INDEX_MIGRATIONS,
    LINEAGE_KIND_RENAMES as _LINEAGE_KIND_RENAMES,
    LINEAGE_NODE_COLUMN_MIGRATIONS as _LINEAGE_NODE_COLUMN_MIGRATIONS,
    LINEAGE_NODE_INDEX_MIGRATIONS as _LINEAGE_NODE_INDEX_MIGRATIONS,
    USER_ACCOUNT_COLUMN_MIGRATIONS as _USER_ACCOUNT_COLUMN_MIGRATIONS,
)
from .persistence.schema import (
    Base,
    CoerceTraceCatalogRow,
    ExternalIdentityRow,  # noqa: F401 - compatibility re-export for direct identity readers
    HistoryAclRow,
    HistoryRow,
    LineageEdgeRow,
    LineageNodeRow,
    OkugakiRow,
    PermissionGroupRow,  # noqa: F401 - compatibility re-export for direct integrity readers
    UnreadWordRow,  # noqa: F401 - compatibility re-export for direct integrity readers
    UserAccountRow,
    UserGroupRow,
    UserPermissionGroupRow,  # noqa: F401 - compatibility re-export for direct integrity readers
    UserSessionRow,  # noqa: F401 - compatibility re-export for direct session readers
)
from .persistence.migrations import MigrationExecutionError, ensure_current_schema, install_history_fts
from .persistence import search as _history_search
from .persistence import history_search_index as _history_search_index
from .persistence.search import HistorySearchService as _HistorySearchService
from .persistence.settings import AppSettingsStore

_SESSION_MAX_AGE_SECONDS = int(os.getenv("INKU_SESSION_COOKIE_MAX_AGE", str(60 * 60 * 24 * 30)))

engine = create_sqlite_engine(
    PERSISTENCE_CONFIG.canonical_url,
    setting=CANONICAL_DB_ENV,
    pragmas=CANONICAL_SQLITE_PRAGMAS,
)

SessionLocal = sessionmaker(bind=engine, autocommit=False, autoflush=False)
_history_search_index.register_session_hooks(SessionLocal)
_logger = logging.getLogger(__name__)
_HISTORY_FTS_ENABLED = False
LINEAGE_DERIVATION_KINDS = _history.LINEAGE_DERIVATION_KINDS

# What a member may do.  Fixed on purpose: a user-extensible set would make the
# authorization branches resolve at runtime, and nothing could be asserted about
# them.  Per-object sharing is a different mechanism and does not live here.
PERMISSION_GROUPS = _groups.PERMISSION_GROUPS
PERMISSION_GROUP_LABELS = _groups.PERMISSION_GROUP_LABELS

# The legacy `user_accounts.role` column is kept as a derived mirror so a database
# taken after this change still starts on a build from before it.  Nothing reads
# it to decide anything; it is written from the permission groups and never the
# other way round.
_ROLE_MIRROR_BY_GROUP = _groups.ROLE_MIRROR_BY_GROUP
# Groups that put a member above the ones a leader may administer.
_ELEVATED_PERMISSION_GROUPS = _groups.ELEVATED_PERMISSION_GROUPS
_LEGACY_ROLE_TO_PERMISSION_GROUP = _groups.LEGACY_ROLE_TO_PERMISSION_GROUP
_UNSET = object()
_BATCH_PROMPT_HISTORY_LIMIT = _settings.BATCH_PROMPT_HISTORY_LIMIT
_BATCH_PROMPT_HISTORY_MAX_TEXT = _settings.BATCH_PROMPT_HISTORY_MAX_TEXT
_SETTINGS_TABS = _settings.SETTINGS_TABS
_UI_MODES = _settings.UI_MODES
_UI_CUSTOM_KEYS = _settings.UI_CUSTOM_KEYS
_HISTORY_STRIP_FIELDS = _settings.HISTORY_STRIP_FIELDS
_HISTORY_STRIP_FIELD_LIMIT = _settings.HISTORY_STRIP_FIELD_LIMIT


def _loads_or_none(raw: str | None):
    return _accounts.loads_or_none(raw)


def normalize_history_strip_fields(value) -> list[str]:
    return _settings.normalize_history_strip_fields(value)
_PLUGIN_STORAGE_MAX_BYTES = _settings.PLUGIN_STORAGE_MAX_BYTES
_OUTPUT_SAVE_SETTINGS_KEY = _settings.OUTPUT_SAVE_SETTINGS_KEY
_OUTPUT_SAVE_DEFAULT_SETTINGS = _settings.OUTPUT_SAVE_DEFAULT_SETTINGS
_THUMBNAIL_SETTINGS_KEY = _settings.THUMBNAIL_SETTINGS_KEY
_THUMBNAIL_DEFAULT_SETTINGS = _settings.THUMBNAIL_DEFAULT_SETTINGS
THUMBNAIL_WORKERS_MIN = _settings.THUMBNAIL_WORKERS_MIN
THUMBNAIL_WORKERS_MAX = _settings.THUMBNAIL_WORKERS_MAX
_RENDER_CONCURRENCY_SETTINGS_KEY = _settings.RENDER_CONCURRENCY_SETTINGS_KEY
_RENDER_CONCURRENCY_DEFAULT_SETTINGS = _settings.RENDER_CONCURRENCY_DEFAULT_SETTINGS
RENDER_CONCURRENCY_MIN = _settings.RENDER_CONCURRENCY_MIN
RENDER_CONCURRENCY_MAX = _settings.RENDER_CONCURRENCY_MAX
_RENDER_LIMIT_SETTINGS_KEY = _settings.RENDER_LIMIT_SETTINGS_KEY
_LOG_RETENTION_SETTINGS_KEY = _settings.LOG_RETENTION_SETTINGS_KEY
_LOG_RETENTION_DEFAULT_SETTINGS = _settings.LOG_RETENTION_DEFAULT_SETTINGS
_DEMO_DEFAULT_SETTINGS = _settings.DEMO_DEFAULT_SETTINGS
_EXPORT_TEMPLATE_LIMIT = _settings.EXPORT_TEMPLATE_LIMIT
_EXPORT_TEMPLATE_DEFAULTS = _settings.EXPORT_TEMPLATE_DEFAULTS
_DEFAULT_DB_BACKUP_DIR = Path.home() / ".local" / "share" / "inku" / "db-backups"
_DB_BACKUP_DIR = Path(os.getenv("INKU_DB_BACKUP_DIR", str(_DEFAULT_DB_BACKUP_DIR))).expanduser()
_MODEL_SETTINGS_KEY = _settings.MODEL_SETTINGS_KEY
def init_db() -> None:
    global _HISTORY_FTS_ENABLED

    db_path = sqlite_database_path(
        PERSISTENCE_CONFIG.canonical_url,
        setting=CANONICAL_DB_ENV,
    )
    if db_path is not None:
        db_path.parent.mkdir(parents=True, exist_ok=True)
    callbacks = _migrations.MigrationBaselineCallbacks(
        Base.metadata,
        Session,
        _ensure_default_user_group,
        _ensure_permission_groups,
        _ensure_bootstrap_admin,
    )
    try:
        outcome = ensure_current_schema(
            engine=engine,
            database_path=db_path,
            create_schema=callbacks.create_schema,
            seed_fresh=callbacks.seed_fresh,
        )
    except MigrationExecutionError as exc:
        _logger.error("verified migration safety snapshot retained at %s", exc.snapshot.path)
        raise
    _HISTORY_FTS_ENABLED = outcome.fts_enabled
    if outcome.mode == "registered_upgrade":
        _logger.info("history normalization: works=%d nodes=%d render_platform=%d; verified snapshot=%s",
                     outcome.normalized_works, outcome.normalized_nodes, outcome.render_platform_backfilled,
                     outcome.snapshot.path if outcome.snapshot else None)
    _backfill_legacy_scores()
    _backfill_draw_route()
    _refresh_planner_statistics()


def _backfill_legacy_scores() -> None:
    """Finish the one-time Score migration before the API accepts requests.

    Unlike the optional draw-route backfill, failure must stop startup: the
    old runtime normalizer is gone and an incomplete migration is not safe to
    serve. The transaction and marker make retries and concurrent starts safe.
    """
    if engine.dialect.name != "sqlite":
        raise RuntimeError("legacy Score migration requires the canonical SQLite database")
    from .persistence import legacy_score_backfill

    connection = engine.raw_connection()
    try:
        report = legacy_score_backfill.migrate(connection)
        if not report.get("already_done"):
            _logger.info("legacy Score backfill: %s", report)
    except Exception:
        _logger.exception("legacy Score backfill failed; Server startup is stopped")
        raise
    finally:
        connection.close()


def _backfill_draw_route() -> None:
    """Run the one-time draw route backfill (marker draw_route_backfill_v2) before any request.

    A failure rolls back and is retried at the next start; it must not stop the Server.
    """
    if engine.dialect.name != "sqlite":
        return
    from .persistence import draw_route_backfill
    connection = engine.raw_connection()
    try:
        report = draw_route_backfill.migrate(connection)
        if not report.get("already_done"):
            _logger.info("draw route backfill: %s", report)
    except Exception:  # noqa: BLE001
        _logger.warning("draw route backfill failed; it will be retried at the next start", exc_info=True)
    finally:
        connection.close()


def _refresh_planner_statistics() -> None:
    """Seed missing statistics; without them production SQLite chose a slow lineage plan.

    Once seeded, let SQLite decide when to refresh them.
    """
    if engine.dialect.name != "sqlite":
        return
    try:
        with engine.begin() as connection:
            exists = connection.exec_driver_sql(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'sqlite_stat1'"
            ).first()
            populated = exists and connection.exec_driver_sql("SELECT 1 FROM sqlite_stat1 LIMIT 1").first()
            connection.exec_driver_sql("PRAGMA optimize" if populated else "ANALYZE")
    except Exception:  # noqa: BLE001
        _logger.warning("could not refresh the query planner statistics", exc_info=True)


def _migrate_columns(connection=None, *, include_fts: bool = True) -> None:
    manifest = _legacy_schema.LegacyColumnMigrationManifest(
        _LINEAGE_KIND_RENAMES,
        _HISTORY_COLUMN_MIGRATIONS,
        _LINEAGE_NODE_COLUMN_MIGRATIONS,
        _USER_ACCOUNT_COLUMN_MIGRATIONS,
        _HISTORY_INDEX_MIGRATIONS,
        _LINEAGE_NODE_INDEX_MIGRATIONS,
    )
    return _legacy_schema.LegacyColumnMigrator(
        engine,
        nullcontext,
        inspect,
        text,
        CoerceTraceCatalogRow.__table__,
        manifest,
        _backfill_render_hashes,
        _migrate_renamed_catalog_nameplates,
        _migrate_history_search,
    ).migrate(connection, include_fts=include_fts)


def _migrate_renamed_catalog_nameplates(conn) -> None:
    return _migrations.RenamedCatalogNameplateMigrator(
        RENAMED_COLOR_CATALOG_IDS,
        text,
    ).migrate(conn)


def _migrate_history_search(conn) -> None:
    global _HISTORY_FTS_ENABLED

    _HISTORY_FTS_ENABLED = _migrations.LegacyHistoryFtsInstaller(
        frozenset({"input", "ddl", "stage1_model", "stage2_model", "catalog_id"}),
        inspect,
        install_history_fts,
    ).install(conn)


def _now_ms() -> int:
    import time

    return int(time.time() * 1000)


def _canonical_json(value) -> str:
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def _legacy_render_hash_for_item(item: dict) -> str:
    return _history.HistoryRenderHashService(_canonical_json, render_hash).legacy_render_hash_for_item(item)


def render_hash_for_item(item: dict) -> str:
    return _history.HistoryRenderHashService(_canonical_json, render_hash).render_hash_for_item(item)


def render_hash_short(render_hash: str | None) -> str | None:
    return _history.render_hash_short(render_hash)


def _backfill_render_hashes(conn) -> None:
    return _history.HistoryRenderHashBackfill(
        engine,
        text,
        _logger,
        render_hash_for_item,
    ).backfill(conn)


def _hash_password(password: str) -> str:
    return _accounts.hash_password(password)


def _hash_token(token: str) -> str:
    return _sessions.hash_token(token)


def verify_password(password: str, stored_hash: str) -> bool:
    return _accounts.verify_password(password, stored_hash)


_DUMMY_PASSWORD_HASH = _accounts.DUMMY_PASSWORD_HASH


def _default_user_group_seeder() -> _groups.DefaultUserGroupSeeder:
    return _groups.DefaultUserGroupSeeder(SessionLocal, uuid.uuid4, _now_ms)


def _ensure_default_user_group(session: Session | None = None) -> None:
    return _default_user_group_seeder().ensure(session)


def has_permission_group(actor: dict, name: str) -> bool:
    return _access.has_permission_group(actor, name)


def _account_actor_reader() -> _accounts.AccountActorReader:
    return _accounts.AccountActorReader(SessionLocal, _permission_groups_of)


def _actor_of(user_id: str) -> dict:
    """The actor a scope decision is made against: identity plus what it holds.

    Read from the account rather than taken from the caller, because every public
    function in this module is handed a bare `user_id` and a scope that trusted
    what it was told would widen for anyone who could name an id.
    """
    return _account_actor_reader().get(user_id)


def _owner_actor(user_id: str) -> dict:
    return _access._owner_actor(user_id)


ACL_SUBJECT_TYPES = _access.ACL_SUBJECT_TYPES
ACL_PERMISSIONS = _access.ACL_PERMISSIONS


def _acl_grants(actor: dict, permissions: tuple[str, ...]):
    return _access._acl_grants(actor, permissions)


def _shared_with_group(actor: dict):
    return _access._shared_with_group(actor)


def _same_org_group(actor: dict):
    return _access._same_org_group(actor)


def _readable_by(actor: dict, owner_column, acl_history_id=None):
    return _access._readable_by(actor, owner_column, acl_history_id)


def _writable_by(actor: dict, owner_column, acl_history_id=None):
    return _access._writable_by(actor, owner_column, acl_history_id)


def _owned_by(actor: dict, owner_column):
    return _access._owned_by(actor, owner_column)


def _readable_node(actor: dict):
    return _access._readable_node(actor)


def _readable_edge(actor: dict):
    return _access._readable_edge(actor)


def _readable_node_sql(actor: dict, alias: str = "n") -> tuple[str, dict]:
    return _access._readable_node_sql(actor, alias)


def _readable_sql(actor: dict, owner_column: str, acl_history_id: str | None = None) -> tuple[str, dict]:
    return _access._readable_sql(actor, owner_column, acl_history_id)


def _derived_role(names) -> str:
    return _groups.derived_role(names)


def _normalize_permission_groups(names) -> list[str]:
    return _groups.normalize_permission_groups(names)


def _permission_group_ids(session) -> dict[str, str]:
    return _permission_group_membership_store().group_ids(session)


def _permission_groups_of(session, user_id: str) -> list[str]:
    return _permission_group_membership_store().groups_of(session, user_id)


def _set_permission_groups(session, row: UserAccountRow, names) -> list[str]:
    """Replace a member's permission groups and refresh the derived role mirror.

    Writes the memberships that decide what the member may do, then the legacy
    role column that only exists so older builds can still read this database.
    """
    return _permission_group_membership_store().set_groups(session, row, names)


def _holds_no_elevated_group(session):
    """Filter for the members a leader may administer: no admins, no leaders.

    Asks the memberships rather than the role mirror, so an account whose legacy
    column still says `user` is judged by what it actually holds.
    """
    return _permission_group_membership_store().holds_no_elevated_group(session)


def _an_admin_remains(session) -> bool:
    return _permission_group_membership_store().an_admin_remains(session)


def _permission_group_membership_store() -> _groups.PermissionGroupMembershipStore:
    return _groups.PermissionGroupMembershipStore(uuid.uuid4, _now_ms)


def _permission_group_seeder() -> _groups.PermissionGroupSeeder:
    return _groups.PermissionGroupSeeder(SessionLocal, uuid.uuid4, _now_ms)


def _ensure_permission_groups(session: Session | None = None) -> None:
    """Seed the three fixed permission groups. Idempotent."""
    return _permission_group_seeder().ensure(session)


def _legacy_role_membership_migrator() -> _groups.LegacyRoleMembershipMigrator:
    return _groups.LegacyRoleMembershipMigrator(SessionLocal, uuid.uuid4, _now_ms)


def _migrate_roles_to_permission_groups(session: Session | None = None) -> None:
    """Give every pre-existing account the one group its legacy role names.

    The mapping is one-to-one on purpose: an admin becomes `admins` and nothing
    else.  Reading it as "an admin is also a leader" would make the original role
    unrecoverable, and the many-to-many exists for accounts that are given both
    deliberately, not for accounts a migration guessed at.

    Idempotent by membership, not by role: an account that already holds any
    permission group is left alone, so a second run adds nothing and an account
    later given `admins` + `leaders` is not knocked back down to one.
    """
    return _legacy_role_membership_migrator().migrate(session)


def _bootstrap_admin_password_resolver() -> _accounts.BootstrapAdminPasswordResolver:
    return _accounts.BootstrapAdminPasswordResolver(os.getenv)


def _bootstrap_admin_password() -> str | None:
    return _bootstrap_admin_password_resolver().resolve()


def _bootstrap_admin_seeder() -> _accounts.BootstrapAdminSeeder:
    return _accounts.BootstrapAdminSeeder(
        SessionLocal,
        _bootstrap_admin_password,
        _hash_password,
        _derived_role,
        _set_permission_groups,
        uuid.uuid4,
        _now_ms,
        os.getenv,
    )


def _ensure_bootstrap_admin(session: Session | None = None) -> None:
    return _bootstrap_admin_seeder().ensure(session)


def _backfill_history_identity_and_lineage(session: Session | None = None) -> None:
    return _lineage.HistoryIdentityLineageBackfill(
        SessionLocal,
        description_hash,
        uuid.uuid4,
    ).backfill(session)


def _lineage_edge_to_dict(row: LineageEdgeRow) -> dict:
    return _lineage.LineageStore(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        row_to_dict_fn=_row_to_dict,
    )._lineage_edge_to_dict(row)


def _ancestor_edge_ids(session, actor: dict, focus_node_id: str, limit: int) -> list[str]:
    return _lineage.LineageStore(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        row_to_dict_fn=_row_to_dict,
    )._ancestor_edge_ids(session, actor, focus_node_id, limit)


def _descendant_edge_ids(
    session,
    actor: dict,
    focus_node_id: str,
    depth: int,
    limit: int,
) -> list[str]:
    return _lineage.LineageStore(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        row_to_dict_fn=_row_to_dict,
    )._descendant_edge_ids(session, actor, focus_node_id, depth, limit)


def _lineage_node_payload(
    node: LineageNodeRow,
    readable: bool,
    child_counts: dict,
    history_by_id: dict,
    generations: dict,
) -> dict:
    return _lineage.LineageStore(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        row_to_dict_fn=_row_to_dict,
    )._lineage_node_payload(node, readable, child_counts, history_by_id, generations)


def _lineage_generations(session, actor: dict, node_ids: list[str]) -> dict[str, int]:
    return _lineage.LineageStore(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        row_to_dict_fn=_row_to_dict,
    )._lineage_generations(session, actor, node_ids)


def description_locked_history_ids(history_ids: list[str]) -> set[str]:
    """Which of these saved works are held by their DDL."""
    from .persistence.description_lock import locked_history_ids

    with SessionLocal() as session:
        return locked_history_ids(session, history_ids)


def history_description_locked(history_id: str) -> bool:
    """Whether a saved work is held by its DDL (not redrawn from its description)."""
    from .persistence.description_lock import locked_history_ids

    with SessionLocal() as session:
        return history_id in locked_history_ids(session, [history_id])


def lineage_node_description_locked(node_id: str) -> bool:
    """Whether the work at this lineage node is held by its DDL (not redrawn from its description)."""
    from .persistence.description_lock import node_is_locked

    with SessionLocal() as session:
        return node_is_locked(session, node_id)


def get_lineage(
    user_id: str, focus_node_id: str, descendant_depth: int = 2, node_limit: int = 200, include_svg: bool = True
) -> dict | None:
    return _lineage.LineageStore(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        row_to_dict_fn=_row_to_dict,
    ).get_lineage(user_id, focus_node_id, descendant_depth, node_limit, include_svg)


def get_lineage_branch(user_id: str, target_node_id: str) -> dict | None:
    """Return the single primary-parent path from root through target."""
    return _lineage.LineageStore(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        row_to_dict_fn=_row_to_dict,
    ).get_lineage_branch(user_id, target_node_id)


def lineage_node_readable(user_id: str, node_id: str) -> bool:
    """Whether the caller may read one lineage node."""
    return _lineage.LineageStore(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        row_to_dict_fn=_row_to_dict,
    ).lineage_node_readable(user_id, node_id)


def _okugaki_to_dict(row: OkugakiRow) -> dict:
    return _okugaki.okugaki_to_dict(row)


def _okugaki_store() -> _okugaki.OkugakiStore:
    return _okugaki.OkugakiStore(
        SessionLocal,
        _actor_of,
        _owner_actor,
        _canonical_json,
    )


def add_okugaki(user_id: str, item: dict, *, idempotency_key: str | None = None) -> dict:
    return _okugaki_store().add_okugaki(user_id, item, idempotency_key=idempotency_key)


def list_okugaki(user_id: str, target_node_id: str) -> list[dict]:
    return _okugaki_store().list_okugaki(user_id, target_node_id)


def get_okugaki_by_idempotency(user_id: str, idempotency_key: str) -> dict | None:
    return _okugaki_store().get_okugaki_by_idempotency(user_id, idempotency_key)


def delete_okugaki(user_id: str, okugaki_id: str) -> bool:
    return _okugaki_store().delete_okugaki(user_id, okugaki_id)



def _account_owner_resolver() -> _accounts.AccountOwnerResolver:
    return _accounts.AccountOwnerResolver(SessionLocal)


def _oldest_admin_id(session) -> str | None:
    return _account_owner_resolver().oldest_admin_id(session)


def _history_owner_user_id(session: Session | None = None) -> str | None:
    return _account_owner_resolver().history_owner_user_id(session)


# ---------------------------------------------------------------------------
# Single-user mode
#
# A server that belongs to one person still runs the whole multi-user
# machinery: nothing is removed, and turning the flag off puts the login
# screen back with every account and every work where it was.  What the flag
# changes is only who an unauthenticated request is taken to be.
# ---------------------------------------------------------------------------

_SINGLE_USER_SETTING_KEY = _settings.SINGLE_USER_SETTINGS_KEY


def _single_user_mode_resolver() -> _accounts.SingleUserModeResolver:
    return _accounts.SingleUserModeResolver(os.getenv)


def single_user_mode_enabled() -> bool:
    return _single_user_mode_resolver().enabled()


def _single_user_account_creator() -> _accounts.SingleUserAccountCreator:
    return _accounts.SingleUserAccountCreator(
        SessionLocal,
        _ensure_default_user_group,
        _ensure_permission_groups,
        _bootstrap_admin_password,
        secrets.token_urlsafe,
        _hash_password,
        _derived_role,
        _set_permission_groups,
        uuid.uuid4,
        _now_ms,
        os.getenv,
    )


def _create_single_user_account() -> str | None:
    return _single_user_account_creator().create()


def _single_user_account_resolver() -> _accounts.SingleUserAccountResolver:
    return _accounts.SingleUserAccountResolver(
        _single_user_pin_store(),
        get_user,
        SessionLocal,
        _oldest_admin_id,
        _create_single_user_account,
    )


def single_user_account() -> dict | None:
    return _single_user_account_resolver().resolve()


def single_user_pinned_id() -> str | None:
    """The pinned account id, without resolving or writing one."""
    return _single_user_pin_store().get()


def _single_user_pin_updater() -> _accounts.SingleUserPinUpdater:
    return _accounts.SingleUserPinUpdater(
        single_user_mode_enabled,
        SessionLocal,
        _permission_groups_of,
        _single_user_pin_store(),
        single_user_pin_status,
    )


def set_single_user_pin(user_id: str) -> dict:
    return _single_user_pin_updater().update(user_id)


def _single_user_pin_status_reader() -> _accounts.SingleUserPinStatusReader:
    return _accounts.SingleUserPinStatusReader(
        _single_user_pin_store(),
        get_user,
        SessionLocal,
        _permission_groups_of,
        single_user_mode_enabled,
    )


def single_user_pin_status() -> dict:
    return _single_user_pin_status_reader().read()


def database_info() -> dict:
    return _database_info_reader().get()


def _database_info_reader() -> _persistence_engine.DatabaseInfoReader:
    return _persistence_engine.DatabaseInfoReader(engine, PERSISTENCE_CONFIG)


def _sqlite_db_path() -> Path | None:
    if engine.dialect.name != "sqlite":
        return None
    database = engine.url.database
    if not database or database == ":memory:":
        return None
    return Path(database).expanduser()


def _app_settings_store() -> AppSettingsStore:
    return AppSettingsStore(SessionLocal, _now_ms)


def _single_user_pin_store() -> _settings.SingleUserPinStore:
    return _settings.SingleUserPinStore(_app_settings_store())


def _read_app_setting(key: str) -> dict | None:
    return _app_settings_store().read(key)


def _write_app_setting(key: str, value: dict) -> dict:
    return _app_settings_store().write(key, value)


def _update_app_setting(key: str, change: Callable[[dict | None], dict]) -> dict:
    return _app_settings_store().update(key, change)


def _backup_service() -> _BackupService:
    return _BackupService(
        backup_dir=_DB_BACKUP_DIR,
        dialect_name=engine.dialect.name,
        database_path=_sqlite_db_path,
        now_ms=_now_ms,
        read_setting=_read_app_setting,
        write_setting=_write_app_setting,
        update_setting=_update_app_setting,
    )


def get_db_backup_settings() -> dict:
    return _backup_service().get_settings()


def update_db_backup_settings(
    interval_days: int,
    max_generations: int,
    backup_hour: int | None = None,
    backup_minute: int | None = None,
    cleanup_unlinked_drafts: bool | None = None,
    cleanup_grace_days: int | None = None,
) -> dict:
    return _backup_service().update_settings(
        interval_days,
        max_generations,
        backup_hour,
        backup_minute,
        cleanup_unlinked_drafts,
        cleanup_grace_days,
    )


def _normalize_output_save_settings(settings: dict | None) -> dict:
    return _settings.normalize_output_save_settings(settings)


def _normalize_render_concurrency_settings(settings: dict | None) -> dict:
    return _settings.normalize_render_concurrency_settings(settings)


def _clamped_concurrency(value: object, key: str) -> int:
    return _settings.clamped_concurrency(value, key)


def get_render_concurrency_settings() -> dict:
    return _render_concurrency_settings_store().get()


def _render_concurrency_settings_store() -> _settings.RenderConcurrencySettingsStore:
    return _settings.RenderConcurrencySettingsStore(_app_settings_store())


def update_render_concurrency_settings(server_limit: int, client_limit: int) -> dict:
    return _render_concurrency_settings_store().update(server_limit, client_limit)


def get_description_meter_settings() -> dict:
    return _settings.DescriptionMeterSettingsStore(_app_settings_store()).get()


def update_description_meter_settings(japanese: bool, english: bool) -> dict:
    return _settings.DescriptionMeterSettingsStore(_app_settings_store()).update(japanese, english)


def get_image_upload_notice_settings() -> dict:
    return _settings.ImageUploadNoticeSettingsStore(_app_settings_store()).get()


def update_image_upload_notice_settings(enabled: bool) -> dict:
    return _settings.ImageUploadNoticeSettingsStore(_app_settings_store()).update(enabled)


def get_db_write_lock() -> dict:
    return _settings.DbWriteLockSettingsStore(_app_settings_store()).get()


_write_lock_cache_guard = threading.RLock()
_write_lock_cache = {"engine": None, "checked": 0.0, "locked": True}


def _cached_db_write_locked() -> bool:
    with _write_lock_cache_guard:
        now = time.monotonic()
        if _write_lock_cache["engine"] is not engine or now - _write_lock_cache["checked"] >= 1.0:
            value = bool(get_db_write_lock()["locked"])
            _write_lock_cache.update(engine=engine, checked=now, locked=value)
        return _write_lock_cache["locked"]


def update_db_write_lock(locked: bool) -> dict:
    with _write_lock_cache_guard:
        value = _settings.DbWriteLockSettingsStore(_app_settings_store()).update(locked)
        _write_lock_cache.update(engine=engine, checked=time.monotonic(), locked=bool(value["locked"]))
        return value


def get_render_limit_settings() -> dict:
    return _render_limit_settings_store().get()


def _render_limit_settings_store() -> _settings.RenderLimitSettingsStore:
    return _settings.RenderLimitSettingsStore(_app_settings_store(), normalize_render_limit_settings)


def update_render_limit_settings(settings: dict) -> dict:
    return _render_limit_settings_store().update(settings)


def get_output_save_settings() -> dict:
    return _output_save_settings_store().get()


def _output_save_settings_store() -> _settings.OutputSaveSettingsStore:
    return _settings.OutputSaveSettingsStore(_app_settings_store())


def update_output_save_settings(enabled: bool, output_dir: str, png_size: int) -> dict:
    return _output_save_settings_store().update(enabled, output_dir, png_size)


def _normalize_thumbnail_settings(settings: dict | None) -> dict:
    return _settings.normalize_thumbnail_settings(settings)


def get_thumbnail_settings() -> dict:
    return _thumbnail_settings_store().get()


def _thumbnail_settings_store() -> _settings.ThumbnailSettingsStore:
    return _settings.ThumbnailSettingsStore(_app_settings_store())


def update_thumbnail_settings(hidpi: bool, workers: int) -> dict:
    return _thumbnail_settings_store().update(hidpi, workers)


def _normalize_log_retention_settings(settings: dict | None) -> dict:
    return _settings.normalize_log_retention_settings(settings)


def get_log_retention_settings() -> dict:
    return _log_retention_settings_store().get()


def _log_retention_settings_store() -> _settings.LogRetentionSettingsStore:
    return _settings.LogRetentionSettingsStore(_app_settings_store())


def update_log_retention_settings(enabled: bool, retention_days: int, rotate: str, compress: bool) -> dict:
    return _log_retention_settings_store().update(
        enabled, retention_days, rotate, compress
    )


def _model_settings_store():
    from .model_settings import normalize_model_settings

    from .model_settings import storage_model_settings

    return _settings.ModelSettingsStore(
        _app_settings_store(), normalize_model_settings, storage_model_settings
    )


def get_model_settings() -> dict:
    return _model_settings_store().get()


def update_model_settings(settings: dict) -> dict:
    return _model_settings_store().update(settings)


def change_model_settings(change: Callable[[dict], dict]) -> dict:
    """Change the model settings as stored now; see ModelSettingsStore.change."""
    return _model_settings_store().change(change)


_AUTH_SETTINGS_KEY = _settings.AUTH_SETTINGS_KEY
_AUTH_DEFAULT_SETTINGS = _settings.AUTH_DEFAULT_SETTINGS


def _normalize_auth_settings(settings: dict | None) -> dict:
    return _settings.normalize_auth_settings(settings)


def _auth_settings_store():
    return _settings.AuthSettingsStore(_app_settings_store(), os.getenv)


def get_auth_settings() -> dict:
    return _auth_settings_store().get()


def update_auth_settings(local_enabled: bool) -> dict:
    return _auth_settings_store().update(local_enabled)


def create_db_backup(*, manual: bool = False) -> dict:
    result = _backup_service().create_backup(manual=manual)
    _cleanup_after_db_backup(result)
    return result


def _unlinked_draft_candidates(cutoff: int) -> list[tuple[str, str]]:
    """Variations the cleanup may remove: no saved work, no child, nothing recent.

    One query without the service lock. ``discard_unlinked_draft`` checks all of
    this again under the write lock, so a variation that changed since is kept;
    the query only spares the lock for the many that are plainly kept.
    """
    from sqlalchemy import exists
    from sqlalchemy.orm import aliased
    from .persistence.schema import (
        PipelineCandidateExecutionRow as Execution,
        PipelineHistoryLinkRow as Link,
        VariationAuthorityRow as Variation,
    )
    child = aliased(Variation)
    with SessionLocal() as session:
        return [tuple(row) for row in session.query(Variation.owner_id, Variation.variation_id).filter(
            Variation.updated_at < cutoff,
            ~exists().where(Link.owner_id == Variation.owner_id, Link.variation_id == Variation.variation_id),
            ~exists().where(child.owner_id == Variation.owner_id, child.parent_variation_id == Variation.variation_id),
            ~exists().where(Execution.owner_id == Variation.owner_id, Execution.variation_id == Variation.variation_id,
                            Execution.updated_at >= cutoff),
        ).all()]


def _cleanup_after_db_backup(backup: dict) -> None:
    from .persistence.schema import VariationAuthorityRow
    from .pipeline_runtime import get_service

    try:
        settings = get_db_backup_settings()
    except Exception:
        _logger.exception("could not read cleanup settings after backup")
        return
    if not settings["cleanup_unlinked_drafts"]:
        return
    result = {"at": _now_ms(), "backup": Path(backup["path"]).name,
              "deleted": 0, "kept": 0, "skipped": False}
    try:
        require_background_write()
        service = get_service()
        cutoff = min(backup["at"], _now_ms() - settings["cleanup_grace_days"] * 86400000)
        with SessionLocal() as session:
            total = session.query(VariationAuthorityRow).count()
        gone, kept = 0, set()
        # Removing a child can free its parent, so ask again until a round
        # removes nothing.
        while True:
            removed = 0
            for owner, variation in _unlinked_draft_candidates(cutoff):
                if (owner, variation) in kept:
                    continue
                outcome = service.discard_variation(owner, variation, before_ms=cutoff, backup_path=backup["path"])
                if outcome["outcome"] in {"discarded", "absent"}:
                    gone += 1
                    removed += 1
                    result["deleted"] += outcome["outcome"] == "discarded"
                else:
                    kept.add((owner, variation))
            if not removed:
                break
        result["kept"] = max(0, total - gone)
    except Exception:
        result["skipped"] = True
        _logger.exception("unlinked draft cleanup skipped after backup")
    try:
        # Only the result is written: the settings read above are minutes old,
        # and an administrator may have changed them meanwhile.
        _backup_service().change_settings(lambda current: current.update(last_cleanup=result))
    except Exception:
        _logger.exception("could not record backup cleanup result")


def delete_db_backup(kind: str, name: str) -> None:
    _backup_service().delete_backup(kind, name)


_db_restore_lock = threading.Lock()
_db_restoring = threading.Event()


def db_restoring() -> bool:
    """True while a backup is being written into the live database."""
    return _db_restoring.is_set()


def database_write_block_reason() -> str | None:
    if db_restoring():
        return "database_restoring"
    try:
        locked = _cached_db_write_locked()
    except Exception:  # noqa: BLE001
        return "database_write_locked"
    if locked:
        return "database_write_locked"
    return None


def require_background_write() -> None:
    from .pipeline_candidate import CandidateHostError
    reason = database_write_block_reason()
    if reason:
        raise CandidateHostError(reason)


def database_maintenance_settings() -> dict:
    stored = _app_settings_store().read(_EXECUTION_RETENTION_KEY) or {}
    days = stored.get("retention_days")
    return {"retention_days": days if type(days) is int and 1 <= days <= 36500 else None}


_EXECUTION_RETENTION_KEY = "execution_retention"
_RETENTION_PRUNE_INTERVAL_MS = 86400000
_RETENTION_PRUNE_CHUNK = 200


def update_execution_retention(days: int | None) -> dict:
    if days is not None and (type(days) is not int or not 1 <= days <= 36500):
        raise ValueError("retention days must be between 1 and 36500 or null")
    settings = _app_settings_store().write(_EXECUTION_RETENTION_KEY, {"retention_days": days})
    if days is not None:
        prune_execution_records(days)
        _record_retention_prune(days)
    return settings


def _record_retention_prune(days: int) -> None:
    def change(stored: dict | None) -> dict:
        stored = dict(stored or {})
        # A change of the setting meanwhile is kept; only the time is added.
        stored.setdefault("retention_days", days)
        stored["last_pruned_at"] = _now_ms()
        return stored
    _app_settings_store().update(_EXECUTION_RETENTION_KEY, change)


def prune_expired_execution_records() -> dict | None:
    """Apply the retention once a day; None when it is off or not due yet.

    The backup scheduler's minute tick calls this, so the retention keeps
    working after the day it was saved (11-28 author ruling).
    """
    stored = _app_settings_store().read(_EXECUTION_RETENTION_KEY) or {}
    days = database_maintenance_settings()["retention_days"]
    if days is None or database_write_block_reason() is not None:
        return None
    last = stored.get("last_pruned_at")
    if type(last) is int and 0 <= _now_ms() - last < _RETENTION_PRUNE_INTERVAL_MS:
        return None
    counts = prune_execution_records(days)
    _record_retention_prune(days)
    return counts


def _execution_is_idle(state: bytes, digest: str) -> bool:
    import hashlib
    try:
        if hashlib.sha256(state).hexdigest() != digest:
            return False
        snapshot = json.loads(state)["snapshot"]
    except (ValueError, TypeError, KeyError):
        return False
    return isinstance(snapshot, dict) and "action" in snapshot and snapshot["action"] is None


def prune_execution_records(days: int | None) -> dict:
    """Delete idle execution records and provider observations older than ``days``.

    The candidates are chosen without the write lock, reading a record's state
    only when it decides something. The lock is then taken once per small chunk,
    and a record whose digest or time moved since it was read is left alone, so
    a save waiting behind the prune waits for one chunk, not for the whole table.
    """
    if days is None:
        return {"executions": 0, "observations": 0}
    if type(days) is not int or not 1 <= days <= 36500:
        raise ValueError("invalid retention days")
    from sqlalchemy import delete, select, tuple_
    from .persistence.schema import PipelineCandidateExecutionRow as Execution, ProviderObservationRow as Observation
    require_background_write()
    cutoff = _now_ms() - days * 86400000
    counts = {"executions": 0, "observations": 0}
    with engine.connect() as connection:
        old = set(connection.execute(select(Execution.owner_id, Execution.execution_id)
                                     .where(Execution.updated_at < cutoff)).all())
        observed = set(connection.execute(select(Observation.owner_id, Observation.execution_id)
                                          .where(Observation.updated_at < cutoff).distinct()).all())
    keys = sorted(old | observed)
    # The state decides: an execution in progress keeps its old observations
    # even when the execution itself is new. Each chunk is read and released
    # before its states are parsed, so no read stays open across the prune.
    seen: dict[tuple[str, str], tuple[str, int, bool]] = {}
    for start in range(0, len(keys), _RETENTION_PRUNE_CHUNK):
        chunk = keys[start:start + _RETENTION_PRUNE_CHUNK]
        with engine.connect() as connection:
            rows = connection.execute(select(
                Execution.owner_id, Execution.execution_id, Execution.state_bytes,
                Execution.state_digest, Execution.updated_at).where(
                tuple_(Execution.owner_id, Execution.execution_id).in_(chunk))).all()
        for owner, execution, state, digest, updated in rows:
            seen[(owner, execution)] = (digest, updated, _execution_is_idle(state, digest))
    for start in range(0, len(keys), _RETENTION_PRUNE_CHUNK):
        chunk = keys[start:start + _RETENTION_PRUNE_CHUNK]
        require_background_write()
        with engine.connect() as connection:
            connection.exec_driver_sql("BEGIN IMMEDIATE")
            try:
                now = {(owner, execution): (digest, updated) for owner, execution, digest, updated in connection.execute(
                    select(Execution.owner_id, Execution.execution_id, Execution.state_digest, Execution.updated_at)
                    .where(tuple_(Execution.owner_id, Execution.execution_id).in_(chunk)))}
                quiet, expired = [], []
                for key in chunk:
                    before = seen.get(key)
                    if before is None:
                        # An observation whose execution is gone; keep it if one appeared since.
                        if key not in now:
                            quiet.append(key)
                        continue
                    digest, updated, idle = before
                    if not idle or now.get(key) != (digest, updated):
                        continue
                    quiet.append(key)
                    if updated < cutoff:
                        expired.append(key)
                if quiet:
                    counts["observations"] += connection.execute(delete(Observation).where(
                        tuple_(Observation.owner_id, Observation.execution_id).in_(quiet),
                        Observation.updated_at < cutoff)).rowcount
                if expired:
                    counts["executions"] += connection.execute(delete(Execution).where(
                        tuple_(Execution.owner_id, Execution.execution_id).in_(expired))).rowcount
                connection.commit()
            except Exception:
                connection.rollback()
                raise
    return counts


def vacuum_database() -> dict:
    if not _db_restore_lock.acquire(blocking=False):
        raise ValueError("Another DB restore or maintenance is in progress")
    _db_restoring.set()
    try:
        before = database_info()["file_size_bytes"]
        if before is None:
            raise ValueError("VACUUM requires a file database")
        with engine.connect().execution_options(isolation_level="AUTOCOMMIT") as connection:
            connection.exec_driver_sql("PRAGMA wal_checkpoint(TRUNCATE)")
            connection.exec_driver_sql("VACUUM")
            connection.exec_driver_sql("PRAGMA wal_checkpoint(TRUNCATE)")
        return {"before_bytes": before, "after_bytes": database_info()["file_size_bytes"]}
    finally:
        _db_restoring.clear()
        _db_restore_lock.release()


def restore_db_backup(kind: str, name: str) -> dict:
    # Writes are refused while the copy goes in (the write-lock middleware reads
    # db_restoring), and pooled connections are dropped afterwards so none keeps
    # a page cache or prepared schema from the replaced contents.
    if not _db_restore_lock.acquire(blocking=False):
        raise ValueError("Another DB restore is in progress")
    _db_restoring.set()
    try:
        result = _backup_service().restore_backup(kind, name)
        engine.dispose()
        with engine.begin() as connection:
            _history_search_index.reconcile(connection)
        return result
    finally:
        engine.dispose()
        _settings.invalidate_model_cache()
        with _write_lock_cache_guard:
            _write_lock_cache.update(engine=None, checked=0.0, locked=True)
        _db_restoring.clear()
        _db_restore_lock.release()


def next_scheduled_db_backup_at(settings: dict | None = None) -> int:
    return _backup_service().next_scheduled_at(settings)


def ensure_scheduled_db_backup() -> dict | None:
    result = _backup_service().ensure_scheduled_backup()
    if result is not None:
        _cleanup_after_db_backup(result)
    return result


def list_db_backups(limit: int = _DB_BACKUP_LIST_LIMIT) -> dict:
    return _backup_service().list_backups(limit)


def db_backup_status() -> dict:
    return _backup_service().status()


def _assign_unowned_history_to_admin(session: Session | None = None) -> None:
    return _history.UnownedHistoryOwnerBackfill(
        SessionLocal,
        _history_owner_user_id,
    ).assign(session)


def _row_to_dict(
    row: HistoryRow,
    *,
    include_svg: bool = True,
    svg_bytes: int | None = None,
) -> dict:
    return _history.row_to_dict(
        row,
        logger=_logger,
        render_hash_short_fn=render_hash_short,
        normalize_canvas_aspect_id_fn=normalize_canvas_aspect_id,
        canvas_aspect_ratio_for_aspect_fn=canvas_aspect_ratio_for_aspect,
        include_svg=include_svg,
        svg_bytes=svg_bytes,
    )


def _rows_to_dicts_with_lineage(
    session,
    rows: list[HistoryRow],
    actor: dict | None = None,
    *,
    include_svg: bool = True,
    svg_bytes_by_id: dict[str, int] | None = None,
) -> list[dict]:
    """Compatibility façade for the lineage-aware history list projection."""
    return _history.HistoryListProjector(
        row_to_dict_fn=_row_to_dict,
        lineage_edge_to_dict_fn=_lineage_edge_to_dict,
    ).rows_to_dicts_with_lineage(
        session,
        rows,
        actor=actor,
        include_svg=include_svg,
        svg_bytes_by_id=svg_bytes_by_id,
    )


def _group_to_dict(row: UserGroupRow) -> dict:
    return _groups.group_to_dict(row)


def _user_account_projector(model_settings: dict | None = None, *, raw: bool = False) -> _accounts.UserAccountProjector:
    from sqlalchemy.orm import object_session
    from .model_settings import normalize_user_model_settings

    return _accounts.UserAccountProjector(
        object_session,
        _permission_groups_of,
        PERMISSION_GROUP_LABELS,
        _UI_MODES,
        _UI_CUSTOM_KEYS,
        _SETTINGS_TABS,
        normalize_history_strip_fields,
        ((lambda value: value) if raw else normalize_user_model_settings if model_settings is None else
         lambda value: normalize_user_model_settings(value, providers=model_settings.get("providers", {}))),
    )


def _user_to_dict(row: UserAccountRow, group_name: str | None = None) -> dict:
    from sqlalchemy.orm import object_session
    from .model_settings import normalize_model_settings
    session = object_session(row)
    if session is None:
        raise RuntimeError("_user_to_dict needs an attached row to read permission groups")
    stored = session.get(_settings.AppSettingRow, _settings.MODEL_SETTINGS_KEY)
    try:
        value = json.loads(stored.value) if stored else None
    except (ValueError, TypeError):
        value = None
    return _user_account_projector(normalize_model_settings(value)).project(row, group_name)


def _user_to_dict_raw(row: UserAccountRow, group_name: str | None = None) -> dict:
    return _user_account_projector(raw=True).project(row, group_name)


def _normalize_session_user(user: dict) -> dict:
    from .model_settings import normalize_user_model_settings
    user["model_settings"] = normalize_user_model_settings(user["model_settings"])
    return user


def add_item(item: dict, *, session=None, actor=None, row_facts=None) -> dict:
    return _history.HistoryWriter(
        session_factory=SessionLocal,
        actor_of_fn=_actor_of,
        owned_by_fn=_owned_by,
        readable_node_fn=_readable_node,
        row_to_dict_fn=_row_to_dict,
        render_hash_for_item_fn=render_hash_for_item,
        description_hash_fn=description_hash,
        normalize_canvas_aspect_id_fn=normalize_canvas_aspect_id,
        canvas_aspect_ratio_for_aspect_fn=canvas_aspect_ratio_for_aspect,
        canonical_json_fn=_canonical_json,
    ).add_item(item, row_facts=row_facts, **({"session": session, "actor": actor} if session is not None else {}))


def record_unread_words(user_id: str, words: list[str], context: str, *, at: int) -> None:
    return _feedback.UnreadWordStore(SessionLocal).record_unread_words(user_id, words, context, at=at)


def list_unread_words(user_id: str | None = None, *, limit: int = 100, offset: int = 0) -> list[dict]:
    return _feedback.UnreadWordStore(SessionLocal).list_unread_words(user_id, limit=limit, offset=offset)


def list_user_groups() -> list[dict]:
    return _groups.UserGroupStore(SessionLocal, uuid.uuid4, _now_ms).list_user_groups()


def add_user_group(name: str) -> dict:
    return _groups.UserGroupStore(SessionLocal, uuid.uuid4, _now_ms).add_user_group(name)


def update_user_group(group_id: str, name: str) -> dict | None:
    return _groups.UserGroupStore(SessionLocal, uuid.uuid4, _now_ms).update_user_group(group_id, name)


def delete_user_group(group_id: str) -> bool:
    return _groups.UserGroupStore(SessionLocal, uuid.uuid4, _now_ms).delete_user_group(group_id)


def _account_reader(model_settings: dict | None = None) -> _accounts.UserAccountReader:
    return _accounts.UserAccountReader(
        SessionLocal,
        (_user_to_dict if model_settings is None else
         lambda row, group_name: _user_account_projector(model_settings).project(row, group_name)),
        verify_password,
        _DUMMY_PASSWORD_HASH,
    )


def list_users() -> list[dict]:
    return _account_reader().list_users()


def get_user(user_id: str, *, model_settings: dict | None = None) -> dict | None:
    return _account_reader(model_settings).get_user(user_id)


def authenticate_user(username: str, password: str) -> dict | None:
    return _account_reader().authenticate_user(username, password)


def _session_store() -> _sessions.SessionStore:
    return _sessions.SessionStore(
        SessionLocal,
        secrets.token_urlsafe,
        _hash_token,
        _now_ms,
        _SESSION_MAX_AGE_SECONDS,
        _user_to_dict_raw,
        _normalize_session_user,
    )


def create_session(user_id: str) -> str:
    return _session_store().create_session(user_id)


def _session_expiry_cutoff_ms(now_ms: int | None = None) -> int | None:
    return _session_store().session_expiry_cutoff_ms(now_ms)


def _delete_expired_sessions(session) -> int:
    return _session_store().delete_expired_sessions(session)


def get_session_user(token: str) -> dict | None:
    return _session_store().get_session_user(token)


def delete_session(token: str) -> bool:
    return _session_store().delete_session(token)


def _end_user_sessions(session, user_id: str, *, keep_token: str | None = None) -> int:
    return _session_store().end_user_sessions(session, user_id, keep_token=keep_token)


def list_users_for_actor(actor: dict) -> list[dict]:
    return _account_reader().list_users_for_actor(actor)


def list_group_peers(user_id: str) -> list[dict]:
    return _account_reader().list_group_peers(user_id)


def _account_creator() -> _accounts.UserAccountCreator:
    return _accounts.UserAccountCreator(
        SessionLocal,
        uuid.uuid4,
        _now_ms,
        _hash_password,
        _normalize_permission_groups,
        _derived_role,
        _set_permission_groups,
        _user_to_dict,
    )


def add_user(username: str, email: str, password: str, permission_groups: list[str], group_id: str | None) -> dict:
    return _account_creator().add_user(username, email, password, permission_groups, group_id)


def _account_updater() -> _accounts.UserAccountUpdater:
    return _accounts.UserAccountUpdater(
        SessionLocal,
        _hash_password,
        _set_permission_groups,
        has_permission_group,
        _holds_no_elevated_group,
        _user_to_dict,
        _UNSET,
        _an_admin_remains,
        _end_user_sessions,
    )


def update_user(
    user_id: str,
    *,
    username: str | None = None,
    email: str | None = None,
    password: str | None = None,
    current_password: str | None = None,
    permission_groups: list[str] | None = None,
    group_id: str | None | object = _UNSET,
    actor: dict | None = None,
) -> dict | None:
    return _account_updater().update_user(
        user_id,
        username=username,
        email=email,
        password=password,
        current_password=current_password,
        permission_groups=permission_groups,
        group_id=group_id,
        actor=actor,
    )


def _current_user_profile_updater() -> _accounts.CurrentUserProfileUpdater:
    return _accounts.CurrentUserProfileUpdater(
        SessionLocal,
        verify_password,
        _hash_password,
        _user_to_dict,
        _end_user_sessions,
    )


def update_current_user_profile(
    user_id: str,
    *,
    email: str | None = None,
    password: str | None = None,
    current_password: str | None = None,
    keep_session_token: str | None = None,
) -> dict | None:
    return _current_user_profile_updater().update_current_user_profile(
        user_id,
        email=email,
        password=password,
        current_password=current_password,
        keep_session_token=keep_session_token,
    )


def _user_generation_counter() -> _accounts.UserGenerationCounter:
    return _accounts.UserGenerationCounter(SessionLocal)


def increment_user_generation_count(user_id: str, amount: int = 1, *, session=None) -> int | None:
    return _user_generation_counter().increment_user_generation_count(
        user_id, amount=amount, **({"session": session} if session is not None else {}))


def _user_settings_updater() -> _settings.UserSettingsUpdater:
    return _settings.UserSettingsUpdater(SessionLocal, _user_to_dict, get_model_settings)


def update_user_theme(user_id: str, ui_theme: str) -> dict | None:
    return _user_settings_updater().update_user_theme(user_id, ui_theme)


def update_user_settings(
    user_id: str,
    ui_theme: str | None = None,
    ui_mode: str | None = None,
    ui_custom: dict | None = None,
    tooltips_enabled: bool | None = None,
    download_folder_enabled: bool | None = None,
    download_folder_name: str | None = None,
    settings_tab: str | None = None,
    model_settings: dict | None = None,
    history_strip_fields: list | None = None,
) -> dict | None:
    return _user_settings_updater().update_user_settings(
        user_id,
        ui_theme=ui_theme,
        ui_mode=ui_mode,
        ui_custom=ui_custom,
        tooltips_enabled=tooltips_enabled,
        download_folder_enabled=download_folder_enabled,
        download_folder_name=download_folder_name,
        settings_tab=settings_tab,
        model_settings=model_settings,
        history_strip_fields=history_strip_fields,
    )


def _normalize_batch_prompt_history(items: list[str]) -> list[str]:
    return _settings.normalize_batch_prompt_history(items)


def _user_batch_prompt_history_store() -> _settings.UserBatchPromptHistoryStore:
    return _settings.UserBatchPromptHistoryStore(SessionLocal)


def get_user_batch_prompt_history(user_id: str) -> list[str]:
    return _user_batch_prompt_history_store().get(user_id)


def update_user_batch_prompt_history(user_id: str, items: list[str]) -> list[str] | None:
    return _user_batch_prompt_history_store().update(user_id, items)


def _normalize_demo_settings(settings: dict) -> dict:
    return _settings.normalize_demo_settings(settings)


def _user_demo_settings_store() -> _settings.UserDemoSettingsStore:
    return _settings.UserDemoSettingsStore(SessionLocal)


def get_user_demo_settings(user_id: str) -> dict:
    return _user_demo_settings_store().get(user_id)


def update_user_demo_settings(user_id: str, settings: dict) -> dict | None:
    return _user_demo_settings_store().update(user_id, settings)


def _normalize_export_templates(items: list[dict]) -> list[dict]:
    return _settings.normalize_export_templates(items)


def _user_export_template_store() -> _settings.UserExportTemplateStore:
    return _settings.UserExportTemplateStore(SessionLocal)


def get_user_export_templates(user_id: str) -> list[dict]:
    return _user_export_template_store().get(user_id)


def update_user_export_templates(user_id: str, items: list[dict]) -> list[dict] | None:
    return _user_export_template_store().update(user_id, items)


def _user_example_descriptions_store() -> _settings.UserExampleDescriptionsStore:
    return _settings.UserExampleDescriptionsStore(_app_settings_store())


def get_user_example_descriptions(user_id: str) -> dict[str, list[str]]:
    return _user_example_descriptions_store().get(user_id)


def update_user_example_descriptions(user_id: str, examples: dict) -> dict[str, list[str]]:
    return _user_example_descriptions_store().update(user_id, examples)


def _normalize_plugin_storage(storage: dict) -> dict:
    return _settings.normalize_plugin_storage(storage)


def _user_plugin_storage_store() -> _settings.UserPluginStorageStore:
    return _settings.UserPluginStorageStore(SessionLocal)


def get_user_plugin_storage(user_id: str) -> dict:
    return _user_plugin_storage_store().get(user_id)


def update_user_plugin_storage(user_id: str, storage: dict) -> dict | None:
    return _user_plugin_storage_store().update(user_id, storage)


def update_user_plugin_value(user_id: str, plugin_id: str, value: dict) -> dict | None:
    return _user_plugin_storage_store().update_value(user_id, plugin_id, value)


def _acl_to_dict(row: HistoryAclRow) -> dict:
    return _access.acl_to_dict(row)


def _may_share(actor: dict, session, item_id: str) -> bool:
    return _access.may_share(actor, session, item_id)


def _history_acl_service() -> _access.HistoryAclService:
    return _access.HistoryAclService(SessionLocal, _actor_of, _now_ms)


def list_history_acl(user_id: str, item_id: str) -> list[dict] | None:
    return _history_acl_service().list_history_acl(user_id, item_id)


def _validated_acl_entries(entries: list[dict]) -> list[tuple[str, str, str]]:
    return _access.validated_acl_entries(entries)


def replace_history_acl(user_id: str, item_id: str, entries: list[dict]) -> list[dict] | None:
    return _history_acl_service().replace_history_acl(user_id, item_id, entries)


def grant_history_acl(user_id: str, item_id: str, subject_type: str, subject_id: str, permission: str) -> list[dict] | None:
    return _history_acl_service().grant_history_acl(user_id, item_id, subject_type, subject_id, permission)


def revoke_history_acl(user_id: str, item_id: str, subject_type: str, subject_id: str) -> list[dict] | None:
    return _history_acl_service().revoke_history_acl(user_id, item_id, subject_type, subject_id)


def _delete_acl_for_histories(session, history_ids: list[str]) -> None:
    return _history_acl_service().delete_acl_for_histories(session, history_ids)


def _account_deleter() -> _accounts.UserAccountDeleter:
    return _accounts.UserAccountDeleter(
        SessionLocal,
        has_permission_group,
        _holds_no_elevated_group,
        _owner_actor,
        _owned_by,
        _delete_acl_for_histories,
        _drop_thumbnails_of_deleted_works,
        _an_admin_remains,
    )


def delete_user(user_id: str, *, cascade: bool = False, actor: dict | None = None) -> bool:
    return _account_deleter().delete_user(user_id, cascade=cascade, actor=actor)


def _fts_match_query(search: str) -> str:
    return _history_search._fts_match_query(search)


_WHOLE_RENDER_HASH = _history_search._WHOLE_RENDER_HASH


def _is_render_hash_suffix_search(search: str) -> bool:
    return _history_search._is_render_hash_suffix_search(search)


def _history_search_clause(search: str):
    return _history_search._history_search_clause(search)


def _history_search_service() -> _HistorySearchService:
    return _HistorySearchService(
        fts_enabled=_HISTORY_FTS_ENABLED,
        dialect_name=engine.dialect.name,
        session_factory=SessionLocal,
        actor_of=_actor_of,
        readable_by=_readable_by,
        readable_sql=lambda actor, owner_column, acl_history_id=None: _readable_sql(
            actor, owner_column, acl_history_id
        ),
        rows_to_dicts_with_lineage=_rows_to_dicts_with_lineage,
    )


def _use_history_fts(search: str) -> bool:
    return _history_search_service().use_history_fts(search)


def _list_items_with_fts(
    session,
    actor: dict,
    offset: int,
    limit: int,
    trashed: bool,
    search: str,
    starred: bool,
    for_revision: bool = False,
    for_share: bool = False,
) -> tuple[list[dict], int]:
    return _history_search_service().list_items_with_fts(
        session,
        actor,
        offset,
        limit,
        trashed,
        search,
        starred,
        for_revision,
        for_share,
    )


def list_items(
    user_id: str,
    offset: int = 0,
    limit: int = 10,
    trashed: bool = False,
    query_text: str = "",
    starred: bool = False,
    for_revision: bool = False,
    for_share: bool = False,
    include_svg: bool = True,
    canvas_search: bool = False,
    actor: dict | None = None,
    batch_run_id: str | None = None,
    model_filter: ModelFilter | None = None,
    instruction_lang: str | None = None,
) -> tuple[list[dict], int]:
    arguments = (
        user_id,
        offset,
        limit,
        trashed,
        query_text,
        starred,
        for_revision,
        for_share,
    )
    if instruction_lang is not None:
        return _history_search_service().list_items(*arguments, include_svg=include_svg,
                                                   canvas_search=canvas_search, actor=actor,
                                                   batch_run_id=batch_run_id, model_filter=model_filter,
                                                   instruction_lang=instruction_lang)
    if model_filter is not None:
        return _history_search_service().list_items(*arguments, include_svg=include_svg,
                                                   canvas_search=canvas_search, actor=actor,
                                                   batch_run_id=batch_run_id, model_filter=model_filter)
    if batch_run_id is not None:
        return _history_search_service().list_items(*arguments, include_svg=include_svg,
                                                   canvas_search=canvas_search, actor=actor, batch_run_id=batch_run_id)
    if actor is not None:
        return _history_search_service().list_items(*arguments, include_svg=include_svg,
                                                   canvas_search=canvas_search, actor=actor)
    if canvas_search:
        return _history_search_service().list_items(*arguments, include_svg=include_svg, canvas_search=True)
    if include_svg:
        return _history_search_service().list_items(*arguments)
    return _history_search_service().list_items(*arguments, include_svg=False)


def list_state(user_id: str, trashed: bool = False) -> tuple[int, int | None, str | None]:
    return _history.HistoryListStateReader(SessionLocal, _actor_of).list_state(user_id, trashed)


def _history_lineage_group_reader() -> _history.HistoryLineageGroupReader:
    return _history.HistoryLineageGroupReader(
        SessionLocal,
        _actor_of,
        _rows_to_dicts_with_lineage,
        _history_search_clause,
    )


def list_lineage_groups(
    user_id: str,
    offset: int = 0,
    limit: int = 12,
    trashed: bool = False,
    query_text: str = "",
    starred: bool = False,
    for_revision: bool = False,
    for_share: bool = False,
    min_item_count: int = 1,
    include_svg: bool = True,
    include_item_id: str | None = None,
    model_filter: ModelFilter | None = None,
    instruction_lang: str | None = None,
) -> tuple[list[dict], int]:
    return _history_lineage_group_reader().list_lineage_groups(
        user_id,
        offset,
        limit,
        trashed,
        query_text,
        starred,
        for_revision,
        for_share,
        min_item_count,
        include_svg,
        **({"include_item_id": include_item_id} if include_item_id else {}),
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )


def lineage_group_position(
    user_id: str, item_id: str, trashed: bool = False, query_text: str = "",
    starred: bool = False, for_revision: bool = False, for_share: bool = False,
    min_item_count: int = 1, model_filter: ModelFilter | None = None, instruction_lang: str | None = None,
) -> int | None:
    return _history_lineage_group_reader().group_position(
        user_id, item_id, trashed, query_text, starred, for_revision, for_share, min_item_count,
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )


def list_lineage_group_items(
    user_id: str,
    root_node_id: str,
    offset: int = 0,
    limit: int = 100,
    trashed: bool = False,
    query_text: str = "",
    starred: bool = False,
    for_revision: bool = False,
    for_share: bool = False,
    include_svg: bool = True,
    model_filter: ModelFilter | None = None,
    instruction_lang: str | None = None,
) -> tuple[list[dict], int]:
    return _history_lineage_group_reader().list_lineage_group_items(
        user_id,
        root_node_id,
        offset,
        limit,
        trashed,
        query_text,
        starred,
        for_revision,
        for_share,
        include_svg,
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )


def _history_description_group_reader() -> _history.HistoryDescriptionGroupReader:
    return _history.HistoryDescriptionGroupReader(
        SessionLocal,
        _actor_of,
        _rows_to_dicts_with_lineage,
        _history_search_clause,
        description_group_key,
    )


def list_description_groups(
    user_id: str,
    offset: int = 0,
    limit: int = 12,
    trashed: bool = False,
    query_text: str = "",
    starred: bool = False,
    for_revision: bool = False,
    for_share: bool = False,
    min_item_count: int = 1,
    include_svg: bool = True,
    include_item_id: str | None = None,
    model_filter: ModelFilter | None = None,
    instruction_lang: str | None = None,
) -> tuple[list[dict], int]:
    return _history_description_group_reader().list_description_groups(
        user_id,
        offset,
        limit,
        trashed,
        query_text,
        starred,
        for_revision,
        for_share,
        min_item_count,
        include_svg,
        **({"include_item_id": include_item_id} if include_item_id else {}),
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )


def list_description_groups_at_anchor(
    user_id: str,
    anchor_item_id: str,
    offset: int = 0,
    limit: int = 12,
    trashed: bool = False,
    query_text: str = "",
    starred: bool = False,
    for_revision: bool = False,
    for_share: bool = False,
    min_item_count: int = 1,
    include_svg: bool = True,
    model_filter: ModelFilter | None = None,
    instruction_lang: str | None = None,
) -> tuple[list[dict], int, int]:
    return _history_description_group_reader().list_description_groups_at_anchor(
        user_id,
        anchor_item_id,
        offset,
        limit,
        trashed,
        query_text,
        starred,
        for_revision,
        for_share,
        min_item_count,
        include_svg,
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )


def description_group_position(
    user_id: str, item_id: str, trashed: bool = False, query_text: str = "",
    starred: bool = False, for_revision: bool = False, for_share: bool = False,
    min_item_count: int = 1, model_filter: ModelFilter | None = None, instruction_lang: str | None = None,
) -> int | None:
    return _history_description_group_reader().description_group_position(
        user_id, item_id, trashed, query_text, starred, for_revision, for_share, min_item_count,
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )


def list_description_group_items(
    user_id: str,
    key: str,
    offset: int = 0,
    limit: int = 100,
    trashed: bool = False,
    query_text: str = "",
    starred: bool = False,
    for_revision: bool = False,
    for_share: bool = False,
    include_svg: bool = True,
    model_filter: ModelFilter | None = None,
    instruction_lang: str | None = None,
) -> tuple[list[dict], int]:
    return _history_description_group_reader().list_description_group_items(
        user_id,
        key,
        offset,
        limit,
        trashed,
        query_text,
        starred,
        for_revision,
        for_share,
        include_svg,
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )


def item_position(
    user_id: str,
    item_id: str,
    trashed: bool = False,
    starred: bool = False,
    for_revision: bool = False,
    for_share: bool = False,
    query_text: str = "",
    actor: dict | None = None,
    batch_run_id: str | None = None,
    model_filter: ModelFilter | None = None,
    instruction_lang: str | None = None,
) -> int | None:
    return _history.HistoryItemPositionReader(SessionLocal, _actor_of, _history_search_service().position_search_clause).item_position(
        user_id, item_id, trashed, starred, for_revision, for_share, query_text,
        **({"actor": actor} if actor is not None else {}),
        **({"batch_run_id": batch_run_id} if batch_run_id is not None else {}),
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )


def set_item_starred(user_id: str, item_id: str, starred: bool, note: str | None = None) -> dict | None:
    return _history.HistoryMarkWriter(SessionLocal, _actor_of, _row_to_dict).set_item_starred(
        user_id, item_id, starred, note
    )


def set_item_for_revision(user_id: str, item_id: str, for_revision: bool) -> dict | None:
    return _history.HistoryMarkWriter(SessionLocal, _actor_of, _row_to_dict).set_item_for_revision(
        user_id, item_id, for_revision
    )


def set_item_title(user_id: str, item_id: str, title: str | None) -> dict | None:
    return _history.HistoryTitleWriter(SessionLocal, _actor_of).set_item_title(user_id, item_id, title)


def set_item_for_share(
    user_id: str, item_id: str, for_share: bool, share_group_id: str | None = None
) -> dict | None:
    return _history.HistoryShareWriter(
        SessionLocal, _actor_of, _row_to_dict, has_permission_group
    ).set_item_for_share(user_id, item_id, for_share, share_group_id)


def history_render_hashes() -> list[tuple[str, str | None]]:
    return _history.HistoryThumbnailSourceReader(SessionLocal).history_render_hashes()


def existing_history_ids(ids: list[str]) -> set[str]:
    return _history.HistoryThumbnailSourceReader(SessionLocal).existing_ids(ids)


def history_svgs(ids: list[str]) -> dict[str, str]:
    return _history.HistoryThumbnailSourceReader(SessionLocal).history_svgs(ids)


def get_items(user_id: str, ids: list[str]) -> list[dict]:
    return _history.HistoryItemReader(
        SessionLocal,
        _actor_of,
        _rows_to_dicts_with_lineage,
    ).get_items(user_id, ids)


def get_items_without_svg(user_id: str, ids: list[str]) -> list[dict]:
    """`get_items` for a caller that needs no picture: `svg` is empty and is not read."""
    return _history.HistoryItemReader(
        SessionLocal, _actor_of, _rows_to_dicts_with_lineage,
    ).get_items(user_id, ids, include_svg=False)


def readable_history_render_hash(user_id: str, item_id: str) -> str | None:
    return _history.HistoryItemReader(
        SessionLocal, _actor_of, _rows_to_dicts_with_lineage,
    ).readable_render_hash(user_id, item_id)


def readable_history_fields(user_id: str, item_id: str, fields: tuple[str, ...]) -> dict | None:
    """A few columns of one readable active work, or None."""
    return _history.HistoryItemReader(
        SessionLocal, _actor_of, _rows_to_dicts_with_lineage,
    ).readable_fields(user_id, item_id, fields)


def can_read_history_item(user_id: str, item_id: str, *, actor: dict | None = None) -> bool:
    """Decide access to one active history work without loading its payload."""
    return _history.HistoryItemReader(
        SessionLocal,
        _actor_of,
        _rows_to_dicts_with_lineage,
    ).can_read_item(user_id, item_id, **({"actor": actor} if actor is not None else {}))


def can_read_history_listing_picture(user_id: str, item_id: str, *, actor: dict | None = None) -> bool:
    """Decide access to a live or trash listing picture without loading the work."""
    return _history.HistoryItemReader(
        SessionLocal, _actor_of, _rows_to_dicts_with_lineage,
    ).can_read_listing_picture(user_id, item_id, **({"actor": actor} if actor is not None else {}))


def trash_items(user_id: str, ids: list[str]) -> int:
    return _history.HistoryTrashStateWriter(SessionLocal, _actor_of).trash_items(user_id, ids)


def restore_items(user_id: str, ids: list[str]) -> int:
    return _history.HistoryTrashStateWriter(SessionLocal, _actor_of).restore_items(user_id, ids)


def _drop_thumbnails_of_deleted_works(history_ids: list[str]) -> None:
    """Delete the thumbnails of works that no longer exist. Never raises.

    The thumbnails live in their own database, so they cannot join the deletion's
    transaction. Nothing serves them once the work is gone -- every thumbnail
    read asks the canonical visibility rule first -- but a permanently deleted
    work's picture must not stay on disk, and the store only grew. A failure
    here is logged and left to the rebuild, which prunes works that are gone.
    """
    from . import thumbs_db

    try:
        thumbs_db.delete_for_history(history_ids)
    except Exception:  # noqa: BLE001
        _logger.exception("could not delete thumbnails of %d deleted works", len(history_ids))


def delete_items(user_id: str, ids: list[str], *, require_trashed: bool = False) -> int:
    return _history.HistoryPermanentDeleteWriter(
        SessionLocal,
        _actor_of,
        _now_ms,
        _delete_acl_for_histories,
        _drop_thumbnails_of_deleted_works,
        _drop_drafts_left_by_deleted_works,
        _keep_holds_below_deleted_works,
    ).delete_items(user_id, ids, require_trashed=require_trashed)


def _keep_holds_below_deleted_works(session, node_ids: list[str]):
    from .persistence.description_lock import keep_holds_below

    return keep_holds_below(session, node_ids)


def _drop_drafts_left_by_deleted_works(session, saved_from: list[tuple[str, str, str]]) -> int:
    from .pipeline_runtime import variation_in_use

    return _variation_authority.drop_drafts_left_by_deleted_works(session, saved_from, variation_in_use)


def delete_all_trashed_items(user_id: str) -> int:
    return _history.HistoryTrashPurgeWriter(
        SessionLocal,
        _owner_actor,
        delete_items,
    ).delete_all_trashed_items(user_id)


def history_model_counts(user_id: str, actor: dict | None = None) -> tuple[list[tuple[str, int]], int]:
    """Each model the caller's readable live works used, with its count, and the count of works with no model."""
    return _HistoryModelCounter(SessionLocal, _actor_of).model_counts(user_id, actor=actor)
