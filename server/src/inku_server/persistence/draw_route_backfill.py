"""One stopped-writer backfill of the drawing route of works read and drawn before it was recorded.

Works drawn by reading their description (read_and_draw) between 2026-10-26 and
2026-11-04 kept the reading record (`description_ddl`) in their saved context,
but `history.draw_route` was added only on 2026-11-04 and never filled back.
Web `drawRouteOf` reads the record alone, so those works showed no route.

The rule is the one of core's saved-work upgrade (`saved_work.rs`: no recorded
route and a present `description_ddl` means `read_and_draw`). Only a NULL or
empty `history.draw_route` is written; every other column and work is kept, the
saved context bytes included (their digests do not move).

v2 (2026-12-03) widens the rule to core's `derived_draw_facts`: the flag object
`config.description_ddl`, which core writes only for `read_and_draw`, also counts when the
top-level record is missing. v1 already ran on 5173, so v2 replaces it with a new marker
and the same rule plus the flag; only works with an empty route are candidates, so a
database that holds the v1 marker runs v2 once and a fresh one needs v2 alone.
"""

import json
import time
from collections import Counter

DONE_SETTING = "draw_route_backfill_v2"
ROUTE = "read_and_draw"


def migrate(connection):
    connection.execute("BEGIN IMMEDIATE")
    try:
        if connection.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone():
            connection.rollback()
            return {"already_done": True}
        counts = Counter()
        rows = connection.execute("""SELECT l.owner_id,l.history_id,l.fork_context_bytes FROM pipeline_history_links l
            JOIN history h ON h.id=l.history_id AND h.user_id=l.owner_id
            WHERE h.draw_route IS NULL OR h.draw_route=''""").fetchall()
        for owner, history_id, raw in rows:
            counts["candidates"] += 1
            try:
                value = json.loads(bytes(raw).decode("utf-8"))
            except (TypeError, UnicodeDecodeError, ValueError):
                counts["unreadable_context"] += 1
                continue
            if not isinstance(value, dict):
                counts["no_description_ddl"] += 1
                continue
            config = value.get("config")
            if value.get("description_ddl") is not None:
                source = "filled_from_record"
            elif isinstance(config, dict) and isinstance(config.get("description_ddl"), dict):
                source = "filled_from_config_flag"
            else:
                counts["no_description_ddl"] += 1
                continue
            changed = connection.execute("""UPDATE history SET draw_route=?
                WHERE user_id=? AND id=? AND (draw_route IS NULL OR draw_route='')""",
                (ROUTE, owner, history_id)).rowcount
            counts["filled"] += changed
            counts[source] += changed
        report = dict(counts)
        connection.execute("INSERT INTO app_settings(key,value,at) VALUES(?,?,?)",
                           (DONE_SETTING, json.dumps(report), int(time.time() * 1000)))
        connection.commit()
        return report
    except BaseException:
        connection.rollback()
        raise
