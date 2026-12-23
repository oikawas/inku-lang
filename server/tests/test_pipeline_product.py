"""Actual core compilation to normal history projection, without SVG execution."""

import json
from types import SimpleNamespace

import pytest
from pydantic import ValidationError
from sqlalchemy import create_engine, func, select
from sqlalchemy.orm import sessionmaker

from inku_server.persistence.schema import (
    Base,
    HistoryRow,
    PipelineHistoryLinkRow,
    UserAccountRow,
)
from inku_server.persistence.variation_authority import VariationAuthorityStore
from inku_server.pipeline_candidate import CandidateExecution, CandidateHostError, PipelineBinding
from inku_server.pipeline_defaults import ADDITIONAL_RESOURCE_LIMITS, default_manifest
from inku_server.pipeline_product import ProductPipelineEffects, RunOptions, _apply_developer_options


def test_parent_models_are_read_from_the_visible_history_row(tmp_path, monkeypatch):
    from inku_server import db
    from inku_server.persistence.schema import HistoryAclRow, LineageNodeRow
    from inku_server.pipeline_product import _parent_models_unrecorded

    engine = create_engine(f"sqlite:///{tmp_path / 'parent-models.db'}")
    Base.metadata.create_all(engine)
    factory = sessionmaker(bind=engine)
    monkeypatch.setattr(db, "SessionLocal", factory)
    monkeypatch.setattr(db, "_actor_of", lambda owner: {"id": owner, "permission_groups": [], "group_id": None})
    with factory.begin() as session:
        for ident, first, second in (("none", None, None), ("one", "model", None), ("blank", "", None)):
            session.add(HistoryRow(id=ident, user_id="author", at=1, input="test data", score="{}", svg="",
                                   stage1_model=first, stage2_model=second))
            session.add(LineageNodeRow(id=f"node-{ident}", user_id="author", history_id=ident,
                                       state="active", at=1, root_node_id=f"node-{ident}"))
        session.add(HistoryAclRow(id="grant", history_id="none", subject_type="user", subject_id="guest",
                                  permission="read", at=1))
    assert _parent_models_unrecorded("author", "node-none") is True
    assert _parent_models_unrecorded("guest", "node-none") is True
    assert _parent_models_unrecorded("other", "node-none") is False
    assert _parent_models_unrecorded("author", "node-one") is False
    assert _parent_models_unrecorded("author", "node-blank") is False
    assert _parent_models_unrecorded("author", "missing") is False
    engine.dispose()


def test_history_usage_flags_report_prior_sends_and_the_actual_parent(monkeypatch):
    from inku_server import pipeline_product

    monkeypatch.setattr(pipeline_product, "_parent_models_unrecorded", lambda owner, node: node == "unrecorded")
    flags = pipeline_product._history_usage_flags
    assert flags("author", None, {}) == {"earlier_sends": False}
    assert flags("author", None, {"earlier_sends": True, "parent_models_unrecorded": True}) == {
        "earlier_sends": True, "parent_models_unrecorded": True}
    assert flags("author", "unrecorded", {}) == {"earlier_sends": False, "parent_models_unrecorded": True}
    assert flags("author", "recorded", {"parent_models_unrecorded": True}) == {
        "earlier_sends": False, "parent_models_unrecorded": False}


def test_stage1_default_budget_is_separate_from_legacy_request_timeout(
    monkeypatch,
):
    monkeypatch.setenv("INKU_LLM_REQUEST_TIMEOUT_SECONDS", "17")
    monkeypatch.delenv("INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS", raising=False)
    monkeypatch.delenv("INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS", raising=False)
    manifest = default_manifest(PipelineBinding())

    assert manifest["pipeline"]["catalog_retry"] == {
        "max_attempts": 4,
        "attempt_timeout_ms": "17000",
        "total_timeout_ms": "17000",
        "retry_delay_ms": "2000",
    }
    assert manifest["pipeline"]["hole_retry"] == manifest["pipeline"][
        "catalog_retry"
    ]
    assert manifest["pipeline"]["stage1_retry"] == {
        "max_attempts": 4,
        "attempt_timeout_ms": "300000",
        "total_timeout_ms": "540000",
        "retry_delay_ms": "2000",
    }
    for name in ("sketch_retry", "composition_retry", "laws_retry", "colors_retry"):
        assert manifest["pipeline"][name] == manifest["pipeline"]["stage1_retry"]
        assert manifest["pipeline"][name] is not manifest["pipeline"]["stage1_retry"]


def test_reading_budgets_follow_custom_stage1_environment(monkeypatch):
    monkeypatch.setenv("INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS", "321")
    monkeypatch.setenv("INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS", "654")
    config = default_manifest(PipelineBinding())["pipeline"]
    for name in ("sketch_retry", "composition_retry", "laws_retry", "colors_retry"):
        assert config[name] == config["stage1_retry"]
        assert config[name]["attempt_timeout_ms"] == "321000"
        assert config[name]["total_timeout_ms"] == "654000"
    _apply_developer_options(config, {"developer_disable_llm_retries": True}, developer_mode=True)
    assert all(config[name]["max_attempts"] == 1 for name in (
        "catalog_retry", "stage1_retry", "hole_retry", "sketch_retry", "composition_retry", "laws_retry", "colors_retry"))


def test_shipping_defaults_apply_all_environment_overrides(monkeypatch):
    for name, value in {
        "INKU_LLM_RETRY_ATTEMPTS": "7", "INKU_LLM_RETRY_BASE_DELAY": "0.5",
        "INKU_LLM_REQUEST_TIMEOUT_SECONDS": "30", "INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS": "200.5",
        "INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS": "400", "INKU_IMAGE_DDL_MAX_TOKENS": "4096",
    }.items():
        monkeypatch.setenv(name, value)
    manifest = default_manifest(PipelineBinding())
    assert manifest["pipeline"]["catalog_retry"] == {
        "max_attempts": 7, "attempt_timeout_ms": "30000", "total_timeout_ms": "30000", "retry_delay_ms": "500"}
    assert manifest["pipeline"]["stage1_retry"] == {
        "max_attempts": 7, "attempt_timeout_ms": "200500", "total_timeout_ms": "400000", "retry_delay_ms": "500"}
    assert manifest["provider"]["image_max_tokens"] == 4096
    monkeypatch.setenv("INKU_LLM_RETRY_ATTEMPTS", "not-a-number")
    with pytest.raises(ValueError):
        default_manifest(PipelineBinding())


