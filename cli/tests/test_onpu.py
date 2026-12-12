import io
import urllib.error
from email.message import Message

import pytest

from inku_cli import cli


def test_onpu_saves_response_bytes(monkeypatch, tmp_path):
    body = b'{ "notes": [1] }\n'
    calls = []

    class Client:
        def request_raw(self, method, path):
            calls.append((method, path))
            return body, None

    monkeypatch.setattr(cli, "_configured_client", lambda *_args: Client())
    monkeypatch.setattr(cli, "load_config", lambda: None)
    output = tmp_path / "onpu.json"
    args = cli.build_parser().parse_args(["onpu", "--work", "work-id", "--out", str(output)])
    assert args.func(args) == 0
    assert output.read_bytes() == body
    assert calls == [("GET", "/api/history/work-id/onpu")]


@pytest.mark.parametrize("status", [404, 422, 429])
def test_onpu_refusals_keep_status_and_retry_after(monkeypatch, status):
    calls = []
    headers = Message()
    if status == 429:
        headers["Retry-After"] = "1"

    def fail(request, **_kwargs):
        calls.append(request.full_url)
        raise urllib.error.HTTPError(request.full_url, status, "failure", headers, io.BytesIO(b'{"detail":"onpu unavailable"}'))

    monkeypatch.setattr(cli.urllib.request, "urlopen", fail)
    client = cli.ApiClient("http://example.test")
    with pytest.raises(cli.CliError) as error:
        client.request_raw("GET", "/api/history/id/onpu")
    assert f"HTTP {status}" in str(error.value)
    assert "onpu unavailable" in str(error.value)
    assert ("Retry-After: 1" in str(error.value)) == (status == 429)
    assert len(calls) == 1
