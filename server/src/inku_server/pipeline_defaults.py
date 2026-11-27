"""Installation defaults for the shared pipeline, separate from core semantics."""

from __future__ import annotations

import json
import os
from copy import deepcopy

from .color_catalogs import render_color_map_for_catalog
from .limits import DEFAULT_LIMITS
from .provider_wire import answer_budget
from .request_timeout import request_timeout_seconds
from .pipeline_candidate import PipelineBinding, _bytes
from .plugins.system.canvas_aspect import CANVAS_BASE_PX


# New works use the adopted structural bounds. Existing saved configurations
# retain their own bounds, just as they retain the four older render limits.
ADDITIONAL_RESOURCE_LIMITS = {
    "logical_objects": 4096,
    "template_nodes": 128,
    "anchor_instances": 4096,
    "transform_instances": 4096,
    "placement_instances": 64,
    "fill_instances": 64,
}


# The pipeline worker pool: threads that perform effects, executions kept
# resident, and effects one drain may advance. A manifest may replace these.
HOST_LIMITS = {"max_workers": 4, "max_effect_steps": 32, "max_retained_runs": 8}


def default_manifest(binding: PipelineBinding) -> dict:
    registry = binding.canvas_registry
    palette = json.loads(binding.resolve_palette(_bytes({
        "color_map": render_color_map_for_catalog("default"), "catalog_id": "default",
        "render_seed": None, "background": "white",
    })))
    budget = {"maximum": {
        **ADDITIONAL_RESOURCE_LIMITS,
        "primitive_marks": DEFAULT_LIMITS.max_expanded_primitives,
        "maximum_per_template_primitive_marks": DEFAULT_LIMITS.max_expanded_per_instruction,
        "maximum_resolved_count": DEFAULT_LIMITS.schema_count_max,
        "object_templates": DEFAULT_LIMITS.max_instructions,
    }}
    # Catalog selection and hole completion retain the existing request bound.
    # Stage 1 has a separate finite budget because its verified models can need
    # longer than one legacy request deadline. Core still owns every retry.
    timeout_ms = max(1, int(request_timeout_seconds() * 1000))
    max_attempts = max(1, int(os.getenv("INKU_LLM_RETRY_ATTEMPTS", "4")))
    retry_delay_ms = max(
        0, int(float(os.getenv("INKU_LLM_RETRY_BASE_DELAY", "2")) * 1000)
    )
    retry = {
        "max_attempts": max_attempts,
        "attempt_timeout_ms": str(timeout_ms),
        "total_timeout_ms": str(timeout_ms),
        "retry_delay_ms": str(retry_delay_ms),
    }
    stage1_attempt_timeout_ms = max(
        1,
        int(
            float(os.getenv("INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS", "300"))
            * 1000
        ),
    )
    stage1_total_timeout_ms = max(
        stage1_attempt_timeout_ms,
        int(
            float(os.getenv("INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS", "540"))
            * 1000
        ),
    )
    stage1_retry = {
        "max_attempts": max_attempts,
        "attempt_timeout_ms": str(stage1_attempt_timeout_ms),
        "total_timeout_ms": str(stage1_total_timeout_ms),
        "retry_delay_ms": str(retry_delay_ms),
    }
    return {
        "schema": "inku.pipeline-host.v1",
        "pipeline": {
            "envelope_limits": {"max_input_bytes": 16 * 1024 * 1024,
                                "max_snapshot_bytes": 32 * 1024 * 1024,
                                "max_output_bytes": 64 * 1024 * 1024},
            "language": "en",
            "compiler": {
                "host": {"canvas_format_id": "square", "canvas_format_registry_id": registry["registry"]["schema"],
                         "canvas_format_registry_digest": registry["digest"], "resolved_catalog_id": "default",
                         "catalog_mode": "default", "background": "white", "palette": palette},
                "composition_seed": None,
                "macro_expansion_limits": {"max_invocations": "64", "max_depth": "16",
                                           "max_evaluation_steps": "8192", "max_nodes_per_invocation": "128",
                                           "max_total_nodes": "128"},
                "error_policy": "omit_and_continue",
                "hard_resource_policy": {"identity": "installation-default.v1", "budget": deepcopy(budget)},
                "operational_resource_budget": deepcopy(budget),
            },
            "definitions": [], "macro_summaries": [], "catalogs": [],
            "prompt_limits": {"max_catalog_entries": 64, "max_summary_bytes": 8192, "max_offered_plugins": 8,
                              "max_catalog_serialized_bytes": 1024 * 1024,
                              "max_source_bytes": 400_000, "max_response_bytes": 1024 * 1024},
            "catalog_retry": deepcopy(retry), "stage1_retry": stage1_retry, "hole_retry": deepcopy(retry),
            "sketch_retry": deepcopy(stage1_retry), "composition_retry": deepcopy(stage1_retry),
            "laws_retry": deepcopy(stage1_retry), "colors_retry": deepcopy(stage1_retry),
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
            "clip": {"tolerance_pixels": 0.1, "max_nodes": "50000", "max_path_elements": "200000",
                     "max_flattened_points": "200000", "max_work": "10000000", "max_output_vertices": "200000"},
        },
        "provider": {"stage1_model": "nvidia:google/gemma-4-31b-it", "stage2_model": "nvidia:google/gemma-4-31b-it",
                     # The core's answer budgets; the environment may replace the written-DDL one.
                     "max_tokens": answer_budget("complete_visible_ddl_holes")[1],
                     "stage1_max_tokens": answer_budget("generate_normalized_ddl")[1],
                     "image_max_tokens": max(1, int(os.getenv("INKU_IMAGE_DDL_MAX_TOKENS",
                                                              str(answer_budget("write_description_ddl")[1]))))},
        "host_limits": deepcopy(HOST_LIMITS),
    }
