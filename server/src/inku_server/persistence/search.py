"""History search policy and query execution with explicit runtime dependencies."""

from __future__ import annotations

import re
from collections.abc import Callable
from dataclasses import dataclass

from sqlalchemy import LargeBinary, column as sql_column, func, or_, select, table, text
from sqlalchemy.orm import defer

from .schema import HistoryRow
from .access import _owned_by
from .model_filter import ModelFilter, apply_model_filter


def _fts_match_query(search: str) -> str:
    return '"' + search.replace('"', '""') + '"'


# A whole render hash, with the version prefix (`rh3:`) or without it: a reader
# who trims the prefix off still means the same work. The prefix is matched
# loosely rather than spelled `rh3` so that a later version does not silently
# stop being searchable.
_WHOLE_RENDER_HASH = re.compile(r"(?:[a-z0-9]+:)?[0-9a-f]{64}", re.IGNORECASE)
_RENDER_HASH_PREFIX = re.compile(r"(?:[a-z0-9]+:)?[0-9a-f]{1,64}", re.IGNORECASE)


def _is_render_hash_prefix_search(search: str) -> bool:
    return bool(_RENDER_HASH_PREFIX.fullmatch(search))


def _history_id_matches(search: str) -> dict:
    from ..saved_work import saved_work
    answer = saved_work({"action": "history_id_search", "query": search})
    if answer.get("outcome") != "ok":
        raise ValueError("history ID search refused")
    return answer


def library_search_plan(search: str) -> dict:
    from ..saved_work import shipping_rule
    return shipping_rule({"action": "library_search_plan", "query": search})


def _is_history_id_prefix_search(search: str) -> bool:
    return _history_id_matches(search)["prefix"]


def _is_history_id_suffix_search(search: str) -> bool:
    return _history_id_matches(search)["suffix"]


def _history_id_edge_clauses(search: str):
    matches = _history_id_matches(search)
    literal = search.replace("/", "//").replace("%", "/%").replace("_", "/_")
    if matches["exact"]:
        yield func.lower(HistoryRow.id) == search.lower()
    if matches["prefix"]:
        yield HistoryRow.id.ilike(f"{literal}%", escape="/")
    if matches["suffix"]:
        yield HistoryRow.id.ilike(f"%{literal}", escape="/")


def _is_render_hash_suffix_search(search: str) -> bool:
    """Text that can only be a render hash, and so is matched against its end.

    Two shapes arrive here. The four characters the UI prints on a work's chip,
    and the whole hash its copy button puts on the clipboard -- which is what a
    reader pastes back into the search box, and which used to reach the
    full-text path instead and find nothing.

    Both are matched as a suffix: that is what the short form is, and the long
    form is trivially one.
    """
    if len(search) == 4 and search.isascii() and search.isalnum():
        return True
    return bool(_WHOLE_RENDER_HASH.fullmatch(search))


def _history_search_clause(search: str):
    plan = library_search_plan(search)
    cached = table("history_search", sql_column("history_id"), sql_column("text"))
    return HistoryRow.id.in_(select(cached.c.history_id).where(func.instr(cached.c.text, plan["query"]) > 0))


def _canvas_history_search_clause(search: str):
    if _history_id_matches(search)["exact"]:
        return func.lower(HistoryRow.id) == search.lower()
    literal = search.replace("/", "//").replace("%", "/%").replace("_", "/_")
    clauses = [
        func.coalesce(HistoryRow.source_text, HistoryRow.input).ilike(f"%{literal}%", escape="/"),
        HistoryRow.title.ilike(f"%{literal}%", escape="/"),
    ]
    for column in (HistoryRow.render_hash, HistoryRow.description_hash):
        clauses.extend([
            column.ilike(f"{literal}%", escape="/"),
            column.ilike(f"%{literal}", escape="/"),
        ])
        if ":" not in search:
            clauses.append(column.ilike(f"%:{literal}%", escape="/"))
    clauses.extend(_history_id_edge_clauses(search))
    return or_(*clauses)


