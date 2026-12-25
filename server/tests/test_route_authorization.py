"""Every endpoint is either behind an authorization guard or on the public list.

The gate walks the live app, not the source text.  A regex over api.py would
stop working the moment routes move into routers -- which is exactly what the
module split does.  Router-level dependencies DO appear in route.dependant
(verified 2026-08-01), so the split does not have to keep per-route guards.

Enumerate through `iter_route_contexts`, not `app.routes` directly: fastapi
0.141 stopped flattening included routers into `app.routes` and puts an opaque
`_IncludedRouter` wrapper there instead, so `isinstance(r, APIRoute)` over
`app.routes` silently yields nothing (measured 2026-08-02: 81 -> 0).  A gate that
enumerates zero routes stays green while checking nothing.
"""

import pathlib
import re

import pytest
from fastapi.routing import APIRoute, iter_route_contexts

from inku_server.api import app

GUARDS = {"_current_user", "_admin_user", "_user_manager", "_session_token"}

# I-086: the reason each entry gives has to be one that was measured. The list
# used to say /api/color-catalogs was "needed to render the login screen"; the
# login screen was then measured and receives no catalog at all, so what kept
# the route public was the startup fetch running before anyone had logged in.
# The notice reader is also public: copyright and license texts do not require
# a session, and these two read-only routes cannot address arbitrary files.
PUBLIC = {  # every entry needs a reason
    "/health",  # container liveness probe, returns no data
    "/api/info",  # build/version and developer_mode, read by the login screen
    "/api/auth/login",  # the login endpoint itself
    "/api/notices",  # the bundled distribution notice index
    "/api/notices/{notice_id}",  # a fixed bundled notice's full text
}

