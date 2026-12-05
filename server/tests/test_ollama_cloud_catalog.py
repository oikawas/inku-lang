"""Ollama Cloud の一覧は、無料枠で叩けないモデルを選べない印つきで残す。

2026-07-29 に 18 本すべてへ 14 トークンの要求を投げたところ、10 本が
HTTP 403 "this model requires a subscription" を返した。一覧から消すのではなく
印を付けて残すのは作者裁定 (2026-07-29)。消すと存在が見えなくなり、契約が変わった
日に戻す作業が要る。**選べるまま残すと、利用者は描こうとしてエラーで初めて知る。**

この印は `eol` と同じ「選べない」だが理由が違うので、別の鍵にしてある。

2026-12-05 から model_catalog.json はこの印・コメント・推奨度を書かない（モデルの詳細は
調査の結果だけ）。有料プラン限定は各環境が鍵の確かめで付ける。ここは一覧の id と、
保存済みの印が正規化で落ちないことだけを見る。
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
# 値の正本は model_catalog.json。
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


def test_a_stored_catalog_keeps_the_flag() -> None:
    """保存済み設定は provider の models を丸ごと置き換える。印が落ちれば選べてしまう。"""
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
    assert models["glm-5.2"].get("requires_subscription") is True
    assert models["gemma4:31b"].get("requires_subscription") is None
