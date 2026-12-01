"""The Server uses the shared SVG refusal boundary and fixtures."""
from contextlib import nullcontext
from copy import deepcopy
import json
from pathlib import Path
from types import SimpleNamespace

import pytest
from fastapi import HTTPException

from inku_server.api_core import rendering
from inku_server.pipeline_candidate import CandidateExecution, PipelineBinding
from inku_server.saved_work import saved_work

FIXTURE = json.loads((Path(__file__).resolve().parents[2] / 'core/crates/inku-pipeline/tests/fixtures/svg-refusal-cases.json').read_text())


def test_shared_cases_go_through_server_binding():
    binding = PipelineBinding()
    for case in FIXTURE['cases']:
        answer = json.loads(binding.saved_work(json.dumps(case['request'], ensure_ascii=False).encode()))
        assert answer['outcome'] == 'ok', case['id']
        if case['id'] == 'final-too-large':
            assert answer['envelope']['payload']['svg_refusal'] == case['expected']
            assert answer['envelope']['payload']['result']['snapshot'] == case['request']['snapshot']
            assert answer['envelope']['payload']['result']['events'] == []
            assert answer['svg'] is None
        elif case['id'] == 'within-limit':
            assert answer['envelope']['payload']['svg_refusal'] is None
            assert answer['svg'].startswith('<svg')
        else:
            assert answer['view']['reason'] == 'svg_output_too_large'
            assert answer['next']['kind'] == 'stopped'


def test_refusal_keeps_snapshot_and_retries_at_the_same_limit(monkeypatch):
    case = FIXTURE['cases'][0]
    snapshot = case['request']['snapshot']
    payload = {key: value for key, value in case['request']['input']['payload'].items() if key != 'version'}
    monkeypatch.setattr(rendering, '_render_capacity', lambda _owner: nullcontext())
    limit = [1]
    monkeypatch.setattr(rendering, '_generated_svg_limit_bytes', lambda: limit[0])
    recorded = []
    def new_run():
        run = CandidateExecution(PipelineBinding(), None, owner_id='author', config=snapshot['config'],
                                 provider=lambda _: None, allow_render=True,
                                 on_render_refusal=lambda _snapshot, refusal: recorded.append(deepcopy(refusal)))
        run.restore(deepcopy(snapshot))
        return run
    run = new_run()
    with pytest.raises(HTTPException) as refused:
        run.command(payload)
    assert refused.value.detail == case['expected']
    assert recorded[-1] == case['expected']
    assert run.snapshot() == snapshot
    view = run.view()
    assert view['view']['reason'] == 'svg_output_too_large'
    assert view['view']['can_cancel'] is False
    assert view['view']['can_resume'] is True
    assert view['view']['log_closed'] is True
    assert view['next']['kind'] == 'stopped'
    # A retry under the same unchanged limit is refused again.
    with pytest.raises(HTTPException) as repeated:
        run.command(payload)
    assert repeated.value.detail == case['expected']
    assert recorded[-1] == case['expected']
    assert run.snapshot() == snapshot
    assert run.view()['view']['can_resume'] is True
    limit[0] = 32768
    run.command(payload)
    assert run.view()['rendered']['svg'].startswith('<svg')
    assert 'svg_refusal' not in run.context


def test_old_refusal_is_still_read_by_core():
    case = FIXTURE['cases'][2]
    answer = saved_work(case['request'])
    assert answer['view']['reason'] == 'svg_output_too_large'
    assert answer['next']['kind'] == 'stopped'


@pytest.mark.parametrize('detail', [
    {'code': 'svg_too_large', 'limit_bytes': 1048576},
    {'code': 'generated_svg_too_large', 'limit_bytes': 1048576, 'limit_mib': 1},
])
def test_server_reopens_legacy_refusal(detail):
    snapshot = FIXTURE['cases'][2]['request']['snapshot']
    run = CandidateExecution(PipelineBinding(), None, owner_id='author', config=snapshot['config'],
                             provider=lambda _: None, context={'svg_refusal': detail})
    run.restore(snapshot)
    view = run.view()
    assert view['view']['reason'] == 'svg_output_too_large'
    assert view['next']['kind'] == 'stopped'
    assert view['current_render_refusal'] == detail


def test_async_refusal_does_not_cancel_or_forge_a_host_failure(monkeypatch):
    from inku_server.pipeline_api import PipelineService

    service = PipelineService.__new__(PipelineService)
    detail = {'reason': 'svg_output_too_large', 'limit_bytes': 1048576, 'measured': 'intermediate'}
    def refuse(_run):
        raise HTTPException(422, detail)
    monkeypatch.setattr(service, '_drain_steps', refuse)
    run = SimpleNamespace(view=lambda: {'execution_id': 'execution', 'busy': False}, context={}, image_data={},
                          command=lambda *_args, **_kwargs: pytest.fail('must not cancel the core state'))
    service._drain(run)
    assert run.context == {}


def test_retry_save_failure_keeps_the_previous_refusal(monkeypatch):
    case = FIXTURE['cases'][1]['request']
    payload = {key: value for key, value in case['input']['payload'].items() if key != 'version'}
    refusal = {'reason': 'svg_output_too_large', 'limit_bytes': 1, 'measured': 'final'}
    monkeypatch.setattr(rendering, '_render_capacity', lambda _owner: nullcontext())
    monkeypatch.setattr(rendering, '_generated_svg_limit_bytes', lambda: 32768)
    def fail_save(*_args):
        raise RuntimeError('save failed')
    run = CandidateExecution(PipelineBinding(), None, owner_id='author', config=case['snapshot']['config'],
                             provider=lambda _: None, allow_render=True, context={'svg_refusal': refusal},
                             save_snapshot=fail_save)
    run.restore(deepcopy(case['snapshot']))
    with pytest.raises(RuntimeError, match='save failed'):
        run.command(payload)
    assert run.context['svg_refusal'] == refusal