# The count is part of the contract: a split that loses an endpoint is a
# regression that no per-route assertion would notice.
#   82 before the ACL work; +2 for GET/PUT /api/history/{item_id}/acl (stage D),
#   +2 for GET/PUT /api/settings/single-user (stage H), and +1 for
#   GET /api/auth/me/group-peers, which lets sharing offer names.
#   +5 for contract 2's thumbnails: GET /api/history/{item_id}/thumb, and
#   GET/PUT /api/settings/thumbnails with GET/POST of its rebuild.
#   +1 for contract 3's GET /api/history/state, which lets the strip ask
#   whether the listing changed without fetching the listing.
#   +1 for POST /api/history/export-card, the shareable one-sheet card.
#   The last two landed in the same cycle from two branches, and each had
#   written 93 on its own: the merged count is the base plus both, not either.
#   +1 for GET /api/saijiki/plugin-preview, which serves a plugin word's
#   artwork so the picture stays out of the saijiki payload the browser
#   asks for on every hydration.
#   +1 for PATCH /api/history/{item_id}/for-share, which opens one work to an
#   organisation group. The listing filter that reads the bit is an argument on
#   a route that already exists, so it adds none.
#   -1 for retiring GET /api/history/{item_id}/neighbors with Nearby works.
#   +11 for the shared pipeline router (/api/pipeline/*: canvas formats,
#   variations and their forks, execution commands, author DDL, history links
#   and forks, older works and their forks, provider observations), and
#   -1 for retiring GET /api/prompts when the Python prompt layers left.
#   Both landed with the shared Rust cutover and were not counted then.
#   +1 for GET /api/pipeline/history/{history_id}/ddl-export, added by
#   draw-system04 after the Server branch's API surface was recorded.
#   +1 for GET /api/pipeline/variations/{variation_id}/system-prompts, the
#   system prompts a work actually sent, for the prompt tab (2026-09-25).
#   +1 for POST /api/description/mora, the sounds of a description for the
#   verse-form meter (2026-09-30).
# The API-surface baseline had 104 endpoints before mora. The older cumulative
# tally above had drifted by three; mora brings the live count to 105.
#   +2 for POST /api/description/syllables and PUT /api/settings/description-meter,
#   the English meter and the switches for both languages (2026-09-30).
#   +1 for PUT /api/settings/db-write-lock, the administrator's lock on every
#   write (2026-09-30).
#   +9 for owner-only ChatGPT state, authorization attempts, profile actions
#   and the personal catalog (2026-10-02).
#   +2 for GET/PUT /api/me/chatgpt/models/settings (2026-10-04).
#   -1 for retiring POST /api/variation/seeds (2026-10-04).
#   +1 for GET /api/composition/ranges, the core's display table (2026-10-05).
#   +2 for the public distribution notice index and text (2026-10-05).
#   +6 for POST plans and renders of color arrangements, ground variants and
#   tool variants: /api/color-arrangements/plan, /api/render-color-arrangement,
#   /api/ground-variants/plan, /api/render-ground-variant,
#   /api/tool-variants/plan and /api/render-tool-variant (2026-10-14).
#   +1 for POST /api/refine/juxtaposition, the sentences a juxtaposition offers (2026-10-19).
#   +1 for PUT /api/settings/juxtaposition, how many sentences it offers the model (2026-10-19).
#   +4 for the AI refinement's runs: POST /api/refine/autonomous, GET /api/refine/autonomous,
#   GET /api/refine/autonomous/{run_id} and POST /api/refine/autonomous/{run_id}/stop, and
#   -1 for retiring POST /api/refine/vision-advice, which they replace (2026-10-21).
#   +1 for POST /api/render-canvas-fit, fitting a saved Score to another paper
#   without reinterpreting its description (2026-10-23).
#   +1 for POST /api/pipeline/images, a transient authenticated image upload (2026-10-24).
#   +1 for POST /api/me/chatgpt/profiles/{profile_id}/delete, deleting a ChatGPT plan
#   registration (2026-10-25).
#   +2 for DELETE /api/settings/db-backup/{kind}/{name} and
#   POST /api/settings/db-backup/{kind}/{name}/restore, deleting and restoring a
#   retained database backup (2026-10-25).
#   +1 for PUT /api/settings/image-upload-notice, the switch for the warning
#   before painting from a picture (2026-10-25).
#   +4 for plugin packages an administrator installs from the Web:
#   POST /api/plugins/packages/validate, POST /api/plugins/packages, and
#   PUT and DELETE /api/plugins/{plugin_id}/words/{heading}/preview (2026-10-26).
#   +1 for GET /api/plugins/{plugin_id}/export, a package as a zip with its
#   pictures (2026-10-26).
# The old document-only validate and reload routes retired with the v2 package cutover.
# Editor inspection and package-word preview add two authenticated routes.
# Five authenticated routes were added: activity, batch list/start/heartbeat,
# and saving a composition-form execution.
# Drawing options and the three maintenance endpoints are guarded.
#   -6 for retiring the juxtaposition and the AI refinement: POST /api/refine/juxtaposition,
#   PUT /api/settings/juxtaposition and the four /api/refine/autonomous routes (2026-11-13).
#   +1 for GET /api/history/{item_id}/composition-boxes, a work's chunks tied to its
#   composition record's things and to the picture (2026-11-13).
#   +2 for GET /api/history/description-groups and
#   GET /api/history/description-groups/{key}/items, the library's "by description"
#   (2026-11-13).
#   +1 for POST /api/history/{item_id}/chunk-place, one thing of a work moved to a
#   place for the refinement "Change the layout" (step 3, 2026-11-13).
#   +1 for POST /api/composition/theses, four theses the composer proposes for a
#   work's description (step 4, 2026-11-14).
#   +2 for POST /api/me/chatgpt/view and POST /api/me/chatgpt/models/draft, the shared
#   core's view of the Sign in with ChatGPT settings and its publication draft
#   (Sign in with ChatGPT step 2, 2026-11-14).
#   -2 for retiring POST /api/me/chatgpt/profiles/{profile_id}/select and
#   POST /api/me/chatgpt/profiles/{profile_id}/delete: the host keeps one
#   registration and OpenAI has no way to delete one (the author, 2026-11-14).
#   +2 for POST /api/history/import-workpack and POST /api/history/import-workpack/plan,
#   the Server's work pack import; the count was not moved with them.
#   -1 for POST /api/settings/models/validate, which nothing called (11-28 review C4).
#   +1 for PATCH /api/history/{item_id}/title, the work title (2026-11-28).
#   +1 for POST /api/ddl/declared-canvas-ratio, a core-backed read of DDL.
#   +1 for GET /api/auth/me/settings-defaults, the shared settings defaults.
#   +1 for GET /api/history/models, the models the works used, for the
#   library's model filter (2026-12-08).
#   +3 for POST /api/history/export-svg, /watermark-chunks, and
#   /watermark-read, the core-backed electronic watermark routes (2026-12-08).
#   +1 for GET /api/history/{item_id}/onpu, the Onpu of a saved work (music-core S4, 2026-12-11).
#   +2 for POST /api/pipeline/placement-states and /placement-rewrite,
#   the core placement editor operations (M2, 2026-12-14).
#   +2 for POST /api/history/{item_id}/grab and /grab/save, moving the things of
#   a work's picture by hand and saving it as a child (2026-12-25).
#   +2 for GET and PUT /api/auth/me/example-descriptions, the texts a user may
#   start a new work from (2026-12-26).
EXPECTED_ROUTE_COUNT = 172  # authenticated placement child; completion-range-states removed


def _guard_names(dependant, seen=None) -> set[str]:
    """Names of every callable in a route's dependency tree.

    Walks sub-dependencies too: _admin_user is itself built on _current_user,
    and a router-level guard arrives the same way a per-route one does.
    """
    if seen is None:
        seen = set()
    names: set[str] = set()
    for dep in dependant.dependencies:
        if dep.call is not None:
            names.add(getattr(dep.call, "__name__", ""))
        if id(dep) not in seen:
            seen.add(id(dep))
            names |= _guard_names(dep, seen)
    return names


