from inku_server.pipeline_candidate import PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.pipeline_settings import PipelineSettings


def test_custom_manifest_render_values_are_preserved(monkeypatch):
    monkeypatch.setenv("INKU_PIPELINE_CONFIG", "custom.json")
    binding = PipelineBinding()
    manifest = default_manifest(binding)
    manifest["render"]["options"]["canvas"] = {"width": 800, "height": 800}
    manifest["render"]["options"]["custom_option"] = "configured"
    manifest["render"]["clip"]["max_iterations"] = 73
    settings = PipelineSettings(binding, manifest, admin_limits_for=lambda _: {})
    result = settings.render_for({"delivery": {"compiler_options": manifest["pipeline"]["compiler"]}})
    assert result["options"]["canvas"] == {"width": 800, "height": 800}
    assert result["options"]["custom_option"] == "configured"
    assert result["clip"]["max_iterations"] == 73
