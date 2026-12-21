"""Language filtering has the same membership in every library view."""
from inku_server import db
from inku_server.persistence.schema import HistoryRow
from tests.test_history_model_filter import _cleanup, _ids, _user, _works, client


def test_language_filter_lists_counts_anchors_and_group_members():
    user, headers, token, group = _user('instruction-lang-filter')
    try:
        works = _works(user['id'])
        with db.SessionLocal() as session:
            for name, work in works.items():
                row = session.get(HistoryRow, work['id'])
                row.instruction_lang_resolved = 'ja' if name in ('root', 'drawn', 'blank') else 'en'
                row.starred = 1 if name in ('drawn', 'split') else 0
                row.for_revision = 1 if name in ('drawn', 'split') else 0
                row.for_share = 1 if name in ('drawn', 'split') else 0
                row.batch_run_id = 'language-batch'
            session.commit()

        def ids(*names):
            return [works[name]['id'] for name in names]
        response = client.get('/api/history', params={'instruction_lang': 'ja'}, headers=headers)
        assert _ids(response) == ids('blank', 'drawn', 'root')
        assert response.json()['total'] == 3
        response = client.get('/api/history', params={'instruction_lang': 'en', 'limit': 1, 'anchor_id': works['split']['id']}, headers=headers)
        assert _ids(response) == ids('split') and response.json()['offset'] == 1
        response = client.get('/api/history', params={'instruction_lang': 'ja', 'starred': 'true', 'for_revision': 'true', 'for_share': 'true', 'batch_run_id': 'language-batch', 'q': '静かな'}, headers=headers)
        assert _ids(response) == ids('drawn') and response.json()['total'] == 1
        response = client.get('/api/history', params={'instruction_lang': 'ja', 'model': 'claude-b'}, headers=headers)
        assert _ids(response) == ids('drawn')
        response = client.get('/api/history', params={'instruction_lang': 'ja', 'limit': 1, 'anchor_id': works['split']['id']}, headers=headers)
        assert response.json()['offset'] == 0 and _ids(response) == ids('blank')
        assert client.get('/api/history', params={'instruction_lang': 'fr'}, headers=headers).status_code == 422

        for endpoint in ('lineage-groups', 'description-groups'):
            response = client.get(f'/api/history/{endpoint}', params={'instruction_lang': 'en'}, headers=headers)
            assert response.status_code == 200, response.text
            groups = response.json()['groups']
            assert len(groups) == 1 and groups[0]['item_count'] == 2
            key = groups[0]['root_node_id'] if endpoint == 'lineage-groups' else groups[0]['key']
            members = client.get(f'/api/history/{endpoint}/{key}/items', params={'instruction_lang': 'en'}, headers=headers)
            assert _ids(members) == ids('none', 'split')
            anchored = client.get(f'/api/history/{endpoint}', params={'instruction_lang': 'en', 'anchor_id': works['split']['id']}, headers=headers)
            assert anchored.status_code == 200 and anchored.json()['groups'][0]['item_count'] == 2
            assert client.get(f'/api/history/{endpoint}', params={'instruction_lang': 'fr'}, headers=headers).status_code == 422
        assert db.description_group_position(user['id'], works['split']['id'], instruction_lang='en') == 0
        assert db.description_group_position(user['id'], works['split']['id'], instruction_lang='ja') is None
        assert db.lineage_group_position(user['id'], works['split']['id'], instruction_lang='en') == 0
        assert db.lineage_group_position(user['id'], works['split']['id'], instruction_lang='ja') is None
        with db.SessionLocal() as session:
            session.get(HistoryRow, works['root']['id']).trashed = 1
            session.commit()
        assert _ids(client.get('/api/history', params={'instruction_lang': 'ja', 'trashed': 'true'}, headers=headers)) == ids('root')
    finally:
        _cleanup(user, token, group)
