from datetime import datetime
from email.parser import BytesParser
from email.policy import default
import io
import re
import urllib.error
from pathlib import Path

import pytest

from inku_cli import cli


WORKS = [
    {"id": "d592c3d5" + "a" * 24 + "_8", "at": 1795000000000, "input": "one"},
    {"id": "01234567-1234-4123-8123-123456789abc", "at": 1795000001000, "input": "two"},
]
PACK = b'work\x00bytes\xff\r\n'


class FakeServer:
    calls = []

    def __init__(self, *_args, **_kwargs):
        pass

    def request(self, method, path, *, query=None, content=None, headers=None, **_kwargs):
        if method == "GET":
            items = WORKS
            if query.get("anchor_id"):
                items = [item for item in items if item["id"] == query["anchor_id"]]
            return {"items": items, "total": len(items)}, None
        assert method == "POST"
        message = BytesParser(policy=default).parsebytes(
            f"Content-Type: {headers['Content-Type']}\r\nMIME-Version: 1.0\r\n\r\n".encode() + content)
        parts = list(message.iter_parts())
        assert len(parts) == 1 and parts[0].get_param("name", header="content-disposition") == "file"
        self.calls.append((path, parts[0].get_payload(decode=True)))
        return ({"works": 1, "skipped": 0, "nodes": 1, "edges": 0, "annotations": 0,
                 "colophons": 0, "refinements": 0, "titles": ["one"]} if path.endswith("/plan")
                else {"ids": ["new"], "count": 1}), None

    def request_raw(self, method, path, *, data=None, **_kwargs):
        assert (method, path) == ("POST", "/api/history/export-workpack")
        self.calls.append((path, data))
        return PACK, None


@pytest.fixture
def fake(monkeypatch):
    FakeServer.calls = []
    monkeypatch.setattr(cli, "ApiClient", FakeServer)
    results = []
    monkeypatch.setattr(cli, "_print_json", results.append)
    return results


def run(*args):
    parsed = cli.build_parser().parse_args(list(args))
    return parsed.func(parsed)


def test_export_bytes_and_web_names(fake, tmp_path):
    directory = tmp_path / "new"
    assert run("workpack", "export", WORKS[0]["id"], "-o", str(directory) + "/") == 0
    stamp = datetime.fromtimestamp(WORKS[0]["at"] / 1000).strftime("%Y%m%d-%H%M")
    name = f"inku-{WORKS[0]['id'][:12]}-{stamp}.inkupack"
    assert (directory / name).read_bytes() == PACK
    assert fake[-1] == {"ids": [WORKS[0]["id"]], "path": str(directory / name), "bytes": len(PACK)}
    assert run("workpack", "export", WORKS[1]["id"], WORKS[0]["id"], "-o", str(directory)) == 0
    multi = Path(fake[-1]["path"])
    assert re.fullmatch(r"inku-works-\d{8}-\d{4}\.inkupack", multi.name)
    assert multi.read_bytes() == PACK
    assert FakeServer.calls[-1][1] == {"ids": [WORKS[1]["id"], WORKS[0]["id"]]}
    target = tmp_path / "exact.inkupack"
    assert run("workpack", "export", WORKS[0]["id"], "-o", str(target)) == 0
    assert target.read_bytes() == PACK


@pytest.mark.parametrize("action", ["plan", "import"])
def test_upload_is_multipart_and_preserves_bytes(fake, tmp_path, action):
    path = tmp_path / "作品.inkupack"
    path.write_bytes(PACK)
    assert run("workpack", action, str(path)) == 0
    assert FakeServer.calls[-1] == ("/api/history/import-workpack" + ("/plan" if action == "plan" else ""), PACK)
    assert fake[-1]["works" if action == "plan" else "count"] == 1


def test_oversize_is_rejected_before_upload(fake, tmp_path, monkeypatch):
    monkeypatch.setattr(cli, "_MAX_WORKPACK_BYTES", 4)
    path = tmp_path / "large.inkupack"
    path.write_bytes(b"12345")
    with pytest.raises(cli.CliError, match="exceeds 256 MiB"):
        run("workpack", "import", str(path))
    assert not FakeServer.calls


def test_api_error_detail_is_reported(tmp_path, monkeypatch, capsys):
    path = tmp_path / "broken.inkupack"
    path.write_bytes(b"broken")
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig(base_url="http://example.test"))
    def reject(request, **_kwargs):
        raise urllib.error.HTTPError(request.full_url, 422, "Unprocessable", {}, io.BytesIO(b'{"detail":"bad pack"}'))
    monkeypatch.setattr(cli.urllib.request, "urlopen", reject)
    assert cli.main(["workpack", "plan", str(path)]) == 2
    assert "HTTP 422: bad pack" in capsys.readouterr().err
