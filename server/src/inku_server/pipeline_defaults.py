"""Installation defaults for the shared pipeline, separate from core semantics."""

from __future__ import annotations

import json
import os
from copy import deepcopy

from .color_catalogs import render_color_map_for_catalog
from .saved_work import shipping_defaults, shipping_rule
from .pipeline_candidate import PipelineBinding, _bytes


# New works use the adopted structural bounds. Existing saved configurations
# retain their own bounds, just as they retain the four older render limits.
ADDITIONAL_RESOURCE_LIMITS = shipping_defaults()["limits"]["structural"]


# The pipeline worker pool: threads that perform effects, executions kept
# resident, and effects one drain may advance. A manifest may replace these.
HOST_LIMITS = shipping_defaults()["host_limits"]


def environment_overrides() -> dict:
    fields = {
        "INKU_LLM_RETRY_ATTEMPTS": ("retry_attempts", int),
        "INKU_LLM_RETRY_BASE_DELAY": ("retry_base_delay_seconds", float),
        "INKU_LLM_REQUEST_TIMEOUT_SECONDS": ("request_timeout_seconds", float),
        "INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS": ("stage1_attempt_timeout_seconds", float),
        "INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS": ("stage1_total_timeout_seconds", float),
        "INKU_IMAGE_DDL_MAX_TOKENS": ("image_ddl_max_tokens", int),
    }
    overrides = {key: convert(os.environ[name]) for name, (key, convert) in fields.items() if name in os.environ}
    return overrides


def _defaults_with_environment() -> dict:
    return shipping_rule({"action": "pipeline_defaults", "overrides": environment_overrides()})


def default_manifest(binding: PipelineBinding) -> dict:
    defaults = _defaults_with_environment()
    answer = shipping_rule({
        "action": "pipeline_manifest", "kind": "description", "language": "en",
        "catalog": {"id": "default", "mode": "fixed"}, "render_seed": "0",
        "composition_read": True, "route": "stages", "reads_images": False,
        "overrides": environment_overrides(),
    })
    pipeline = answer["config"]
    # The installation template precedes choosing a work seed and limits.
    pipeline["colors"] = {}
    pipeline["compiler"]["composition_seed"] = None
    pipeline["compiler"]["hard_resource_policy"]["identity"] = "installation-default.v1"
    pipeline["compiler"]["host"]["palette"] = json.loads(binding.resolve_palette(_bytes({
        "color_map": render_color_map_for_catalog("default"), "catalog_id": "default",
        "render_seed": None, "background": "white",
    })))
    return {
        "schema": "inku.pipeline-host.v1",
        "pipeline": pipeline,
        "render": answer["render"],
        "provider": {
            "stage1_model": "nvidia:google/gemma-4-31b-it",
            "stage2_model": "nvidia:google/gemma-4-31b-it",
            **deepcopy(defaults["answer_tokens"]),
        },
        "host_limits": deepcopy(defaults["host_limits"]),
    }
