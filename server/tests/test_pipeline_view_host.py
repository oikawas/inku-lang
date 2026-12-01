"""Host facts and durable send claims use the shared pipeline view."""
import json
from pathlib import Path
import runpy

import pytest
from sqlalchemy import create_engine

from inku_server.pipeline_candidate import CandidateExecution, PipelineBinding
from inku_server.persistence.variation_authority import ExecutionSnapshotConflict, VariationAuthorityStore
from inku_server.saved_work import saved_work

FIXTURES = Path(__file__).resolve().parents[2] / 'core/crates/inku-pipeline/tests/fixtures'
_fixture_config = runpy.run_path(str(Path(__file__).with_name('test_pipeline_candidate.py')))['_fixture_config']


def test_shared_execution_view_requires_facts_before_send():
    fixture = json.loads((FIXTURES / 'pipeline-view-execution.json').read_text())
    snapshot = fixture['pending_snapshot']
    missing = saved_work({'action': 'pipeline_view', 'snapshot': snapshot})
    assert missing['next']['kind'] == 'host_facts_required'
    assert 'send_mark' in missing['next']['needs']
    for mark, kind in [(False, 'send'), (True, 'cancel_interrupted_send')]:
        answer = saved_work({'action': 'pipeline_view', 'snapshot': snapshot,
                             'host_facts': {'svg_refusal': False, 'send_mark': mark}})
        assert answer['next']['kind'] == kind


def test_saved_svg_refusal_is_passed_as_a_host_fact():
    pending = json.loads((FIXTURES / 'pipeline-view-execution.json').read_text())['pending_snapshot']
    refusal = {'code': 'generated_svg_too_large', 'limit_bytes': 1024}
    run = CandidateExecution(PipelineBinding(), None, owner_id='owner', config=pending['config'],
                             provider=lambda _: pytest.fail('must not send'), context={'svg_refusal': refusal})
    run.restore(pending, rendered={'svg': '<svg/>'})
    view = run.view()
    assert view['view']['svg_refusal'] == refusal
    assert view['view']['phase'] == 'failed'
    assert view['next']['kind'] == 'stopped'
    assert view['rendered'] is None


def test_host_write_failure_is_visible_separately_from_core_state():
    pending = json.loads((FIXTURES / 'pipeline-view-execution.json').read_text())['pending_snapshot']
    run = CandidateExecution(PipelineBinding(), None, owner_id='owner', config=pending['config'], provider=lambda _: None)
    run.restore(pending)
    run.fail_without_persist('database_write_locked')
    assert run.view()['view']['reason'] == 'database_write_locked'
    assert run.view()['busy'] is False


def test_send_mark_survives_restore_and_is_exclusive(tmp_path):
    fixture = json.loads((FIXTURES / 'pipeline-view-execution.json').read_text())
    snapshot = fixture['pending_snapshot']
    engine = create_engine(f'sqlite:///{tmp_path / "mark.db"}')
    store = VariationAuthorityStore(engine)
    store.install_schema()
    state = json.dumps({'snapshot': snapshot, 'context': {}, 'rendered': None}).encode()
    owner, execution, variation, sequence = 'owner', snapshot['execution_id'], snapshot['variation_id'], snapshot['sequence']
    store.create_execution(owner, execution, variation, sequence, state)
    store.mark_provider_send(owner, execution, expected_sequence=sequence)
    with pytest.raises(ExecutionSnapshotConflict):
        store.mark_provider_send(owner, execution, expected_sequence=sequence)
    restored = json.loads(store.read_execution(owner, execution).state_bytes)
    run = CandidateExecution(PipelineBinding(), store, owner_id=owner, config=snapshot['config'],
                             provider=lambda _: pytest.fail('must not resend'), context=restored['context'])
    run.restore(restored['snapshot'])
    assert run.view()['next']['kind'] == 'cancel_interrupted_send'
    assert not run.busy
    assert run.run_effect() is None
    engine.dispose()


