"""Trusted host selections and legacy settings aliases.

The manifest supplies explicit policies, catalogs and locked definitions. This
adapter selects them and preserves saved budgets; only Rust interprets DDL.
"""

from __future__ import annotations

import hashlib
import json
import os
from copy import deepcopy
from typing import Callable

from .limits import normalize_limits
from .pipeline_candidate import CandidateHostError, PipelineBinding
from .saved_work import saved_work, shipping_defaults


def select_canvas(config: dict, registry: dict | None, format_id: str) -> dict:
    if registry is None:
        raise CandidateHostError("binding_canvas_registry_unavailable")
    if format_id not in {item["id"] for item in registry["registry"]["formats"]}:
        raise CandidateHostError("unknown_canvas_format")
    selected = deepcopy(config)
    hosts = [selected["compiler"]["host"], *(entry["resolved"] for entry in selected["catalogs"])]
    for host in hosts:
        host.update(canvas_format_id=format_id,
                    canvas_format_registry_id=registry["registry"]["schema"],
                    canvas_format_registry_digest=registry["digest"])
    return selected


def _saved_limits(work: dict | None) -> dict | None:
    """The limits a saved work's row recorded, or None when it recorded none."""
    saved = (work or {}).get("metadata", {}).get("render_limits")
    return json.loads(saved) if isinstance(saved, str) else saved


class PipelineSettings:
    def __init__(self, binding: PipelineBinding, manifest: dict, *,
                 admin_limits_for: Callable[[str], dict]):
        if manifest.get("schema") != "inku.pipeline-host.v1":
            raise CandidateHostError("pipeline_manifest_mismatch")
        self.binding, self.manifest = binding, deepcopy(manifest)
        self.admin_limits_for = admin_limits_for

    def config_for(self, owner: str, work: dict | None, requested: dict | None = None) -> dict:
        if work and "saved_config" in work:
            # A derived edition inherits the full saved policy/definition lock.
            return deepcopy(work["saved_config"])
        config = deepcopy(self.manifest["pipeline"])
        saved_limits = _saved_limits(work)
        if requested is not None:
            # Element-wise under today's settings, as a saved-Score render
            # bounds it: a request may lower a ceiling, never raise one.
            settings = normalize_limits(self.admin_limits_for(owner))
            asked = normalize_limits(requested)
            limits = {name: min(asked[name], settings[name]) for name in settings}
        else:
            limits = normalize_limits(saved_limits if saved_limits is not None else self.admin_limits_for(owner))
        compiler = config["compiler"]
        # Only the four existing settings are translated. The six additional
        # structural dimensions must be supplied explicitly by the manifest.
        mapping = shipping_defaults()["limits"]["budget_mapping"]
        for budget in (compiler["hard_resource_policy"]["budget"], compiler["operational_resource_budget"]):
            maximum = budget["maximum"]
            for field in ("logical_objects", "template_nodes", "anchor_instances", "transform_instances", "placement_instances", "fill_instances"):
                if field not in maximum:
                    raise CandidateHostError("explicit_structural_budget_required")
        if not os.getenv("INKU_PIPELINE_CONFIG"):
            answer = saved_work({
                "action": "pipeline_manifest", "kind": "description", "language": "en",
                "catalog": {"id": "default", "mode": "fixed"}, "render_seed": "0",
                "composition_read": True, "route": "stages", "reads_images": False,
                "limits": limits,
            })
            if answer.get("outcome") != "ok":
                raise CandidateHostError(answer.get("code", "invalid"))
            core_compiler = answer["config"]["compiler"]
            compiler["hard_resource_policy"] = core_compiler["hard_resource_policy"]
            compiler["operational_resource_budget"] = core_compiler["operational_resource_budget"]
        else:
            # An installation manifest may define structural ceilings itself.
            for budget in (compiler["hard_resource_policy"]["budget"], compiler["operational_resource_budget"]):
                budget["maximum"].update({field: limits[setting] for field, setting in mapping.items()})
            policy_bytes = json.dumps(compiler["hard_resource_policy"]["budget"], sort_keys=True, separators=(",", ":")).encode()
            compiler["hard_resource_policy"]["identity"] = "host-settings:" + hashlib.sha256(policy_bytes).hexdigest()
        metadata = (work or {}).get("metadata", {})
        selected = metadata.get("render_canvas_aspect_id") or metadata.get("render_canvas_aspect")
        if selected is None:
            # No longer the old per-user canvas (plugin storage): the release's
            # describe-tab default, as a request without a canvas meets it.
            from .model_settings import release_draw_defaults
            selected = release_draw_defaults()["describe"]["canvas_aspect"]
            registry = self.binding.canvas_registry
            if registry is not None and selected not in {entry["id"] for entry in registry["registry"]["formats"]}:
                selected = "square"
        return select_canvas(config, self.binding.canvas_registry, selected)

    @staticmethod
    def limits_source(work: dict | None, requested: dict | None = None) -> str:
        """Where `config_for` took the limits from, in a saved-Score render's words.

        The order differs from `_limits_for_render` in one place: a derived
        edition keeps the budgets locked into its saved config, so a request
        does not outrank them there.
        """
        from .api_core.rendering import (
            LIMITS_SOURCE_REQUEST,
            LIMITS_SOURCE_SETTINGS,
            LIMITS_SOURCE_WORK,
            LIMITS_SOURCE_WORK_UNRECORDED,
        )

        if work and "saved_config" in work:
            return LIMITS_SOURCE_WORK
        if requested is not None:
            return LIMITS_SOURCE_REQUEST
        if work is None or "metadata" not in work:
            return LIMITS_SOURCE_SETTINGS
        return LIMITS_SOURCE_WORK if _saved_limits(work) is not None else LIMITS_SOURCE_WORK_UNRECORDED

    def render_for(self, snapshot: dict) -> dict:
        compiler = snapshot["delivery"]["compiler_options"]
        answer = saved_work({
            "action": "render_options", "compiler_options": compiler,
            "color_maps": self.manifest.get("render_color_maps", {}),
        })
        if answer.get("outcome") != "ok":
            raise CandidateHostError(answer.get("code", "invalid"))
        render = {"options": answer["options"], "clip": answer["clip"]}
        if os.getenv("INKU_PIPELINE_CONFIG"):
            # Installation-specific render fields remain authoritative.
            configured = self.manifest["render"]
            render.update({key: deepcopy(value) for key, value in configured.items()
                           if key != "options"})
            render["options"].update(deepcopy(configured["options"]))
            host = compiler["host"]
            options = render["options"]
            options["catalog_id"] = host["resolved_catalog_id"]
            options["canvas_aspect_id"] = host["canvas_format_id"]
            options["composition_seed"] = compiler["composition_seed"]
            options["error_policy"] = compiler["error_policy"]
            if host["resolved_catalog_id"] in self.manifest.get("render_color_maps", {}):
                options["resolved_color_map"] = deepcopy(self.manifest["render_color_maps"][host["resolved_catalog_id"]])
            registry = self.binding.canvas_registry
            if registry is None:
                raise CandidateHostError("binding_canvas_registry_unavailable")
            entry = next(item for item in registry["registry"]["formats"] if item["id"] == host["canvas_format_id"])
            height = options["canvas"]["height"]
            options["canvas"] = {"width": round(height * entry["width_units"] / entry["height_units"]), "height": height}
        return render
