"""A plugin id that is not a `Namespace.name` is a plugin that does not exist.

Export already answered 404 for it; delete and switching on or off let the
package manager's refusal escape as a 500.
"""

from __future__ import annotations

import uuid

import pytest
from fastapi.testclient import TestClient

from inku_server import db
from inku_server.api import app
from inku_server.plugins import PLUGIN_PACKAGE_MANAGER

client = TestClient(app, raise_server_exceptions=False)


@pytest.fixture
def admin_headers(tmp_path, monkeypatch):
    monkeypatch.setattr(PLUGIN_PACKAGE_MANAGER, "directory", tmp_path / "packages")
    monkeypatch.setattr(PLUGIN_PACKAGE_MANAGER, "_signature", None)
    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"plugin-id-{suffix}")
    admin = db.add_user(username=f"plugin-id-{suffix}", email=f"plugin-id-{suffix}@example.test",
                        password="password-123", permission_groups=["admins"], group_id=group["id"])
    token = db.create_session(admin["id"])
    yield {"Authorization": f"Bearer {token}"}
    db.delete_session(token)
    db.delete_user(admin["id"])
    db.delete_user_group(group["id"])


@pytest.mark.parametrize("plugin_id", ["bad", "Ns.missing"])
def test_delete_and_switch_answer_not_found(admin_headers, plugin_id):
    deleted = client.delete(f"/api/plugins/{plugin_id}", headers=admin_headers)
    switched = client.put(f"/api/plugins/{plugin_id}/enabled", headers=admin_headers, json={"enabled": False})
    exported = client.get(f"/api/plugins/{plugin_id}/export", headers=admin_headers)
    assert (deleted.status_code, switched.status_code, exported.status_code) == (404, 404, 404)
    assert deleted.json()["detail"] == switched.json()["detail"] == "plugin not found"


def test_the_bundled_package_still_cannot_be_deleted(admin_headers):
    assert client.delete("/api/plugins/Nature.leaves", headers=admin_headers).status_code == 409