def test_long_hole_from_shared_fixture_is_visible_in_full(tmp_path):
    case = json.loads((FIXTURES / 'pipeline-view-cases.json').read_text())['cases'][0]
    source = case['issues'][0]['source']
    config = _fixture_config()
    config['prompt_limits']['max_source_bytes'] = 20_000
    engine = create_engine(f'sqlite:///{tmp_path / "hole.db"}')
    store = VariationAuthorityStore(engine)
    store.install_schema()
    def provider(action):
        return {'tag': 'visible_ddl_hole_patch_generated', 'identity': action['identity'],
                'response': json.dumps({'results': [{'id': 'h1', 'status': 'unresolved', 'reason': 'unsupported'}]}),
                'elapsed_ms': '1'}
    run = CandidateExecution(PipelineBinding(), store, owner_id='owner', config=config, provider=provider)
    run.start_new({'tag': 'direct_ddl', 'source': source})
    run.run_effect()
    # The host must render the safe score before the hole provider is called.
    assert run.view()['next']['kind'] == 'render'
    run._rendered = {'svg': '<svg/>'}
    run.run_effect()
    issue = run.view()['view']['hole_completion_issues'][0]
    assert issue['source'] == source
    assert len(issue['source']) > 8192
    assert len(run.context['hole_completion_check']['results'][0]['source']) == 8192
    engine.dispose()


def test_mark_is_saved_before_send_and_removed_with_the_next_step(tmp_path, monkeypatch):
    from inku_server import db
    monkeypatch.setattr(db, 'require_background_write', lambda: None)
    engine = create_engine(f'sqlite:///{tmp_path / "send.db"}')
    store = VariationAuthorityStore(engine)
    store.install_schema()
    def save(previous, snapshot, context, rendered):
        raw = json.dumps({'snapshot': snapshot, 'context': context, 'rendered': rendered}).encode()
        if previous is None:
            store.create_execution('owner', snapshot['execution_id'], snapshot['variation_id'], snapshot['sequence'], raw)
        else:
            store.compare_and_set_execution('owner', snapshot['execution_id'], expected_sequence=previous['sequence'],
                                            next_sequence=snapshot['sequence'], state_bytes=raw)
    def provider(action):
        stored = json.loads(store.read_execution('owner', run.snapshot()['execution_id']).state_bytes)
        assert stored['context']['send_mark'] is True
        return {'tag': 'normalized_ddl_generated', 'identity': action['identity'],
                'response': json.dumps({'normalized_ddl': 'place one black circle at center.'}), 'elapsed_ms': '1'}
    run = CandidateExecution(PipelineBinding(), store, owner_id='owner', config=_fixture_config(),
                             provider=provider, save_snapshot=save)
    run.start_new({'tag': 'description', 'description': 'one black circle', 'auto_catalog': False})
    run.run_effect()
    saved = json.loads(store.read_execution('owner', run.snapshot()['execution_id']).state_bytes)
    assert 'send_mark' not in saved['context']
    assert saved['snapshot']['sequence'] == run.snapshot()['sequence']
    engine.dispose()


def test_failed_step_removes_previous_picture(tmp_path):
    fixture = json.loads((FIXTURES / 'pipeline-view-execution.json').read_text())
    pending = fixture['pending_snapshot']
    assert fixture['failed_step']['payload']['render_invalidated'] is True
    engine = create_engine(f'sqlite:///{tmp_path / "failed.db"}')
    store = VariationAuthorityStore(engine)
    store.install_schema()
    def provider(action):
        return {'tag': 'provider_failed', 'identity': action['identity'],
                'failure': 'provider_rejected', 'elapsed_ms': '1'}
    run = CandidateExecution(PipelineBinding(), store, owner_id='owner', config=pending['config'], provider=provider)
    run.restore(pending, rendered={'svg': '<svg/>'})
    run.run_effect()
    result = run.view()
    assert result['view']['phase'] == 'failed'
    assert result['rendered'] is None
    engine.dispose()


def test_service_reopens_marked_send_without_sending_and_allows_cancel(tmp_path, monkeypatch):
    from inku_server import db
    from inku_server.pipeline_api import PipelineService

    fixture = json.loads((FIXTURES / 'pipeline-view-execution.json').read_text())
    snapshot = fixture['pending_snapshot']
    engine = create_engine(f'sqlite:///{tmp_path / "restore.db"}')
    store = VariationAuthorityStore(engine)
    store.install_schema()
    owner, execution = 'owner', snapshot['execution_id']
    raw = json.dumps({'snapshot': snapshot, 'context': {}, 'rendered': None}).encode()
    store.create_execution(owner, execution, snapshot['variation_id'], snapshot['sequence'], raw)
    store.mark_provider_send(owner, execution, expected_sequence=snapshot['sequence'])
    monkeypatch.setattr(db, 'require_background_write', lambda: None)
    service = PipelineService(PipelineBinding(), store, config_for=lambda *_: snapshot['config'],
                              provider_for=lambda _: lambda _action: pytest.fail('must not resend'), max_workers=1,
                              render_for=None, max_effect_steps=16, max_retained_runs=4)
    try:
        restored = service.execution(owner, execution).view()
        assert restored['next']['kind'] == 'cancel_interrupted_send'
        assert restored['view']['can_cancel'] is True
        assert restored['busy'] is False
        cancelled = service.command(owner, execution, {'tag': 'cancel'})
        assert cancelled['view']['phase'] == 'cancelled'
        saved = json.loads(store.read_execution(owner, execution).state_bytes)
        assert 'send_mark' not in saved['context']
    finally:
        service.close()
        engine.dispose()


