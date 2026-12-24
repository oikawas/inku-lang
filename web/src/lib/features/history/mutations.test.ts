import assert from 'node:assert/strict';
import test from 'node:test';

import type { HistoryItem } from '../../historyManagerState.svelte.ts';
import { HistoryMutationError, HistoryMutations, type HistoryBulkMutationPath } from './mutations.ts';

const work = (overrides: Partial<HistoryItem> = {}): HistoryItem => ({
	id: 'work-1',
	input: 'mist',
	ddl: 'mist',
	score: { instructions: [] },
	svg: '<svg/>',
	at: 1,
	starred: false,
	for_revision: false,
	for_share: false,
	share_group_id: null,
	...overrides
});

const jsonResponse = (body: unknown, status = 200): Response => new Response(
	JSON.stringify(body),
	{ status, headers: { 'Content-Type': 'application/json' } }
);

function harness(responder: (path: string, init?: RequestInit) => Promise<Response>) {
	const calls: Array<{ path: string; init?: RequestInit }> = [];
	const projections: string[] = [];
	const refreshes: string[] = [];
	const warnings: string[] = [];
	const failures: Array<[string, unknown]> = [];
	let current: HistoryItem | null = work();
	let focusedLineageNodeId: string | null = 'node-1';

	const manager = {
		open: true,
		starredOnly: false,
		forRevisionOnly: false,
		forShareOnly: false,
		selectedIds: ['work-1'],
		async fetch() { refreshes.push('manager'); }
	};
	const browsing = {
		items: [work()],
		offset: 0,
		cursor: 0,
		windowSize: 2,
		starredOnly: false,
		forRevisionOnly: false,
		forShareOnly: false,
		manager,
		applyStarState(item: { id?: string; starred?: boolean; note?: string | null }) {
			projections.push(`browse:star:${String(item.starred)}:${String(item.note)}`);
		},
		applyForRevisionState(item: { id?: string; for_revision?: boolean }) {
			projections.push(`browse:revision:${String(item.for_revision)}`);
		},
		applyForShareState(item: { id?: string; for_share?: boolean; share_group_id?: string | null }) {
			projections.push(`browse:share:${String(item.for_share)}:${String(item.share_group_id)}`);
		},
		clearStarredFilter() { this.starredOnly = false; projections.push('filter:star:clear'); },
		clearForRevisionFilter() { this.forRevisionOnly = false; projections.push('filter:revision:clear'); },
		clearForShareFilter() { this.forShareOnly = false; projections.push('filter:share:clear'); },
		clearSelection() { this.cursor = -1; projections.push('selection:clear'); },
		async syncToItem(item: HistoryItem) { projections.push(`selection:sync:${item.id}`); },
		async fetchOffset(offset: number, options?: { anchorId?: string }) {
			refreshes.push(`strip:${offset}:${options?.anchorId ?? ''}`);
			return 'found' as const;
		},
		async fetchTrashPage() { refreshes.push('trash'); }
	};

	const mutations = new HistoryMutations({
		apiFetch: async (path, init) => {
			calls.push({ path, init });
			return await responder(path, init);
		},
		signedIn: () => true,
		browsing,
		currentItem: () => current,
		setCurrentItem: (item) => {
			current = item;
			projections.push(`current:${item?.id ?? 'none'}:${String(item?.starred)}:${String(item?.for_revision)}:${String(item?.for_share)}:${String(item?.trashed)}`);
		},
		applyCurrentResultStarState: (item) => projections.push(`result:star:${String(item.starred)}:${String(item.note)}`),
		applyLineageStarState: (item) => projections.push(`lineage:star:${String(item.starred)}:${String(item.note)}`),
		applyLineageForRevisionState: (item) => projections.push(`lineage:revision:${String(item.for_revision)}`),
		applyLineageForShareState: (item) => projections.push(`lineage:share:${String(item.for_share)}:${String(item.share_group_id)}`),
		focusedLineageNodeId: () => focusedLineageNodeId,
		reloadLineage: async (id) => { refreshes.push(`lineage:${id}`); },
		displayCurrentItem: (item) => { current = item; projections.push(`display:${item.id}`); },
		clearCurrentWork: () => { current = null; projections.push('display:clear'); },
		markFailed: (mark, cause) => failures.push([mark, cause]),
		warn: (message) => warnings.push(message)
	});

	return {
		mutations,
		calls,
		projections,
		refreshes,
		warnings,
		failures,
		browsing,
		manager,
		current: () => current,
		setCurrent: (item: HistoryItem | null) => { current = item; },
		setFocusedLineageNodeId: (id: string | null) => { focusedLineageNodeId = id; }
	};
}

