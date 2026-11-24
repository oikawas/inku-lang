import json
from pathlib import Path

from inku_render import pipeline_lineage_generations


def test_lineage_generations_wheel():
    fixture = Path(__file__).resolve().parents[4] / "persistence/fixtures/lineage-generations.json"
    case = next(case for case in json.loads(fixture.read_bytes()) if case["name"] == "multiple_tree_maxima")
    output = pipeline_lineage_generations(json.dumps(case["input"]).encode())
    assert isinstance(output, bytes)
    assert json.loads(output) == case["expected"]