def _use_history_fts(search: str, *, fts_enabled: bool, dialect_name: str) -> bool:
    # The existing FTS index omits fields and does not implement Unicode lower.
    return False


@dataclass(frozen=True)
class HistorySearchService:
    """History listing behavior with host runtime dependencies supplied explicitly."""

    fts_enabled: bool
    dialect_name: str
    session_factory: Callable
    actor_of: Callable
    readable_by: Callable
    readable_sql: Callable
    rows_to_dicts_with_lineage: Callable

    def _project_rows(self, session, query, actor: dict, *, include_svg: bool) -> list[dict]:
        """Project a list page without fetching artwork the caller declined."""
        query = query.options(defer(HistoryRow.score_pre_coerce), defer(HistoryRow.coerce_trace))
        if include_svg:
            return self.rows_to_dicts_with_lineage(session, query.all(), actor)
        projected = query.options(defer(HistoryRow.svg)).add_columns(
            func.length(func.cast(HistoryRow.svg, LargeBinary)).label("svg_bytes")
        ).all()
        rows = [row for row, _svg_bytes in projected]
        svg_bytes_by_id = {
            row.id: int(svg_bytes or 0)
            for row, svg_bytes in projected
        }
        return self.rows_to_dicts_with_lineage(
            session,
            rows,
            actor,
            include_svg=False,
            svg_bytes_by_id=svg_bytes_by_id,
        )

    def use_history_fts(self, search: str) -> bool:
        return _use_history_fts(
            search,
            fts_enabled=self.fts_enabled,
            dialect_name=self.dialect_name,
        )

    def position_search_clause(self, search: str):
        """Use the listing's search policy when locating a work within it."""
        if self.use_history_fts(search):
            return HistoryRow.id.in_(text(
                "SELECT h.id FROM history h JOIN history_fts ON history_fts.rowid = h.rowid "
                "WHERE history_fts MATCH :anchor_match"
            ).bindparams(anchor_match=_fts_match_query(search)))
        return _history_search_clause(search)

    def list_items_with_fts(
        self,
        session,
        actor: dict,
        offset: int,
        limit: int,
        trashed: bool,
        search: str,
        starred: bool,
        for_revision: bool = False,
        for_share: bool = False,
        include_svg: bool = True,
        batch_run_id: str | None = None,
        model_filter: ModelFilter | None = None,
        instruction_lang: str | None = None,
    ) -> tuple[list[dict], int]:
        visible, visible_params = self.readable_sql(actor, "h.user_id", "h.id")
        params = {
            **visible_params,
            "trashed": 1 if trashed else 0,
            "match": _fts_match_query(search),
            "limit": limit,
            "offset": offset,
        }
        starred_clause = "AND h.starred = 1" if starred else ""
        # Both marks filter at once and independently: asking for starred and for
        # for_revision means both, not either.
        for_revision_clause = "AND h.for_revision = 1" if for_revision else ""
        # The third mark narrows the same way: AND, not OR. Asking for the bundle
        # asks for the works in it, not for the works in it plus one's own.
        for_share_clause = "AND h.for_share = 1" if for_share else ""
        batch_clause = "AND h.user_id = :batch_owner AND h.batch_run_id = :batch_run_id" if batch_run_id is not None else ""
        if batch_run_id is not None:
            params.update(batch_owner=actor["id"], batch_run_id=batch_run_id)
        model_clause = ""
        if model_filter is not None:
            model_sql, model_params = model_filter.sql("h")
            model_clause = f"AND {model_sql}"
            params.update(model_params)
        language_clause = "AND h.instruction_lang_resolved = :instruction_lang" if instruction_lang is not None else ""
        if instruction_lang is not None:
            params["instruction_lang"] = instruction_lang
        total = session.execute(
            text(
                f"""
                SELECT count(h.id)
                FROM history h
                JOIN history_fts ON history_fts.rowid = h.rowid
                WHERE {visible}
                  AND h.trashed = :trashed
                  {starred_clause}
                  {for_revision_clause}
                  {for_share_clause}
                  {batch_clause}
                  {model_clause}
                  {language_clause}
                  AND history_fts MATCH :match
                """
            ),
            params,
        ).scalar() or 0
        ids = [
            row[0]
            for row in session.execute(
                text(
                    f"""
                    SELECT h.id
                    FROM history h
                    JOIN history_fts ON history_fts.rowid = h.rowid
                    WHERE {visible}
                      AND h.trashed = :trashed
                      {starred_clause}
                      {for_revision_clause}
                      {for_share_clause}
                      {batch_clause}
                      {model_clause}
                      {language_clause}
                      AND history_fts MATCH :match
                    ORDER BY h.at DESC, h.id ASC
                    LIMIT :limit OFFSET :offset
                    """
                ),
                params,
            )
        ]
        if not ids:
            return [], int(total)
        order = {item_id: index for index, item_id in enumerate(ids)}
        rows = session.query(HistoryRow).filter(HistoryRow.id.in_(ids))
        items = self._project_rows(session, rows, actor, include_svg=include_svg)
        return sorted(items, key=lambda item: order[item["id"]]), int(total)

    def list_items(
        self,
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
        actor = actor if actor is not None and actor.get("id") == user_id else self.actor_of(user_id)
        with self.session_factory() as session:
            query = session.query(HistoryRow).filter(
                self.readable_by(actor, HistoryRow.user_id, HistoryRow.id),
                HistoryRow.trashed == (1 if trashed else 0),
            )
            if starred:
                query = query.filter(HistoryRow.starred == 1)
            if for_revision:
                query = query.filter(HistoryRow.for_revision == 1)
            if for_share:
                query = query.filter(HistoryRow.for_share == 1)
            if batch_run_id is not None:
                query = query.filter(_owned_by(actor, HistoryRow.user_id), HistoryRow.batch_run_id == batch_run_id)
            query = apply_model_filter(query, model_filter)
            if instruction_lang is not None:
                query = query.filter(HistoryRow.instruction_lang_resolved == instruction_lang)
            search = library_search_plan(query_text)["query"] if not canvas_search else query_text.strip()
            if search and not canvas_search:
                from .history_search_index import repair_before_search
                repair_before_search(session)
            if search and not canvas_search and self.use_history_fts(search):
                arguments = (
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
                if instruction_lang is not None:
                    return self.list_items_with_fts(*arguments, include_svg=include_svg, batch_run_id=batch_run_id,
                                                    model_filter=model_filter, instruction_lang=instruction_lang)
                if model_filter is not None:
                    return self.list_items_with_fts(
                        *arguments, include_svg=include_svg, batch_run_id=batch_run_id, model_filter=model_filter,
                    )
                if batch_run_id is not None:
                    return self.list_items_with_fts(*arguments, include_svg=include_svg, batch_run_id=batch_run_id)
                if include_svg:
                    return self.list_items_with_fts(*arguments)
                return self.list_items_with_fts(*arguments, include_svg=False)
            if search:
                query = query.filter(_canvas_history_search_clause(search) if canvas_search else _history_search_clause(search))
            total: int = query.with_entities(func.count(HistoryRow.id)).scalar() or 0
            # Choose the page by id first, then read only its rows. Sorting whole
            # rows made SQLite carry every readable work's columns (and the SVG
            # length) through the sort: about 0.4 s for one work out of 4,169 on
            # production, against 0.05 s for the same sort of ids alone.
            # `at + 0`, the same order, so the `at` index is not taken for it:
            # with statistics SQLite 3.37 walked that index and read each row to
            # test its filters, 0.2 s for a page 3,000 works back on production,
            # where sorting the filtered ids takes 4 ms for any page.
            page_ids = [
                history_id for (history_id,) in query.with_entities(HistoryRow.id)
                .order_by((HistoryRow.at + 0).desc(), HistoryRow.id.asc())
                .offset(offset)
                .limit(limit)
            ]
            rows = (
                session.query(HistoryRow)
                .filter(HistoryRow.id.in_(page_ids))
                .order_by(HistoryRow.at.desc(), HistoryRow.id.asc())
            )
            return self._project_rows(session, rows, actor, include_svg=include_svg), total