def test_developer_retry_opt_in_does_not_change_the_normal_default():
    config = {
        name: {"max_attempts": 4}
        for name in ("catalog_retry", "stage1_retry", "hole_retry")
    }
    _apply_developer_options(config, {"developer_disable_llm_retries": True}, developer_mode=True)
    assert [config[name]["max_attempts"] for name in (
        "catalog_retry", "stage1_retry", "hole_retry",
    )] == [1, 1, 1]
    normal = {
        name: {"max_attempts": 4}
        for name in ("catalog_retry", "stage1_retry", "hole_retry")
    }
    _apply_developer_options(normal, {}, developer_mode=False)
    assert [normal[name]["max_attempts"] for name in normal] == [4, 4, 4]
    with pytest.raises(CandidateHostError, match="developer_mode_required"):
        _apply_developer_options(normal, {"developer_capture_provider_io": True}, developer_mode=False)
    # The option that adds the color stage to a run without one asks for developer mode.
    with pytest.raises(CandidateHostError, match="developer_mode_required"):
        _apply_developer_options(normal, {"developer_colors_stage": True}, developer_mode=False)
    assert "colors" not in normal
    with pytest.raises(ValidationError):
        RunOptions.model_validate({"developer_disable_llm_retries": "true"})


def test_stage1_timeout_retries_inside_total_budget_then_stops(
    tmp_path, monkeypatch
):
    binding = PipelineBinding()
    config = default_manifest(binding)["pipeline"]
    engine = create_engine(f"sqlite:///{tmp_path / 'stage1-budget.db'}")
    store = VariationAuthorityStore(engine)
    calls: list[tuple[int, int]] = []

    def provider(action):
        calls.append(
            (
                int(action["identity"]["attempt"]),
                int(action["timeout_ms"]),
            )
        )
        return {
            "tag": "provider_failed",
            "identity": action["identity"],
            "failure": "transport_timeout",
            "elapsed_ms": action["timeout_ms"],
        }

    monkeypatch.setattr("inku_server.pipeline_candidate.time.sleep", lambda _delay: None)
    run = CandidateExecution(
        binding,
        store,
        owner_id="author",
        config=config,
        provider=provider,
    )
    run.start_new(
        {
            "tag": "description",
            "description": "One quiet black circle",
            "auto_catalog": False,
        }
    )

    run.run_effect()
    retry = run.snapshot()["action"]
    assert retry["identity"]["attempt"] == 2
    assert retry["timeout_ms"] == "238000"
    run.run_effect()

    assert calls == [(1, 300000), (2, 238000)]
    assert run.view()["phase"] == {"tag": "failed", "reason": "stage1_failed"}
    assert run.view()["busy"] is False
    engine.dispose()


def test_provider_failure_diagnostic_is_cleared_by_success(monkeypatch):
    from inku_server import db, pipeline_product

    binding = PipelineBinding()
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    context = {
        "host_options": {
            "stage1_model": "fixture:stage1",
            "stage2_model": "fixture:stage2",
        },
        "metrics": {},
    }
    results = [
        {
            "tag": "provider_failed",
            "failure": "provider_rejected",
            "elapsed_ms": "300000",
        },
        {
            "tag": "normalized_ddl_generated",
            "response": json.dumps({"normalized_ddl": "one black circle"}),
            "elapsed_ms": "11",
        },
    ]

    class FixtureProvider:
        def __init__(self, _options, **_kwargs):
            self.failure_detail = None

        def __call__(self, action):
            result = results.pop(0)
            if result["tag"] == "provider_failed":
                self.failure_detail = "credentials_unavailable"
            return {**result, "identity": action["identity"]}

    monkeypatch.setattr(db, "get_model_settings", lambda: {})
    monkeypatch.setattr(pipeline_product, "SingleAttemptProvider", FixtureProvider)
    perform = effects.provider_for("author", context)
    action = {
        "tag": "generate_normalized_ddl",
        "identity": {
            "action_id": "action-1",
            "attempt": 1,
            "request_digest": "request-1",
        },
    }

    perform(action)
    assert context["provider_usage"]["stage1"]["sends"] == 1
    assert context["provider_failure"] == {
        "failure": "provider_rejected",
        "stage": "stage1",
        "attempt": 1,
        "elapsed_ms": 300000,
        "detail": "credentials_unavailable",
    }
    perform(
        {
            **action,
            "identity": {
                **action["identity"],
                "action_id": "action-2",
                "attempt": 2,
            },
        }
    )
    assert "provider_failure" not in context
    assert context["provider_usage"]["stage1"]["sends"] == 2
    assert context["metrics"] == {"stage1": 300011}


