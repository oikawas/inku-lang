"""A fake pipeline server the CLI tests share: the image run and the author's own commands.

`FakePipeline` is the server an image run talks to; `execution` and the 409
continuation use the same view shape, so they are tested against the same fake.
"""

from __future__ import annotations

IMAGE = b"\x89PNG\r\n\x1a\n not really a png"
CATALOGS = {
    "default_catalog_id": "default",
    "catalogs": [{
        "id": "default",
        "name": "inku Default",
        "map": {"white": "#ffffff", "black": "#111111"},
        "palette": [],
    }],
}


class FakePipeline:
    """A server whose image run is busy once before the score and once before the drawing."""

    def __init__(self, *, saved: bool = True, failure: dict | None = None, failed_phase: bool = False,
                 retried: bool = False):
        self.calls: list[tuple[str, str, object]] = []
        self.saved = saved
        self.failure = failure
        self.failed_phase = failed_phase
        self.retried = retried
        self.polls = 0

    def view(self, **fields):
        view = {"variation_id": "v1", "execution_id": "e1", "phase": {"tag": "running"}, "busy": False, **fields}
        if self.retried or self.failed_phase:
            # The record of a provider request that failed; the run may have sent it again.
            view["provider_failure"] = {"failure": "transport_timeout", "stage": "image", "attempt": 1}
        return view

    def request(self, method, path, *, data=None, content=None, **kwargs):
        self.calls.append((method, path, content if content is not None else data))
        if (method, path) == ("GET", "/api/color-catalogs"):
            return CATALOGS, None
        if (method, path) == ("POST", "/api/pipeline/images"):
            return {
                "image_id": "img-1", "thumbnail": "data:", "original_width": 4000, "original_height": 3000,
                "width": 1600, "height": 1200, "nearest_format_id": "golden",
            }, None
        if (method, path) == ("POST", "/api/pipeline/variations"):
            return self.view(busy=True), None
        if (method, path) == ("GET", "/api/pipeline/variations/v1"):
            self.polls += 1
            if self.failure is not None:
                return self.view(phase={"tag": "failed", "reason": "image_ddl_failed"}, image_failure=self.failure), None
            if self.failed_phase:
                return self.view(phase={"tag": "failed", "reason": "provider_failed"}), None
            if self.polls == 1:
                return self.view(phase={"tag": "delivered"}, delivery={"score": {"instructions": []}}), None
            result = {
                "description": "", "ddl": "円を置く。", "svg": "<svg/>", "score": {"instructions": []},
                "image_provenance": "2026年 京都で撮影", "image_ddl": {"before_review": "円。"},
                "elapsed_total_ms": 900, "elapsed_image_ms": 700,
            }
            if self.saved:
                result["history_id"] = "h1"
            return self.view(phase={"tag": "performed"}, delivery={"score": {}}, result=result), None
        if (method, path) == ("POST", "/api/pipeline/executions/e1/commands"):
            return self.view(busy=True), None
        if (method, path) == ("POST", "/api/pipeline/executions/e1/discard"):
            return {}, None
        if (method, path) == ("POST", "/api/pipeline/executions/e1/author-ddl"):
            return self.view(busy=True), None
        raise AssertionError(f"unexpected request {method} {path}")
