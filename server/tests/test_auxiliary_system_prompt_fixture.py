import json
from pathlib import Path

from inku_server.api_core.routers.public import _demo_instruction_system


def test_demo_system_matches_shared_fixture():
    fixture = json.loads((Path(__file__).resolve().parents[2] / "fixtures" / "auxiliary-system-prompts.json").read_text())
    for lang in ("ja", "en"):
        assert _demo_instruction_system(lang) == fixture["demo"][lang]