def test_a_cut_answer_is_relayed_to_the_core_and_its_reduced_retry_recorded(monkeypatch):
    # 2026-11-27: the host names no cut; it relays the core's reading to the
    # core, and records the retry the core marked for reduced thinking.
    from inku_server import db, pipeline_product

    monkeypatch.delenv("INKU_IMAGE_DDL_MAX_TOKENS", raising=False)
    binding = PipelineBinding()
    manifest = default_manifest(binding)
    assert manifest["provider"]["image_max_tokens"] == 16384
    effects = ProductPipelineEffects(binding, manifest)
    context = {"host_options": {"stage1_model": "fixture:stage1", "stage2_model": "fixture:stage2"}, "metrics": {}}
    read = {"schema": "inku.provider-wire.v1", "outcome": "cut", "cut": {"stop_reason": "max_tokens"}}
    results = [read, None]
    budgets = []

    class FixtureProvider:
        def __init__(self, options, **_kwargs):
            budgets.append(options.max_tokens)
            self.failure_detail = None

        def __call__(self, action):
            cut = results.pop(0)
            self.thinking_sent = {"fields": ([{"param": "output_config.effort", "value": "low"}]
                                             if action.get("thinking") == "reduced" else []), "default": "adaptive"}
            if cut is None:
                return {"tag": "description_ddl_written", "identity": action["identity"], "response": "{}", "elapsed_ms": "5"}
            return {"tag": "provider_failed", "identity": action["identity"], "failure": "malformed_payload",
                    "elapsed_ms": "7", "read": cut}

    monkeypatch.setattr(db, "get_model_settings", lambda: {})
    monkeypatch.setattr(pipeline_product, "SingleAttemptProvider", FixtureProvider)
    perform = effects.provider_for("author", context)
    identity = {"action_id": "a", "attempt": 1, "request_digest": "r"}

    failed = perform({"tag": "write_description_ddl", "identity": identity})
    assert failed["read"] == read
    assert context["provider_failure"] == {"failure": "malformed_payload", "stage": "read_and_draw", "attempt": 1,
                                           "elapsed_ms": 7}
    perform({"tag": "write_description_ddl", "identity": {**identity, "attempt": 2}, "thinking": "reduced"})
    assert "provider_failure" not in context
    assert [send.get("thinking") for send in context["provider_sends"]] == [None, "reduced"]
    assert [send["thinking_sent"] for send in context["provider_sends"]] == [
        {"fields": [], "default": "adaptive"},
        {"fields": [{"param": "output_config.effort", "value": "low"}], "default": "adaptive"},
    ]
    assert context["provider_usage"]["read_and_draw"]["thinking_sent"] == ["default:adaptive", "output_config.effort=low"]
    assert budgets == [16384, 16384]


def test_bundled_macro_enters_new_work_with_localized_summary_and_saved_lock(tmp_path, monkeypatch):
    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'bundled-macro.db'}")
    Base.metadata.create_all(engine)
    from inku_server import db

    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    source = "｛青葉｝。"
    config, context = effects.prepare("author", "direct_ddl", source,
        {"instruction_lang": "ja", "catalog_id": "default", "composition_seed": 17, "render_seed": 77,
         "stage1_model": "nvidia:poolside/laguna-xs-2.1"}, None)
    assert len(config["definitions"]) == 7
    assert config["language"] == "ja"
    assert any("青葉" in summary for summary in config["macro_summaries"])
    omissions = context["macro_catalog"]["diagnostics"]
    assert omissions == []
    context.update(description="", committed_description="", derivation_kind="new")
    store = VariationAuthorityStore(engine)
    run = CandidateExecution(binding, store, owner_id="author", config=config,
        context=context, provider=lambda _action: pytest.fail("complete Macro called a provider"))
    run.start_new({"tag": "direct_ddl", "source": source})
    run.run_effect()
    snapshot = run.snapshot()
    assert snapshot["phase"]["tag"] == "score_ready"
    assert snapshot["document"]["source"] == source
    score = snapshot["delivery"]["score"]
    assert score["version"] == "0.24.0"
    assert score["resource_policy"]
    contacts = [instruction["relation"] for instruction in score["instructions"]
                if (instruction.get("relation") or {}).get("target_path_position") is not None]
    assert 6 <= len(contacts) <= 8
    assert all(relation["target_instruction_index"] == 0 for relation in contacts)
    stored = store.read("author", snapshot["variation_id"])
    assert stored["document"]["macro_locks"]
    engine.dispose()


