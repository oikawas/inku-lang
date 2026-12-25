"""History-row presentation projection owned by the persistence boundary."""
from __future__ import annotations

import importlib
import json
import logging
import uuid
from contextvars import ContextVar
from copy import deepcopy
from contextlib import nullcontext
from collections.abc import Callable
from dataclasses import dataclass
from functools import lru_cache
from hashlib import sha256
from typing import Any

from sqlalchemy import LargeBinary, and_, case, func, or_, select, tuple_
from sqlalchemy.exc import IntegrityError
from sqlalchemy.orm import defer, load_only

from . import access
from .search import library_search_plan
from .model_filter import ModelFilter, apply_model_filter
from .composition_rules import kinds_with
from .schema import (
    CoerceTraceCatalogRow,
    HistoryAclRow,
    HistoryRow,
    LineageEdgeRow,
    LineageNodeRow,
    OkugakiRow,
    PipelineHistoryLinkRow,
    UserAccountRow,
    UserGroupRow,
)
from .description_lock import (
    moves_by_hand,
    DESCRIPTION_READING_KINDS,
    locked_history_ids,
    replay_ddls,
)
from .ddl_source import LEGACY_EXPANDED_ORIGIN
from .in_batches import delete_in, rows_in
from .work_title import stored_title
from .variation_authority import (
    VariationAuthorityAdapterError,
    history_link_facts,
    history_link_records,
    laws_records_on,
)


# The device name a work drawn here records (2026-12-07), spelled as a work
# pack header's producer.host. The Web, the CLI and batches are all "server".
SERVER_RENDER_PLATFORM = "server"
LINEAGE_DERIVATION_KINDS = kinds_with("saveable")
WRITABLE_DERIVATION_KINDS = kinds_with("writable")

_projection_options_cache: ContextVar[dict | None] = ContextVar("history_projection_options", default=None)


@dataclass(frozen=True)
class HistoryRenderHashService:
    """Calculate the persisted legacy and current render identities."""

    canonical_json_fn: Callable[[Any], str]
    # rh3 is shared with Android and Swift, so the shared core computes it
    # (identity.render_hash, server/tests/data/identity-cases.json); rh2 stays Server's.
    render_hash_fn: Callable[[dict], str]

    @staticmethod
    def _canonical_seed(value):
        if value is None:
            return None
        try:
            return int(value)
        except (TypeError, ValueError):
            return value

    def legacy_render_hash_for_item(self, item: dict) -> str:
        payload = {
            "version": "rh2",
            "score": item.get("score") or {},
            "render_seed": self._canonical_seed(item.get("render_seed")),
            # Freeze the key as `vary_seed`: it is hash material, not a field label.
            # Renaming it would change every persisted rh2. The value still comes
            # from the renamed column; a v2.8.0 check caught this exact drift.
            "vary_seed": self._canonical_seed(item.get("composition_seed")),
            "render_build_number": item.get("render_build_number"),
            "render_engine_id": item.get("render_engine_id"),
            "render_engine_version": item.get("render_engine_version"),
            "render_color_catalog_id": item.get("render_color_catalog_id") or item.get("catalog_id"),
        }
        return "rh2:" + sha256(self.canonical_json_fn(payload).encode("utf-8")).hexdigest()

    def render_hash_for_item(self, item: dict) -> str:
        return self.render_hash_fn(item)


@dataclass(frozen=True)
class HistoryRenderHashBackfill:
    """Fill missing render identities on legacy SQLite history rows."""

    engine: Any
    text_fn: Callable[[str], Any]
    logger: logging.Logger
    render_hash_for_item_fn: Callable[[dict], str]

    def backfill(self, conn: Any) -> None:
        if self.engine.dialect.name != "sqlite":
            return
        rows = conn.execute(self.text_fn(
            """
            SELECT id, input, ddl, score, svg, catalog_id, render_build_number,
                   render_engine_id, render_engine_version,
                   render_color_catalog_id, render_color_catalog_name,
                   render_color_catalog_sub, render_color_map, render_canvas_aspect,
                   render_canvas_aspect_id, render_canvas_aspect_ratio, render_seed,
                   composition_seed
            FROM history
            WHERE render_hash IS NULL OR render_hash = ''
            """
        ))
        for row in rows.mappings():
            try:
                score = json.loads(row["score"]) if row["score"] else {}
            except (json.JSONDecodeError, TypeError):
                self.logger.error(
                    "skipping render-hash backfill for corrupt score JSON: history_id=%s",
                    row["id"],
                )
                continue
            if not isinstance(score, dict):
                self.logger.error(
                    "skipping render-hash backfill for non-object score JSON: history_id=%s",
                    row["id"],
                )
                continue
            item = {
                "input": row["input"],
                "ddl": row["ddl"],
                "score": score,
                "svg": row["svg"],
                "catalog_id": row["catalog_id"],
                "render_build_number": row["render_build_number"],
                "render_engine_id": row["render_engine_id"],
                "render_engine_version": row["render_engine_version"],
                "render_canvas_aspect": row["render_canvas_aspect"],
                "render_canvas_aspect_id": row["render_canvas_aspect_id"],
                "render_canvas_aspect_ratio": row["render_canvas_aspect_ratio"],
                "render_color_catalog_id": row["render_color_catalog_id"],
                "render_color_catalog_name": row["render_color_catalog_name"],
                "render_color_catalog_sub": row["render_color_catalog_sub"],
                "render_seed": row["render_seed"],
                "composition_seed": row["composition_seed"],
            }
            if row["render_color_map"] is not None:
                try:
                    item["render_color_map"] = json.loads(row["render_color_map"])
                except json.JSONDecodeError:
                    item["render_color_map"] = None
            conn.execute(
                self.text_fn("UPDATE history SET render_hash = :render_hash WHERE id = :id"),
                {"id": row["id"], "render_hash": self.render_hash_for_item_fn(item)},
            )


@dataclass(frozen=True)
class UnownedHistoryOwnerBackfill:
    """Assign the canonical account only to legacy history rows without an owner."""

    session_factory: Callable[[], Any]
    history_owner_user_id_fn: Callable[[Any], str | None]

    def assign(self, session: Any | None = None) -> None:
        if session is not None:
            self._assign(session, owns_session=False)
            return
        with self.session_factory() as owned_session:
            self._assign(owned_session, owns_session=True)

    def _assign(self, session: Any, *, owns_session: bool) -> None:
        owner_id = self.history_owner_user_id_fn(session)
        if not owner_id:
            return
        session.query(HistoryRow).filter(HistoryRow.user_id.is_(None)).update(
            {HistoryRow.user_id: owner_id},
            synchronize_session=False,
        )
        if owns_session:
            session.commit()
        else:
            session.flush()


