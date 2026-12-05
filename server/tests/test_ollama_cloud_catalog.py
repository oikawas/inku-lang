"""Ollama Cloud の一覧の id と、有料プラン限定の札をやめた後の振る舞いを見る。

2026-07-29 に 18 本すべてへ 14 トークンの要求を投げたところ、10 本が
HTTP 403 "this model requires a subscription" を返した。その時は印を付けて残したが、
2026-12-05 に作者が「有料プラン限定」の札をやめた（測ったモデルはどれも有料で、
札では区別できない）。今は 1 トークンの試しも無く、保存済みの requires_subscription は
正規化で捨てる。ここは一覧の id と、その捨て方だけを見る。
"""

from __future__ import annotations

from pathlib import Path

from inku_server.model_settings import (
    PROVIDER_DEFINITIONS,
    normalize_model_settings,
)
from inku_server.verified_model_catalog import (
    MODEL_CONFIG_VERSION,
    VERIFIED_OLLAMA_CLOUD_MODELS,
)

_BY_ID = {str(provider["id"]): provider for provider in PROVIDER_DEFINITIONS}

# 2026-07-29 実測。`cli/out2/766-v2.9.7-ollama-cloud-bench/probe.json` が生ログ。2026-10-13 の
# 計測（run ce176ec2・d3ab43b9）と Free プランの鍵での確かめで minimax-m3 が有料（402）に移った。
# 札はやめた（2026-12-05）。この表は測りの記録で、一覧の id を尽くすかだけを見る。値の正本は model_catalog.json。
SUBSCRIPTION_ONLY = {
    "deepseek-v4-flash",
    "deepseek-v4-pro",
    "glm-5.1",
    "glm-5.2",
    "kimi-k2.5",
    "kimi-k2.6",
    "kimi-k2.7-code",
    "minimax-m2.7",
    "minimax-m3",
    "mistral-large-3:675b",
    "qwen3.5:397b",
}
FREE_TIER_REACHABLE = {
    "gemma4:31b",
    "gpt-oss:20b",
    "gpt-oss:120b",
    "minimax-m2.5",
    "nemotron-3-nano:30b",
    "nemotron-3-super",
    "nemotron-3-ultra",
}


def _by_id() -> dict[str, dict]:
    return {str(model["id"]): model for model in VERIFIED_OLLAMA_CLOUD_MODELS}


def test_the_measured_split_covers_the_whole_list() -> None:
    """18 本は「叩ける 7」と「有料 11」に尽きる。片方に足すともう片方が減る。"""
    shipped = set(_by_id())
    assert shipped == SUBSCRIPTION_ONLY | FREE_TIER_REACHABLE
    assert not (SUBSCRIPTION_ONLY & FREE_TIER_REACHABLE)
    assert len(shipped) == 18


def test_the_web_uses_the_api_instead_of_a_fallback_list() -> None:
    source = (Path(__file__).resolve().parents[2] / "web/src/lib/models.ts").read_text(encoding="utf-8")
    assert "PROVIDER_GROUPS" not in source
    assert {str(model["id"]) for model in _BY_ID["ollama-cloud"]["models"]} == set(_by_id())


def test_the_provider_hides_speed_outside_developer_mode() -> None:
    """1 台・1 時間帯で測った数字を全利用者への約束として出さない (2026-07-27 裁定)。"""
    assert _BY_ID["ollama-cloud"].get("speed_developer_only") is True


def test_a_stored_catalog_drops_the_retired_flag() -> None:
    """保存済みの requires_subscription は、札をやめた後は正規化で捨てる。"""
    stored = {
        "model_catalog_version": MODEL_CONFIG_VERSION,
        "providers": {
            "ollama-cloud": {
                "id": "ollama-cloud",
                "models": [
                    {"id": "glm-5.2", "label": "glm-5.2", "purposes": ["llm"], "requires_subscription": True},
                    {"id": "gemma4:31b", "label": "gemma4:31b", "purposes": ["llm"]},
                ],
            }
        },
    }
    provider = normalize_model_settings(stored)["providers"]["ollama-cloud"]
    models = {str(m["id"]): m for m in provider["models"]}
    assert "requires_subscription" not in models["glm-5.2"]
    assert "requires_subscription" not in models["gemma4:31b"]