def test_unsaved_success_exposes_compiler_delivery_and_logs_safe_projection(
    monkeypatch, caplog
):
    from inku_server import db

    monkeypatch.setattr(db, "require_background_write", lambda: None)

    effects = object.__new__(ProductPipelineEffects)
    effects.binding = SimpleNamespace(canvas_registry={
        "registry": {"formats": [{"id": "square", "width_units": 1, "height_units": 1}]}
    })
    monkeypatch.setattr(db, "render_hash_for_item", lambda _item: "a" * 64)
    monkeypatch.setattr(db, "render_hash_short", lambda digest: digest[:12])
    source = "raw DDL must not enter the log"
    snapshot = {
        "execution_id": "execution-1",
        "variation_id": "variation-1",
        "authority": {"revision": "1"},
        "document": {"source": source},
        "delivery": {
            "score": {"version": "0.10.0", "instructions": []},
            "source_digest": "b" * 64,
            "outcome": "complete_with_omissions",
            "compiler_options": {
                "host": {"resolved_catalog_id": "default"},
                "composition_seed": None,
                "operational_resource_budget": {"maximum": {
                    "primitive_marks": 1,
                    "maximum_per_template_primitive_marks": 1,
                    "maximum_resolved_count": 1,
                    "object_templates": 1,
                }},
            },
            "upstream_diagnostics": [{
                "issue_kind": "blocking_diagnostic",
                "issue_id": "compiler-issue:0",
                "reason": "provider raw response",
                "span": {"start": 0, "end": 7},
                "owner": {"credential": "secret-value"},
                "target": "provider raw response",
                "disposition": {"kind": "omitted"},
            }],
            "downstream_diagnostics": [{
                "reason": {"type": "unbound_macro_caller_meaning", "value": "provider raw response"},
                "owner": {"credential": "secret-value"},
                "disposition": {"kind": "omitted", "unit": {
                    "kind": "macro_caller_field", "field": "action",
                    "source_instruction_index": 0, "invocation_ordinal": "0",
                }},
            }],
            "resource_omissions": [{
                "owner": {"kind": "source_instruction", "value": {"source_instruction_index": 0}},
                "cause": {
                    "owner": {"kind": "object", "value": {"kind": "source_instruction", "instruction_index": 0}},
                    "reason": {"kind": "budget_exceeded", "value": {
                        "authority": "hard_policy",
                        "dimension": "maximum_per_template_primitive_marks",
                        "required": 300,
                        "maximum": 240,
                    }},
                },
                "partial_execution": {"requested_count": 300, "executed_count": 240},
            }],
            "relation_omissions": [],
        },
    }
    context = {
        "committed_description": "private description",
        "host_options": {
            "stage1_model": "fixture:stage1",
            "stage2_model": "fixture:stage2",
            "render_seed": "71",
            "instruction_lang": "auto",
            "instruction_lang_resolved": "en",
            "catalog_mode": "fixed",
            "save_history": False,
            "count_generation": False,
        },
        "performance_options": {
            "canvas_aspect_id": "square",
            "resolved_color_map": {},
            "wild": False,
        },
    }
    render_diagnostics = {"diagnostics": []}
    resource_execution = {"omitted_units": []}
    rendered = {
        "svg": "<svg/>",
        "metadata": {
            "render_engine_id": "default",
            "render_engine_version": "1",
            "execution": render_diagnostics,
            "resource_execution": resource_execution,
        },
    }

    # This log-projection test deliberately uses an incomplete synthetic snapshot.
    # The core boundary is covered separately with complete shared fixtures.
    effects.manifest = {"render": {"clip": {}}}
    context["performance_options"]["canvas"] = {"width": 1, "height": 1}
    def project(_store, *, snapshot, **_kwargs):
        delivery = snapshot["delivery"]
        diagnostics = {key: delivery[key] for key in (
            "upstream_diagnostics", "downstream_diagnostics", "resource_omissions", "relation_omissions")}
        diagnostics.update(render_diagnostics=render_diagnostics, resource_execution=resource_execution,
                           plugin_diagnostics=[])
        # The core's row always names the time of each stage (2026-12-10).
        return {"row_facts": {"compiler_outcome": delivery["outcome"], "pipeline_diagnostics": diagnostics,
                              "elapsed_stage1_ms": 0, "elapsed_stage2_ms": 0}}
    monkeypatch.setattr(VariationAuthorityStore, "build_history_context", project)
    with caplog.at_level("INFO", logger="inku_server.pipeline_product"):
        result = effects.save_result("author", snapshot, context, rendered)

    assert result["compiler_outcome"] == "complete_with_omissions"
    assert result["pipeline_diagnostics"] == {
        "upstream_diagnostics": snapshot["delivery"]["upstream_diagnostics"],
        "downstream_diagnostics": snapshot["delivery"]["downstream_diagnostics"],
        "resource_omissions": snapshot["delivery"]["resource_omissions"],
        "relation_omissions": [],
        "render_diagnostics": render_diagnostics,
        "resource_execution": resource_execution,
        "plugin_diagnostics": [],
    }
    assert "history_id" not in result
    records = [
        record.getMessage()
        for record in caplog.records
        if record.getMessage().startswith("pipeline_compiler_outcome ")
    ]
    assert len(records) == 1
    assert json.loads(records[0].removeprefix("pipeline_compiler_outcome ")) == {
        "execution_id": "execution-1",
        "variation_id": "variation-1",
        "revision": "1",
        "source_digest": "b" * 64,
        "compiler_outcome": "complete_with_omissions",
        "diagnostic_counts": {
            "upstream_diagnostics": 1,
            "downstream_diagnostics": 1,
            "resource_omissions": 1,
            "relation_omissions": 0,
        },
        "diagnostics": [
            {
                "channel": "upstream_diagnostics",
                "kind": "blocking_diagnostic",
                "issue_id": "compiler-issue:0",
                "actual_action": "omitted",
            },
            {
                "channel": "downstream_diagnostics",
                "kind": "unbound_macro_caller_meaning",
                "issue_id": None,
                "actual_action": "omitted",
            },
            {
                "channel": "resource_omissions",
                "kind": "budget_exceeded",
                "issue_id": None,
                "actual_action": "partially_executed",
            },
        ],
    }
    assert source not in records[0]
    assert "provider raw response" not in records[0]
    assert "secret-value" not in records[0]


def test_an_issued_render_seed_survives_a_javascript_number(tmp_path, monkeypatch):
    # The Web reads a work's seed as a JavaScript number and sends it back to
    # redraw. A 63-bit seed came back rounded and drew a different picture.
    import secrets
    from inku_server import db

    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'seed.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(secrets, "randbits", lambda bits: (1 << bits) - 1)
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    _config, context = effects.prepare("author", "direct_ddl", "Nature.青葉。",
                                       {"instruction_lang": "ja", "catalog_id": "default",
                                        "stage1_model": "nvidia:poolside/laguna-xs-2.1"}, None)
    assert context["host_options"]["render_seed"] == str(2**53 - 1)
    engine.dispose()


@pytest.mark.parametrize(
    ("requested", "expected"),
    [
        ({"stage1_model": "fixture:one", "stage2_model": "fixture:two"}, "nvidia:fixture:one"),
        ({"stage2_model": "fixture:two"}, "nvidia:fixture:two"),
    ],
    ids=["two-named-keeps-stage1", "stage2-alone-is-the-one-model"],
)
def test_one_model_draws_both_stages(tmp_path, monkeypatch, requested, expected):
    # 2026-09-30, the author: Stage 1 and Stage 2 no longer take different models.
    from inku_server import db
    from inku_server.api_core import common

    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'models.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    _config, context = effects.prepare("author", "direct_ddl", "Nature.青葉。",
                                       {"instruction_lang": "ja", "catalog_id": "default", **requested}, None)
    assert context["host_options"]["stage1_model"] == expected
    assert context["host_options"]["stage2_model"] == expected
    parent = {"metadata": {"stage1_model": None, "stage2_model": None}, "result": {"lineage_node_id": "parent"}}
    _, child = effects.prepare("author", "direct_ddl", "Nature.青葉。",
                               {"instruction_lang": "ja", "catalog_id": "default", **requested}, parent)
    assert child["host_options"]["stage1_model"] == expected
    assert child["host_options"]["stage2_model"] == expected
    engine.dispose()


