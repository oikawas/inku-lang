import json
from pathlib import Path

from inku_server.pipeline_product import _add_provider_usage, record_system_prompt, usage_result

_FIXTURE = json.loads(
    (Path(__file__).resolve().parents[2] / "fixtures" / "provider-usage-cases.json").read_text()
)


def test_usage_matches_shared_fixture():
    for case in _FIXTURE["cases"]:
        context = {}
        for step in case["steps"]:
            _add_provider_usage(context, step["stage"], step["used"], cut=step["cut"],
                                reduced=step["reduced"], thinking_sent=step["thinking_sent"],
                                send_action=step.get("send_action"))
        record = context.get("provider_usage", {})
        assert (record or None) == case["provider_usage"], case["name"]
        assert usage_result(record) == case["totals"], case["name"]


def test_prompt_record_matches_shared_fixture():
    for case in _FIXTURE["prompt_cases"]:
        request = case["request"]
        context = {} if request["system_prompts"] is None else {"system_prompts": request["system_prompts"]}
        record_system_prompt(context, request["send"])
        assert context.get("system_prompts", {}) == case["result"]["system_prompts"], case["name"]
