from inku_cli import cli


def test_words_and_reposition(monkeypatch):
    args = cli.build_parser().parse_args(["paint", "--route", "read_and_draw", "--placement", "words"])
    assert cli._paint_payload(args, "moon")["placement"] == "words"
    calls = []

    class Client:
        def request(self, method, path, *, data):
            calls.append((method, path, data))
            return {}, {}

    monkeypatch.setattr(cli, "_configured_client", lambda *_: Client())
    args = cli.build_parser().parse_args(["reposition", "work", "--index", "0", "--index", "2", "--model", "reader"])
    assert args.func(args) == 0
    assert calls == [("POST", "/api/pipeline/history/work/reposition", {"indices": [0, 2], "stage1_model": "reader"})]


def test_ordinary_paint_omits_placement():
    args = cli.build_parser().parse_args(["paint", "--route", "read_and_draw"])
    assert "placement" not in cli._paint_payload(args, "moon")