@dataclass(frozen=True)
class HistoryLineageGroupReader:
    """Read history cards grouped by their lineage root."""

    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]
    rows_to_dicts_with_lineage_fn: Callable[[object, list[HistoryRow], dict], list[dict]]
    history_search_clause_fn: Callable[[str], object]

    def _visible_query(self, session, actor, trashed, query_text, starred, for_revision, for_share, model_filter=None, instruction_lang=None):
        # The trash test is on the row itself: wrapping it in `id IN (SELECT ...)`
        # made SQLite build every visible id into a temporary list first, and a
        # group's position took 40 ms on production's 7,400 works (11-28 review D6).
        query = session.query(HistoryRow).join(
            LineageNodeRow, LineageNodeRow.history_id == HistoryRow.id
        ).filter(
            access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
            access._readable_node(actor),
            HistoryRow.trashed == (1 if trashed else 0),
        )
        if starred:
            query = query.filter(HistoryRow.starred == 1)
        if for_revision:
            query = query.filter(HistoryRow.for_revision == 1)
        if for_share:
            query = query.filter(HistoryRow.for_share == 1)
        query = apply_model_filter(query, model_filter)
        if instruction_lang is not None:
            query = query.filter(HistoryRow.instruction_lang_resolved == instruction_lang)
        search = library_search_plan(query_text)["query"]
        if search:
            from .history_search_index import repair_before_search
            repair_before_search(session)
            query = query.filter(self.history_search_clause_fn(search))
        return query

    def group_position(
        self, user_id: str, item_id: str, trashed: bool = False,
        query_text: str = "", starred: bool = False, for_revision: bool = False,
        for_share: bool = False, min_item_count: int = 1, model_filter: ModelFilter | None = None,
        instruction_lang: str | None = None,
    ) -> int | None:
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            query = self._visible_query(session, actor, trashed, query_text, starred, for_revision, for_share, model_filter, instruction_lang)
            root_id = func.coalesce(LineageNodeRow.root_node_id, LineageNodeRow.id)
            target = query.with_entities(root_id).filter(HistoryRow.id == item_id).first()
            if target is None:
                return None
            grouped = query.with_entities(
                root_id.label("root_node_id"), func.max(HistoryRow.at).label("latest_at")
            ).group_by(root_id).having(or_(
                func.count(HistoryRow.id) >= min_item_count, root_id == target[0],
            )).subquery()
            anchor = session.query(grouped).filter(grouped.c.root_node_id == target[0]).first()
            if anchor is None:
                return None
            return int(session.query(func.count()).select_from(grouped).filter(or_(
                grouped.c.latest_at > anchor.latest_at,
                and_(grouped.c.latest_at == anchor.latest_at, grouped.c.root_node_id < anchor.root_node_id),
            )).scalar() or 0)

    def list_lineage_groups(
        self,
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
        """List deterministic history groups, paginated by lineage rather than artwork.

        `min_item_count` drops lineages with fewer members than that. The filter has
        to run here rather than on the returned page: a caller that threw away the
        one-work groups after the fact would show fewer than `limit` cards per page
        and would disagree with `total`.
        """
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            # Join by history id and count matching lineage members before paging.
            query = self._visible_query(session, actor, trashed, query_text, starred, for_revision, for_share, model_filter, instruction_lang)
            root_id = func.coalesce(LineageNodeRow.root_node_id, LineageNodeRow.id)
            grouped = query.with_entities(
                root_id.label("root_node_id"),
                func.count(HistoryRow.id).label("item_count"),
                func.sum(case((HistoryRow.starred == 1, 1), else_=0)).label("starred_count"),
                func.sum(case((HistoryRow.for_revision == 1, 1), else_=0)).label("for_revision_count"),
                func.max(HistoryRow.at).label("latest_at"),
            ).group_by(root_id)
            if min_item_count > 1:
                enough_members = func.count(HistoryRow.id) >= min_item_count
                if include_item_id:
                    selected_root = query.with_entities(root_id).filter(HistoryRow.id == include_item_id).scalar_subquery()
                    enough_members = or_(enough_members, root_id == selected_root)
                grouped = grouped.having(enough_members)
            aggregates = grouped.subquery()
            # total counts the same subquery, so the page and the count cannot disagree.
            total = int(session.query(func.count()).select_from(aggregates).scalar() or 0)
            page_rows = (
                session.query(aggregates)
                .order_by(aggregates.c.latest_at.desc(), aggregates.c.root_node_id.asc())
                .offset(offset)
                .limit(limit)
                .all()
            )
            if not page_rows:
                return [], total

            ranked = (
                query.with_entities(
                    HistoryRow.id.label("history_id"),
                    root_id.label("root_node_id"),
                    func.row_number().over(
                        partition_by=root_id,
                        order_by=(HistoryRow.at.desc(), HistoryRow.id.asc()),
                    ).label("row_number"),
                )
                .subquery()
            )
            selected_roots = [row.root_node_id for row in page_rows]
            representative_pairs = (
                session.query(ranked.c.root_node_id, ranked.c.history_id)
                .filter(ranked.c.root_node_id.in_(selected_roots), ranked.c.row_number == 1)
                .all()
            )
            representative_id_by_root = {root: history_id for root, history_id in representative_pairs}
            representative_ids = list(representative_id_by_root.values())
            representatives = session.query(HistoryRow).options(defer(HistoryRow.score_pre_coerce), defer(HistoryRow.coerce_trace)).filter(HistoryRow.id.in_(representative_ids))
            if include_svg:
                representative_items = self.rows_to_dicts_with_lineage_fn(session, representatives.all(), actor)
            else:
                # A card is drawn from its thumbnail; a page of 24 whole SVGs was
                # 3.4 MB and about a second on production.
                projected = representatives.options(defer(HistoryRow.svg)).add_columns(
                    func.length(func.cast(HistoryRow.svg, LargeBinary)).label("svg_bytes")
                ).all()
                representative_items = self.rows_to_dicts_with_lineage_fn(
                    session,
                    [row for row, _svg_bytes in projected],
                    actor,
                    include_svg=False,
                    svg_bytes_by_id={row.id: int(svg_bytes or 0) for row, svg_bytes in projected},
                )
            representative_by_id = {item["id"]: item for item in representative_items}
            groups = []
            for row in page_rows:
                representative_id = representative_id_by_root.get(row.root_node_id)
                representative = representative_by_id.get(representative_id or "")
                if representative is None:
                    continue
                groups.append({
                    "root_node_id": row.root_node_id,
                    "representative": representative,
                    "item_count": int(row.item_count or 0),
                    "starred_count": int(row.starred_count or 0),
                    "for_revision_count": int(row.for_revision_count or 0),
                    "latest_at": int(row.latest_at or 0),
                })
            return groups, total

    def list_lineage_group_items(
        self,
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
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            # The root is looked up without a readability test, and the members
            # below are filtered with one. A lineage started by someone else and
            # continued here has THEIR work as its root: requiring the root to be
            # readable would close the group on its own later members, who would see
            # a card in the listing that opens onto nothing. Nothing about the root
            # is returned from this lookup -- only the fact that the id names a root.
            root = session.get(LineageNodeRow, root_node_id)
            if root is None or (root.root_node_id or root.id) != root_node_id:
                return [], 0
            # The members' nodes first, then their works by the unique
            # lineage_node_id index. The same test as the coalesce
            # list_lineage_groups groups by, not a bare ==: the root_node_id
            # column was added by migration without a backfill, so a root node
            # created before it holds NULL and would not match its own id. Such
            # a lineage counted its own root in the group aggregate but dropped
            # it from the member list. Asked as one join, production's SQLite
            # (3.37, no statistics) walked every visible work instead and took
            # about 0.45 s for any lineage, even one of a single work.
            member_node_ids = [
                node_id for (node_id,) in session.query(LineageNodeRow.id).filter(
                    or_(
                        LineageNodeRow.root_node_id == root_node_id,
                        and_(LineageNodeRow.root_node_id.is_(None), LineageNodeRow.id == root_node_id),
                    )
                )
            ]
            query = (
                session.query(HistoryRow)
                .join(LineageNodeRow, LineageNodeRow.id == HistoryRow.lineage_node_id)
                .filter(
                    access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                    access._readable_node(actor),
                    HistoryRow.lineage_node_id.in_(member_node_ids),
                    HistoryRow.trashed == (1 if trashed else 0),
                )
            )
            if starred:
                query = query.filter(HistoryRow.starred == 1)
            if for_revision:
                query = query.filter(HistoryRow.for_revision == 1)
            if for_share:
                query = query.filter(HistoryRow.for_share == 1)
            query = apply_model_filter(query, model_filter)
            if instruction_lang is not None:
                query = query.filter(HistoryRow.instruction_lang_resolved == instruction_lang)
            search = library_search_plan(query_text)["query"]
            if search:
                from .history_search_index import repair_before_search
                repair_before_search(session)
                query = query.filter(self.history_search_clause_fn(search))
            total: int = query.with_entities(func.count(HistoryRow.id)).scalar() or 0
            page = query.options(defer(HistoryRow.score_pre_coerce), defer(HistoryRow.coerce_trace)).order_by(HistoryRow.at.desc(), HistoryRow.id.asc()).offset(offset).limit(limit)
            if include_svg:
                rows = page.all()
                return self.rows_to_dicts_with_lineage_fn(session, rows, actor), total
            # The listing's projection: the SVG stays in SQLite, which reports its
            # size. A lineage is asked for whole -- up to 10,000 works -- and one
            # work's SVG can run to megabytes.
            projected = page.options(defer(HistoryRow.svg)).add_columns(
                func.length(func.cast(HistoryRow.svg, LargeBinary)).label("svg_bytes")
            ).all()
            return self.rows_to_dicts_with_lineage_fn(
                session,
                [row for row, _svg_bytes in projected],
                actor,
                include_svg=False,
                svg_bytes_by_id={row.id: int(svg_bytes or 0) for row, svg_bytes in projected},
            ), total


# description_hash -> library "by description" key. The same hash is the same
# canonical description, so its key is made once per process.
_DESCRIPTION_GROUP_KEYS: dict[str, str] = {}
# (history id, saved time) -> the same key, so a call reads no row it has seen.
_DESCRIPTION_GROUP_KEY_BY_WORK: dict[tuple[str, int], str] = {}
_DESCRIPTION_TEXT_CHUNK = 500


def _composition_rules(request: dict) -> dict:
    native = importlib.import_module("inku_render")
    answer = json.loads(native.pipeline_composition_rules(json.dumps(request, ensure_ascii=False).encode("utf-8")))
    if answer.get("outcome") != "ok":
        raise RuntimeError(f"composition rules core: {answer!r}")
    return answer["result"]


@lru_cache(maxsize=1)
def _composition_keeping_kinds() -> frozenset[str]:
    return frozenset(_composition_rules({"action": "keeping_kinds"})["kinds"])


@dataclass(frozen=True)
class _DescriptionGroup:
    key: str
    member_ids: list[str]
    starred_count: int
    for_revision_count: int
    latest_at: int


@dataclass(frozen=True)
class HistoryDescriptionGroupReader(HistoryLineageGroupReader):
    """Read history cards grouped by their description (the library's "by description").

    The key (`dg1:` from the shared core) is not a column. Every call reads all
    visible rows once -- id, time and marks -- and groups them here, so the work
    grows with the number of works. A work's key is read once per process (see
    `_keys_for`). Works painted from a
    picture (`image_provenance`) and works whose description leaves nothing to
    group by are not grouped. The visibility, search and marks are the lineage
    groups' (`_visible_query`), and so are the order, `min_item_count` and the
    work that keeps its group listed.
    """

    description_group_key_fn: Callable[[str], str]

    def _keys_for(self, session, rows) -> dict[str, str]:
        """Each row id's key; "" for a row with nothing to group by.

        `rows` carry the id and time only. The description hash sits after the
        SVG in the row, so reading it walks the drawing's overflow pages: on
        production's 7,400 works that read was 0.4 s of every call (11-28 review
        D6). A saved work's description does not change, so its key is kept by
        (id, time) and only a work this process has not seen is read.
        """
        keys: dict[str, str] = {}
        unseen: list[str] = []
        for row in rows:
            cached = _DESCRIPTION_GROUP_KEY_BY_WORK.get((row.id, row.at))
            if cached is None:
                unseen.append(row.id)
            else:
                keys[row.id] = cached
        if not unseen:
            return keys
        at_by_id = {row.id: row.at for row in rows}
        texts_needed: list[str] = []
        hash_by_id: dict[str, str | None] = {}
        for start in range(0, len(unseen), _DESCRIPTION_TEXT_CHUNK):
            chunk = unseen[start:start + _DESCRIPTION_TEXT_CHUNK]
            for history_id, description_hash in session.query(
                HistoryRow.id, HistoryRow.description_hash
            ).filter(HistoryRow.id.in_(chunk)):
                hash_by_id[history_id] = description_hash
                cached = _DESCRIPTION_GROUP_KEYS.get(description_hash) if description_hash else None
                if cached is None:
                    texts_needed.append(history_id)
                else:
                    keys[history_id] = cached
                    _DESCRIPTION_GROUP_KEY_BY_WORK[history_id, at_by_id[history_id]] = cached
        for start in range(0, len(texts_needed), _DESCRIPTION_TEXT_CHUNK):
            chunk = texts_needed[start:start + _DESCRIPTION_TEXT_CHUNK]
            for history_id, source_text, input_text in session.query(
                HistoryRow.id, HistoryRow.source_text, HistoryRow.input
            ).filter(HistoryRow.id.in_(chunk)):
                text = source_text if source_text is not None else (input_text or "")
                key = self.description_group_key_fn(text)
                keys[history_id] = key
                _DESCRIPTION_GROUP_KEY_BY_WORK[history_id, at_by_id[history_id]] = key
                if hash_by_id.get(history_id):
                    _DESCRIPTION_GROUP_KEYS[hash_by_id[history_id]] = key
        return keys

    def _groups(
        self, session, actor, trashed, query_text, starred, for_revision, for_share,
        min_item_count, include_item_id=None, model_filter=None, instruction_lang=None,
    ) -> list[_DescriptionGroup]:
        rows = (
            self._visible_query(session, actor, trashed, query_text, starred, for_revision, for_share, model_filter, instruction_lang)
            .filter(HistoryRow.image_provenance.is_(None))
            .with_entities(
                HistoryRow.id, HistoryRow.at, HistoryRow.starred, HistoryRow.for_revision,
            )
            .order_by(HistoryRow.at.desc(), HistoryRow.id.asc())
            .all()
        )
        keys = self._keys_for(session, rows)
        native = importlib.import_module("inku_render")
        request = {"action": "group", "items": [
            {"id": row.id, "at": row.at, "starred": row.starred == 1,
             "for_revision": row.for_revision == 1, "key": keys.get(row.id) or ""}
            for row in rows], "min_items": min_item_count, "include_item_id": include_item_id}
        result = json.loads(native.pipeline_description_groups(json.dumps(request, ensure_ascii=False).encode("utf-8")))
        if result.get("outcome") != "ok":
            raise RuntimeError(f"description groups core: {result!r}")
        return [
            _DescriptionGroup(
                key=group["key"], member_ids=group["member_ids"], starred_count=group["starred_count"],
                for_revision_count=group["for_revision_count"], latest_at=group["latest_at"],
            )
            for group in result["groups"]
        ]

    def _items(self, session, actor, ids: list[str], include_svg: bool) -> list[dict]:
        if not ids:
            return []
        query = session.query(HistoryRow).options(
            defer(HistoryRow.score_pre_coerce), defer(HistoryRow.coerce_trace)
        ).filter(HistoryRow.id.in_(ids)).order_by(HistoryRow.at.desc(), HistoryRow.id.asc())
        if include_svg:
            items = self.rows_to_dicts_with_lineage_fn(session, query.all(), actor)
        else:
            projected = query.options(defer(HistoryRow.svg)).add_columns(
                func.length(func.cast(HistoryRow.svg, LargeBinary)).label("svg_bytes")
            ).all()
            items = self.rows_to_dicts_with_lineage_fn(
                session,
                [row for row, _svg_bytes in projected],
                actor,
                include_svg=False,
                svg_bytes_by_id={row.id: int(svg_bytes or 0) for row, svg_bytes in projected},
            )
        order = {history_id: index for index, history_id in enumerate(ids)}
        return sorted(items, key=lambda item: order.get(item["id"], len(order)))

    def description_group_position(
        self, user_id: str, item_id: str, trashed: bool = False,
        query_text: str = "", starred: bool = False, for_revision: bool = False,
        for_share: bool = False, min_item_count: int = 1, model_filter: ModelFilter | None = None,
        instruction_lang: str | None = None,
    ) -> int | None:
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            groups = self._groups(
                session, actor, trashed, query_text, starred, for_revision, for_share,
                min_item_count, include_item_id=item_id, model_filter=model_filter, instruction_lang=instruction_lang,
            )
            for position, group in enumerate(groups):
                if item_id in group.member_ids:
                    return position
            return None

    def list_description_groups(
        self,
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
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            groups = self._groups(
                session, actor, trashed, query_text, starred, for_revision, for_share,
                min_item_count, include_item_id=include_item_id if min_item_count > 1 else None,
                model_filter=model_filter, instruction_lang=instruction_lang,
            )
            return self._listed(session, actor, groups[offset:offset + limit], include_svg), len(groups)

    def list_description_groups_at_anchor(
        self,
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
        """One page of groups, moved to the anchor's group when it is listed.

        The groups are built once, so the position, the total and the page
        come from the same rows. The anchor's group is listed under
        min_item_count; when the anchor is not among the groups, offset stays.
        Returns the page, the total and the offset used.
        """
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            groups = self._groups(
                session, actor, trashed, query_text, starred, for_revision, for_share,
                min_item_count, include_item_id=anchor_item_id if min_item_count > 1 else None,
                model_filter=model_filter, instruction_lang=instruction_lang,
            )
            offset = next(
                (position for position, group in enumerate(groups) if anchor_item_id in group.member_ids),
                offset,
            )
            return self._listed(session, actor, groups[offset:offset + limit], include_svg), len(groups), offset

    def _listed(self, session, actor, page: list[_DescriptionGroup], include_svg: bool) -> list[dict]:
        representatives = self._items(session, actor, [group.member_ids[0] for group in page], include_svg)
        representative_by_id = {item["id"]: item for item in representatives}
        listed = []
        for group in page:
            representative = representative_by_id.get(group.member_ids[0])
            if representative is None:
                continue
            listed.append({
                "key": group.key,
                "representative": representative,
                "item_count": len(group.member_ids),
                "starred_count": group.starred_count,
                "for_revision_count": group.for_revision_count,
                "latest_at": group.latest_at,
            })
        return listed

    def list_description_group_items(
        self,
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
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            groups = self._groups(
                session, actor, trashed, query_text, starred, for_revision, for_share, 1,
                model_filter=model_filter, instruction_lang=instruction_lang,
            )
            group = next((group for group in groups if group.key == key), None)
            if group is None:
                return [], 0
            return (
                self._items(session, actor, group.member_ids[offset:offset + limit], include_svg),
                len(group.member_ids),
            )


@dataclass(frozen=True)
class HistoryThumbnailSourceReader:
    session_factory: Callable[[], object]

    def history_render_hashes(self) -> list[tuple[str, str | None]]:
        """Every stored work and the render hash of the SVG it holds.

        Unscoped, unlike get_items(): the only caller is the thumbnail rebuild,
        which the settings screen runs for the whole installation and which returns
        no work to anybody -- it writes pictures into the derived store, and every
        read of that store goes back through the ordinary visibility rules.
        """
        with self.session_factory() as session:
            rows = session.execute(select(HistoryRow.id, HistoryRow.render_hash)).all()
        return [(str(item_id), render_hash) for item_id, render_hash in rows]

    def existing_ids(self, ids: list[str]) -> set[str]:
        """Which of these ids still name a stored work. Unscoped, as above.

        The thumbnail prune asks this of the ids it holds pictures for. Asked in
        chunks so a large store never exceeds SQLite's bound-parameter limit.
        """
        found: set[str] = set()
        with self.session_factory() as session:
            for start in range(0, len(ids), 500):
                chunk = ids[start:start + 500]
                found.update(
                    str(item_id)
                    for item_id, in session.execute(
                        select(HistoryRow.id).where(HistoryRow.id.in_(chunk))
                    )
                )
        return found

    def history_svgs(self, ids: list[str]) -> dict[str, str]:
        """The stored SVG of each id, for the thumbnail rebuild. Unscoped, as above.

        Taken in batches by the caller: one work's SVG averages about a megabyte,
        so the whole table at once is the very cost this exists to remove.
        """
        if not ids:
            return {}
        with self.session_factory() as session:
            rows = session.execute(
                select(HistoryRow.id, HistoryRow.svg).where(HistoryRow.id.in_(ids))
            ).all()
        return {str(item_id): (svg or "") for item_id, svg in rows}


@dataclass(frozen=True)
class HistoryItemReader:
    """ID-addressed history reads with runtime-owned compatibility dependencies."""

    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]
    rows_to_dicts_with_lineage_fn: Callable[[object, list[HistoryRow], dict], list[dict]]

    def get_items(self, user_id: str, ids: list[str], *, include_svg: bool = True) -> list[dict]:
        """Fetch works by id, in the order asked for, skipping the trash.

        Without `include_svg` the picture, which can be megabytes, is not read and `svg` is empty.

        Trashed works are addressable by id but are not a thing to act on: every
        caller here exports, rebuilds, or inspects a work. The trash view has its
        own listing (`list_items(trashed=True)`) and cannot load a work onto the
        canvas, so nothing legitimate is lost by not answering for them here.
        Without this filter an id sent straight to the export endpoints put a
        trashed work into the output (ledger I-094).
        """
        if not ids:
            return []
        order = {item_id: index for index, item_id in enumerate(ids)}
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            unread = (HistoryRow.score_pre_coerce, HistoryRow.coerce_trace, *(() if include_svg else (HistoryRow.svg,)))
            rows = (
                session.query(HistoryRow)
                .options(*(defer(column) for column in unread))
                .filter(
                    access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                    HistoryRow.id.in_(ids),
                    HistoryRow.trashed == 0,
                )
                .all()
            )
            items = self.rows_to_dicts_with_lineage_fn(session, rows, actor, **({} if include_svg else {"include_svg": False}))
            return sorted(items, key=lambda item: order.get(item["id"], len(order)))

    def can_read_item(self, user_id: str, item_id: str, *, actor: dict | None = None) -> bool:
        """Check one active work's visibility without materializing its artwork.

        A thumbnail request needs the same permission decision as ``get_items()``,
        but not its SVG, Score, or lineage projection.  Those fields can be
        megabytes each, and the browser asks this question once per thumbnail.
        """
        actor = actor if actor is not None and actor.get("id") == user_id else self.actor_of_fn(user_id)
        with self.session_factory() as session:
            return (
                session.query(HistoryRow.id)
                .filter(
                    access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                    HistoryRow.id == item_id,
                    HistoryRow.trashed == 0,
                )
                .first()
                is not None
            )

    def can_read_listing_picture(self, user_id: str, item_id: str, *, actor: dict | None = None) -> bool:
        """Check one card's visibility in the live or trash listing, without its payload."""
        actor = actor if actor is not None and actor.get("id") == user_id else self.actor_of_fn(user_id)
        with self.session_factory() as session:
            return (
                session.query(HistoryRow.id)
                .filter(
                    access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                    HistoryRow.id == item_id,
                    HistoryRow.trashed.in_((0, 1)),
                )
                .first()
                is not None
            )

    def readable_render_hash(self, user_id: str, item_id: str) -> str | None:
        """Read only the validator, using the same access rule as get_items."""
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            row = session.query(HistoryRow.render_hash).filter(
                access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                HistoryRow.id == item_id,
                HistoryRow.trashed == 0,
            ).first()
            return row[0] if row else None

    def readable_fields(self, user_id: str, item_id: str, fields: tuple[str, ...]) -> dict | None:
        """Read a few columns of one active work, with the access rule of get_items.

        A route that needs one or two values used to load the whole work,
        score, SVG and lineage included (11-28 review D5).
        """
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            row = session.query(*(getattr(HistoryRow, name) for name in fields)).filter(
                access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                HistoryRow.id == item_id,
                HistoryRow.trashed == 0,
            ).first()
            return dict(zip(fields, row)) if row else None


def history_marks(row: HistoryRow) -> dict:
    """The marks of one work: what a mark route changes and answers with.

    The routes used to answer with the whole work, its SVG included, read for
    a star (11-28 review D5, author ruling: answer with the marks only).
    """
    return {
        "id": row.id,
        "starred": bool(row.starred),
        "note": row.note,
        "for_revision": bool(row.for_revision),
        "for_share": bool(row.for_share),
        "share_group_id": row.share_group_id,
    }


def _mark_columns():
    # Only the columns a mark change reads or writes: never the SVG or score.
    return load_only(HistoryRow.id, HistoryRow.user_id, HistoryRow.starred, HistoryRow.note,
                     HistoryRow.for_revision, HistoryRow.for_share, HistoryRow.share_group_id)


@dataclass(frozen=True)
class HistoryMarkWriter:
    """Write the two independent, user-owned marks on one history row."""

    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]
    row_to_dict_fn: Callable[[HistoryRow], dict]

    def set_item_starred(
        self, user_id: str, item_id: str, starred: bool, note: str | None = None
    ) -> dict | None:
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            row = (
                session.query(HistoryRow)
                .options(_mark_columns())
                .filter(access._writable_by(actor, HistoryRow.user_id, HistoryRow.id), HistoryRow.id == item_id)
                .first()
            )
            if not row:
                return None
            row.starred = 1 if starred else 0
            if note is not None:
                clean_note = note.strip()[:240]
                row.note = clean_note or None
            result = history_marks(row)
            session.commit()
            return result

    def set_item_for_revision(self, user_id: str, item_id: str, for_revision: bool) -> dict | None:
        """Raise or drop the revision mark. Independent of starred: neither reads the other."""
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            row = (
                session.query(HistoryRow)
                .options(_mark_columns())
                .filter(access._writable_by(actor, HistoryRow.user_id, HistoryRow.id), HistoryRow.id == item_id)
                .first()
            )
            if not row:
                return None
            row.for_revision = 1 if for_revision else 0
            result = history_marks(row)
            session.commit()
            return result


@dataclass(frozen=True)
class HistoryTitleWriter:
    """Write a work's title (2026-11-28), apart from its marks."""

    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]

    def set_item_title(self, user_id: str, item_id: str, title: str | None) -> dict | None:
        """Write a work's title, already kept by the rule; ``None`` removes it."""
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            row = (
                session.query(HistoryRow)
                .options(load_only(HistoryRow.id, HistoryRow.user_id, HistoryRow.title))
                .filter(access._writable_by(actor, HistoryRow.user_id, HistoryRow.id), HistoryRow.id == item_id)
                .first()
            )
            if not row:
                return None
            row.title = title
            result = {"id": row.id, "title": row.title}
            session.commit()
            return result


@dataclass(frozen=True)
class HistoryTrashStateWriter:
    """Move history rows between the active listing and the trash."""

    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]

    def trash_items(self, user_id: str, ids: list[str]) -> int:
        if not ids:
            return 0
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            count = (
                session.query(HistoryRow)
                .filter(
                    access._writable_by(actor, HistoryRow.user_id, HistoryRow.id),
                    HistoryRow.id.in_(ids),
                    HistoryRow.trashed == 0,
                )
                .update({HistoryRow.trashed: 1}, synchronize_session=False)
            )
            session.commit()
            return count

    def restore_items(self, user_id: str, ids: list[str]) -> int:
        if not ids:
            return 0
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            count = (
                session.query(HistoryRow)
                .filter(
                    access._writable_by(actor, HistoryRow.user_id, HistoryRow.id),
                    HistoryRow.id.in_(ids),
                    HistoryRow.trashed == 1,
                )
                .update({HistoryRow.trashed: 0}, synchronize_session=False)
            )
            session.commit()
            return count


@dataclass(frozen=True)
class HistoryPermanentDeleteWriter:
    """Permanently remove selected history and preserve its lineage tombstone."""

    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]
    now_ms_fn: Callable[[], int]
    delete_acl_for_histories_fn: Callable[[object, list[str]], None]
    # Told the ids that are gone once the deletion has committed, so a store
    # outside this database -- the thumbnails -- can drop its copies. Called
    # after the commit on purpose: a failure there leaves a picture behind for
    # the next rebuild to prune, never a work half deleted.
    after_delete_fn: Callable[[list[str]], None] | None = None
    # Told, inside the transaction and once the fork links are gone, the
    # (owner, draft, revision) each deleted work was saved from, so the drafts
    # nothing else reaches go with the works (the author's decision, 2026-09-26).
    drafts_left_fn: Callable[[object, list[tuple[str, str, str]]], object] | None = None
    # Reads, before the lineage loses the works, whether those left below them
    # are held by their instructions; what it answers keeps that afterwards.
    keep_holds_fn: Callable[[object, list[str]], Callable[[], None]] | None = None

    def delete_items(
        self, user_id: str, ids: list[str], *, require_trashed: bool = False
    ) -> int:
        if not ids:
            return 0
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            query = session.query(HistoryRow).options(defer(HistoryRow.svg)).filter(
                access._writable_by(actor, HistoryRow.user_id, HistoryRow.id),
            )
            if require_trashed:
                query = query.filter(HistoryRow.trashed == 1)
            rows = rows_in(query, HistoryRow.id, dict.fromkeys(ids))
            now = self.now_ms_fn()
            node_ids = [row.lineage_node_id for row in rows if row.lineage_node_id]
            if node_ids:
                keep_holds = self.keep_holds_fn(session, node_ids) if self.keep_holds_fn is not None else None
                # No owner test on these two. They follow `rows`, which the filter
                # above already authorised, and the nodes and edges belong to the
                # WORK's owner -- who is not the actor once a write grant lets
                # someone else delete it. Re-testing against the actor would match
                # nothing and quietly leave the deleted work's node un-tombstoned,
                # its child still pointing at a parent whose history is gone.
                for node in rows_in(session.query(LineageNodeRow), LineageNodeRow.id, node_ids):
                    node.state = "tombstone"
                    node.history_id = None
                    node.description_hash = None
                    node.render_hash = None
                    node.deleted_at = now
                # An edge between two of the works comes twice, and is written the same.
                touching = [
                    edge for end in (LineageEdgeRow.parent_node_id, LineageEdgeRow.child_node_id)
                    for edge in rows_in(session.query(LineageEdgeRow), end, node_ids)
                ]
                going = set(node_ids)
                for edge in touching:
                    # What a child that stays needs of its own must outlive its parent:
                    # the moves that made it, which say that its DDL holds it, and the
                    # laws records of a child with no saved context.
                    kept: dict = {} if edge.child_node_id in going else laws_records_on(edge)
                    moves = moves_by_hand(edge) if edge.child_node_id not in going else None
                    if moves is not None:
                        kept["moves"] = moves
                    edge.metadata_json = json.dumps(kept, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
                if keep_holds is not None:
                    keep_holds()
            self.delete_acl_for_histories_fn(session, [row.id for row in rows])
            # Read before the commit: the rows are expired and detached after it.
            deleted_ids = [row.id for row in rows]
            if deleted_ids:
                saved_from = [
                    (link.owner_id, link.variation_id, link.revision)
                    for link in rows_in(session.query(PipelineHistoryLinkRow), PipelineHistoryLinkRow.history_id, deleted_ids)
                ] if self.drafts_left_fn is not None else []
                # The link from a performance to its authoring revision exists
                # only so that performance can be forked, and the performance is
                # going. Left behind it kept the work's fork inputs, and the link
                # route went on answering 200 for a work that no longer exists.
                delete_in(session.query(PipelineHistoryLinkRow), PipelineHistoryLinkRow.history_id, deleted_ids)
                from .saved_context_bodies import prune_unreferenced
                prune_unreferenced(session)
                if saved_from:
                    self.drafts_left_fn(session, saved_from)
            if deleted_ids and session.connection().exec_driver_sql(
                "SELECT 1 FROM sqlite_master WHERE type='table' AND name='saijiki_v5_placement'"
            ).first():
                session.connection().exec_driver_sql(
                    "DELETE FROM saijiki_v5_placement WHERE history_id=?", [(i,) for i in deleted_ids]
                )
            for row in rows:
                session.delete(row)
            session.commit()
        if deleted_ids and self.after_delete_fn is not None:
            self.after_delete_fn(deleted_ids)
        return len(rows)


@dataclass(frozen=True)
class HistoryOwnedDataPurgeWriter:
    """Delete every history-domain row owned by one account."""

    session_factory: Callable[[], object]
    owner_actor_fn: Callable[[str], dict]
    delete_acl_for_histories_fn: Callable[[object, list[str]], None]

    def delete_all(self, user_id: str) -> None:
        # Ownership, not write permission: "erase everything of mine" must keep
        # meaning one account's works however wide writing becomes.
        owner = self.owner_actor_fn(user_id)
        with self.session_factory() as session:
            self.delete_acl_for_histories_fn(session, [
                item_id for item_id, in
                session.query(HistoryRow.id).filter(
                    access._owned_by(owner, HistoryRow.user_id)
                )
            ])
            session.query(OkugakiRow).filter(
                access._owned_by(owner, OkugakiRow.user_id)
            ).delete()
            session.query(LineageEdgeRow).filter(
                access._owned_by(owner, LineageEdgeRow.user_id)
            ).delete()
            session.query(LineageNodeRow).filter(
                access._owned_by(owner, LineageNodeRow.user_id)
            ).delete()
            session.query(HistoryRow).filter(
                access._owned_by(owner, HistoryRow.user_id)
            ).delete()
            session.commit()


@dataclass(frozen=True)
class HistoryTrashPurgeWriter:
    """Select one owner's trash before delegating permanent deletion."""

    session_factory: Callable[[], object]
    owner_actor_fn: Callable[[str], dict]
    delete_items_fn: Callable[..., int]

    def delete_all_trashed_items(self, user_id: str) -> int:
        # Ownership, not write permission: emptying the trash empties one's own trash.
        owner = self.owner_actor_fn(user_id)
        with self.session_factory() as session:
            ids = [
                item_id
                for item_id, in session.query(HistoryRow.id).filter(
                    access._owned_by(owner, HistoryRow.user_id),
                    HistoryRow.trashed == 1,
                )
            ]
        return self.delete_items_fn(user_id, ids, require_trashed=True)


@dataclass(frozen=True)
class HistoryShareWriter:
    """Write a work's group-read bit and its retained destination."""

    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]
    row_to_dict_fn: Callable[[HistoryRow], dict]
    has_permission_group_fn: Callable[[dict, str], bool]

    def set_item_for_share(
        self, user_id: str, item_id: str, for_share: bool, share_group_id: str | None = None
    ) -> dict | None:
        """Open a work to an organisation group, or close it again.

        Who may do it is `_writable_by`, the same test starring uses -- opening a
        work is an act of its owner, not of everyone who can read it. `None` means
        the caller may not write this work, and the route answers 404 rather than
        403: telling a caller that a work they may not touch exists is itself a
        disclosure.

        Raising the bit with no destination names the owner's own organisation
        group, the way a new file takes the group of whoever made it. Naming
        somebody else's group is an administrator's act, because a member who could
        do it would be able to hand their organisation's work to any other.

        Dropping the bit leaves the destination where it is: `chmod g-r` does not
        forget the group, and clearing it would silently re-aim the work the next
        time the bit went up.
        """
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            row = (
                session.query(HistoryRow)
                .options(_mark_columns())
                .filter(access._writable_by(actor, HistoryRow.user_id, HistoryRow.id), HistoryRow.id == item_id)
                .first()
            )
            if not row:
                return None
            if not for_share:
                row.for_share = 0
                result = history_marks(row)
                session.commit()
                return result
            # Only a NAMED group is checked, not the one already on the row. `chmod
            # g+r` asks nothing of the group the file is in; re-opening a work its
            # owner had opened before is the same act, and requiring administrator
            # rights for it would make the destination unrepeatable by the one person
            # who chose it.
            if share_group_id and share_group_id != actor.get("group_id") and not self.has_permission_group_fn(actor, "admins"):
                raise PermissionError("only administrators may share a work outside their own group")
            owner = session.get(UserAccountRow, row.user_id) if row.user_id else None
            owner_group_id = owner.group_id if owner else None
            # The destination the work already carries wins over the owner's own: it
            # is what "the bit went down and came back up" has to mean, and a fresh
            # work has none, so the owner's group is what fills the blank.
            target_group = share_group_id or row.share_group_id or owner_group_id
            if not target_group:
                raise ValueError("this work has no organisation group to be shared with")
            if session.get(UserGroupRow, target_group) is None:
                raise ValueError(f"no such organisation group: {target_group}")
            row.for_share = 1
            row.share_group_id = target_group
            result = history_marks(row)
            session.commit()
            return result


