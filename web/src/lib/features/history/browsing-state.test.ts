import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { HistoryItem } from '../../historyManagerState.svelte.ts';

const identity = <T>(value: T): T => value;
const stateShim = identity as (<T>(value: T) => T) & { raw: <T>(value: T) => T };
stateShim.raw = identity;
const runeHost = globalThis as unknown as Record<string, unknown>;
runeHost.$state = stateShim;
runeHost.$derived = identity;

const { HistoryBrowsingState } = await import('./browsing-state.svelte.ts');
const { workOnCanvas } = await import('./canvas-work.ts');
const { projectHistoryCurrentWork } = await import('./current-work.ts');

type PendingRequest = {
	path: string;
	init?: RequestInit;
	resolve: (response: Response) => void;
};

function work(id: string, at = 1): HistoryItem {
	return {
		id,
		input: id,
		ddl: null,
		score: { instructions: [] },
		svg: '',
		at
	};
}

function jsonResponse(value: unknown, status = 200): Response {
	return new Response(JSON.stringify(value), {
		status,
		headers: { 'Content-Type': 'application/json' }
	});
}

function deferredTransport() {
	const requests: PendingRequest[] = [];
	const apiFetch = (path: string, init?: RequestInit): Promise<Response> => new Promise((resolve) => {
		requests.push({ path, init, resolve });
	});
	return { apiFetch, requests };
}

test('cancelling a work selection aborts its strip request and ignores a late answer', async () => {
	const { apiFetch, requests } = deferredTransport();
	const { state } = makeState(apiFetch);
	const controller = new AbortController();
	const pending = state.syncToItem(work('old'), controller.signal);
	controller.abort();
	assert.equal(requests[0].init?.signal?.aborted, true);
	requests[0].resolve(jsonResponse({ items: [work('old')], total: 1, offset: 0 }));
	await pending;
	assert.notEqual(state.items[0]?.id, 'old');
});

function makeState(apiFetch: (path: string, init?: RequestInit) => Promise<Response>) {
	const controls = {
		signedIn: true,
		drawing: false,
		visible: true,
		locked: false,
		currentId: null as string | null,
		currentItem: null as HistoryItem | null,
		now: 10_000,
		starredNotices: 0,
		otherNotices: 0,
		cleared: [] as string[][]
	};
	const state = new HistoryBrowsingState({
		apiFetch,
		signedIn: () => controls.signedIn,
		drawing: () => controls.drawing,
		visible: () => controls.visible,
		navigationLocked: () => controls.locked,
		currentHistoryId: () => controls.currentId,
		currentItem: () => controls.currentItem,
		managerPageSize: () => 5,
		now: () => controls.now,
		// One notice per clearing; it names every filter that was on.
		onFiltersCleared: (cleared) => {
			controls.cleared.push(cleared);
			if (cleared.includes('starred')) controls.starredNotices += 1;
			else controls.otherNotices += 1;
		}
	});
	void state.resize(3);
	return { state, controls };
}

test('canvas search carries its query through strip paging and clears back to ordinary history', async () => {
	const calls: string[] = [];
	const { state, controls } = makeState(async (path) => {
		calls.push(path);
		const params = new URL(path, 'https://inku.invalid').searchParams;
		const offset = Number(params.get('offset'));
		return jsonResponse({ items: [work(params.has('q') ? `match-${offset}` : 'ordinary')], total: 6, offset });
	});
	await state.fetchOffset(0);
	controls.currentId = 'ordinary';
	assert.deepEqual(state.manager.activeItems.map((item) => item.id), ['ordinary']);
	await state.setSearch(' 青い円 ');
	assert.equal(state.filtered, true);
	assert.equal(state.cursor, -1, 'search does not highlight a different work from the one still on the canvas');
	assert.equal(new URL(calls.at(-1)!, 'https://inku.invalid').searchParams.get('q'), '青い円');
	assert.match(calls.at(-1)!, /canvas_search=true/);
	assert.deepEqual(state.manager.activeItems.map((item) => item.id), ['ordinary']);
	await state.movePage('older');
	const page = new URL(calls.at(-1)!, 'https://inku.invalid').searchParams;
	assert.equal(page.get('q'), '青い円');
	assert.equal(page.get('canvas_search'), 'true');
	assert.equal(page.get('offset'), '3');
	await state.setSearch('');
	assert.equal(state.filtered, false);
	assert.equal(state.search, '');
	assert.equal(state.offset, 0);
	assert.equal(new URL(calls.at(-1)!, 'https://inku.invalid').searchParams.has('q'), false);
	assert.deepEqual(state.items.map((item) => item.id), ['ordinary']);
});

