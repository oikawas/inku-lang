import assert from 'node:assert/strict';
import { test } from 'node:test';

const identity = <T>(value: T): T => value;
const runeHost = globalThis as unknown as Record<string, unknown>;
runeHost.$state = identity;

const { RefinementSessionState, requestRefinementClose } = await import('./refinement-session.svelte.ts');

type FakeCandidate = {
	id: string;
	label: string;
	selected: boolean;
	saved?: boolean;
	result: Record<string, unknown>;
};

function fakeElapsed() {
	return {
		ms: 0,
		starts: 0,
		stops: 0,
		start() { this.starts += 1; this.ms = 0; },
		stop() { this.stops += 1; }
	};
}

function candidate(id: string): FakeCandidate {
	return { id, label: id, selected: false, result: {} };
}

test('parallel model progress follows a named running lane and ignores stale updates', () => {
	const session = new RefinementSessionState(fakeElapsed());
	const run = session.beginGrid({ includesReading: true, taskLabel: 'models', count: 2 });
	session.setPlans(run, ['A', 'B']);
	session.seatSlot(run, 0, 'running');
	session.seatSlot(run, 1, 'running');
	const sample = (action: string) => ({ event: 'progress' as const,
		run_progress: { current: { kind: 'provider' as const, action }, finished: [] }, stage_tokens: {},
		total: { input_tokens: 1, output_tokens: 2, unreported_sends: 0 }, received_bytes: null });
	session.setSlotProgress(run, 1, sample('B'));
	assert.equal(session.gridProgressLabel, 'B');
	assert.equal(session.gridProgress?.run_progress.current?.action, 'B');
	session.setSlotProgress(run, 0, sample('A'));
	assert.equal(session.gridProgressLabel, 'A');
	session.finishSlot(run, 0);
	assert.equal(session.gridProgressLabel, 'B');
	session.setSlotProgress(new AbortController(), 1, sample('stale'));
	assert.equal(session.gridProgress?.run_progress.current?.action, 'B');
	session.reset();
	assert.equal(session.gridProgress, null);
});

test('T-308: single and grid sessions own busy, elapsed, and initial progress', () => {
	const elapsed = fakeElapsed();
	const session = new RefinementSessionState(elapsed);
	session.beginSingle();
	assert.equal(session.busy, true);
	assert.deepEqual([session.tokensIn, session.tokensOut, elapsed.starts], [null, null, 1]);
	session.finishSingle();
	assert.equal(session.busy, false);
	assert.equal(elapsed.stops, 1);

	const controller = session.beginGrid({ includesReading: true, taskLabel: 'reading', count: 4 });
	assert.equal(session.gridBusy, true);
	assert.equal(session.gridCanAbort, false);
	assert.equal(session.gridIncludesReading, true);
	assert.equal(session.gridTaskLabel, 'reading');
	assert.deepEqual(session.gridSlots, ['waiting', 'waiting', 'waiting', 'waiting']);
	assert.deepEqual(session.gridSlotLabels, ['', '', '', '']);
	assert.deepEqual([session.gridDone, session.gridTotal], [0, 4]);
	assert.equal(session.isActive(controller), true);
});

test('T-309/T-310: only the active controller can move slots or settle the grid', () => {
	const elapsed = fakeElapsed();
	const session = new RefinementSessionState(elapsed);
	const active = session.beginGrid({ includesReading: false, taskLabel: 'layout', count: 2 });
	const stale = new AbortController();

	assert.equal(session.enableAbort(stale), false);
	assert.equal(session.setPlans(stale, ['old', 'old']), false);
	assert.equal(session.setPlans(active, ['one', 'two']), true);
	assert.equal(session.enableAbort(active), true);
	assert.equal(session.seatSlot(active, 1, 'running'), true);
	assert.equal(session.finishSlot(active, 1), true);
	assert.deepEqual(session.gridSlots, ['waiting', 'done']);
	assert.equal(session.gridDone, 1);

	const items = [candidate('a'), candidate('b')];
	assert.equal(session.commitCandidates(stale, items as never[]), false);
	assert.equal(session.commitCandidates(active, items as never[]), true);
	assert.equal(session.addTokens(active, 5, 7), true);
	assert.deepEqual([session.tokensIn, session.tokensOut], [5, 7]);
	assert.equal(session.failGrid(stale, 'stale'), false);
	assert.equal(session.failGrid(active, 'kept'), true);
	assert.equal(session.status, 'kept');
	assert.equal(session.finishGrid(stale), false);
	assert.equal(session.gridBusy, true);
	assert.equal(session.finishGrid(active), true);
	assert.equal(session.gridBusy, false);
	assert.equal(elapsed.stops, 1);
});