@pytest.mark.parametrize("supplied, expected", [({}, False), ({"wild": None}, False), ({"wild": False}, False), ({"wild": True}, True)])
def test_fork_does_not_inherit_the_parent_stroke_limit(tmp_path, monkeypatch, supplied, expected):
    from inku_server import db
    from inku_server.api_core import common

    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'wild.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    parent = {"host_options": {"wild": True}, "metadata": {"render_wild": True}}
    _config, context = effects.prepare("author", "direct_ddl", "Nature.青葉。",
        {"instruction_lang": "ja", "catalog_id": "default", "stage1_model": "fixture:one", **supplied}, parent)
    assert context["host_options"]["wild"] is expected
    engine.dispose()


def test_description_fork_uses_inherited_route_and_composition(tmp_path, monkeypatch):
    from inku_server import db
    from inku_server.api_core import common

    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'inherited.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    parent = {"metadata": {"draw_route": "read_and_draw", "composition_requested": 1},
              "host_options": {"route": "stages", "composition": "off", "sketch_text": "old input",
                               "save_artifacts": False, "count_generation": False}}
    _, context = effects.prepare("author", "description", "A line",
        {"instruction_lang": "en", "stage1_model": "fixture:one", "sketch": "on"}, parent)
    assert context["host_options"]["route"] == "read_and_draw"
    assert context["host_options"]["composition"] == "on"
    assert "sketch_text" not in context["host_options"]
    assert "save_artifacts" not in context["host_options"]
    assert "count_generation" not in context["host_options"]
    assert context["sketch_request"]["mode"] == "on"
    engine.dispose()


@pytest.mark.parametrize(("recorded", "requested", "expected"), [
    ("1", None, "on"),        # a child takes its parent's process words
    ("0", None, "off"),
    (None, None, None),       # a parent drawn before the record: off
    ("1", "off", "off"),      # a request that names them wins
])
def test_description_fork_takes_the_parents_process_words_when_left_out(tmp_path, monkeypatch, recorded, requested,
                                                                       expected):
    """P9 (2026-12-06): only a new work sends the tab's default; a child's request leaves it out."""
    from inku_server import db
    from inku_server.api_core import common

    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'kotei.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    parent = {"metadata": {"draw_route": "read_and_draw", "composition_requested": "0", "kotei_requested": recorded}}
    options = {"instruction_lang": "en", "stage1_model": "fixture:one", **({"kotei": requested} if requested else {})}
    config, context = effects.prepare("author", "description", "A line", options, parent)
    assert context["host_options"].get("kotei") == expected
    assert config["description_ddl"].get("kotei", False) is (expected == "on")
    engine.dispose()


def test_description_fork_accepts_a_parent_without_a_result(tmp_path, monkeypatch):
    from inku_server import db
    from inku_server.api_core import common
    from inku_server.pipeline_api import PipelineService, pipeline_router
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'no-result.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    service = PipelineService.__new__(PipelineService)
    service.store = SimpleNamespace(read=lambda *_args: {"authority": "present"})
    service.get = lambda *_args: {"execution_id": "old", "variation_id": "parent", "result": None,
        "authority": {"revision": "1", "authority": "description_authoritative"}, "description": "A line"}
    source_config = default_manifest(binding)["pipeline"]
    service.execution = lambda *_args: SimpleNamespace(config=source_config, context={},
                                                        snapshot=lambda: {"config": source_config})
    def start(owner, kind, text, **kwargs):
        _, context = effects.prepare(owner, kind, text,
            {"instruction_lang": "en", "stage1_model": "fixture:one"}, kwargs["source_work"])
        assert context["host_options"].get("lineage_parent_node_id") is None
        return {"execution_id": "new"}
    service.start = start
    app = FastAPI()
    app.include_router(pipeline_router(service, lambda: {"id": "author"}))
    response = TestClient(app).post("/api/pipeline/variations/parent/fork-description",
        json={"expected_revision": "1", "description": "A line"})
    assert response.status_code == 200 and response.json()["execution_id"] == "new"
    engine.dispose()