test('canvas search clearing rejects late matches and a failed search never presents old works as matches', async () => {
	const { apiFetch, requests } = deferredTransport();
	const { state } = makeState(apiFetch);
	const first = state.setSearch('abcde');
	const clear = state.setSearch('');
	assert.equal(requests[0].init?.signal?.aborted, true);
	requests[1].resolve(jsonResponse({ items: [work('ordinary')], total: 1, offset: 0 }));
	await clear;
	requests[0].resolve(jsonResponse({ items: [work('late-match')], total: 1, offset: 0 }));
	await first;
	assert.deepEqual(state.items.map((item) => item.id), ['ordinary']);
	assert.equal(state.searchFailed, false);
	const failed = state.setSearch('missing');
	assert.deepEqual(state.items, []);
	requests[2].resolve(jsonResponse({}, 500));
	assert.equal(await failed, false);
	assert.equal(state.searchFailed, true);
	assert.equal(state.search, 'missing');
	assert.deepEqual(state.items, []);
});

test('T-275: only the latest strip request settles items, offset, and busy state', async () => {
	const { apiFetch, requests } = deferredTransport();
	const { state, controls } = makeState(apiFetch);

	const first = state.fetchOffset(0);
	const second = state.fetchOffset(3);
	assert.equal(state.fetchInFlight, 1);
	assert.equal(requests[0]?.init?.signal?.aborted, true);
	assert.equal(requests[1]?.init?.signal?.aborted, false);
	assert.match(requests[0]?.path ?? '', /^\/api\/history\?offset=0&limit=3&include_svg=false$/);
	assert.match(requests[1]?.path ?? '', /^\/api\/history\?offset=3&limit=3&include_svg=false$/);
	controls.now = 20_000;
	await state.refreshExternal();
	assert.equal(requests.length, 2, 'background refresh does not compete with the pending page');

	requests[1]?.resolve(jsonResponse({ items: [work('newer')], total: 8, offset: 3 }));
	await second;
	assert.equal(state.fetchInFlight, 0, 'navigation resumes without waiting for the obsolete page');
	requests[0]?.resolve(jsonResponse({ items: [work('stale')], total: 8, offset: 0 }));
	await first;

	assert.deepEqual(state.items.map((item) => item.id), ['newer']);
	assert.equal(state.offset, 3);
	assert.equal(state.fetchInFlight, 0);

	controls.signedIn = false;
	assert.equal(await state.fetchOffset(0), 'failed');
	assert.deepEqual(state.items, []);
	assert.equal(state.total, 0);
	assert.equal(state.offset, 0);

	controls.signedIn = true;
	const invalidated = state.fetchOffset(0);
	state.clear();
	assert.equal(requests[2]?.init?.signal?.aborted, true);
	requests[2]?.resolve(jsonResponse({ items: [work('after-reset')], total: 1, offset: 0 }));
	await invalidated;
	assert.deepEqual(state.items, []);
	assert.deepEqual(state.manager.activeItems, []);
});

test('a superseded anchor lookup does not clear filters', async () => {
	const { apiFetch, requests } = deferredTransport();
	const { state, controls } = makeState(apiFetch);
	state.items = [work('previous')];
	state.cursor = 0;
	state.starredOnly = true;
	const sync = state.syncToItem(work('wanted'));
	const newer = state.fetchOffset(0);
	requests[0].resolve(jsonResponse({ items: [], total: 0 }));
	await sync;
	assert.equal(state.starredOnly, true);
	assert.equal(state.cursor, -1);
	assert.equal(controls.starredNotices, 0);
	requests[1].resolve(jsonResponse({ items: [work('previous')], total: 1, offset: 0 }));
	await newer;
});

test('an older selection does not restart or abort the newer selection', async () => {
	const { apiFetch, requests } = deferredTransport();
	const { state, controls } = makeState(apiFetch);
	controls.currentItem = work('new');
	const first = state.syncToItem(work('old'));
	const second = state.syncToItem(work('new'));
	requests[0].resolve(jsonResponse({ items: [work('old')], total: 1, offset: 0 }));
	await first;
	assert.equal(requests.length, 2);
	assert.equal(requests[1].init?.signal?.aborted, false);
	requests[1].resolve(jsonResponse({ items: [work('new')], total: 1, offset: 0 }));
	await second;
	assert.equal(state.items[state.cursor]?.id, 'new');
});

