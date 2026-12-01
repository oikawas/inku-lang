"""Server exercises the same routing examples as every other host."""

from copy import deepcopy
import json
from pathlib import Path

import inku_render
import pytest
from pydantic import ValidationError

from inku_server import model_settings


def _merge(target, changes):
    for key, value in changes.items():
        if isinstance(value, dict) and isinstance(target.get(key), dict):
            _merge(target[key], value)
        else:
            target[key] = deepcopy(value)


def _contains(actual, expected):
    if isinstance(expected, dict):
        assert isinstance(actual, dict)
        for key, value in expected.items():
            assert key in actual
            _contains(actual[key], value)
    elif isinstance(expected, list):
        assert len(actual) == len(expected)
        for item, value in zip(actual, expected, strict=True):
            _contains(item, value)
    else:
        assert actual == expected


def test_shared_routing_fixture():
    path = Path(__file__).resolve().parents[2] / 'core/crates/inku-pipeline/data/model-routing-cases.json'
    fixture = json.loads(path.read_text())
    assert len(fixture['cases']) == 55
    for case in fixture['cases']:
        request = deepcopy(fixture['base'])
        _merge(request, case['request'])
        result = json.loads(inku_render.pipeline_model_catalog(json.dumps(request).encode()))
        try:
            _contains(result, case['expected'])
        except AssertionError as error:
            raise AssertionError(case['name']) from error


def test_routing_context_never_passes_credentials(monkeypatch):
    monkeypatch.setattr(model_settings, 'decrypt_secret', lambda value: value)
    monkeypatch.setenv('INKU_TEST_ROUTE_KEY', 'environment-secret')
    rows = {'providers': {'one': {'api_key': 'database-secret', 'api_key_env': 'INKU_TEST_ROUTE_KEY',
                                  'kind': 'openai_compatible', 'models': []},
                          'two': {'api_key': '', 'api_key_env': 'INKU_TEST_ROUTE_KEY',
                                  'kind': 'openai_compatible', 'models': []}}}
    providers, keys = model_settings.routing_context(rows, normalized_settings=rows)
    assert keys == {'one': True, 'two': True}
    assert 'secret' not in json.dumps(providers)
    assert all('api_key' not in row and 'api_key_env' not in row for row in providers.values())
    monkeypatch.delenv('INKU_TEST_ROUTE_KEY')
    _, keys = model_settings.routing_context(rows, normalized_settings=rows)
    assert keys == {'one': True, 'two': False}


def test_send_target_reads_changed_key_and_settings_without_caching(monkeypatch):
    settings = model_settings.default_model_settings()
    row = settings['providers']['openai']
    row.update(active=True, api_key='', api_key_env='INKU_TEST_ROUTE_KEY',
               models=[{'id': 'example', 'purposes': ['llm']}], enabled_models={})
    monkeypatch.delenv('INKU_TEST_ROUTE_KEY', raising=False)
    real = model_settings.core_catalog
    requests = []
    def call(action, **fields):
        if action == 'send_target':
            requests.append(fields)
        return real(action, **fields)
    monkeypatch.setattr(model_settings, 'core_catalog', call)
    kwargs = dict(stage='stage1', settings=settings, normalized_settings=settings,
                  user_settings={'stage1_provider': 'openai', 'stage1_model': 'example'})
    assert model_settings.send_target('openai:example', **kwargs)['reason'] == 'api_key_missing'
    monkeypatch.setenv('INKU_TEST_ROUTE_KEY', 'private-environment-key')
    assert model_settings.send_target('openai:example', **kwargs)['available'] is True
    row['enabled_models']['example'] = False
    assert model_settings.send_target('openai:example', **kwargs)['reason'] == 'model_not_offered'
    assert [request['keys']['openai'] for request in requests] == [False, True, True]
    assert 'private-environment-key' not in json.dumps(requests)


def test_server_url_validation_uses_shared_rule_without_scheme_restriction():
    from inku_server.api_core.routers.settings import ModelProviderPatch
    assert ModelProviderPatch(base_url='http://192.168.1.4:11434/v1').base_url
    assert ModelProviderPatch(base_url='local-custom-endpoint').base_url
    for value in ('https://user@example.test/v1', 'https://example.test/v1?q=x', 'https://example.test/v1#x'):
        with pytest.raises(ValidationError):
            ModelProviderPatch(base_url=value)


def test_server_keeps_admin_exception_for_unoffered_ordinary_models(monkeypatch):
    from inku_server.api_core import common
    settings = model_settings.default_model_settings()
    settings['providers']['openai'].update(active=True, models=[{'id': 'example', 'purposes': ['llm']}],
                                           enabled_models={'example': False})
    monkeypatch.setattr(common._db, 'has_permission_group', lambda actor, group: actor.get('admin') is True)
    kwargs = dict(model_ref='openai:example', stage='stage1', purpose='llm', settings=settings,
                  normalized_settings=settings, operation='pipeline')
    assert common._model_offered_to({'id': 'admin', 'admin': True}, **kwargs)
    assert not common._model_offered_to({'id': 'user'}, **kwargs)
    settings['providers']['openai']['base_url'] = 'https://user@example.test/v1'
    assert not common._model_offered_to({'id': 'admin', 'admin': True}, **kwargs)
    with pytest.raises(ValueError):
        model_settings.connection_for('openai', settings, normalized_settings=settings)
