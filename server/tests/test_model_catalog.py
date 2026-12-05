"""One catalog of model information in a common format (the author, 2026-10-13).

model_catalog.json holds every provider's model information, the ChatGPT plan's included, and
the label table that files a model into a fold. These check the file itself, the rules that
label a model (the same cases the Web, macOS and Android read), and how an installation's copy
follows the catalog.
"""

from __future__ import annotations

import json
from pathlib import Path

from inku_server.api_core.routers import settings as settings_routes
from inku_server.model_catalog import MODEL_LABELS, catalog_models, catalog_problems, model_fold, model_labels
from inku_server.model_settings import (
    chatgpt_assessments,
    default_model_settings,
    model_provider_catalog,
    normalize_model_settings,
    update_model_settings,
)
from inku_server.verified_model_catalog import MODEL_CATALOG, MODEL_CONFIG_VERSION, STORED_LABEL_KEYS, core_catalog

CASES = json.loads((Path(__file__).parents[2] / "core/crates/inku-pipeline/data/model-catalog-cases.json").read_text(encoding="utf-8"))
_PUBLISHABLE = {label["id"]: label["publishable"] for label in MODEL_LABELS}


def test_public_model_catalog_only_exposes_key_presence(monkeypatch):
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from inku_server.api_core.deps import _current_user
    from inku_server.api_core.routers import public
    from inku_server import chatgpt_runtime
    from inku_server.chatgpt_store import ChatGPTError

    settings = default_model_settings()
    settings["providers"]["openai"]["api_key"] = "fixture-private-key"
    monkeypatch.setattr(public._db, "get_model_settings", lambda: settings)
    monkeypatch.setattr(chatgpt_runtime, "check_owner", lambda _owner: (_ for _ in ()).throw(ChatGPTError("chatgpt_not_connected")))
    app = FastAPI()
    app.include_router(public.router)
    app.dependency_overrides[_current_user] = lambda: {"id": "fixture-owner"}
    response = TestClient(app).get("/api/models")
    assert response.status_code == 200
    body = response.json()
    assert body["recommendation_tiers"] == CASES["tier_table"]
    assert "fixture-private-key" not in response.text and "api_key_hint" not in response.text
    for catalog in ("catalog", "llm_catalog", "drawing_catalog", "vision_catalog"):
        assert all(type(group["api_key_set"]) is bool for group in body[catalog])
        assert next(group for group in body[catalog] if group["id"] == "openai")["api_key_set"] is True


def _kept_by_the_server(model: dict) -> dict:
    """A model in the common format as the Server keeps it: each stored label as its boolean."""
    kept = {key: value for key, value in model.items() if key != "labels"}
    for label in model.get("labels", []):
        if label in STORED_LABEL_KEYS:  # labels the catalog no longer writes are not kept
            kept[STORED_LABEL_KEYS[label]] = True
    return kept


def test_the_catalog_file_is_well_formed():
    assert catalog_problems() == []
    assert [label["id"] for label in MODEL_LABELS] == [
        "subscription", "measured", "unmeasured", "eol"]
    assert set(MODEL_CATALOG["providers"]) == {
        "openai", "anthropic", "gemini", "nvidia", "ollama", "ollama-cloud", "local-mlx", "chatgpt"}


def test_a_model_is_labelled_and_filed_as_the_shared_cases_say():
    for case in CASES["cases"]:
        labels = model_labels(_kept_by_the_server(case["model"]))
        assert (labels, model_fold(labels), all(_PUBLISHABLE[label] for label in labels)) == (
            case["labels"], case["fold"], case["publishable"]), case["name"]
    assert len(CASES["cases"]) == 12


def test_core_selection_and_validation_cases():
    for case in CASES["selection_cases"]:
        selection = core_catalog("label", model=case["model"])["model"]["selection"]
        assert selection["unselectable"] == case["unselectable"], case["name"]
        assert selection["unsupported"][case["purpose"]] == case["unsupported"], case["name"]
        assert selection["levels"][case["purpose"]][case["stage"]] == case["level"], case["name"]
        assert selection["tiers"][case["purpose"]][case["stage"]] == case["tier"], case["name"]
    for case in CASES["drawing_cases"]:
        selection = core_catalog("label", model=case["model"])["model"]["selection"]
        assert selection["drawing"] == {"level": case["level"], "tier": case["tier"]}, case["name"]
        if "llm_level" in case:
            assert selection["levels"]["llm"]["none"] == case["llm_level"], case["name"]
    assert core_catalog("recommendation_tiers")["tiers"] == CASES["tier_table"]
    for case in CASES["sort_cases"]:
        answer = core_catalog("sort", models=case["models"], purpose="llm")
        assert [model["id"] for model in answer["models"]] == case["order"], case["name"]
    for case in CASES["problem_cases"]:
        assert core_catalog("problems", catalog=case["catalog"])["problems"] == case["problems"], case["name"]