test('search clears the old selection when the opened work is not in the strip', async () => {
	const { state } = makeState(async () => jsonResponse({ items: [work('old')], total: 1, offset: 0 }));
	await state.setSearch('old');
	state.select(0);
	assert.equal(state.cursor, 0);
	await state.syncToItem(work('different'));
	assert.equal(state.cursor, -1);
});

test('T-276/T-278: anchored selection clears strip filters and seeds the one manager', async () => {
	const calls: string[] = [];
	const { state, controls } = makeState(async (path) => {
		calls.push(path);
		if (path.includes('starred=true')) {
			return jsonResponse({ items: [], total: 1, offset: 0 });
		}
		return jsonResponse({ items: [work('anchor')], total: 1, offset: 0 });
	});
	state.starredOnly = true;
	state.forRevisionOnly = true;
	state.forShareOnly = true;
	state.modelFilter = { label: 'GPT A', models: ['gpt-a'], unrecorded: false };
	controls.currentItem = work('anchor');

	await state.syncToItem(controls.currentItem);

	assert.equal(state.cursor, 0);
	assert.equal(state.starredOnly, false);
	assert.equal(state.forRevisionOnly, false);
	assert.equal(state.forShareOnly, false);
	assert.equal(state.modelFilter, null);
	assert.equal(controls.starredNotices, 1);
	assert.equal(controls.otherNotices, 0);
	assert.deepEqual(controls.cleared, [['starred', 'forRevision', 'forShare', 'model']]);
	assert.match(calls.at(-1) ?? '', /anchor_id=anchor/);

	await state.fetchOffset(0);
	assert.deepEqual(state.manager.activeItems.map((item) => item.id), ['anchor']);
	assert.equal(state.manager.activeTotal, 1);
});

test('T-277: navigation applies the canonical target after a page arrives', async () => {
	const { state, controls } = makeState(async (path) => {
		const offset = Number(new URL(path, 'https://inku.invalid').searchParams.get('offset'));
		return jsonResponse({
			items: [work(`w-${offset}`), work(`w-${offset + 1}`), work(`w-${offset + 2}`)],
			total: 6,
			offset
		});
	});
	await state.fetchOffset(0);
	state.select(2);

	const older = await state.move('older');
	assert.equal(older?.id, 'w-3');
	assert.equal(state.offset, 3);
	assert.equal(state.cursor, 0);

	controls.locked = true;
	assert.equal(await state.move('newer'), null);
	controls.locked = false;

	await state.resize(4);
	assert.equal(state.windowSize, 4);
	assert.equal(state.offset, 0);
});

test('T-279: external refresh probes first, skips an unchanged list, and fetches a changed one', async () => {
	const calls: string[] = [];
	let serverState = { total: 1, newest_at: 1, newest_id: 'held' };
	const { state, controls } = makeState(async (path) => {
		calls.push(path);
		if (path === '/api/history/state') return jsonResponse(serverState);
		return jsonResponse({ items: [work(serverState.newest_id, serverState.newest_at)], total: serverState.total, offset: 0 });
	});
	await state.fetchOffset(0);
	calls.length = 0;
	controls.now = 20_000;

	await state.refreshExternal();
	assert.deepEqual(calls, ['/api/history/state']);

	serverState = { total: 2, newest_at: 2, newest_id: 'fresh' };
	controls.now = 26_000;
	await state.refreshExternal();
	assert.equal(calls[1], '/api/history/state');
	assert.match(calls[2] ?? '', /^\/api\/history\?/);
	assert.equal(state.items[0]?.id, 'fresh');
});

test('T-279: a failed external state probe falls through to the safe listing fetch', async () => {
	const calls: string[] = [];
	const { state, controls } = makeState(async (path) => {
		calls.push(path);
		if (path === '/api/history/state') return jsonResponse({}, 503);
		return jsonResponse({ items: [work('fallback')], total: 1, offset: 0 });
	});
	controls.now = 20_000;

	await state.refreshExternal();

	assert.deepEqual(calls.slice(0, 1), ['/api/history/state']);
	assert.match(calls[1] ?? '', /^\/api\/history\?/);
	assert.equal(state.items[0]?.id, 'fallback');
});