@dataclass(frozen=True)
class HistoryListStateReader:
    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]

    def list_state(self, user_id: str, trashed: bool = False) -> tuple[int, int | None, str | None]:
        """How many works the caller may see, and which one is newest.

        This is what a client polls when it only wants to know whether the listing
        it already holds is still current. It reads no drawing: the count comes from
        the database and the newest work is fetched as two columns, so a caller
        asking every twelve seconds costs a few hundred bytes rather than the whole
        gallery.

        The three filters are `list_items`' three, in its order. Sharing decides who
        may see a work, so a state that judged visibility its own way would let
        somebody else's private work move the count and pull the whole listing back
        across the wire.

        The newest work is the listing's first row, not `max(id)`: the listing is
        ordered by `at DESC, id ASC`, so when two works share a millisecond the one
        the listing shows first is the one reported here. Reporting `max(at)` alone
        would miss a second save inside the same millisecond entirely.
        """
        actor = self.actor_of_fn(user_id)
        with self.session_factory() as session:
            query = session.query(HistoryRow).filter(
                access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                HistoryRow.trashed == (1 if trashed else 0),
            )
            total: int = query.with_entities(func.count(HistoryRow.id)).scalar() or 0
            newest = (
                query
                .with_entities(HistoryRow.id, HistoryRow.at)
                .order_by(HistoryRow.at.desc(), HistoryRow.id.asc())
                .first()
            )
            if newest is None:
                return int(total), None, None
            return int(total), int(newest.at), str(newest.id)


