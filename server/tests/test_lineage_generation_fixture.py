import json
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import MagicMock

import pytest

from inku_server.persistence import ancestry


FIXTURE = Path(__file__).resolve().parents[2] / "persistence" / "fixtures" / "lineage-generations.json"
SUCCESS_CASES = [case for case in json.loads(FIXTURE.read_bytes()) if case["expected"]["outcome"] == "ok"]


@pytest.mark.parametrize("case", SUCCESS_CASES, ids=[case["name"] for case in SUCCESS_CASES])
def test_server_generation_projection_matches_shared_fixture(case):
    payload, expected = case["input"], case["expected"]
    edges = {
        row["child"]: SimpleNamespace(id=index, parent_node_id=row["parent"])
        for index, row in enumerate(payload["edges"])
    }
    readable = {edge.id for edge in edges.values()}
    assert ancestry.generations(iter(payload["nodes"]), edges, readable) == expected["generations"]

    if "trees" in payload:
        roots = {member: tree["root"] for tree in payload["trees"] for member in tree["nodes"]}
        session = MagicMock()
        query = session.query.return_value.outerjoin.return_value.filter.return_value
        query.all.return_value = [
            (node_id, roots[node_id], edges.get(node_id)) for node_id in payload["nodes"]
        ]
        nodes = [SimpleNamespace(id=root, root_node_id=root) for root in expected["max_generations"]]
        assert ancestry.max_generations_by_root(session, nodes) == expected["max_generations"]
        session.query.assert_called_once()
