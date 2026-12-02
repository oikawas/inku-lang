from fastapi.testclient import TestClient
from inku_server.api import app
from inku_server import db
from inku_server.pipeline_runtime import get_binding


def test_client_config_reports_the_loaded_core_protocol():
    user = db.add_user(username='k9-protocol', email='k9-protocol@example.test',
                       password='password-123', permission_groups=['users'], group_id=None)
    token = db.create_session(user['id'])
    try:
        response = TestClient(app).get('/api/client-config', headers={'Authorization': f'Bearer {token}'})
        assert response.status_code == 200
        assert response.json()['binding_protocol_version'] == get_binding().versions['protocol_version']
    finally:
        db.delete_session(token)
        db.delete_user(user['id'], cascade=True)
