"""One work is found by a narrowed request, not by reading the whole listing (I-801).

The server narrows with `q` and `canvas_search`; the CLI still applies its own
match to what comes back, so a work that only mentions the term in its text is
never chosen. A `--from`/`--to` range reads only the works between its two ends.
"""

from __future__ import annotations

import pytest

from inku_cli import cli

COUNT = 260


def _work_id(number: int) -> str:
    return f"{number:08x}-0000-4000-8000-{number:012x}"


def _work(number: int, **extra) -> dict:
    render_hash = f"rh3:{number:064x}"
    return {"id": _work_id(number), "at": 10_000 - number, "input": f"text {number}", "ddl": "d", "score": {},
            "svg": "<svg/>", "render_hash": render_hash, "render_hash_short": render_hash[-4:].upper(),
            "starred": number % 2 == 0, **extra}


def _suffix(number: int) -> str:
    return f"{number:06x}"


class FakeServer:
    """`GET /api/history` as the server answers it: filters, search, anchor and pages."""

    def __init__(self, works):
        self.works = works
        self.calls: list[dict] = []
        self.cards: list[dict] = []
        self.before_answer = lambda query: None

    def _finds(self, work, term):
        term = term.strip().lower()
        text, render_hash, work_id = work["input"].lower(), work["render_hash"], work["id"]
        return (term in text or render_hash.startswith(term) or render_hash.endswith(term)
                or f":{term}" in render_hash or work_id.startswith(term) or work_id.endswith(term))

    def request(self, method, path, *, query=None, **kwargs):
        assert (method, path) == ("GET", "/api/history")
        query = {k: v for k, v in query.items() if v is not None}
        self.calls.append(query)
        self.before_answer(query)
        limit, offset = query.get("limit", 10), query.get("offset", 0)
        term = query.get("q", "")
        assert len(term) <= 200 and 1 <= limit <= 100
        works = sorted(self.works, key=lambda work: (-work["at"], work["id"]))
        if query.get("starred"):
            works = [work for work in works if work["starred"]]
        if term.strip():
            works = [work for work in works
                     if (self._finds(work, term) if query.get("canvas_search") else term in work["input"])]
        if query.get("anchor_id") and not (query.get("canvas_search") and term.strip()):
            for position, work in enumerate(works):
                if work["id"] == query["anchor_id"]:
                    offset = position // limit * limit
        page = [dict(work) for work in works[offset:offset + limit]]
        if query.get("include_svg") is False:
            page = [{**work, "svg": ""} for work in page]
        return {"items": page, "total": len(works), "offset": offset, "limit": limit}, None

    def request_raw(self, method, path, *, data=None, **kwargs):
        assert (method, path) == ("POST", "/api/history/export-card")
        self.cards.append(data)
        return b"\x89PNG", None


@pytest.fixture
def server(monkeypatch):
    fake = FakeServer([_work(number) for number in range(1, COUNT + 1)])
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    monkeypatch.setattr(cli, "_configured_client", lambda args, config: fake)
    monkeypatch.setattr(cli, "_print_json", lambda data: None)
    return fake


@pytest.fixture
def written(monkeypatch):
    items: list[dict] = []
    monkeypatch.setattr(cli, "_write_history_export", lambda selected, **kwargs: items.extend(selected) or {})
    return items


def _run(*argv):
    args = cli.build_parser().parse_args([str(arg) for arg in argv])
    return args.func(args)


def _ids(items):
    return [item["id"] for item in items]


def _listing_calls(server):
    """Every request but the one-work reads that fetch the chosen pictures."""
    return [call for call in server.calls if call.get("include_svg") is False]


# ---- export-card -------------------------------------------------------------


@pytest.mark.parametrize("ref", [_suffix(200), f"#{_suffix(200)}", f" {_suffix(200).upper()} ", f"rh3:{200:064x}"])
def test_export_card_asks_only_for_the_named_hash(server, tmp_path, ref):
    assert _run("export-card", ref, "-o", tmp_path / "card.png") == 0
    [call] = server.calls
    assert call["q"] == ref.strip().lower().removeprefix("#")
    assert call["canvas_search"] is True
    assert call["include_svg"] is False
    assert server.cards[0]["id"] == _work_id(200)


@pytest.mark.parametrize("spell", [str, str.upper])
def test_export_card_takes_a_full_uuid(server, tmp_path, spell):
    assert _run("export-card", spell(_work_id(200)), "-o", tmp_path / "card.png") == 0
    assert server.calls == [{"anchor_id": _work_id(200), "limit": 1, "include_svg": False}]
    assert server.cards[0]["id"] == _work_id(200)


def test_export_card_refuses_a_uuid_that_is_not_there(server, tmp_path):
    with pytest.raises(cli.CliError, match="work id not found"):
        _run("export-card", _work_id(COUNT + 1), "-o", tmp_path / "card.png")
    assert server.cards == []


def test_a_work_that_only_mentions_the_term_is_not_chosen(server, tmp_path):
    server.works.append(_work(900, at=20_000, input=f"about {_suffix(200)}",
                              id="deadbeef-0000-4000-8000-000000000000"))
    assert _run("export-card", _suffix(200), "-o", tmp_path / "card.png") == 0
    assert server.cards[0]["id"] == _work_id(200)
    # The head of an id is not a hash suffix either, though the server finds it.
    for ref in ("about", "deadbeef"):
        with pytest.raises(cli.CliError, match=f"^history hash not found: {ref}$"):
            _run("export-card", ref, "-o", tmp_path / "card.png")