test('a library opened during an external refresh receives the refreshed page', async () => {
	let finishProbe!: (response: Response) => void;
	const { state, controls } = makeState(async (path) => {
		if (path === '/api/history/state') return new Promise<Response>((resolve) => { finishProbe = resolve; });
		return jsonResponse({ items: [work('fresh')], total: 1, offset: 0 });
	});
	controls.now = 20_000;
	let managerFetches = 0;
	state.manager.fetch = async () => { managerFetches += 1; };
	const refresh = state.refreshExternal();
	state.manager.open = true;
	finishProbe(jsonResponse({ total: 1, newest_at: 1, newest_id: 'fresh' }));
	await refresh;
	assert.equal(managerFetches, 1);
});

test('T-280: save/run refresh and named mark projections update browsing state', async () => {
	const calls: string[] = [];
	const { state, controls } = makeState(async (path) => {
		calls.push(path);
		return jsonResponse({ items: [work('active')], total: 4, offset: 0 });
	});
	await state.fetchOffset(0);
	controls.currentId = 'active';
	await state.refreshAfterServerSave();
	assert.equal(state.cursor, 0);

	state.applyStarState({ id: 'active', starred: true, note: 'kept' });
	state.applyForRevisionState({ id: 'active', for_revision: true });
	state.applyForShareState({ id: 'active', for_share: true, share_group_id: 'group-a' });
	assert.equal(state.items[0]?.starred, true);
	assert.equal(state.items[0]?.note, 'kept');
	assert.equal(state.items[0]?.for_revision, true);
	assert.equal(state.items[0]?.for_share, true);
	assert.equal(state.items[0]?.share_group_id, 'group-a');

	state.offset = 3;
	await state.refreshAfterRun();
	assert.match(calls.at(-1) ?? '', /offset=3/);
});

/** A listing of six works; the filters and the search leave w-4 and w-5. */
function filteredListing(displayed: string | null) {
	const all = [0, 1, 2, 3, 4, 5].map((index) => work(`w-${index}`));
	const made = makeState(async (path) => {
		const params = new URL(path, 'https://inku.invalid').searchParams;
		const narrowed = ['starred', 'for_revision', 'for_share', 'model', 'q'].some((name) => params.has(name));
		const listed = narrowed ? all.slice(4) : all;
		const offset = Number(params.get('offset'));
		return jsonResponse({ items: listed.slice(offset, offset + 3), total: listed.length, offset });
	});
	made.controls.currentId = displayed;
	return made;
}
const answered = () => new Promise((resolve) => setTimeout(resolve, 0));
type Listing = ReturnType<typeof filteredListing>['state'];
const NARROWINGS: [string, (state: Listing) => unknown][] = [
	['starred', (state) => state.setStarredOnly(true)],
	['revision', (state) => state.setForRevisionOnly(true)],
	['shared', (state) => state.setForShareOnly(true)],
	['model', (state) => state.setModelFilter({ label: 'A', models: ['a'], unrecorded: false })],
	['search', (state) => state.setSearch('found')],
];

test('narrowing the strip marks the work on the canvas or none, and every button then starts at the head', async () => {
	for (const [name, narrow] of NARROWINGS) {
		for (const button of ['older', 'newer', 'latest'] as const) {
			const { state } = filteredListing('w-1');
			await state.fetchOffset(0);
			assert.equal(state.cursor, 1);
			await narrow(state);
			await answered();
			assert.equal(state.total, 2, name);
			assert.equal(state.cursor, -1, `${name}: the first match is not the displayed work`);
			assert.equal((state.destination('work', button) as HistoryItem).id, 'w-4');
			assert.equal((await state.move(button))?.id, 'w-4', `${name} ${button}`);
		}
		const { state } = filteredListing('w-5');
		await narrow(state);
		await answered();
		assert.equal(state.items[state.cursor]?.id, 'w-5', `${name}: a displayed work that matches keeps its mark`);
		assert.equal(state.destination('work', 'older'), null);
	}
	const oldest = filteredListing('w-1').state;
	oldest.setStarredOnly(true);
	await answered();
	assert.equal((await oldest.movePage('oldest'))?.id, 'w-5');
});