def test_compact_delivery_preserves_authority_in_normal_history(tmp_path, monkeypatch, caplog):
    from inku_server import db
    from inku_server.api_core import rendering, thumbnails
    from inku_server.api_core.models import HistoryItem

    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'normal-history.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(rendering, "_submit_history_artifact_save", lambda _item: None)
    monkeypatch.setattr(thumbnails, "submit_thumbnail_build", lambda _item: None)
    with engine.begin() as connection:
        connection.execute(UserAccountRow.__table__.insert().values(
            id="author", username="author", email="author@example.test",
            password_hash="unused", role="user", at=1,
        ))
    manifest = default_manifest(binding)
    manifest["pipeline"]["definitions"] = [{
        "schema": "inku.macro-definition.v1", "namespace": "Example", "heading": "Circle",
        "version": "1.0.0", "parameters": {}, "components": {}, "body": [{
            "op": "emit", "binding": None, "fields": {
                "shape": {"expr": "semantic_ref", "category": "shape", "id": "circle"},
                "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
                "color": {"expr": "semantic_ref", "category": "color", "id": "black"},
                "position_x": {"expr": "exact_decimal", "value": "0.5"},
                "position_y": {"expr": "exact_decimal", "value": "0.5"},
                "count": {"expr": "integer", "value": 1},
            },
        }],
    }]
    manifest["pipeline"]["macro_summaries"] = ["A black circle at the center"]
    effects = ProductPipelineEffects(binding, manifest)
    source = "｛Circle｝。"
    legacy_parent = db.add_item({
        "id": "legacy-parent", "user_id": "author", "at": 1,
        "input": "Old description", "ddl": "Example.Circle.", "ddl_source_origin": "legacy_expanded",
        "score": {}, "svg": "<svg id='old-parent'/>", "title": "Parent title", "note": "test data",
        "image_provenance": "a parent photo",
    })
    options, context = effects.prepare("author", "direct_ddl", source,
                                       {"canvas_aspect": "hd_monitor", "render_seed": "71",
                                        "stage1_model": "nvidia:poolside/laguna-xs-2.1"}, None)
    context.update(description="Old description", committed_description="Old description",
                   derivation_kind="legacy_ddl_fork", parent_legacy_history_id=legacy_parent["id"])
    # Exercise the saved description execution's requested choices through the
    # real history writer without sending a request to a model.
    context.update(input_kind="description", sketch_request={"mode": "on"})
    context["host_options"].update(route="read_and_draw", composition="on")
    assert options["definitions"][0]["heading"] == "Circle"
    lock = context["macro_catalog"]["definition_locks"][0]
    assert lock["qualified_name"] == "Example.Circle"
    assert lock["version"] == "1.0.0"
    assert len(lock["digest"]) == 64
    maximum = options["compiler"]["hard_resource_policy"]["budget"]["maximum"]
    assert {key: maximum[key] for key in ADDITIONAL_RESOURCE_LIMITS} == {
        "logical_objects": 4096, "template_nodes": 128, "anchor_instances": 4096,
        "transform_instances": 4096, "placement_instances": 64, "fill_instances": 64,
    }
    assert maximum["primitive_marks"] == 400
    assert maximum["maximum_per_template_primitive_marks"] == 240
    assert maximum["maximum_resolved_count"] == 2000
    assert maximum["object_templates"] == 64
    saved = effects.settings.config_for("author", {"saved_config": options})
    saved["compiler"]["hard_resource_policy"]["budget"]["maximum"]["logical_objects"] = 257
    restored = effects.settings.config_for("author", {"saved_config": saved})
    assert restored == saved
    assert options["compiler"]["hard_resource_policy"]["budget"]["maximum"]["logical_objects"] == 4096
    store = VariationAuthorityStore(engine)
    run = CandidateExecution(binding, store, owner_id="author", config=options,
                             context=context, provider=lambda _action: pytest.fail("complete DDL called a provider"))
    run.start_new({"tag": "direct_ddl", "source": source})
    run.run_effect()
    snapshot = run.snapshot()
    assert snapshot["phase"]["tag"] == "score_ready"
    assert snapshot["delivery"]["score"]["version"] == "0.10.0"
    render = effects.render_options(snapshot, run.context, {"tag": "perform"})
    assert render["options"]["canvas"] == {"width": 1778, "height": 1000}
    # Only history projection is exercised here. Native SVG execution belongs
    # to the Linux check, and artifact/thumbnail workers above are disconnected.
    render_diagnostics = {
        "rendered_instruction_indices": [0],
        "omitted_instruction_indices": [],
        "diagnostics": [],
    }
    resource_execution = {
        "demand": {"primitive_marks": 1},
        "omitted_units": [],
        "relation_omissions": [],
    }
    # A host color the core would not draw; it drew the default and went on.
    render_warnings = [{"kind": "invalid_color", "name": "black"}]
    rendered = {"svg": "<svg xmlns='http://www.w3.org/2000/svg'/>",
                "metadata": {"render_engine_id": "default", "render_engine_version": "59",
                             "execution": render_diagnostics,
                             "resource_execution": resource_execution,
                             "render_warnings": render_warnings}}
    expected_diagnostics = {
        "upstream_diagnostics": snapshot["delivery"]["upstream_diagnostics"],
        "downstream_diagnostics": snapshot["delivery"]["downstream_diagnostics"],
        "resource_omissions": snapshot["delivery"]["resource_omissions"],
        "relation_omissions": snapshot["delivery"]["relation_omissions"],
        "render_diagnostics": render_diagnostics,
        "resource_execution": resource_execution,
        "render_warnings": render_warnings,
        "plugin_diagnostics": [],
    }
    from inku_server.persistence.schema import LineageNodeRow
    with db.SessionLocal() as session:
        before = (session.query(HistoryRow).count(), session.query(LineageNodeRow).count(),
                  session.get(UserAccountRow, "author").image_generation_count)
    with monkeypatch.context() as failing:
        def refuse_link(*args, **kwargs):
            raise RuntimeError("link failed")
        failing.setattr(VariationAuthorityStore, "link_history", refuse_link)
        with pytest.raises(RuntimeError, match="link failed"):
            effects.save_result("author", snapshot, run.context, rendered)
    with db.SessionLocal() as session:
        assert (session.query(HistoryRow).count(), session.query(LineageNodeRow).count(),
                session.get(UserAccountRow, "author").image_generation_count) == before
    with monkeypatch.context() as no_host_hash:
        no_host_hash.setattr(db, "render_hash_for_item", lambda _item: pytest.fail("host recomputed saved hash"))
        original_build = VariationAuthorityStore.build_history_context
        def core_with_null_models(store, **kwargs):
            answer = original_build(store, **kwargs)
            if kwargs.get("row_input") is not None:
                assert kwargs["row_input"]["parent_models_unrecorded"] is True
                assert kwargs["row_input"]["earlier_sends"] is False
                answer["row_facts"]["stage1_model"] = None
                answer["row_facts"]["stage2_model"] = None
            return answer
        no_host_hash.setattr(VariationAuthorityStore, "build_history_context", core_with_null_models)
        original_add = db.add_item
        def save_without_language(item, **kwargs):
            return original_add({**item, "instruction_lang_requested": None, "instruction_lang_resolved": None,
                                 "note": "test data"}, **kwargs)
        no_host_hash.setattr(db, "add_item", save_without_language)
        result = effects.save_result("author", snapshot, run.context, rendered)
        replay = effects.save_result("author", snapshot, run.context, rendered)
    assert result["history_id"] == replay["history_id"]
    assert result["stage1_model"] is None and result["stage2_model"] is None
    assert result["compiler_outcome"] == snapshot["delivery"]["outcome"]
    assert result["pipeline_diagnostics"] == expected_diagnostics
    assert result["render_warnings"] == render_warnings
    assert "invalid_color" in caplog.text
    item = db.get_items("author", [result["history_id"]])[0]
    assert item["stage1_model"] is None and item["stage2_model"] is None
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from inku_server.api_core.deps import _current_user
    from inku_server.api_core.routers import history as history_routes
    app = FastAPI()
    app.include_router(history_routes.router)
    app.dependency_overrides[_current_user] = lambda: {"id": "author", "permission_groups": []}
    listing = TestClient(app).get("/api/history", params={"model_unrecorded": "true"})
    assert listing.status_code == 200, listing.text
    saved = next(row for row in listing.json()["items"] if row["id"] == result["history_id"])
    assert saved.get("stage1_model") is None and saved.get("stage2_model") is None
    assert item["instruction_lang_resolved"] == "en"
    assert item["draw_options"]["route"] == "read_and_draw"
    assert item["draw_options"]["sketch"] == item["draw_options"]["composition"] == "on"
    assert item["draw_options"] == result["draw_options"]
    assert item["render_hash"] == result["render_hash"] == db.render_hash_for_item(item)
    assert item["title"] == "Parent title"
    linked = store.read_linked_history("author", result["history_id"])
    assert linked.history.metadata["title"] == "Parent title"
    from inku_server.pipeline_api import linked_source_work
    child = linked_source_work(linked, "ddl_edit")
    assert child["image_provenance"] == "a parent photo"
    response = HistoryItem.model_validate(item).model_dump()
    assert response["score"] == snapshot["delivery"]["score"]
    assert response["ddl"] == snapshot["document"]["source"]
    assert response["ddl_source_origin"] is None
    assert "expanded_ddl" not in response
    assert "source_ddl" not in result
    assert response["lineage_parent_node_id"] == legacy_parent["lineage_node_id"]
    assert response["svg"] == rendered["svg"]
    assert response["pipeline_variation_id"] == snapshot["variation_id"]
    assert response["pipeline_revision"] == "1"
    assert response["render_canvas_aspect_id"] == "hd_monitor"
    assert response["render_seed"] == 71
    assert response["pipeline_diagnostics"] == expected_diagnostics
    with engine.begin() as connection:
        connection.execute(
            PipelineHistoryLinkRow.__table__.update()
            .where(PipelineHistoryLinkRow.history_id == result["history_id"])
            .values(fork_context_digest="invalid")
        )
    damaged = db.get_items("author", [result["history_id"]])[0]
    assert damaged["data_warnings"] == ["pipeline_diagnostics_invalid"]
    assert "pipeline_diagnostics" not in damaged
    assert damaged["ddl"] == snapshot["document"]["source"]
    assert damaged["score"] == snapshot["delivery"]["score"]
    assert damaged["svg"] == rendered["svg"]
    assert store.history_link("another", result["history_id"]) is None
    assert store.read("author", snapshot["variation_id"])["authority"]["authority"] == "ddl_authoritative"
    unchanged_parent = db.get_items("author", [legacy_parent["id"]])[0]
    preserved = ("id", "input", "ddl", "ddl_source_origin", "score", "svg", "lineage_node_id")
    assert {key: unchanged_parent[key] for key in preserved} == {key: legacy_parent[key] for key in preserved}
    with engine.connect() as connection:
        assert connection.scalar(select(func.count()).select_from(HistoryRow)) == 2
        assert connection.scalar(select(UserAccountRow.image_generation_count)) == 1
    engine.dispose()


