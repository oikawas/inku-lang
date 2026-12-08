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

from sqlalchemy import and_, func, literal, or_, select, union

from . import access
from .schema import HistoryRow

# SQLite's trim() takes away spaces only unless told which characters to take.
_BLANK = " \t\r\n"


def _trimmed(column):
    return func.trim(column, _BLANK)


def _blank(column):
    return func.coalesce(_trimmed(column), "") == ""


@dataclass(frozen=True)
class ModelFilter:
    models: tuple[str, ...] = ()
    unrecorded: bool = False

    @classmethod
    def of(cls, models=None, unrecorded: bool = False) -> "ModelFilter | None":
        """The filter asked for, or None when nothing narrows the listing."""
        values = tuple(dict.fromkeys(
            value.strip(_BLANK) for value in (models or ()) if value and value.strip(_BLANK)
        ))
        if not values and not unrecorded:
            return None
        return cls(values, bool(unrecorded))

    def clause(self):
        tests = []
        if self.models:
            tests.append(or_(
                _trimmed(HistoryRow.stage1_model).in_(self.models),
                _trimmed(HistoryRow.stage2_model).in_(self.models),
            ))
        if self.unrecorded:
            tests.append(and_(_blank(HistoryRow.stage1_model), _blank(HistoryRow.stage2_model)))
        return or_(*tests) if len(tests) > 1 else tests[0]

    def sql(self, alias: str) -> tuple[str, dict]:
        """The same test as a SQL fragment, for the raw full-text listing."""
        params: dict = {}
        tests = []
        if self.models:
            names = []
            for index, value in enumerate(self.models):
                params[f"model_filter_{index}"] = value
                names.append(f":model_filter_{index}")
            listed = ", ".join(names)
            tests.append(
                f"(trim({alias}.stage1_model, :model_filter_blank) IN ({listed}) "
                f"OR trim({alias}.stage2_model, :model_filter_blank) IN ({listed}))"
            )
        if self.unrecorded:
            tests.append(
                f"(coalesce(trim({alias}.stage1_model, :model_filter_blank), '') = '' "
                f"AND coalesce(trim({alias}.stage2_model, :model_filter_blank), '') = '')"
            )
        params["model_filter_blank"] = _BLANK
        return "(" + " OR ".join(tests) + ")", params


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
                select(HistoryRow.id.label("history_id"), _trimmed(column).label("model"))
                .where(visible, func.coalesce(_trimmed(column), "") != "")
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
                    visible, _blank(HistoryRow.stage1_model), _blank(HistoryRow.stage2_model),
                )
            ).scalar() or 0
        return counts, int(unrecorded)