test('T-284/T-285: each mark owns its endpoint, optimistic projection, and server projection', async () => {
	const cases = [
		{
			name: 'star',
			path: '/api/history/work-1/star',
			body: { starred: true },
			updated: work({ starred: true, note: 'kept' }),
			run: (owner: HistoryMutations) => owner.toggleStar(work())
		},
		{
			name: 'revision',
			path: '/api/history/work-1/for-revision',
			body: { for_revision: true },
			updated: work({ for_revision: true }),
			run: (owner: HistoryMutations) => owner.toggleForRevision(work())
		},
		{
			name: 'share',
			path: '/api/history/work-1/for-share',
			body: { for_share: true },
			updated: work({ for_share: true, share_group_id: 'group-7' }),
			run: (owner: HistoryMutations) => owner.toggleForShare(work())
		}
	] as const;

	for (const item of cases) {
		const h = harness(async () => jsonResponse(item.updated));
		await item.run(h.mutations);
		assert.equal(h.calls.length, 1, item.name);
		assert.equal(h.calls[0]?.path, item.path, item.name);
		assert.equal(h.calls[0]?.init?.method, 'PATCH', item.name);
		assert.deepEqual(JSON.parse(String(h.calls[0]?.init?.body)), item.body, item.name);
		assert.match(h.projections[0] ?? '', new RegExp(`browse:${item.name}`), `${item.name} did not project optimistically first`);
		assert.ok(h.projections.some((entry) => entry.startsWith(`lineage:${item.name}`)), `${item.name} missed lineage`);
	}
});

test('T-285/T-287: failures roll back, and optimistic share never invents a destination', async () => {
	const h = harness(async () => { throw new Error('offline'); });
	const original = work({ for_share: false, share_group_id: 'group-old' });
	h.setCurrent(original);
	await h.mutations.toggleForShare(original);
	assert.equal(h.projections[0], 'browse:share:true:group-old');
	assert.ok(h.projections.includes('browse:share:false:group-old'));
	assert.deepEqual(h.warnings, ['failed to update the share mark']);
});

test('a mark that could not be saved is put back and the page is told why', async () => {
	for (const [mark, press] of [
		['star', (owner: HistoryMutations) => owner.toggleStar(work())],
		['revision', (owner: HistoryMutations) => owner.toggleForRevision(work())],
		['share', (owner: HistoryMutations) => owner.toggleForShare(work())],
	] as const) {
		const h = harness(async () => jsonResponse({ detail: { code: 'db_write_locked' } }, 503));
		await press(h.mutations);
		assert.equal(h.failures.length, 1, mark);
		assert.equal(h.failures[0][0], mark);
		const cause = h.failures[0][1];
		assert.ok(cause instanceof HistoryMutationError);
		assert.deepEqual([cause.status, cause.detail], [503, { code: 'db_write_locked' }]);
	}
});

test('T-286: leaving an active mark filter clears it and refreshes only the affected listings', async () => {
	const h = harness(async () => jsonResponse(work({ starred: false })));
	h.browsing.starredOnly = true;
	h.manager.starredOnly = true;
	await h.mutations.toggleStar(work({ starred: true }));
	assert.ok(h.projections.includes('filter:star:clear'));
	assert.deepEqual(h.refreshes, ['strip:0:work-1', 'manager']);
});

test('the current saved result receives optimistic, server, and rollback star projections', async () => {
	const success = harness(async () => jsonResponse(work({ starred: true, note: 'saved' })));
	success.setCurrent(null);
	await success.mutations.toggleStar(work({ starred: false }));
	assert.deepEqual(
		success.projections.filter((entry) => entry.startsWith('result:star:')),
		['result:star:true:undefined', 'result:star:true:saved']
	);

	const failure = harness(async () => { throw new Error('offline'); });
	failure.setCurrent(null);
	await failure.mutations.toggleStar(work({ starred: false }));
	assert.deepEqual(
		failure.projections.filter((entry) => entry.startsWith('result:star:')),
		['result:star:true:undefined', 'result:star:false:undefined']
	);
});

