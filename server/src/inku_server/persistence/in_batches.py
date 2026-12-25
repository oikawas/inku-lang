"""Ask for many ids a few hundred at a time.

One SQL statement holds a limited number of variables, and a permanent deletion
can name every work in a large trash.
"""

from __future__ import annotations

from collections.abc import Iterable
from itertools import batched

AT_ONCE = 500


def rows_in(query, column, values: Iterable) -> list:
    """The query's rows whose `column` is one of `values`."""
    return [row for some in batched(values, AT_ONCE) for row in query.filter(column.in_(some)).all()]


def delete_in(query, column, values: Iterable) -> int:
    """Delete the query's rows whose `column` is one of `values`; how many went."""
    return sum(int(query.filter(column.in_(some)).delete(synchronize_session=False) or 0)
               for some in batched(values, AT_ONCE))