def test_service_reopens_unmarked_send_and_continues(tmp_path, monkeypatch):
    import threading
    from inku_server import db
    from inku_server.pipeline_api import PipelineService

    snapshot = json.loads((FIXTURES / 'pipeline-view-execution.json').read_text())['pending_snapshot']
    engine = create_engine(f'sqlite:///{tmp_path / "resume.db"}')
    store = VariationAuthorityStore(engine)
    store.install_schema()
    owner, execution = 'owner', snapshot['execution_id']
    raw = json.dumps({'snapshot': snapshot, 'context': {}, 'rendered': None}).encode()
    store.create_execution(owner, execution, snapshot['variation_id'], snapshot['sequence'], raw)
    monkeypatch.setattr(db, 'require_background_write', lambda: None)
    called = threading.Event()
    def provider(action):
        called.set()
        return {'tag': 'provider_failed', 'identity': action['identity'],
                'failure': 'provider_rejected', 'elapsed_ms': '1'}
    service = PipelineService(PipelineBinding(), store, config_for=lambda *_: snapshot['config'],
                              provider_for=lambda _: provider, max_workers=1, render_for=None,
                              max_effect_steps=16, max_retained_runs=4)
    try:
        service.execution(owner, execution)
        assert called.wait(5)
        service._jobs[(owner, execution)].result(timeout=5)
        saved = json.loads(store.read_execution(owner, execution).state_bytes)
        assert saved['snapshot']['phase']['tag'] == 'failed'
        assert 'send_mark' not in saved['context']
    finally:
        service.close()
        engine.dispose()


def test_compatibility_path_does_not_render_when_core_stops(monkeypatch):
    from fastapi import HTTPException
    from inku_server import pipeline_compat

    view = {'busy': False, 'next': {'kind': 'stopped'}, 'view': {'proposal': None, 'reason': 'stage1_failed'},
            'delivery': {'score': {}}, 'result': None, 'document': {'source': 'old'}}
    monkeypatch.setattr(pipeline_compat, '_service', lambda: pytest.fail('must not request render'))
    # _wait obtains the service first even when it does not poll.
    monkeypatch.setattr(pipeline_compat, '_wait', lambda _owner, value, _reader=None: value)
    with pytest.raises(HTTPException) as refused:
        pipeline_compat._settled('owner', view, perform=True)
    assert refused.value.status_code == 409


def test_sketch_stream_waits_for_the_settled_core_view(tmp_path):
    import time
    from inku_server.pipeline_compat import _progress

    engine = create_engine(f'sqlite:///{tmp_path / "sketch.db"}')
    store = VariationAuthorityStore(engine)
    store.install_schema()
    def provider(action):
        assert action['tag'] == 'generate_sketch'
        return {'tag': 'sketch_generated', 'identity': action['identity'],
                'response': json.dumps({'sketch': 'A wide marsh under a pale winter sky.'}), 'elapsed_ms': '5'}
    run = CandidateExecution(PipelineBinding(), store, owner_id='owner', config=_fixture_config(), provider=provider)
    try:
        run.start_new({'tag': 'description', 'description': 'A crane stands alone',
                       'auto_catalog': False, 'sketch': {'mode': 'on'}})
        sent = set()
        before = list(_progress('owner', run.view(), time.monotonic(), sent))
        assert not any(event['event'] == 'sketch' for event in before)
        run.run_effect()
        after = list(_progress('owner', run.view(), time.monotonic(), sent))
        sketches = [event for event in after if event['event'] == 'sketch']
        assert len(sketches) == 1
        assert sketches[0]['sketch_state'] == 'supplemented'
        assert sketches[0]['fallback_used'] is False
    finally:
        engine.dispose()

