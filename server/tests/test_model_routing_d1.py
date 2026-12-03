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
    assert fixture['schema'] == 'inku.model-routing-cases.v1'
    assert any('inspection' in case['name'] for case in fixture['cases'])
    for case in fixture['cases']:
        request = deepcopy(fixture['base'])
        _merge(request, case['request'])
        result = json.loads(inku_render.pipeline_model_catalog(json.dumps(request).encode()))
        try:
            _contains(result, case['expected'])
        except AssertionError as error:
            raise AssertionError(case['name']) from error


def test_shared_readiness_cases():
    path = Path(__file__).resolve().parents[2] / 'core/crates/inku-pipeline/data/model-routing-cases.json'
    cases = json.loads(path.read_text())['readiness_cases']
    assert len(cases) >= 12
    for case in cases:
        request = {'schema': 'inku.model-catalog-request.v1', 'action': 'model_readiness', **case['request']}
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


def test_model_inspection_can_probe_unpublished_model_without_changing_publication(monkeypatch):
    from inku_server.api_core.routers import settings as settings_api

    settings = model_settings.default_model_settings()
    row = settings['providers']['ollama-cloud']
    row.update(active=True, models=[{'id': 'unpublished-test', 'purposes': ['llm']}],
               enabled_models={'unpublished-test': False})
    original = deepcopy(settings)
    seen = []
    monkeypatch.setattr(settings_api, '_probe_model_access', lambda base, key, model: seen.append(model) or {})
    models = [{'id': 'unpublished-test', 'purposes': ['llm']}]
    settings_api._apply_model_access('ollama-cloud', settings, models)
    assert seen == ['unpublished-test']
    assert settings == original


def test_the_sign_in_models_of_the_model_list_carry_the_routing_answer(monkeypatch):
    from inku_server import chatgpt_models, chatgpt_provider, chatgpt_runtime
    from inku_server.api_core.routers import public

    monkeypatch.setattr(chatgpt_runtime, 'check_owner', lambda owner, **_: None)
    monkeypatch.setattr(chatgpt_provider, 'pin', lambda owner: ('profile', 1))
    monkeypatch.setattr(chatgpt_models, 'saved_publication', lambda *_: {"models": [
        {"id": "plan-model", "label": "Plan", "enabled": True, "purposes": ["llm", "vision"]}]})
    available, _profile, _generation, offered = public._chatgpt_offered_models({"id": "owner"}, {})
    assert available is True
    for purpose in ("llm", "vision"):
        assert [(model["id"], model["routing_available"], model["routing_reason"]) for model in offered[purpose]] == [
            ("plan-model", True, None)]