test('T-288: bulk lifecycle mutations keep endpoint, refresh, and displayed-work outcomes together', async () => {
	const cases: Array<{
		path: HistoryBulkMutationPath;
		expectedProjection: string;
	}> = [
		{ path: '/api/history/trash', expectedProjection: 'current:work-1:false:false:false:true' },
		{ path: '/api/history/restore', expectedProjection: 'selection:sync:work-1' },
		{ path: '/api/history/permanent-delete', expectedProjection: 'current:none:undefined:undefined:undefined:undefined' }
	];

	for (const item of cases) {
		const h = harness(async () => new Response(null, { status: 204 }));
		await h.mutations.postIds(item.path, ['work-1']);
		assert.equal(h.calls[0]?.path, item.path);
		assert.deepEqual(JSON.parse(String(h.calls[0]?.init?.body)), { ids: ['work-1'] });
		assert.ok(h.projections.includes(item.expectedProjection), item.path);
		assert.deepEqual(h.refreshes.slice(0, 4), ['strip:0:', 'trash', 'manager', 'lineage:node-1']);
	}
});

test('a closed library is not read again after a change; it reads when it opens (11-28 review E6)', async () => {
	const h = harness(async () => new Response(null, { status: 204 }));
	h.manager.open = false;
	await h.mutations.postIds('/api/history/trash', ['work-1']);
	assert.deepEqual(h.refreshes.slice(0, 3), ['strip:0:', 'trash', 'lineage:node-1']);
	assert.ok(!h.refreshes.includes('manager'));

	const marked = harness(async () => jsonResponse(work({ starred: false })));
	marked.manager.open = false;
	marked.browsing.starredOnly = true;
	marked.manager.starredOnly = true;
	await marked.mutations.toggleStar(work({ starred: true }));
	assert.deepEqual(marked.refreshes, ['strip:0:work-1']);
});

test('T-288: removing the displayed work reseats the canvas on the refreshed strip', async () => {
	const h = harness(async () => new Response(null, { status: 204 }));
	h.browsing.items = [work({ id: 'work-2' })];
	await h.mutations.postIds('/api/history/trash', ['work-1']);
	assert.ok(h.projections.includes('display:work-2'));
});

test('a refused bulk request rejects and leaves the canvas, selection and listing alone', async () => {
	const h = harness(async () => jsonResponse({ detail: 'refused' }, 500));
	await assert.rejects(
		h.mutations.postIds('/api/history/permanent-delete', ['work-1']),
		(error: unknown) => error instanceof HistoryMutationError && error.status === 500 && error.detail === 'refused'
	);
	assert.deepEqual(h.projections, []);
	assert.deepEqual(h.refreshes, []);
	assert.deepEqual(h.manager.selectedIds, ['work-1']);
	assert.equal(h.current()?.id, 'work-1');
});

test('saving a comment keeps the star and reaches every view of the work', async () => {
	const h = harness(async () => jsonResponse(work({ starred: true, note: 'kept' })));
	h.setCurrent(null);
	const saved = await h.mutations.saveNote(work({ starred: true }), '  kept  ');
	assert.equal(h.calls[0]?.path, '/api/history/work-1/star');
	assert.deepEqual(JSON.parse(String(h.calls[0]?.init?.body)), { starred: true, note: 'kept' });
	assert.equal(saved.note, 'kept');
	assert.ok(h.projections.includes('browse:star:true:kept'));
	assert.ok(h.projections.includes('result:star:true:kept'));
	assert.ok(h.projections.includes('lineage:star:true:kept'));

	const failure = harness(async () => jsonResponse({}, 500));
	await assert.rejects(failure.mutations.saveNote(work(), 'lost'));
	assert.deepEqual(failure.projections, []);
});

test('a quick second press is not undone by the first press answering or failing (11-28 review B3)', async () => {
	const answers: Array<(response: Response) => void> = [];
	const owner = harness(() => new Promise<Response>((resolve) => { answers.push(resolve); }));
	const first = owner.mutations.toggleStar(work({ starred: false }));
	const second = owner.mutations.toggleStar(work({ starred: true }));
	await new Promise((resolve) => setTimeout(resolve, 0));
	// The second answer arrives first; the first one, starred as it was then, arrives last.
	answers[1](jsonResponse(work({ starred: false })));
	await second;
	answers[0](jsonResponse(work({ starred: true })));
	await first;
	const stars = owner.projections.filter((line) => line.startsWith('browse:star:'));
	assert.deepEqual(stars, ['browse:star:true:undefined', 'browse:star:false:undefined', 'browse:star:false:undefined']);
	assert.deepEqual(owner.failures, []);
});