def test_a_changed_catalog_replaces_the_model_information_an_installation_kept():
    # An installation stored gpt-6-sol under the catalog before this one, with a stale comment,
    # a speed label the catalog no longer carries, its own name and its probe's paid-plan mark.
    stored = {"model_catalog_version": "2.5.0", "providers": {"openai": {"models": [
        {"id": "gpt-6.2-sol", "label": "shown here", "purposes": ["llm"], "comment_ja": "古い", "speed_label": "古い",
         "requires_subscription": True}]}}}
    model = normalize_model_settings(stored)["providers"]["openai"]["models"][0]
    catalog = catalog_models("openai")["gpt-6.2-sol"]
    assert {key: value for key, value in model.items() if key not in ("label", "requires_subscription")} == {
        key: value for key, value in catalog.items() if key != "label"}
    assert (model["label"], model["requires_subscription"]) == ("shown here", True)


def test_a_provider_an_operator_added_follows_the_catalog_that_names_it():
    # Mac local LLM is not builtin: an operator adds it with its own name and address. Its
    # measurements are in the catalog (the author, 2026-10-15), so they are laid over the models
    # the installation lists, which still decide what exists and what is switched on.
    stored = {"model_catalog_version": "2.5.0", "providers": {"local-mlx": {
        "label": "Mac local LLM", "kind": "mlx", "base_url": "http://192.168.0.11:8080/v1",
        "models": [{"id": "mlx-community/gemma-4-12B-it-4bit", "label": "gemma 12B", "purposes": ["llm"]},
                   {"id": "someone/unmeasured-4bit", "label": "unmeasured-4bit"}],
        "enabled_models": {"mlx-community/gemma-4-12B-it-4bit": False}}}}
    provider = normalize_model_settings(stored)["providers"]["local-mlx"]
    assert (provider["builtin"], provider["kind"], provider["label"], provider["base_url"]) == (
        False, "mlx", "Mac local LLM", "http://192.168.0.11:8080/v1")
    models = {model["id"]: model for model in provider["models"]}
    assert set(models) == {"mlx-community/gemma-4-12B-it-4bit", "someone/unmeasured-4bit"}
    catalog = catalog_models("local-mlx")["mlx-community/gemma-4-12B-it-4bit"]
    assert {key: value for key, value in models["mlx-community/gemma-4-12B-it-4bit"].items() if key != "label"} == {
        key: value for key, value in catalog.items() if key != "label"}
    assert models["mlx-community/gemma-4-12B-it-4bit"]["label"] == "gemma 12B"
    assert provider["enabled_models"]["mlx-community/gemma-4-12B-it-4bit"] is False
    shown = next(group for group in model_provider_catalog(stored) if group["id"] == "local-mlx")
    assert all(model["label"] == model["id"] for model in shown["models"])
    labels = {model["id"]: model["labels"] for model in shown["models"]}
    assert labels == {"mlx-community/gemma-4-12B-it-4bit": ["unmeasured"], "someone/unmeasured-4bit": ["unmeasured"]}
    # A provider the catalog does not name keeps what the installation stored.
    other = normalize_model_settings({"model_catalog_version": "2.5.0", "providers": {"my-box": {
        "models": [{"id": "mlx-community/gemma-4-12B-it-4bit", "label": "x", "comment_ja": "手元"}]}}})
    assert other["providers"]["my-box"]["models"][0]["comment_ja"] == "手元"


