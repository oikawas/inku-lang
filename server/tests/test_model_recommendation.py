"""Recommendation levels: per stage where the measurement was per stage.

The expectation table lives in web/scripts/model-recommendation-expectations.json
and is read by web/scripts/model-recommendation-check.mjs. The server owns the
values; the web owns what the picker does with them. The catalog of 2026-12-05
keeps recommendation_llm for the measured models only, so this file checks how
the keys are normalised, not what the catalog holds.
"""

from __future__ import annotations

import pytest

from inku_server.model_settings import (
    MODEL_METADATA_KEYS,
    MODEL_RECOMMENDATION_KEYS,
    normalize_model_settings,
)
from inku_server.verified_model_catalog import MODEL_CONFIG_VERSION


@pytest.mark.parametrize("key", ["recommendation_stage1", "recommendation_stage2"])
def test_a_stage_level_survives_normalisation_and_is_clamped(key):
    clean = normalize_model_settings(
        {
            "providers": {
                "ollama": {
                    "models": [
                        {"id": "a", "label": "a", key: 4},
                        {"id": "b", "label": "b", key: 99},
                        {"id": "c", "label": "c", key: -3},
                        {"id": "d", "label": "d", key: "4"},
                        {"id": "e", "label": "e", key: True},
                    ]
                }
            }
        }
    )
    by_id = {str(model["id"]): model for model in clean["providers"]["ollama"]["models"]}
    assert by_id["a"][key] == 4
    assert by_id["b"][key] == 5
    assert by_id["c"][key] == 1
    # A string and a bool are not levels. Absent beats guessing at one.
    assert key not in by_id["d"]
    assert key not in by_id["e"]


def test_a_stage_level_is_not_filled_in_from_the_legacy_key():
    """recommendation_level feeds the purpose keys, not the stage keys.

    Reading it here would turn "not measured for this stage" into a number nobody
    measured, which is the distinction the em dash exists to keep.
    """
    clean = normalize_model_settings(
        {"providers": {"ollama": {"models": [{"id": "a", "label": "a", "recommendation_level": 3}]}}}
    )
    model = clean["providers"]["ollama"]["models"][0]
    assert model["recommendation_llm"] == 3
    assert "recommendation_stage1" not in model
    assert "recommendation_stage2" not in model


def test_a_stale_stored_level_survives_at_the_current_version():
    """The counterpart: the refresh is what the version gates.

    Without this pair, a refresh that ran unconditionally would pass the test above
    and the version would be doing nothing.
    """
    stored = {
        "model_catalog_version": MODEL_CONFIG_VERSION,
        "providers": {
            "ollama": {
                "models": [
                    {"id": "qwen3.5:4b-q4_K_M", "label": "x", "purposes": ["llm"], "recommendation_stage1": 1}
                ]
            }
        },
    }
    model = normalize_model_settings(stored)["providers"]["ollama"]["models"][0]
    assert model["recommendation_stage1"] == 1


def test_every_place_that_lists_metadata_keys_knows_the_recommendation_keys():
    """Three lists have to agree, and a key added to only some is lost silently.

    The normalizer receives them, MODEL_METADATA_KEYS refreshes them on a version
    bump, and api.py's `carried` keeps them across a live model-list fetch -- which
    is the path an operator actually takes when they press the fetch button.

    The keys are written out here rather than read from the constant. Looping over
    MODEL_RECOMMENDATION_KEYS to check that MODEL_METADATA_KEYS contains them is a
    statement about a list and itself: measured 2026-07-30, deleting the two stage
    keys from the constant left the earlier version of this test green.
    """
    from inku_server import model_settings as ms
    from inku_server.verified_model_catalog import core_catalog

    expected = (
        "recommendation_llm",
        "recommendation_vision",
        "recommendation_stage1",
        "recommendation_stage2",
        "recommendation_level",
    )
    assert MODEL_RECOMMENDATION_KEYS == expected

    for key in expected:
        assert key in MODEL_METADATA_KEYS, key

    raw = {"id": "test", "purposes": ["llm", "vision"], **{key: 3 for key in expected}}
    normalised = ms._normalize_models([raw])[0]
    for key in expected[:-1]:
        assert normalised[key] == 3
    prepared = core_catalog("refresh_prepare", provider="openai", models=[{"id": "test", "label": "test"}],
                            previous={"models": [normalised]})["models"][0]
    for key in expected[:-1]:
        assert prepared[key] == 3