test('clearing the conditions finds the displayed work again, or marks none', async () => {
	for (const [displayed, cursor] of [['w-1', 1], ['w-4', -1]] as const) {
		const { state } = filteredListing(displayed);
		state.setStarredOnly(true);
		await answered();
		state.clearConditions();
		await answered();
		assert.equal(state.total, 6);
		assert.equal(state.cursor, cursor);
	}
});

test('an empty canvas or an unsaved picture marks no work, however the strip is read again', async () => {
	const reads: [string, (state: Listing) => unknown][] = [
		...NARROWINGS,
		['clear', async (state) => { state.setStarredOnly(true); await answered(); state.clearConditions(); }],
		['page', (state) => state.fetchOffset(3)],
		['width', (state) => state.resize(2)],
		['save', (state) => state.refreshAfterServerSave()],
		['outside', (state) => state.refreshExternal(true)],
	];
	for (const [name, read] of reads) {
		const { state, controls } = filteredListing(null);
		await state.fetchOffset(0);
		assert.equal(state.cursor, -1, name);
		controls.now = 60_000;
		await read(state);
		await answered();
		assert.ok(state.items.length > 0, name);
		assert.equal(state.cursor, -1, name);
		assert.equal((await state.move('older'))?.id, state.items[0]?.id, name);
	}
});

test('the mark follows the canvas: the first work opened at start, a batch line shown after its save, then none', async () => {
	const { state, controls } = filteredListing(null);
	await state.fetchOffset(0);
	assert.equal(state.cursor, -1, 'nothing is opened yet');
	assert.equal(state.select(0)?.id, 'w-0', 'the start opens the head of the listing without a mark to go by');
	controls.currentId = 'w-0';
	await state.fetchOffset(0);
	assert.equal(state.cursor, 0);
	controls.currentId = 'w-2';
	state.markDisplayed();
	assert.equal(state.cursor, 2);
	controls.currentId = null;
	state.markDisplayed();
	assert.equal(state.cursor, -1);
});

test('starring another thumbnail under a filter leaves the mark on the displayed work', async () => {
	const { state } = filteredListing('w-1');
	await state.fetchOffset(0);
	assert.equal(await state.fetchOffset(0, { anchorId: 'w-2' }), 'found');
	assert.equal(state.items[state.cursor]?.id, 'w-1');
	assert.equal(await state.fetchOffset(0, { anchorId: 'gone' }), 'missing');
	assert.equal(state.items[state.cursor]?.id, 'w-1');
});

test('an empty history marks nothing', async () => {
	const { state } = makeState(async () => jsonResponse({ items: [], total: 0, offset: 0 }));
	await state.fetchOffset(0);
	assert.equal(state.cursor, -1);
	assert.equal(state.select(0), null);
	assert.deepEqual(state.navDisabled, { latest: true, newer: true, older: true });
});

test('a new width keeps the marked work in the strip', async () => {
	const { state } = filteredListing('w-5');
	await state.fetchOffset(3);
	assert.equal(state.cursor, 2);
	await state.resize(2);
	assert.equal(state.offset, 4);
	assert.equal(state.items[state.cursor]?.id, 'w-5');
});

test('a drawing that starts, stops or is saved: the mark stays with the picture on the canvas', async () => {
	const { state, controls } = filteredListing(null);
	await state.fetchOffset(0);
	const opened = state.items[1];
	const result = projectHistoryCurrentWork(opened).result;
	assert.equal(result.history_id ?? null, null, 'an opened work leaves no id in the result, so the held work names it');
	const held = { item: opened, result };
	const show = (live: HistoryItem | null, picture: unknown) => { controls.currentId = workOnCanvas(live, held, picture)?.id ?? null; };
	show(opened, result);
	state.markDisplayed();
	assert.equal(state.cursor, 1);
	// The drawing starts: the opened work is let go, its picture stays, and so it does when stopped.
	show(null, result);
	state.clearSelection();
	assert.equal(state.cursor, 1);
	await state.refreshAfterServerSave();
	assert.equal(state.cursor, 1, 'a listing read meanwhile keeps it');
	// The new work is saved and shown.
	show(state.items[0], { history_id: 'w-0' });
	state.markDisplayed();
	assert.equal(state.cursor, 0);
	// A failure, New and a move to the trash leave no picture; another unsaved picture is not the held work.
	for (const picture of [null, { ...result }]) {
		show(null, picture);
		state.clearSelection();
		assert.equal(state.cursor, -1);
	}
});