test('T-309: target reset aborts and invalidates the active grid', () => {
	const elapsed = fakeElapsed();
	const session = new RefinementSessionState(elapsed);
	const controller = session.beginGrid({ includesReading: false, taskLabel: 'color', count: 1 });
	session.enableAbort(controller);
	session.reset();
	assert.equal(controller.signal.aborted, true);
	assert.equal(session.isActive(controller), false);
	assert.equal(session.gridBusy, false);
	assert.equal(session.gridCanAbort, false);
	assert.deepEqual(session.candidates, []);
	assert.deepEqual(session.gridSlots, []);
	assert.equal(session.status, null);
	assert.equal(elapsed.stops, 1);
	assert.equal(session.finishGrid(controller), false);
	assert.equal(elapsed.stops, 1);
});

test('T-309: target reset releases a single-operation lock and its elapsed owner', () => {
	const elapsed = fakeElapsed();
	const session = new RefinementSessionState(elapsed);
	session.beginSingle();
	session.reset();
	assert.equal(session.busy, false);
	assert.equal(elapsed.stops, 1);
});

test('T-311: selection, saved projection, and save lock stay in the session owner', () => {
	const session = new RefinementSessionState(fakeElapsed());
	const controller = session.beginGrid({ includesReading: false, taskLabel: 'layout', count: 1 });
	session.commitCandidates(controller, [candidate('a'), candidate('b')] as never[]);
	session.finishGrid(controller);
	session.toggleCandidate('a');
	assert.equal(session.candidates[0]?.selected, true);

	session.beginSave();
	assert.equal(session.gridBusy, true);
	assert.equal(session.status, null);
	session.markSaved('a');
	assert.deepEqual(
		[session.candidates[0]?.saved, session.candidates[0]?.selected],
		[true, false]
	);
	session.finishSave();
	assert.equal(session.gridBusy, false);

	session.reset({ preserveCandidates: true });
	assert.equal(session.candidates.length, 2);
});

test('unsaved options hold the dialog until they are saved or discarded', () => {
	const session = new RefinementSessionState(fakeElapsed());
	assert.equal(session.hasUnsaved, false);
	const controller = session.beginGrid({ includesReading: false, taskLabel: 'layout', count: 2 });
	session.commitCandidates(controller, [candidate('a'), candidate('b')] as never[]);
	session.finishGrid(controller);
	assert.equal(session.hasUnsaved, true);

	// Enlarging one stays inside the dialog; a new set of options clears it.
	session.preview('b');
	assert.equal(session.previewId, 'b');
	session.markSaved('a');
	assert.equal(session.hasUnsaved, true);
	session.discardCandidates();
	assert.deepEqual([session.candidates.length, session.previewId, session.hasUnsaved], [0, null, false]);
});

test('closing is blocked during either operation and until unsaved options are resolved', () => {
	const session = new RefinementSessionState(fakeElapsed());
	assert.equal(session.closeBlocked, false);
	session.beginSingle();
	assert.equal(session.closeBlocked, true);
	session.finishSingle();
	assert.equal(session.closeBlocked, false);
	const run = session.beginGrid({ includesReading: true, taskLabel: 'composition', count: 1 });
	assert.equal(session.closeBlocked, true);
	session.abort();
	assert.equal(session.closeBlocked, true, 'stay open until the aborted run settles');
	session.finishGrid(run);
	assert.equal(session.closeBlocked, false);
	const next = session.beginGrid({ includesReading: false, taskLabel: 'layout', count: 1 });
	session.commitCandidates(next, [candidate('a')] as never[]);
	session.finishGrid(next);
	assert.equal(session.closeBlocked, true);
	session.discardCandidates();
	assert.equal(session.closeBlocked, false);
});

test('backdrop, Escape and close button attempts give the drawing message until work settles', () => {
	const session = new RefinementSessionState(fakeElapsed());
	const messages = { drawing: 'drawing', unsaved: 'unsaved' };
	for (const state of ['single', 'grid'] as const) {
		const run = state === 'grid' ? session.beginGrid({ includesReading: true, taskLabel: 'composition', count: 1 }) : null;
		if (state === 'single') session.beginSingle();
		for (const route of ['backdrop', 'escape', 'button']) {
			assert.equal(requestRefinementClose(session, messages), false, `${state}: ${route}`);
			assert.equal(session.status, messages.drawing);
		}
		if (run) { session.abort(); session.finishGrid(run); }
		else session.finishSingle();
		assert.equal(requestRefinementClose(session, messages), true);
	}
	const run = session.beginGrid({ includesReading: false, taskLabel: 'layout', count: 1 });
	session.commitCandidates(run, [candidate('a')] as never[]);
	assert.equal(requestRefinementClose(session, messages), false);
	assert.equal(session.status, messages.drawing, 'running takes precedence over unsaved');
	session.finishGrid(run);
	assert.equal(requestRefinementClose(session, messages), false);
	assert.equal(session.status, messages.unsaved);
});
