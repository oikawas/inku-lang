"""The render warnings of the making processes (相の筆) reach a host as the core wrote them."""
from inku_server.api_core.rendering import _render_warnings

KINDS = (
    "process_scrape_residue_small",
    "process_reserve_unused",
    "process_reserve_covers",
    "process_dropped_on_arc_pair",
    "process_reserve_too_complex",
    "process_scrape_kept",
    "process_reserve_kept",
    "newer_score_version",
    "unsupported_score_version",
    "score_version_mismatch",
)


def test_every_warning_of_a_making_process_is_returned_whole():
    warnings = [{"kind": kind, "instruction_index": 2} for kind in KINDS]
    for warning in warnings:
        if warning["kind"].endswith("_kept"):
            warning["reason"] = "bytes"
    assert _render_warnings({"render_warnings": warnings}, "test") == warnings
    assert _render_warnings({}, "test") is None