def test_partway_score_replay_routes_preserve_the_symbolic_position(monkeypatch):
    from fastapi import FastAPI, HTTPException
    from fastapi.testclient import TestClient
    from types import SimpleNamespace
    from inku_server.api_core.routers import render as render_routes
    from inku_server import pipeline_runtime

    app = FastAPI()
    app.include_router(render_routes.router)
    app.dependency_overrides[render_routes._current_user] = lambda: {"id": "author"}
    client = TestClient(app)
    score = {"version": "0.13.0", "instructions": [
        {"primitive": "arc"}, {"primitive": "line", "relation": {
            "type": "connected", "target_instruction_index": 0,
            "target_path_position": "interior", "position_authority": "named_movable",
        }},
    ]}
    calls = []

    def replay(owner_id, payload, work):
        calls.append((owner_id, payload, work))
        # Stop at the shared service boundary without producing SVG on the host.
        raise HTTPException(status_code=409, detail="shared replay reached")

    monkeypatch.setattr(pipeline_runtime, "get_service", lambda: SimpleNamespace(replay_for=replay))
    for path in ("/api/render-score", "/api/render-svg"):
        response = client.post(path, json={"score": score, "render_seed": 77})
        assert response.status_code == 409
        assert response.json()["detail"] == "shared replay reached"
    assert len(calls) == 2
    for owner_id, payload, work in calls:
        assert owner_id == "author"
        assert payload["score"] == score
        assert payload["render_seed"] == 77
        assert work is None


def test_a_compact_work_exports_through_the_shared_replay(monkeypatch):
    # Every profile but display redraws the saved work. The plain render
    # refuses a compact Score without its resource policy, so editable, compat
    # and live exports of such a work answered 422 InvalidCompactPerformance.
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from types import SimpleNamespace
    from inku_server.api_core.routers import history as history_routes
    from inku_server import pipeline_runtime

    app = FastAPI()
    app.include_router(history_routes.router)
    app.dependency_overrides[history_routes._current_user] = lambda: {"id": "author"}
    client = TestClient(app)
    work = {"id": "work", "score": {"version": "0.10.0", "instructions": []}, "svg": "<svg/>",
            "render_seed": 77, "composition_seed": 5, "render_wild": True, "catalog_id": "default"}
    monkeypatch.setattr(history_routes._db, "get_items", lambda owner, ids: [work])
    calls = []

    def replay(owner_id, payload, row):
        calls.append((owner_id, payload, row))
        return {"svg": "<svg id='replayed'/>"}

    monkeypatch.setattr(pipeline_runtime, "get_service", lambda: SimpleNamespace(replay_for=replay))
    response = client.get("/api/history/work/svg", params={"profile": "live"})
    assert response.status_code == 200
    assert response.text == "<svg id='replayed'/>"
    [(owner_id, payload, row)] = calls
    assert owner_id == "author"
    assert row is work
    assert payload["svg_profile"] == "live"
    assert (payload["render_seed"], payload["composition_seed"], payload["wild"]) == (77, 5, True)


