import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { LineageGraph } from './types.ts';

const identity = <T>(value: T): T => value;
const stateShim = identity as (<T>(value: T) => T) & { raw: <T>(value: T) => T };
stateShim.raw = identity;
(globalThis as unknown as Record<string, unknown>).$state = stateShim;

const { LineageBrowsingState, LineageQueryState } = await import('./lineage-state.svelte.ts');

type PendingRequest = {
	path: string;
	init?: RequestInit;
	resolve: (response: Response) => void;
};

function deferredTransport() {
	const requests: PendingRequest[] = [];
	const apiFetch = (path: string, init?: RequestInit): Promise<Response> => new Promise((resolve) => {
		requests.push({ path, init, resolve });
	});
	return { apiFetch, requests };
}

function jsonResponse(value: unknown, status = 200): Response {
	return new Response(JSON.stringify(value), {
		status,
		headers: { 'Content-Type': 'application/json' }
	});
}

function graph(focus: string, nodes = [focus], edges: LineageGraph['edges'] = []): LineageGraph {
	return {
		focus_node_id: focus,
		nodes: nodes.map((id) => ({ id, state: 'active', at: 1, history: null })),
		edges
	};
}

test('same focus shares its request and a new focus aborts the old request', async () => {
	const { apiFetch, requests } = deferredTransport();
	const state = new LineageQueryState(apiFetch);
	const first = state.load('a');
	const shared = state.load('a', true);
	assert.equal(first, shared);
	assert.equal(requests.length, 1);
	const second = state.load('b');
	assert.equal(requests[0].init?.signal?.aborted, true);
	requests[1].resolve(jsonResponse(graph('b')));
	await second;
	requests[0].resolve(jsonResponse(graph('a')));
	await first;
	assert.equal(state.graph?.focus_node_id, 'b');
});

test('T-267/T-268: the latest base lineage request alone may settle state', async () => {
	const { apiFetch, requests } = deferredTransport();
	const state = new LineageQueryState(apiFetch);

	const first = state.load('node-a');
	const second = state.load('node-b');
	assert.equal(state.loading, true);
	assert.equal(requests[0]?.path, '/api/lineage/node-a?descendant_depth=3&node_limit=200&include_svg=false');
	assert.equal(requests[0]?.init?.cache, 'no-store');
	assert.equal(requests[1]?.path, '/api/lineage/node-b?descendant_depth=3&node_limit=200&include_svg=false');

	requests[1]?.resolve(jsonResponse(graph('node-b')));
	await second;
	requests[0]?.resolve(jsonResponse(graph('node-a')));
	await first;

	assert.equal(state.graph?.focus_node_id, 'node-b');
	assert.equal(state.loading, false);
	assert.equal(state.error, null);

	await state.load('node-b');
	assert.equal(requests.length, 2, 'the loaded focus is not fetched twice');
	const forced = state.load('node-b', true);
	assert.equal(requests.length, 3);
	requests[2]?.resolve(jsonResponse(graph('node-b')));
	await forced;

	const failed = state.load('node-c');
	requests[3]?.resolve(jsonResponse({}, 503));
	await failed;
	assert.equal(state.graph, null);
	assert.equal(state.error, 'HTTP 503');
	assert.equal(state.loading, false);
});