@pytest.mark.parametrize("ref", ["", " # ", "f" * 201])
def test_a_hash_the_server_cannot_search_is_not_found(server, tmp_path, ref):
    with pytest.raises(cli.CliError, match="history hash not found"):
        _run("export-card", ref, "-o", tmp_path / "card.png")
    assert server.calls == []


def test_an_ambiguous_hash_is_refused_with_candidates(server, tmp_path):
    server.works.append(_work(900, render_hash="rh3:" + "e" * 58 + _suffix(200)))
    with pytest.raises(cli.CliError, match="history hash is ambiguous.*text 200.*Use more digits") as error:
        _run("export-card", _suffix(200), "-o", tmp_path / "card.png")
    assert "text 900" in str(error.value)
    assert len(server.calls) == 1


# ---- a work id's first characters ---------------------------------------------


def test_an_id_prefix_is_narrowed_by_the_server(server):
    item = cli._fetch_history_item_by_id(server, _work_id(200)[:8].upper(), include_svg=False)
    assert item["id"] == _work_id(200)
    narrowed, anchored = server.calls
    assert narrowed["q"] == _work_id(200)[:8] and narrowed["canvas_search"] is True
    assert anchored == {"anchor_id": _work_id(200), "limit": 1, "include_svg": False}


def test_an_id_prefix_is_not_taken_from_text_or_the_ids_end(server):
    server.works.append(_work(900, input="deadbeef", id="11111111-0000-4000-8000-0000deadbeef"))
    with pytest.raises(cli.CliError, match="^work id not found: deadbeef$"):
        cli._fetch_history_item_by_id(server, "deadbeef")
    server.works.append(_work(901, id="000000c8-ffff-4000-8000-000000000000"))
    with pytest.raises(cli.CliError, match="work id is ambiguous: 000000c8.*Use more characters"):
        cli._fetch_history_item_by_id(server, "000000c8")
    assert len(server.calls) == 2


# ---- history-export ------------------------------------------------------------


def test_history_export_narrows_each_hash_and_keeps_the_filters(server, written, tmp_path):
    refs = [_suffix(200), _suffix(4), _suffix(200)]
    _run("history-export", *refs, "--starred", "-o", tmp_path)
    assert _ids(written) == [_work_id(200), _work_id(4)]
    listing = _listing_calls(server)
    assert [call["q"] for call in listing] == refs
    assert all(call["canvas_search"] is True and call["starred"] is True for call in listing)
    with pytest.raises(cli.CliError, match="history hash not found"):
        _run("history-export", _suffix(5), "--starred", "-o", tmp_path)


def test_history_export_needs_a_hash_and_both_ends(server, written, tmp_path):
    with pytest.raises(cli.CliError, match="no history hashes were specified"):
        _run("history-export", "-o", tmp_path)
    with pytest.raises(cli.CliError, match="--from and --to must be used together"):
        _run("history-export", "--from", _suffix(5), "-o", tmp_path)


@pytest.mark.parametrize(("start", "end"), [(20, 30), (30, 20), (7, 7), (5, 250)])
def test_a_range_reads_only_the_works_between_its_ends(server, written, tmp_path, start, end):
    _run("history-export", "--from", _suffix(start), "--to", _suffix(end), "-o", tmp_path)
    lo, hi = sorted((start, end))
    assert _ids(written) == [_work_id(number) for number in range(lo, hi + 1)]
    pages = [call for call in _listing_calls(server) if "q" not in call and "anchor_id" not in call]
    assert all(call["offset"] >= lo - 1 and call["offset"] + call["limit"] <= hi for call in pages)
    assert len(pages) <= 3


def test_a_range_keeps_the_filters_and_adds_the_hashes_after_it(server, written, tmp_path):
    _run("history-export", _suffix(24), _suffix(2), "--from", _suffix(20), "--to", _suffix(28), "--starred", "-o", tmp_path)
    assert _ids(written) == [_work_id(number) for number in (20, 22, 24, 26, 28, 2)]
    assert all(call["starred"] is True for call in _listing_calls(server))


@pytest.mark.parametrize("at_page", [1, 2])
def test_a_range_is_read_again_when_a_new_work_moves_it(server, written, tmp_path, at_page):
    pages = []

    def save_a_work(query):
        if "q" not in query and "anchor_id" not in query:
            pages.append(query)
            if len(pages) == at_page:
                server.works.append(_work(900, at=20_000))

    server.before_answer = save_a_work
    _run("history-export", "--from", _suffix(5), "--to", _suffix(250), "-o", tmp_path)
    assert _ids(written) == [_work_id(number) for number in range(5, 251)]


def test_a_range_that_keeps_moving_is_refused(server, written, tmp_path):
    def save_a_work(query):
        if "q" not in query and "anchor_id" not in query:
            server.works.append(_work(900 + len(server.works), at=20_000 + len(server.works)))

    server.before_answer = save_a_work
    with pytest.raises(cli.CliError, match="history changed while the range was being read"):
        _run("history-export", "--from", _suffix(5), "--to", _suffix(9), "-o", tmp_path)
    assert written == []


def test_a_query_still_filters_the_listing_the_hashes_are_matched_in(server, written, tmp_path):
    _run("history-export", _suffix(25), "--from", _suffix(20), "--to", _suffix(22), "--query", "text 2", "-o", tmp_path)
    assert _ids(written) == [_work_id(number) for number in (20, 21, 22, 25)]
    listing = _listing_calls(server)
    assert all(call["q"] == "text 2" and "canvas_search" not in call for call in listing)
    with pytest.raises(cli.CliError, match="history hash not found"):
        _run("history-export", _suffix(30), "--query", "text 2", "-o", tmp_path)
