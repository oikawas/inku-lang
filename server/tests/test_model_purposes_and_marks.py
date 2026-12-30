"""Publication and retirement determine availability for both operations."""

from __future__ import annotations

from inku_server.model_settings import (
    MODEL_METADATA_KEYS,
    model_provider_catalog,
    normalize_model_settings,
)


def _settings(model: dict, *, enabled: bool = True) -> dict:
    return {"providers": {"gemini": {"models": [{"id": "measured-model", "label": "Measured", **model}],
                                     "enabled_models": {"measured-model": enabled}}}}


def _offered(settings: dict, purpose: str) -> bool:
    catalog = model_provider_catalog(settings, include_disabled=False, purpose=purpose)
    gemini = next(group for group in catalog if group["id"] == "gemini")
    return any(model["id"] == "measured-model" for model in gemini["models"])


def test_a_stored_unsupported_purposes_is_dropped_and_publication_decides():
    settings = _settings({"purposes": ["llm", "vision"], "unsupported_purposes": ["llm"],
                          "allowed_unsupported_purposes": ["llm"]})
    model = normalize_model_settings(settings)["providers"]["gemini"]["models"][0]
    assert model["purposes"] == ["llm", "vision"]
    assert "unsupported_purposes" not in model and "allowed_unsupported_purposes" not in model
    assert (_offered(settings, "llm"), _offered(settings, "vision")) == (True, True)
    assert "unsupported_purposes" not in MODEL_METADATA_KEYS


def test_a_model_left_out_of_the_benchmark_is_not_supported_and_cannot_be_published():
    # gemini-2.5-flash-preview-tts and the other kinds inku does not draw with.
    settings = _settings({"purposes": ["llm"], "not_supported": True})
    provider = normalize_model_settings(settings)["providers"]["gemini"]
    assert (provider["models"][0]["not_supported"], provider["enabled_models"]["measured-model"]) == (True, False)
    assert (_offered(settings, "llm"), _offered(settings, "vision")) == (False, False)
    assert "not_supported" in MODEL_METADATA_KEYS


def test_an_older_model_keeps_its_mark_and_can_still_be_published():
    # The OpenAI API models up to GPT-5.4 are folded away, not withdrawn.
    settings = _settings({"purposes": ["llm"], "legacy": True})
    provider = normalize_model_settings(settings)["providers"]["gemini"]
    assert (provider["models"][0]["legacy"], provider["enabled_models"]["measured-model"]) == (True, True)
    assert (_offered(settings, "llm"), _offered(settings, "vision")) == (True, True)
    assert "legacy" in MODEL_METADATA_KEYS


def test_an_unmeasured_model_with_no_purpose_serves_both_operations():
    model = normalize_model_settings(_settings({"purposes": []}))["providers"]["gemini"]["models"][0]
    assert model["purposes"] == ["llm", "vision"] and "unsupported_purposes" not in model