test('T-273: a same-tree refresh retains browsing state but fresh roots and rejected access discard it', async () => {
	const { apiFetch, requests } = deferredTransport();
	const browsing = new LineageBrowsingState();
	const state = new LineageQueryState(apiFetch, browsing);
	const initial: LineageGraph = {
		focus_node_id: 'shown',
		nodes: [
			{ id: 'root', state: 'active', at: 1, history: null },
			{ id: 'shown', state: 'active', at: 2, history: { id: 'old-history', input: 'remembered work', ddl: null, score: { instructions: [] }, svg: '<svg/>', at: 2, starred: false, for_revision: false, for_share: false } }
		],
		edges: [{ id: 'root-shown', parent_node_id: 'root', child_node_id: 'shown', derivation_kind: 'replay' }]
	};
	state.graph = initial;
	browsing.reconcileGraph(initial);
	browsing.expandedNodeIds = ['root', 'shown'];
	browsing.overviewOpen = true;
	browsing.overviewScale = 0.7;
	browsing.setScroll(false, { left: 13, top: 21 });
	browsing.setScroll(true, { left: 34, top: 55 });

	const refresh = state.load('shown', true);
	assert.equal(requests[0]?.path, '/api/lineage/root?descendant_depth=200&node_limit=200&include_svg=false');
	requests[0]?.resolve(jsonResponse({
		focus_node_id: 'root',
		nodes: [
			{ id: 'root', state: 'active', at: 1, history: null },
			{ id: 'shown', state: 'active', at: 2, redacted: 'not_permitted', history: null }
		],
		edges: [{ id: 'root-shown', parent_node_id: 'root', child_node_id: 'shown', derivation_kind: 'replay' }]
	}));
	await refresh;
	browsing.reconcileGraph(state.graph);

	assert.equal(state.graph?.focus_node_id, 'shown');
	assert.equal(state.graph?.nodes.find((node) => node.id === 'shown')?.redacted, 'not_permitted');
	assert.equal(state.graph?.nodes.find((node) => node.id === 'shown')?.history, null, 'fresh redaction must replace retained history');
	assert.deepEqual(browsing.expandedNodeIds, ['root', 'shown']);
	assert.equal(browsing.overviewOpen, true);
	assert.equal(browsing.overviewScale, 0.7);
	assert.deepEqual(browsing.scrollFor(false), { left: 13, top: 21 });
	assert.deepEqual(browsing.scrollFor(true), { left: 34, top: 55 });

	const newRoot = state.load('new-shown', true);
	assert.equal(requests[1]?.path, '/api/lineage/root?descendant_depth=200&node_limit=200&include_svg=false');
	requests[1]?.resolve(jsonResponse(graph('new-shown', ['new-root', 'new-shown'], [
		{ id: 'new-root-shown', parent_node_id: 'new-root', child_node_id: 'new-shown', derivation_kind: 'replay' }
	])));
	await newRoot;
	browsing.reconcileGraph(state.graph);
	assert.equal(browsing.treeId, 'new-root');
	assert.deepEqual(browsing.expandedNodeIds, ['new-shown']);
	assert.equal(browsing.overviewOpen, false);
	assert.equal(browsing.overviewScale, 1);
	assert.deepEqual(browsing.scrollFor(false), { left: 0, top: 0 });
	assert.deepEqual(browsing.scrollFor(true), { left: 0, top: 0 });

	browsing.overviewOpen = true;
	const rejected = state.load('denied', true);
	assert.equal(requests[2]?.path, '/api/lineage/new-root?descendant_depth=200&node_limit=200&include_svg=false');
	requests[2]?.resolve(jsonResponse({}, 403));
	await rejected;
	assert.equal(state.graph, null);
	assert.equal(browsing.treeId, null);
	assert.deepEqual(browsing.expandedNodeIds, []);
	assert.equal(browsing.overviewOpen, false);
});

test('T-268: reset invalidates a response already in flight', async () => {
	const { apiFetch, requests } = deferredTransport();
	const state = new LineageQueryState(apiFetch);

	const pending = state.load('node-a');
	state.reset();
	requests[0]?.resolve(jsonResponse(graph('node-a')));
	await pending;

	assert.equal(state.graph, null);
	assert.equal(state.loading, false);
	assert.equal(state.error, null);
});

