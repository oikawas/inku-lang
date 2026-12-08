"""The library's model filter: which works used a model, and which kept no record of one.

A work records the model of its instruction step (`stage1_model`) and of its
drawing step (`stage2_model`). The filter keeps a work when either of them,
without surrounding blank space, is exactly one of the chosen values; asked for
"no record", it keeps the works whose two columns are both null or blank. The
two may be asked together, and then a work that meets either is kept: the
Web groups the values that share a display name into one choice and sends them
all, so the values are alternatives, and "no record" is one more.

The same test runs on every listing path: the plain list, its position, the
lineage and description groups, their members and their positions.
"""

from __future__ import annotations

from dataclasses import dataclass

from sqlalchemy import and_, func, literal, literal_column, or_, select, union

from . import access
from .schema import MODEL_BLANK, HistoryRow, model_value_sql

# Written inline, not bound: SQLite matches an expression index only when the
# query spells the same expression, literals included (schema.model_value_sql).
_BLANK_SQL = literal_column(f"'{MODEL_BLANK}'")
_EMPTY_SQL = literal_column("''")


def _value(column):
    """The work's model value: the column without surrounding blank space, '' when none."""
    return func.coalesce(func.trim(column, _BLANK_SQL), _EMPTY_SQL)


@dataclass(frozen=True)
class ModelFilter:
    models: tuple[str, ...] = ()
    unrecorded: bool = False

    @classmethod
    def of(cls, models=None, unrecorded: bool = False) -> "ModelFilter | None":
        """The filter asked for, or None when nothing narrows the listing."""
        values = tuple(dict.fromkeys(
            value.strip(MODEL_BLANK) for value in (models or ()) if value and value.strip(MODEL_BLANK)
        ))
        if not values and not unrecorded:
            return None
        return cls(values, bool(unrecorded))

    def _tests(self, first, second):
        tests = []
        if self.models:
            tests.append(or_(_value(first).in_(self.models), _value(second).in_(self.models)))
        if self.unrecorded:
            tests.append(and_(_value(first) == _EMPTY_SQL, _value(second) == _EMPTY_SQL))
        return or_(*tests) if len(tests) > 1 else tests[0]

    def clause(self):
        # The works are chosen in a subquery of their own and met by rowid, as
        # the visibility test meets its owners (access._readable_by). Written
        # straight into a listing joined to lineage_nodes, SQLite 3.37.2 took
        # the two indexes in turn and then spent 50 ms on 1,519 joins; chosen
        # apart, the same groups took 1.6 ms.
        rows = HistoryRow.__table__.alias("model_p")
        return literal_column("history.rowid").in_(
            select(literal_column("model_p.rowid")).select_from(rows).where(
                self._tests(rows.c.stage1_model, rows.c.stage2_model)
            )
        )

    def sql(self, alias: str) -> tuple[str, dict]:
        """The same test as a SQL fragment, for the raw full-text listing."""
        params: dict = {}
        first, second = model_value_sql("model_p.stage1_model"), model_value_sql("model_p.stage2_model")
        tests = []
        if self.models:
            names = []
            for index, value in enumerate(self.models):
                params[f"model_filter_{index}"] = value
                names.append(f":model_filter_{index}")
            listed = ", ".join(names)
            tests.append(f"({first} IN ({listed}) OR {second} IN ({listed}))")
        if self.unrecorded:
            tests.append(f"({first} = '' AND {second} = '')")
        return f"{alias}.rowid IN (SELECT model_p.rowid FROM history AS model_p WHERE " + " OR ".join(tests) + ")", params


def apply_model_filter(query, model_filter: ModelFilter | None):
    return query if model_filter is None else query.filter(model_filter.clause())


@dataclass(frozen=True)
class HistoryModelCounter:
    """How many readable works used each model, for the filter's choices.

    The visibility is the listing's (`_readable_by`, the live works only), and
    the marks do not narrow it: the choices stay the same whatever else is on.
    A work whose two steps used two models counts once under each; a work that
    names one model for both counts once. Counted in SQL, so the answer stays a
    few rows on thousands of works.
    """

    session_factory: object
    actor_of_fn: object

    def model_counts(self, user_id: str, actor: dict | None = None) -> tuple[list[tuple[str, int]], int]:
        actor = actor if actor is not None and actor.get("id") == user_id else self.actor_of_fn(user_id)
        visible = and_(
            access._readable_by(actor, HistoryRow.user_id, HistoryRow.id),
            HistoryRow.trashed == 0,
        )
        with self.session_factory() as session:
            used = union(*(
                select(HistoryRow.id.label("history_id"), _value(column).label("model"))
                # `> ''`, not `!= ''`: a range the index on the expression can take.
                .where(visible, _value(column) > _EMPTY_SQL)
                for column in (HistoryRow.stage1_model, HistoryRow.stage2_model)
            )).subquery()
            counts = [
                (str(model), int(count))
                for model, count in session.execute(
                    select(used.c.model, func.count(literal(1)))
                    .group_by(used.c.model)
                    .order_by(func.count(literal(1)).desc(), used.c.model.asc())
                )
            ]
            unrecorded = session.execute(
                select(func.count(HistoryRow.id)).where(
                    visible, _value(HistoryRow.stage1_model) == _EMPTY_SQL, _value(HistoryRow.stage2_model) == _EMPTY_SQL,
                )
            ).scalar() or 0
        return counts, int(unrecorded)