@dataclass(frozen=True)
class HistoryItemPositionReader:
    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]
    history_search_clause_fn: Callable[[str], object] | None = None

    def item_position(
        self,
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
        actor = actor if actor is not None and actor.get("id") == user_id else self.actor_of_fn(user_id)
        with self.session_factory() as session:
            visible = session.query(HistoryRow.id, HistoryRow.at).filter(
                access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                HistoryRow.trashed == (1 if trashed else 0),
            )
            if starred:
                visible = visible.filter(HistoryRow.starred == 1)
            if for_revision:
                visible = visible.filter(HistoryRow.for_revision == 1)
            if for_share:
                visible = visible.filter(HistoryRow.for_share == 1)
            visible = apply_model_filter(visible, model_filter)
            if instruction_lang is not None:
                visible = visible.filter(HistoryRow.instruction_lang_resolved == instruction_lang)
            if batch_run_id is not None:
                visible = visible.filter(access._owned_by(actor, HistoryRow.user_id), HistoryRow.batch_run_id == batch_run_id)
            search = library_search_plan(query_text)["query"]
            if search:
                from .history_search_index import repair_before_search
                repair_before_search(session)
                visible = visible.filter(self.history_search_clause_fn(search))
            target = visible.filter(HistoryRow.id == item_id).first()
            if target is None:
                return None
            query = visible.with_entities(func.count(HistoryRow.id)).filter(
                # `at + 0`, the same comparison, so the `at` index is not taken:
                # with statistics SQLite 3.37 walked its range and read every
                # newer row, 0.2 s for a work 3,000 back on production.
                or_(
                    HistoryRow.at + 0 > target.at,
                    and_(HistoryRow.at + 0 == target.at, HistoryRow.id < target.id),
                ),
            )
            return int(query.scalar() or 0)


@dataclass(frozen=True)
class HistoryListProjector:
    row_to_dict_fn: Callable[[HistoryRow], dict]
    lineage_edge_to_dict_fn: Callable[[LineageEdgeRow], dict]

    def rows_to_dicts_with_lineage(
        self,
        session,
        rows: list[HistoryRow],
        actor: dict | None = None,
        *,
        include_svg: bool = True,
        svg_bytes_by_id: dict[str, int] | None = None,
    ) -> list[dict]:
        """Attach edge provenance while keeping lineage_edges as the source of truth.

        `actor` marks the works that reached this listing through someone else's
        permission -- a group scope or a grant -- rather than by being the caller's
        own. Without the mark, another person's work sits in the listing looking
        exactly like one of yours, and the first thing anyone does with a listing is
        select and delete from it.

        Set only when true, so `response_model_exclude_none` keeps it off the wire
        for the ordinary case of a person looking at their own works.
        """
        token = _projection_options_cache.set({})
        try:
            if include_svg:
                items = [self.row_to_dict_fn(row) for row in rows]
            else:
                svg_bytes_by_id = svg_bytes_by_id or {}
                items = [self.row_to_dict_fn(row, include_svg=False, svg_bytes=svg_bytes_by_id.get(row.id, 0))
                         for row in rows]
        finally:
            _projection_options_cache.reset(token)
        from .ancestry import ancestors, generations, max_generations_by_root
        node_ids = [row.lineage_node_id for row in rows if row.lineage_node_id]
        ancestry = ancestors(session, node_ids, actor)
        ancestor_nodes, _, _ = ancestry
        link_keys = {(row.user_id, row.id) for row in rows if row.user_id}
        link_keys.update((node.user_id, node.history_id) for node in ancestor_nodes.values()
                         if node.user_id and node.history_id)
        links = []
        if link_keys:
            links = session.query(PipelineHistoryLinkRow).filter(
                tuple_(PipelineHistoryLinkRow.owner_id, PipelineHistoryLinkRow.history_id).in_(link_keys),
            ).all()
        from .saved_context_bodies import bodies_for_links
        bodies_by_link = bodies_for_links(session, [(link.owner_id, link.history_id) for link in links])
        if rows:
            links_by_work = {(link.owner_id, link.history_id): link for link in links}
            for item, row in zip(items, rows, strict=True):
                link = links_by_work.get((row.user_id, row.id))
                if link is not None:
                    item["pipeline_variation_id"] = link.variation_id
                    item["pipeline_revision"] = link.revision
                    try:
                        stored_diagnostics, records, resolved_catalog_mode, placement = history_link_facts(
                            {
                                "variation_id": link.variation_id,
                                "revision": link.revision,
                                "ddl_digest": link.ddl_digest,
                                "fork_context_bytes": link.fork_context_bytes,
                                "fork_context_digest": link.fork_context_digest,
                                "bodies": bodies_by_link[(link.owner_id, link.history_id)],
                            }
                        )
                    except VariationAuthorityAdapterError:
                        # A broken optional sidecar must not hide the immutable
                        # work itself. Report only that its saved diagnostics
                        # cannot be trusted; never reconstruct them from latest.
                        item.setdefault("data_warnings", []).append(
                            "pipeline_diagnostics_invalid"
                        )
                        stored_diagnostics, records, resolved_catalog_mode, placement = None, {}, None, None
                    if stored_diagnostics is not None:
                        item["pipeline_diagnostics"] = stored_diagnostics
                    item.update(records)
                    if row.draw_route == "read_and_draw":
                        item["draw_options"]["placement"] = placement
                    mark_catalog_fallback(item, resolved_catalog_mode)
        if actor is not None:
            owned_ids = {row.id for row in rows if row.user_id == actor["id"]}
            acl_shared_ids = (
                {
                    history_id
                    for (history_id,) in session.query(HistoryAclRow.history_id)
                    .filter(HistoryAclRow.history_id.in_(owned_ids))
                    .distinct()
                    .all()
                }
                if owned_ids else set()
            )
            for item, row in zip(items, rows):
                if row.id in owned_ids:
                    item["has_acl_shares"] = row.id in acl_shared_ids
                else:
                    item["shared"] = True
        # A work its DDL holds (edited, or derived from an edited one) is not
        # drawn from its description again; the client offers the fork instead.
        ddls = replay_ddls(session, ancestry)
        locked = locked_history_ids(session, [row.id for row in rows], ancestry=ancestry, links=links, ddls=ddls)
        for item, row in zip(items, rows, strict=True):
            item["description_locked"] = row.id in locked
        self._attach_inherited_compositions(session, rows, items, ancestry, ddls, links, bodies_by_link, actor)
        if not node_ids:
            return items
        node_by_id, ancestor_edges, readable_edges = ancestry
        user_ids = {row.user_id for row in rows}
        edges = session.query(LineageEdgeRow).filter(
            LineageEdgeRow.user_id.in_(user_ids),
            LineageEdgeRow.child_node_id.in_(node_ids),
        ).all()
        edge_by_child = {edge.child_node_id: edge for edge in edges}
        generation_by_node = generations(node_ids, ancestor_edges, readable_edges)
        max_generation_by_root = max_generations_by_root(
            session, (node_by_id[node_id] for node_id in node_ids if node_id in node_by_id), actor
        )

        for row, item in zip(rows, items, strict=True):
            node = node_by_id.get(row.lineage_node_id)
            if node is not None and node.user_id == row.user_id:
                item["lineage_root_node_id"] = node.root_node_id or node.id
                item["lineage_generation"] = generation_by_node[node.id]
                item["lineage_max_generation"] = max_generation_by_root.get(item["lineage_root_node_id"])
                item["lineage_state"] = node.state
            edge = edge_by_child.get(row.lineage_node_id)
            if edge is None or edge.user_id != row.user_id:
                continue
            item["lineage_parent_node_id"] = edge.parent_node_id
            item["derivation_kind"] = edge.derivation_kind
            item["derivation_metadata"] = self.lineage_edge_to_dict_fn(edge)["metadata"]
        return items

    @staticmethod
    def _attach_inherited_compositions(session, rows, items, ancestry, ddls, links, bodies_by_link, actor) -> None:
        """The composition a work without its own record keeps from an ancestor
        (step 1d, 2026-11-13): that work's id and time, the kinds walked, and
        the record's answer and requested form. Not its targets, its colors or
        each sentence's thing: the child's colors and places may differ, and
        its sentences are its own DDL's.

        The ancestors and their saving contexts are the ones this listing read
        already; only a shared ancestor's visibility may need one more query."""
        nodes, edges, readable = ancestry
        copied = kinds_with("copies_composition_record")

        def is_copy(node_id) -> bool:
            edge = edges.get(node_id)
            return edge is not None and edge.derivation_kind in copied

        # Project the listing only. Keep the saved answer intact for future edits.
        for row, item in zip(rows, items, strict=True):
            record = item.get("description_ddl")
            if is_copy(row.lineage_node_id) and isinstance(record, dict) and "composition" in record:
                item["description_ddl"] = {k: v for k, v in record.items() if k != "composition"}

        def own_record(item) -> bool:
            record = item.get("description_ddl")
            return isinstance(record, dict) and isinstance(record.get("composition"), dict)

        starts = {row.id: row.lineage_node_id for row, item in zip(rows, items, strict=True)
                  if row.lineage_node_id and not own_record(item)}
        if not starts:
            return
        keeping_kinds = _composition_keeping_kinds()
        links_by_work = {(link.owner_id, link.history_id): link for link in links}
        node_of_history = {node.history_id: node for node in nodes.values() if node.history_id}
        records: dict[str, dict | None] = {}

        def record_of(history_id: str) -> dict | None:
            if history_id not in records:
                node = node_of_history.get(history_id)
                link = links_by_work.get((node.user_id, history_id)) if node is not None else None
                composition = None
                if link is not None:
                    try:
                        _, kept = history_link_records({
                            "variation_id": link.variation_id, "revision": link.revision,
                            "ddl_digest": link.ddl_digest, "fork_context_bytes": link.fork_context_bytes,
                            "fork_context_digest": link.fork_context_digest,
                            "bodies": bodies_by_link[(link.owner_id, link.history_id)],
                        })
                    except VariationAuthorityAdapterError:
                        kept = {}
                    composition = (kept.get("description_ddl") or {}).get("composition")
                records[history_id] = composition if isinstance(composition, dict) else None
            return records[history_id]

        # A parent is readable when it is the viewer's, or when an edge that is
        # readable (its child is) leaves it; others are asked once, together.
        def readable_node(node_id: str) -> bool:
            if actor is None:
                return True
            node = nodes.get(node_id)
            edge = edges.get(node_id)
            return (node is not None and node.user_id == actor["id"]) or (edge is not None and edge.id in readable)

        unknown: set[str] = set()
        if actor is not None:
            # Only the parents a walk could land on: up the readable edges of
            # the kinds that keep a composition, from the works asked about.
            for start in starts.values():
                seen, current = set(), start
                while current not in seen:
                    seen.add(current)
                    edge = edges.get(current)
                    if edge is None or edge.id not in readable or edge.derivation_kind not in keeping_kinds:
                        break
                    if edge.parent_node_id not in nodes:
                        break
                    if not readable_node(edge.parent_node_id):
                        unknown.add(edge.parent_node_id)
                    current = edge.parent_node_id
        if unknown:
            readable_ids = {node_id for node_id, in session.query(LineageNodeRow.id).filter(
                LineageNodeRow.id.in_(unknown), access._readable_node(actor)).all()}

            def readable_node(node_id: str, _known=readable_node) -> bool:
                return _known(node_id) or node_id in readable_ids

        for row, item in zip(rows, items, strict=True):
            start = starts.get(row.id)
            if start is None:
                continue
            chain, seen, current = [], set(), start
            while current not in seen and current in nodes:
                seen.add(current)
                node, edge = nodes[current], edges.get(current)
                metadata = {}
                if edge is not None:
                    try:
                        value = json.loads(getattr(edge, "metadata_json", None) or "{}")
                        metadata = value if isinstance(value, dict) else {}
                    except (TypeError, ValueError):
                        pass
                composition = record_of(node.history_id) if current != start and node.history_id and not is_copy(current) else None
                chain.append({"node_id": node.id, "history_id": node.history_id, "at": getattr(node, "at", None),
                              "state": node.state, "readable": readable_node(node.id),
                              "edge_readable": edge is not None and edge.id in readable,
                              "parent_node_id": edge.parent_node_id if edge else None,
                              "derivation_kind": edge.derivation_kind if edge else None,
                              "ddl": ddls.get(node.history_id or ""), "composition": composition,
                              "metadata": metadata})
                if composition is not None or edge is None or edge.id not in readable \
                        or edge.derivation_kind not in keeping_kinds:
                    break
                current = edge.parent_node_id
            inherited = _composition_rules({"action": "walk", "start": start, "nodes": chain})["composition_inherited"]
            if inherited is not None:
                item["composition_inherited"] = inherited


@dataclass(frozen=True)
class HistoryWriter:
    session_factory: Callable[[], object]
    actor_of_fn: Callable[[str], dict]
    owned_by_fn: Callable[[dict, object], object]
    readable_node_fn: Callable[[dict], object]
    row_to_dict_fn: Callable[[HistoryRow], dict]
    render_hash_for_item_fn: Callable[[dict], str]
    description_hash_fn: Callable[[str], str]
    normalize_canvas_aspect_id_fn: Callable[[str], str]
    canvas_aspect_ratio_for_aspect_fn: Callable[[str], float]
    canonical_json_fn: Callable[[dict], str]

    def add_item(self, item: dict, *, session=None, actor=None, row_facts=None) -> dict:
        from ..language_support.registry import stored_instruction_lang

        canvas_aspect_id = item.get("render_canvas_aspect_id") or item.get("render_canvas_aspect")
        if canvas_aspect_id is not None:
            canvas_aspect_id = self.normalize_canvas_aspect_id_fn(canvas_aspect_id)
            item.setdefault("render_canvas_aspect", canvas_aspect_id)
            item["render_canvas_aspect_id"] = canvas_aspect_id
            item.setdefault(
                "render_canvas_aspect_ratio",
                self.canvas_aspect_ratio_for_aspect_fn(canvas_aspect_id),
            )
        render_hash = row_facts["render_hash"] if row_facts is not None else self.render_hash_for_item_fn(item)
        source_text = item.get("source_text")
        if source_text is None:
            source_text = item.get("input", "")
        desc_hash = row_facts["description_hash"] if row_facts is not None else self.description_hash_fn(source_text)
        parent_node_id = item.get("lineage_parent_node_id")
        derivation_kind = item.get("derivation_kind")
        derivation_metadata = item.get("derivation_metadata") or {}
        if parent_node_id and derivation_kind not in LINEAGE_DERIVATION_KINDS:
            raise ValueError("invalid lineage derivation kind")
        if not parent_node_id and derivation_kind:
            raise ValueError("lineage parent is required for a derivation")
        if not isinstance(derivation_metadata, dict):
            raise ValueError("lineage derivation metadata must be an object")
        if item.get("ddl_source_origin") not in (None, LEGACY_EXPANDED_ORIGIN):
            raise ValueError("invalid DDL source origin")
        if item.get("image_provenance") is not None and not isinstance(item["image_provenance"], str):
            raise ValueError("image provenance must be text or null")
        if item.get("image_ddl") is not None and not isinstance(item["image_ddl"], dict):
            raise ValueError("image DDL record must be an object or null")

        node_id = str(uuid.uuid4())
        row = HistoryRow(
            id=item["id"], user_id=item["user_id"], at=item["at"], input=item.get("input", ""),
            image_provenance=item.get("image_provenance"),
            image_ddl=json.dumps(item["image_ddl"], ensure_ascii=False) if item.get("image_ddl") is not None else None,
            ddl=item.get("ddl"), ddl_source_origin=item.get("ddl_source_origin"),
            score=json.dumps(item.get("score", {})), svg=item.get("svg", ""),
            output_path=item.get("output_path"), elapsed_ms=item.get("elapsed_ms", 0),
            stage1_model=item.get("stage1_model"), stage2_model=item.get("stage2_model"),
            tokens_in=item.get("tokens_in"), tokens_out=item.get("tokens_out"), catalog_id=item.get("catalog_id"),
            catalog_mode=item.get("catalog_mode"),
            ddl_version=item.get("ddl_version"), ddl_engine_version=item.get("ddl_engine_version"),
            # Every work this writer saves is drawn here; an imported work is
            # written by the pack import and keeps the pack's device.
            render_platform=SERVER_RENDER_PLATFORM,
            render_build_number=item.get("render_build_number"),
            render_color_profile=json.dumps(item.get("render_color_profile"), ensure_ascii=False) if item.get("render_color_profile") is not None else None,
            render_engine_id=item.get("render_engine_id"), render_engine_version=item.get("render_engine_version"),
            render_color_catalog_id=item.get("render_color_catalog_id"),
            render_color_catalog_name=item.get("render_color_catalog_name"),
            render_color_catalog_sub=item.get("render_color_catalog_sub"),
            render_color_map=json.dumps(item.get("render_color_map"), ensure_ascii=False) if item.get("render_color_map") is not None else None,
            render_canvas_aspect=item.get("render_canvas_aspect"),
            render_canvas_aspect_id=item.get("render_canvas_aspect_id") or item.get("render_canvas_aspect"),
            render_canvas_aspect_ratio=item.get("render_canvas_aspect_ratio"),
            instruction_lang_requested=item.get("instruction_lang_requested"),
            instruction_lang_resolved=stored_instruction_lang(
                source_text, item.get("instruction_lang_requested"), item.get("instruction_lang_resolved")
            ), ui_lang=item.get("ui_lang"),
            render_seed=str(item.get("render_seed")) if item.get("render_seed") is not None else None,
            render_wild=("1" if item.get("render_wild") else "0") if item.get("render_wild") is not None else None,
            draw_route=item.get("draw_route"), sketch_requested=item.get("sketch_requested"),
            composition_requested=item.get("composition_requested"),
            kotei_requested=item.get("kotei_requested"),
            composition_seed=str(item.get("composition_seed")) if item.get("composition_seed") is not None else None,
            # Pipeline saves copy the core's variation facts. Other writers keep
            # their historical behavior for the legacy variation columns.
            variation_amplitude=(str(row_facts["variation_amplitude"])
                                 if row_facts is not None and row_facts.get("variation_amplitude") is not None else None),
            variation_seed=(str(row_facts["variation_seed"])
                            if row_facts is not None and row_facts.get("variation_seed") is not None else None),
            tenkei=item.get("tenkei"),
            interpret_fallback=item.get("interpret_fallback"),
            # Carried through, never derived: an absent key means the writer said
            # nothing, and guessing "none" here would put a claim in the row that
            # nobody made.
            compose_fallback=item.get("compose_fallback"),
            interpretation_seed=str(item.get("interpretation_seed")) if item.get("interpretation_seed") is not None else None,
            seed_text=item.get("seed_text"),
            sketch_text=item.get("sketch_text"),
            sketch_grain=item.get("sketch_grain"),
            # Carried through, never derived here: an import restores what the
            # exporting database recorded, and an old export legitimately has none.
            sketch_state=item.get("sketch_state"),
            render_limits=json.dumps(item.get("render_limits"), ensure_ascii=False, sort_keys=True) if isinstance(item.get("render_limits"), dict) else None,
            # A new work is closed, and the destination stays NULL rather than being
            # filled with the author's group: a work nobody opened has no readers, and
            # writing the group here would make "closed" and "open to my own group"
            # look the same in the table.
            render_hash=render_hash, trashed=0, starred=0, for_revision=0, for_share=0, note=item.get("note"),
            title=stored_title(item.get("title")),
            score_pre_coerce=json.dumps(item.get("score_pre_coerce"), ensure_ascii=False) if item.get("score_pre_coerce") is not None else None,
            coerce_trace_version=item.get("coerce_trace_version"), coerce_catalog_digest=item.get("coerce_catalog_digest"),
            coerce_trace=json.dumps(item.get("coerce_trace"), ensure_ascii=False) if item.get("coerce_trace") is not None else None,
            source_text=source_text, display_label=item.get("display_label"),
            batch_line_number=item.get("batch_line_number"), batch_run_id=item.get("batch_run_id"),
            description_hash=desc_hash, history_visibility="normal", lineage_node_id=node_id,
        )
        node = LineageNodeRow(
            id=node_id, user_id=item["user_id"], history_id=item["id"],
            state="active",
            description_hash=desc_hash, render_hash=render_hash, at=item["at"],
            root_node_id=node_id,
        )
        actor = actor if actor is not None else self.actor_of_fn(item["user_id"])
        own_session = session is None
        with (self.session_factory() if own_session else nullcontext(session)) as session:
            idempotency_key = item.get("idempotency_key")
            if idempotency_key:
                existing = session.query(HistoryRow).filter(
                    self.owned_by_fn(actor, HistoryRow.user_id),
                    HistoryRow.idempotency_key == idempotency_key,
                ).first()
                if existing is not None:
                    result = self.row_to_dict_fn(existing)
                    result["_idempotent_replay"] = True
                    return result
            if parent_node_id:
                parent = session.query(LineageNodeRow).filter(
                    LineageNodeRow.id == parent_node_id,
                    self.readable_node_fn(actor),
                    LineageNodeRow.state != "tombstone",
                ).first()
                if parent is None:
                    raise ValueError("lineage parent not found")
                node.root_node_id = parent.root_node_id or parent.id
                # A derivation keeps its input's provenance even when its client
                # predates the image fields. The node already proved readability.
                parent_history_id = getattr(parent, "history_id", None)
                if (parent_history_id and derivation_kind not in DESCRIPTION_READING_KINDS
                        and (row.image_provenance is None or row.image_ddl is None)):
                    parent_work = session.get(HistoryRow, parent_history_id)
                    if parent_work is not None:
                        if row.image_provenance is None:
                            row.image_provenance = parent_work.image_provenance
                        if row.image_ddl is None:
                            row.image_ddl = parent_work.image_ddl
                # A child takes its parent's title (2026-11-28, the author's
                # choice) unless its writer named one.
                if parent_history_id and "title" not in item:
                    parent_work = session.get(HistoryRow, parent_history_id)
                    if parent_work is not None:
                        row.title = parent_work.title
            row.idempotency_key = idempotency_key
            # SQLite foreign-key enforcement requires the new child node to exist
            # before its edge is inserted. Both writes remain in one transaction.
            try:
                if not own_session:
                    connection = session.connection()
                    if connection.dialect.name == "sqlite" and not connection.connection.driver_connection.in_transaction:
                        # A released SQLite savepoint must remain inside the caller's transaction.
                        connection.exec_driver_sql("BEGIN")
                with (nullcontext() if own_session else session.begin_nested()):
                    if item.get("coerce_catalog_digest") and item.get("coerce_catalog_snapshot") is not None:
                        digest = item["coerce_catalog_digest"]
                        trace_version = item.get("coerce_trace_version") or 1
                        snapshot_json = json.dumps(
                            item["coerce_catalog_snapshot"], ensure_ascii=False, separators=(",", ":")
                        )
                        if sha256(snapshot_json.encode("utf-8")).hexdigest() != digest:
                            raise ValueError("coerce catalog digest does not match its snapshot bytes")
                        catalog = session.get(CoerceTraceCatalogRow, digest)
                        if catalog is None:
                            session.add(CoerceTraceCatalogRow(digest=digest, trace_version=trace_version,
                                                             snapshot_json=snapshot_json))
                        elif catalog.trace_version != trace_version or catalog.snapshot_json != snapshot_json:
                            raise ValueError("coerce catalog digest does not match its immutable snapshot")
                    session.add(row)
                    session.add(node)
                    session.flush()
            except IntegrityError:
                if own_session:
                    session.rollback()
                if not idempotency_key:
                    raise
                existing = session.query(HistoryRow).filter(
                    self.owned_by_fn(actor, HistoryRow.user_id),
                    HistoryRow.idempotency_key == idempotency_key,
                ).first()
                if existing is None:
                    raise
                result = self.row_to_dict_fn(existing)
                result["_idempotent_replay"] = True
                return result
            if parent_node_id:
                if parent_history_id and derivation_kind not in DESCRIPTION_READING_KINDS:
                    connection = session.connection()
                    if connection.exec_driver_sql(
                        "SELECT 1 FROM sqlite_master WHERE type='table' AND name='saijiki_v5_placement'"
                    ).first():
                        connection.exec_driver_sql(
                            "INSERT INTO saijiki_v5_placement SELECT owner_id,?,?,kind,detail,consumed "
                            "FROM saijiki_v5_placement WHERE owner_id=? AND history_id=?",
                            (row.id, sha256((row.ddl or "").encode()).hexdigest(), row.user_id, parent_history_id),
                        )
                session.add(LineageEdgeRow(
                    id=str(uuid.uuid4()), user_id=item["user_id"], parent_node_id=parent_node_id,
                    child_node_id=node_id, derivation_kind=derivation_kind,
                    metadata_json=self.canonical_json_fn(derivation_metadata), at=item["at"],
                ))
            if own_session:
                session.commit()
                session.refresh(row)
            else:
                session.flush()
            result = self.row_to_dict_fn(row)
            if parent_node_id:
                result["lineage_parent_node_id"] = parent_node_id
                result["derivation_kind"] = derivation_kind
                result["derivation_metadata"] = derivation_metadata
            return result


def render_hash_short(render_hash: str | None) -> str | None:
    return render_hash[-4:].upper() if render_hash else None


def mark_catalog_fallback(item: dict, resolved_catalog_mode: object) -> None:
    """Mark the catalog of `draw_options` when the work asked for an automatic
    choice and its run fell back to the default (I-730, 2026-12-07).

    Only such a row asks the core again, with the catalog it already shows and
    the resolved mode, so the listing's shared `options_of_work` cache stays as
    it is. The resolved mode itself is never written into the response."""
    if resolved_catalog_mode != "auto_fallback_default":
        return
    options = item.get("draw_options")
    catalog = options.get("catalog") if isinstance(options, dict) else None
    if not isinstance(catalog, dict) or catalog.get("mode") != "auto":
        return
    from ..verified_model_catalog import core_catalog
    record = {"catalog_id": catalog.get("id"), "catalog_mode": catalog["mode"],
              "resolved_catalog_mode": resolved_catalog_mode}
    options["catalog"] = core_catalog("options_of_work", record=record)["options"]["catalog"]


def row_to_dict(
    row: HistoryRow,
    *,
    logger: logging.Logger,
    render_hash_short_fn: Callable[[str | None], str | None],
    normalize_canvas_aspect_id_fn: Callable[[str], str],
    canvas_aspect_ratio_for_aspect_fn: Callable[[str], float],
    include_svg: bool = True,
    svg_bytes: int | None = None,
) -> dict:
    data_warnings: list[str] = []
    try:
        score = json.loads(row.score) if row.score else {}
    except (json.JSONDecodeError, TypeError):
        score = {}
        data_warnings.append("score_json_invalid")
        logger.error("history score JSON is corrupt: history_id=%s", row.id)
    if not isinstance(score, dict):
        score = {}
        data_warnings.append("score_json_not_object")
        logger.error("history score JSON is not an object: history_id=%s", row.id)
    item = {
        "id":           row.id,
        "user_id":      row.user_id,
        "at":           row.at,
        "input":        row.input,
        "image_provenance": getattr(row, "image_provenance", None),
        "image_ddl": None,
        "ddl":          row.ddl,
        "ddl_source_origin": row.ddl_source_origin,
        "score":        score,
        "svg":          row.svg if include_svg else "",
        "output_path":  row.output_path,
        "elapsed_ms":   row.elapsed_ms,
        "stage1_model": row.stage1_model,
        "stage2_model": row.stage2_model,
        "tokens_in":    row.tokens_in,
        "tokens_out":   row.tokens_out,
        "catalog_id":   row.catalog_id,
        "catalog_mode": row.catalog_mode,
        "render_hash":  row.render_hash,
        "render_hash_short": render_hash_short_fn(row.render_hash),
        "trashed":      bool(row.trashed),
        "starred":      bool(row.starred),
        "for_revision": bool(row.for_revision),
        # bool(), not the stored integer: a client reading `0`/`1` as truth is
        # reading a value SQLite is free to hand back as a string, and `bool("0")`
        # is True. The two keys always ride together -- the bit says whether the
        # work is open, the group says to whom, and either alone is unreadable.
        "for_share":    bool(row.for_share),
        "share_group_id": row.share_group_id,
    "note":         row.note,
    "title":        row.title,
    "source_text": row.source_text if row.source_text is not None else row.input,
    "display_label": row.display_label,
    "batch_line_number": row.batch_line_number,
    "batch_run_id": row.batch_run_id,
    "description_hash": row.description_hash,
    "lineage_node_id": row.lineage_node_id,
}
    image_ddl = getattr(row, "image_ddl", None)
    from ..verified_model_catalog import core_catalog
    record = {key: getattr(row, key, None) for key in (
        "draw_route", "sketch_requested", "composition_requested", "kotei_requested", "render_wild",
        "catalog_id", "catalog_mode", "render_color_catalog_id", "render_canvas_aspect_id",
        "render_canvas_aspect", "stage1_model", "stage2_model",
    )}
    record["image_ddl"] = {} if image_ddl is not None else None
    cache = _projection_options_cache.get()
    key = json.dumps(record, ensure_ascii=False, sort_keys=True) if cache is not None else None
    if cache is not None and key in cache:
        item["draw_options"] = deepcopy(cache[key])
    else:
        item["draw_options"] = core_catalog("options_of_work", record=record)["options"]
        if cache is not None:
            cache[key] = deepcopy(item["draw_options"])
    if image_ddl is not None:
        try:
            record = json.loads(image_ddl)
            if isinstance(record, dict):
                item["image_ddl"] = record
        except (json.JSONDecodeError, TypeError):
            data_warnings.append("image_ddl_json_invalid")
            logger.error("history image DDL JSON is corrupt: history_id=%s", row.id)
    if not include_svg:
        # SQLite counts characters for TEXT. Casting to BLOB in the list query
        # counts UTF-8 bytes, which is the exported SVG's actual size.
        item["svg_bytes"] = svg_bytes or 0
    if data_warnings:
        item["data_warnings"] = data_warnings
    if row.stage1_prompt_digest is not None:
        item["stage1_prompt_digest"] = row.stage1_prompt_digest
    if row.stage1_prompt_base_digest is not None:
        item["stage1_prompt_base_digest"] = row.stage1_prompt_base_digest
    if row.stage2_prompt_digest is not None:
        item["stage2_prompt_digest"] = row.stage2_prompt_digest
    if row.ddl_version is not None:
        item["ddl_version"] = row.ddl_version
    if row.ddl_engine_version is not None:
        item["ddl_engine_version"] = row.ddl_engine_version
    if (render_platform := getattr(row, "render_platform", None)) is not None:
        item["render_platform"] = render_platform
    if row.render_build_number is not None:
        item["render_build_number"] = row.render_build_number
    if row.render_color_profile is not None:
        try:
            item["render_color_profile"] = json.loads(row.render_color_profile)
        except json.JSONDecodeError:
            item["render_color_profile"] = None
    if row.render_engine_id is not None:
        item["render_engine_id"] = row.render_engine_id
    if row.render_engine_version is not None:
        item["render_engine_version"] = row.render_engine_version
    if row.render_color_catalog_id is not None:
        item["render_color_catalog_id"] = row.render_color_catalog_id
    if row.render_color_catalog_name is not None:
        item["render_color_catalog_name"] = row.render_color_catalog_name
    if row.render_color_catalog_sub is not None:
        item["render_color_catalog_sub"] = row.render_color_catalog_sub
    if row.render_color_catalog is not None:
        try:
            legacy_catalog = json.loads(row.render_color_catalog)
        except json.JSONDecodeError:
            legacy_catalog = None
        if isinstance(legacy_catalog, dict):
            item.setdefault("render_color_catalog_id", legacy_catalog.get("id"))
            item.setdefault("render_color_catalog_name", legacy_catalog.get("name"))
            item.setdefault("render_color_catalog_sub", legacy_catalog.get("sub"))
    if row.render_color_map is not None:
        try:
            item["render_color_map"] = json.loads(row.render_color_map)
        except json.JSONDecodeError:
            item["render_color_map"] = None
    if row.render_canvas_aspect is not None:
        item["render_canvas_aspect"] = row.render_canvas_aspect
    canvas_aspect_id = row.render_canvas_aspect_id or row.render_canvas_aspect
    if canvas_aspect_id is not None:
        normalized_canvas_aspect_id = normalize_canvas_aspect_id_fn(canvas_aspect_id)
        item["render_canvas_aspect_id"] = normalized_canvas_aspect_id
        item.setdefault("render_canvas_aspect", normalized_canvas_aspect_id)
        item["render_canvas_aspect_ratio"] = (
            row.render_canvas_aspect_ratio
            if row.render_canvas_aspect_ratio is not None
            else canvas_aspect_ratio_for_aspect_fn(normalized_canvas_aspect_id)
        )
    if row.instruction_lang_requested is not None:
        item["instruction_lang_requested"] = row.instruction_lang_requested
    if row.instruction_lang_resolved is not None:
        item["instruction_lang_resolved"] = row.instruction_lang_resolved
    if row.ui_lang is not None:
        item["ui_lang"] = row.ui_lang
    if row.render_seed is not None:
        try:
            item["render_seed"] = int(row.render_seed)
        except ValueError:
            item["render_seed"] = row.render_seed
    if row.render_wild is not None:
        item["render_wild"] = row.render_wild == "1"
    if row.composition_seed is not None:
        try:
            item["composition_seed"] = int(row.composition_seed)
        except ValueError:
            item["composition_seed"] = row.composition_seed
    if row.tenkei is not None:
        item["tenkei"] = row.tenkei
    if row.focus is not None:
        item["focus"] = row.focus
    if row.variation_amplitude is not None:
        item["variation_amplitude"] = row.variation_amplitude
    if row.variation_seed is not None:
        item["variation_seed"] = row.variation_seed
    if row.interpret_fallback is not None:
        item["interpret_fallback"] = row.interpret_fallback
    # Absent, not null: no key means the work was drawn before the column
    # existed, and "none" means a writer said the stage held. A reader that got
    # NULL for both could not tell an unrecorded work from a sound one.
    if row.compose_fallback is not None:
        item["compose_fallback"] = row.compose_fallback
    if row.interpretation_seed is not None:
        item["interpretation_seed"] = row.interpretation_seed
    if row.seed_text is not None:
        item["seed_text"] = row.seed_text
    if row.sketch_text is not None:
        item["sketch_text"] = row.sketch_text
    if row.sketch_grain is not None:
        item["sketch_grain"] = row.sketch_grain
    # Absent, not null: a reader that receives no key is looking at a work drawn
    # before the column existed, and that is not the same as "off".
    if row.sketch_state is not None:
        item["sketch_state"] = row.sketch_state
    # Absent, not null, for the same reason: no key means "drawn before the
    # limits were recorded", which is not "drawn at the defaults".
    if row.render_limits is not None:
        try:
            stored = json.loads(row.render_limits)
        except json.JSONDecodeError:
            stored = None
        if isinstance(stored, dict):
            item["render_limits"] = stored
    return item