test('T-269: a branch merges by id only while the same focus is current', async () => {
	const { apiFetch, requests } = deferredTransport();
	const state = new LineageQueryState(apiFetch);
	state.graph = graph('focus', ['focus', 'existing'], [
		{ id: 'edge-existing', parent_node_id: 'focus', child_node_id: 'existing', derivation_kind: 'replay' }
	]);

	const merge = state.loadBranch('existing');
	assert.equal(requests[0]?.path, '/api/lineage/existing?descendant_depth=1&node_limit=200&include_svg=false');
	requests[0]?.resolve(jsonResponse(graph('existing', ['existing', 'child'], [
		{ id: 'edge-child', parent_node_id: 'existing', child_node_id: 'child', derivation_kind: 'variation' }
	])));
	await merge;

	assert.deepEqual(state.graph?.nodes.map((node) => node.id), ['focus', 'existing', 'child']);
	assert.deepEqual(state.graph?.edges.map((edge) => edge.id), ['edge-existing', 'edge-child']);
	assert.equal(state.graph?.focus_node_id, 'focus');

	const stale = state.loadBranch('child');
	state.graph = graph('other');
	requests[1]?.resolve(jsonResponse(graph('child', ['child', 'late'])));
	await stale;
	assert.equal(state.graph?.focus_node_id, 'other');
	assert.deepEqual(state.graph?.nodes.map((node) => node.id), ['other']);
});

test('T-270: overview starts at the loaded root and keeps the selected focus', async () => {
	const { apiFetch, requests } = deferredTransport();
	const state = new LineageQueryState(apiFetch);
	state.graph = graph('focus', ['root', 'focus'], [
		{ id: 'root-focus', parent_node_id: 'root', child_node_id: 'focus', derivation_kind: 'replay' }
	]);

	const pending = state.loadOverview('fallback');
	assert.equal(requests[0]?.path, '/api/lineage/root?descendant_depth=200&node_limit=200&include_svg=false');
	requests[0]?.resolve(jsonResponse(graph('root', ['root', 'focus', 'descendant'])));
	await pending;

	assert.equal(state.graph?.focus_node_id, 'focus');
	assert.deepEqual(state.graph?.nodes.map((node) => node.id), ['root', 'focus', 'descendant']);

	const stale = state.loadOverview(null);
	const replacement = state.load('replacement', true);
	requests[2]?.resolve(jsonResponse(graph('replacement')));
	await replacement;
	requests[1]?.resolve(jsonResponse(graph('root', ['root', 'late'])));
	await stale;
	assert.equal(state.graph?.focus_node_id, 'replacement');
	assert.deepEqual(state.graph?.nodes.map((node) => node.id), ['replacement']);
});

test('T-272: named history projections update only the matching lineage node', () => {
	const state = new LineageQueryState(async () => jsonResponse({}));
	state.graph = {
		focus_node_id: 'node-a',
		nodes: [
			{
				id: 'node-a',
				state: 'active',
				at: 1,
				history: {
					id: 'history-a',
					input: 'a',
					ddl: null,
					score: { instructions: [] },
					svg: '',
					at: 1,
					starred: false,
					for_revision: false,
					for_share: false
				}
			},
			{ id: 'node-b', state: 'active', at: 2, history: null }
		],
		edges: []
	};

	state.applyStarState({ id: 'history-a', starred: true, note: 'kept' });
	state.applyForRevisionState({ id: 'history-a', for_revision: true });
	state.applyForShareState({ id: 'history-a', for_share: true, share_group_id: 'group-a' });

	const history = state.graph?.nodes[0]?.history;
	assert.equal(history?.starred, true);
	assert.equal(history?.note, 'kept');
	assert.equal(history?.for_revision, true);
	assert.equal(history?.for_share, true);
	assert.equal(history?.share_group_id, 'group-a');
	assert.equal(state.graph?.nodes[1]?.history, null);
});

test('a branch or overview read is aborted by the next read (11-28 review B4)', async () => {
	const { apiFetch, requests } = deferredTransport();
	const state = new LineageQueryState(apiFetch);
	const base = state.load('a');
	requests[0].resolve(jsonResponse(graph('a', ['a', 'b'])));
	await base;
	const branch = state.loadBranch('b');
	const overview = state.loadOverview('a');
	assert.equal(requests[1].init?.signal?.aborted, true);
	const focus = state.load('c');
	assert.equal(requests[2].init?.signal?.aborted, true);
	requests[1].resolve(jsonResponse(graph('b')));
	requests[2].resolve(jsonResponse(graph('a')));
	requests[3].resolve(jsonResponse(graph('c')));
	await Promise.all([branch, overview, focus]);
	assert.equal(state.graph?.focus_node_id, 'c');
	assert.equal(state.error, null);
});