@pytest.mark.parametrize("version", ["0.10.0", None])
def test_a_watermarked_export_takes_its_render_turn_once(monkeypatch, version):
    # I-776: POST /api/history/export-svg held the account's render turn and
    # then called a renderer that takes the same turn again, so a non-display
    # export waited on itself and answered 503 render_capacity_full after 30 s.
    # Both branches must take the turn exactly once, and render inside it.
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from inku_server.api_core import state
    from inku_server.api_core.routers import history as history_routes
    from inku_server import pipeline_runtime
    from inku_server.watermark import read_watermark
    import inku_server.api  # noqa: F401  -- prepares the test database the plain render reads limits from

    app = FastAPI()
    app.include_router(history_routes.router)
    app.dependency_overrides[history_routes._current_user] = lambda: {"id": "author"}
    client = TestClient(app)
    score = {"instructions": [{"primitive": "line", "from": [0.0, 0.5], "to": [1.0, 0.5]}]}
    if version is not None:
        score["version"] = version
    work = {"id": "work", "score": score, "svg": "<svg/>", "render_seed": 77, "catalog_id": "default"}
    monkeypatch.setattr(history_routes._db, "get_items", lambda owner, ids: [work])
    # Waiting on itself would otherwise take the full 30 s before the 503.
    monkeypatch.setattr(state, "_RENDER_TURN_WAIT_SECONDS", 0.2)
    turns = []
    acquire = state._render_turns.acquire

    def counted(owner, timeout):
        turns.append(owner)
        return acquire(owner, timeout)

    monkeypatch.setattr(state._render_turns, "acquire", counted)
    held = []

    def replay(owner_id, payload, row):
        # The shared replay takes the turn itself, as pipeline_product does.
        with state._render_capacity(owner_id):
            held.append(owner_id in state._render_turns._rendering)
            return {"svg": '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10"><rect/></svg>'}

    monkeypatch.setattr(pipeline_runtime, "get_service", lambda: SimpleNamespace(replay_for=replay))
    response = client.post("/api/history/export-svg", json={"id": "work", "profile": "compat"})
    assert response.status_code == 200, response.text
    assert read_watermark(svg=response.text)["found"] is True
    assert turns == ["author"]
    assert held == ([True] if version is not None else [])
    assert "author" not in state._render_turns._rendering


def test_a_compact_work_saves_through_the_shared_replay(monkeypatch):
    # Saving a refinement option of a compact work answered 422: the save drew
    # its Score through the plain render, which refuses InvalidCompactPerformance.
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from types import SimpleNamespace
    from inku_server.api_core.routers import history as history_routes
    from inku_server import pipeline_runtime

    app = FastAPI()
    app.include_router(history_routes.router)
    app.dependency_overrides[history_routes._current_user] = lambda: {"id": "author"}
    client = TestClient(app)
    score = {"version": "0.10.0", "instructions": [], "resource_policy": {"identity": "kept"}}
    replays, saved = [], []

    def replay(owner_id, payload, work):
        replays.append((owner_id, payload, work))
        return {"svg": "<svg id='replayed'/>", "score": payload["score"], "catalog_id": "default",
                "render_engine_version": "71", "render_seed": payload["render_seed"]}

    def add(**kwargs):
        saved.append(kwargs)
        return {"id": "work", "input": kwargs["input_text"], "score": kwargs["score"], "at": kwargs["at"],
                "ddl": kwargs["ddl"], "ddl_source_origin": kwargs["ddl_source_origin"],
                "svg": kwargs["svg"], **kwargs["render_metadata"]}

    monkeypatch.setattr(pipeline_runtime, "get_service", lambda: SimpleNamespace(replay_for=replay))
    monkeypatch.setattr(history_routes, "_add_history_item", add)
    response = client.post("/api/history", json={
        "input": "a", "score": score, "svg": "<svg/>", "at": 1,
        "ddl": "\u3000", "expanded_ddl": "\nScene: Moon \n",
        "render_seed": "1553303611486672067", "composition_seed": 5, "render_wild": True,
    })
    assert response.status_code == 200, response.text
    assert response.json()["ddl"] == "\nScene: Moon \n"
    assert response.json()["ddl_source_origin"] == "legacy_expanded"
    assert "expanded_ddl" not in response.json()
    [(owner_id, payload, work)] = replays
    assert (owner_id, work) == ("author", None)
    assert (payload["render_seed"], payload["composition_seed"], payload["wild"]) == (1553303611486672067, 5, True)
    [record] = saved
    assert record["score"] == score
    assert record["ddl"] == "\nScene: Moon \n"
    assert record["ddl_source_origin"] == "legacy_expanded"
    assert "expanded_ddl" not in record
    assert record["svg"] == "<svg id='replayed'/>"
    assert record["render_metadata"]["render_engine_version"] == "71"


def test_prepare_reads_model_settings_once_and_core_selects_only_one_catalog(tmp_path, monkeypatch):
    from inku_server import db
    from inku_server.api_core import common

    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'prepare-efficiency.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    reads, palettes = [], []
    get_settings, resolve = db.get_model_settings, binding.resolve_palette
    def read_settings():
        reads.append(1)
        return get_settings()
    def resolve_palette(value):
        palettes.append(json.loads(value)["catalog_id"])
        return resolve(value)
    monkeypatch.setattr(db, "get_model_settings", read_settings)
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    binding.resolve_palette = resolve_palette
    _, context = effects.prepare("author", "direct_ddl", "A line", {
        "catalog_id": "default", "catalog_mode": "fixed", "stage1_model": "fixture:one",
    }, None)
    assert reads == [1]
    assert palettes == []  # Palette resolution moved into the core.
    assert set(context["color_maps"]) == {"default"}
    engine.dispose()