def test_an_administrators_change_lasts_until_the_catalog_changes():
    stored = {"model_catalog_version": MODEL_CONFIG_VERSION, "providers": {"openai": {"models": [
        {"id": "gpt-6.2-sol", "label": "gpt-6.2-sol", "purposes": ["llm"], "comment_ja": "手直し"}]}}}
    assert normalize_model_settings(stored)["providers"]["openai"]["models"][0]["comment_ja"] == "手直し"
    moved = normalize_model_settings({**stored, "model_catalog_version": "2.5.0"})
    assert moved["providers"]["openai"]["models"][0]["comment_ja"] == catalog_models("openai")["gpt-6.2-sol"]["comment_ja"]


def test_the_chatgpt_plan_is_kept_in_the_same_format():
    catalog = catalog_models("chatgpt")
    assert len(catalog) == 10 and set(chatgpt_assessments(default_model_settings())) == set(catalog)
    model_id = "gpt-6-luna"
    saved = update_model_settings(default_model_settings(), {"providers": {"chatgpt": {"models": [
        {"id": model_id, "label": "GPT-6-Luna", "comment_ja": "手直し"}]}}})
    assessment = chatgpt_assessments(saved)[model_id]
    assert assessment["comment_ja"] == "手直し"
    older_client = update_model_settings(default_model_settings(), {"chatgpt_models": [
        {"id": model_id, "label": "GPT-6-Luna", "comment_ja": "古い形"}]})
    assert chatgpt_assessments(older_client)[model_id]["comment_ja"] == "古い形"
    # Once the catalog changes, the administrator's change gives way to the catalog's assessment.
    expected = chatgpt_assessments(default_model_settings())[model_id]
    assert chatgpt_assessments({**saved, "model_catalog_version": "2.5.0"})[model_id] == expected


def test_every_listed_model_carries_its_labels_its_fold_and_the_old_marks():
    stored = {"model_catalog_version": "2.5.0", "providers": {"openai": {"models": [
        {"id": "gpt-6.2-sol", "label": "gpt-6.2-sol"}, {"id": "gpt-4o", "label": "gpt-4o"}, {"id": "brand-new", "label": "brand-new"}]}}}
    openai = next(group for group in model_provider_catalog(stored) if group["id"] == "openai")
    shown = {model["id"]: model for model in openai["models"]}
    assert (shown["gpt-6.2-sol"]["labels"], shown["gpt-6.2-sol"]["fold"]) == (["measured"], None)
    assert (shown["gpt-4o"]["labels"], shown["gpt-4o"]["fold"]) == (["unmeasured"], None)
    assert (shown["brand-new"]["labels"], shown["brand-new"]["fold"]) == (["unmeasured"], None)
    # Only the end of life folds; the paid-plan mark is a badge and the model stays in the list.
    marked = {"model_catalog_version": MODEL_CONFIG_VERSION, "providers": {"openai": {"models": [
        {"id": "retired", "label": "retired", "eol": True}, {"id": "paid", "label": "paid", "requires_subscription": True}]}}}
    group = next(group for group in model_provider_catalog(marked) if group["id"] == "openai")
    shown = {model["id"]: model for model in group["models"]}
    assert (shown["retired"]["labels"], shown["retired"]["fold"]) == (["unmeasured", "eol"], "eol")
    assert (shown["paid"]["labels"], shown["paid"]["fold"]) == (["subscription", "unmeasured"], None)


def test_a_model_first_met_in_a_fetched_list_takes_what_the_catalog_knows(monkeypatch):
    saved = {}

    class Store:
        def get_model_settings(self):
            return default_model_settings()

        def update_model_settings(self, settings):
            saved.update(settings)
            return settings

        def change_model_settings(self, change):
            return self.update_model_settings(change(self.get_model_settings()))

    monkeypatch.setattr(settings_routes, "_db", Store())
    monkeypatch.setattr(settings_routes, "_fetch_provider_model_list",
                        lambda provider_id, current: [{"id": "gpt-6.2-sol", "label": "gpt-6.2-sol"}, {"id": "dall-e-3", "label": "dall-e-3"}])
    settings_routes.api_settings_fetch_provider_models("openai")
    fetched = {model["id"]: model for model in saved["providers"]["openai"]["models"]}
    catalog = catalog_models("openai")
    assert fetched["gpt-6.2-sol"]["comment_ja"] == catalog["gpt-6.2-sol"]["comment_ja"]
    # Listed again means offered: the catalog's end-of-life mark is not taken.
    assert not fetched["dall-e-3"].get("eol")


