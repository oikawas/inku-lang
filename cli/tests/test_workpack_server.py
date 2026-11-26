"""Exercise the CLI multipart body against the candidate Server's real route."""

from pathlib import Path

import pytest

pytest.importorskip("inku_server", reason="requires the candidate Server test environment")
pytest.importorskip("inku_render", reason="requires the candidate native wheel")
pytest.importorskip("fastapi", reason="requires the candidate Server test environment")
pytest.importorskip("sqlalchemy", reason="requires the candidate Server test environment")

from fastapi import FastAPI
from fastapi.testclient import TestClient
from sqlalchemy import create_engine
from sqlalchemy.orm import sessionmaker

from inku_cli.cli import _workpack_multipart
from inku_server.api_core.deps import _current_user
from inku_server.api_core.routers import history
from inku_server.persistence.schema import Base


def test_cli_multipart_is_accepted_by_server_plan(tmp_path, monkeypatch):
    engine = create_engine(f"sqlite:///{tmp_path / 'server.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(history._db, "SessionLocal", sessionmaker(bind=engine))
    app = FastAPI()
    app.include_router(history.router)
    app.dependency_overrides[_current_user] = lambda: {"id": "owner", "permission_groups": []}
    fixture = Path(__file__).resolve().parents[2] / "persistence/fixtures/workpack-minimal.inkupack"
    body, headers = _workpack_multipart(fixture)
    with TestClient(app) as client:
        response = client.post("/api/history/import-workpack/plan", content=body, headers=headers)
    assert response.status_code == 200, response.text
    assert response.json()["works"] == 3
    assert response.json()["skipped"] == 0
    engine.dispose()
