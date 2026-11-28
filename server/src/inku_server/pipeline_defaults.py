"""Installation defaults for the shared pipeline, separate from core semantics."""

from __future__ import annotations

import json
import os
from copy import deepcopy

from .color_catalogs import render_color_map_for_catalog
from .saved_work import shipping_defaults, shipping_rule
from .pipeline_candidate import PipelineBinding, _bytes
from .plugins.system.canvas_aspect import CANVAS_BASE_PX


# New works use the adopted structural bounds. Existing saved configurations
# retain their own bounds, just as they retain the four older render limits.
ADDITIONAL_RESOURCE_LIMITS = shipping_defaults()["limits"]["structural"]


# The pipeline worker pool: threads that perform effects, executions kept
# resident, and effects one drain may advance. A manifest may replace these.
HOST_LIMITS = shipping_defaults()["host_limits"]


def _defaults_with_environment() -> dict:
    fields = {
        "INKU_LLM_RETRY_ATTEMPTS": ("retry_attempts", int),
        "INKU_LLM_RETRY_BASE_DELAY": ("retry_base_delay_seconds", float),
        "INKU_LLM_REQUEST_TIMEOUT_SECONDS": ("request_timeout_seconds", float),
        "INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS": ("stage1_attempt_timeout_seconds", float),
        "INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS": ("stage1_total_timeout_seconds", float),
        "INKU_IMAGE_DDL_MAX_TOKENS": ("image_ddl_max_tokens", int),
    }
    overrides = {key: convert(os.environ[name]) for name, (key, convert) in fields.items() if name in os.environ}
    return shipping_rule({"action": "pipeline_defaults", "overrides": overrides})


def default_manifest(binding: PipelineBinding) -> dict:
    defaults = _defaults_with_environment()
    registry = binding.canvas_registry
    palette = json.loads(binding.resolve_palette(_bytes({
        "color_map": render_color_map_for_catalog("default"), "catalog_id": "default",
        "render_seed": None, "background": "white",
    })))
    budget = {"maximum": {
        **defaults["limits"]["structural"],
        **{budget: defaults["limits"]["defaults"][field]
           for budget, field in defaults["limits"]["budget_mapping"].items()},
    }}
    return {
        "schema": "inku.pipeline-host.v1",
        "pipeline": {
            "envelope_limits": deepcopy(defaults["envelope_limits"]),
            "language": "en",
            "compiler": {
                "host": {"canvas_format_id": "square", "canvas_format_registry_id": registry["registry"]["schema"],
                         "canvas_format_registry_digest": registry["digest"], "resolved_catalog_id": "default",
                         "catalog_mode": "default", "background": "white", "palette": palette},
                "composition_seed": None,
                "macro_expansion_limits": deepcopy(defaults["macro_expansion_limits"]),
                "error_policy": "omit_and_continue",
                "hard_resource_policy": {"identity": "installation-default.v1", "budget": deepcopy(budget)},
                "operational_resource_budget": deepcopy(budget),
            },
            "definitions": [], "macro_summaries": [], "catalogs": [],
            "prompt_limits": deepcopy(defaults["prompt_limits"]),
            "catalog_retry": deepcopy(defaults["retry"]["catalog"]),
            "stage1_retry": deepcopy(defaults["retry"]["stage1"]),
            "hole_retry": deepcopy(defaults["retry"]["hole"]),
            "sketch_retry": deepcopy(defaults["retry"]["sketch"]),
            "composition_retry": deepcopy(defaults["retry"]["composition"]),
            "laws_retry": deepcopy(defaults["retry"]["laws"]),
            "colors_retry": deepcopy(defaults["retry"]["colors"]),
            # Place the layers whose place the description does not state, from a
            # reading of the description (COMPOSITION-PRODUCT-DESIGN).
            "composition": {"read": True},
            # Then lay the laws a reader chooses for the composed plan, printed in
            # numbers before the commit (SPEC 12.6.4).
            "laws": {},
            # Then the color laws a reader chooses for the document the laws
            # left (SPEC 12.6.5), a default since 2026-10-20. The run's render
            # seed is added when it starts.
            "colors": {},
        },
        "render": {
            "options": {"canvas": {"width": CANVAS_BASE_PX, "height": CANVAS_BASE_PX}, "svg_profile": "display"},
            "clip": deepcopy(defaults["clip"]),
        },
        "provider": {"stage1_model": "nvidia:google/gemma-4-31b-it", "stage2_model": "nvidia:google/gemma-4-31b-it",
                     **deepcopy(defaults["answer_tokens"])},
        "host_limits": deepcopy(defaults["host_limits"]),
    }