def _api_routes() -> list:
    # RouteContext forwards .path and .dependant to the effective route.
    return [
        ctx
        for ctx in iter_route_contexts(app.routes)
        if isinstance(ctx.original_route, APIRoute)
    ]


def test_endpoint_count_is_unchanged():
    assert len(_api_routes()) == EXPECTED_ROUTE_COUNT


def test_every_route_is_guarded_or_listed_public():
    unguarded = {r.path for r in _api_routes() if not (_guard_names(r.dependant) & GUARDS)}
    assert unguarded == PUBLIC


def test_the_share_route_is_guarded_and_the_public_list_did_not_grow():
    """I-191: opening a work is an act of its owner, so it is never public.

    Named beside the count rather than left to the sweep above: the sweep says
    "everything not in PUBLIC is guarded", which stays true if the route were
    added to PUBLIC instead. Both halves are needed -- the route is guarded, AND
    the allowlist has only the login/liveness entries and two notice readers.
    """
    path = "/api/history/{item_id}/for-share"
    assert len(PUBLIC) == 5
    assert path not in PUBLIC
    routes = [ctx for ctx in _api_routes() if ctx.route.path == path]
    assert len(routes) == 1, f"the share route is declared {len(routes)} times"
    assert _guard_names(routes[0].dependant) & GUARDS


def test_public_list_names_only_real_routes():
    # Keeps the allowlist from going stale: a removed or renamed path would
    # otherwise sit in PUBLIC forever and silently widen it.
    paths = {r.path for r in _api_routes()}
    assert PUBLIC <= paths


def test_only_stronger_admin_guards_remain_as_unused_route_arguments():
    """A route argument exists only when its value or stronger guard is needed."""
    import ast
    from pathlib import Path

    routers = Path(__file__).parents[1] / "src" / "inku_server" / "api_core" / "routers"
    unused: set[tuple[str, str, str]] = set()
    for path in routers.glob("*.py"):
        tree = ast.parse(path.read_text())
        for function in tree.body:
            if not isinstance(function, (ast.FunctionDef, ast.AsyncFunctionDef)):
                continue
            is_route = any(
                isinstance(decorator, ast.Call)
                and isinstance(decorator.func, ast.Attribute)
                and isinstance(decorator.func.value, ast.Name)
                and decorator.func.value.id.endswith("router")
                for decorator in function.decorator_list
            )
            if not is_route:
                continue
            defaults = zip(function.args.args[-len(function.args.defaults):], function.args.defaults)
            for argument, default in defaults:
                if not (
                    isinstance(default, ast.Call)
                    and isinstance(default.func, ast.Name)
                    and default.func.id == "Depends"
                    and default.args
                ):
                    continue
                used = any(
                    isinstance(node, ast.Name) and node.id == argument.arg
                    for statement in function.body
                    for node in ast.walk(statement)
                )
                if not used:
                    unused.add((path.name, function.name, ast.unparse(default.args[0])))

    assert unused == {
        ("plugins.py", "api_plugin_delete", "_admin_user"),
        ("plugins.py", "api_plugin_package_export", "_admin_user"),
        ("plugins.py", "api_plugin_preview_replace", "_admin_user"),
        ("plugins.py", "api_plugin_preview_reset", "_admin_user"),
        ("plugins.py", "api_plugin_set_enabled", "_admin_user"),
    }


# T-89: the published architecture note spells the allowlist out by hand, in two
# languages. A hand-copied list is a copy that goes stale the day the list moves
# -- and a reader who trusts it is told a route is public when it is not. Both
# files are read here so neither half can drift alone.
_DOCS = pathlib.Path(__file__).parents[2] / "docs" / "architecture"
_ALLOWLIST_DOCS = ("server-components.ja.md", "server-components.md")


def _documented_public_paths(text: str) -> set[str]:
    """Every `/...` path in the sentence that names the allowlist."""
    sentence = next(
        line for line in text.splitlines() if "test_route_authorization.py" in line
    )
    return set(re.findall(r"`(/[a-z0-9/{}_\-]+)`", sentence))


@pytest.mark.skipif(not _DOCS.is_dir(), reason="docs/ is absent from this checkout")
@pytest.mark.parametrize("name", _ALLOWLIST_DOCS)
def test_the_published_allowlist_matches_the_one_the_gate_uses(name) -> None:
    documented = _documented_public_paths((_DOCS / name).read_text(encoding="utf-8"))
    assert documented == PUBLIC, (
        f"{name} lists {sorted(documented)}; the gate holds {sorted(PUBLIC)}"
    )
