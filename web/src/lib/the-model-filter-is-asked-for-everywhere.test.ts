// Run with: npm run test:unit  (node:test, no test dependency)
//
// The library's model filter (2026-12-08). Every place that asks for a
// filtered listing carries the share mark; each of them has to carry the model
// filter too, or a view disagrees with the menu the reader just set. Counted
// against the share mark, as the share filter itself is counted against the
// revision mark (the-bundle-is-asked-for-everywhere-it-is-shown.test.ts).
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { HistoryManagerState, refreshDerived, works } from './history-manager-harness.ts';
import { appendModelFilter, modelFilterChoices, modelFilterKey } from './features/library/model-filter.ts';

const { HistoryBrowsingState } = await import('./features/history/browsing-state.svelte.ts');

const here = path.dirname(new URL(import.meta.url).pathname);
const read = (relative: string) => fs.readFileSync(path.join(here, relative), 'utf8');
const settle = () => new Promise<void>((resolve) => setImmediate(resolve));
const json = (value: unknown) => new Response(JSON.stringify(value));
const paramsOf = (requestPath: string) => new URL(requestPath, 'https://inku.invalid').searchParams;

test('the choices join the values of one display name, most works first, no record last', () => {
	const display = (model: string) => (model.endsWith('gpt-a') ? 'OpenAI / GPT A' : model === 'claude-b' ? 'Anthropic / Claude B' : model);
	const choices = modelFilterChoices({
		models: [
			{ model: 'claude-b', count: 3 },
			{ model: 'gpt-a', count: 2 },
			{ model: 'openai:gpt-a', count: 2 },
			{ model: 'zeta', count: 1 },
			{ model: 'alpha', count: 1 },
		],
		unrecorded_count: 4,
	}, display, 'No model record');
	assert.deepEqual(choices, [
		{ label: 'OpenAI / GPT A', models: ['gpt-a', 'openai:gpt-a'], unrecorded: false, count: 4 },
		{ label: 'Anthropic / Claude B', models: ['claude-b'], unrecorded: false, count: 3 },
		{ label: 'alpha', models: ['alpha'], unrecorded: false, count: 1 },
		{ label: 'zeta', models: ['zeta'], unrecorded: false, count: 1 },
		{ label: 'No model record', models: [], unrecorded: true, count: 4 },
	]);
	assert.deepEqual(modelFilterChoices({ models: [], unrecorded_count: 0 }, display, 'none'), []);
});

test('a filter goes on the wire as repeated model values and model_unrecorded', () => {
	const params = new URLSearchParams({ offset: '0' });
	appendModelFilter(params, { label: 'GPT A', models: ['gpt-a', 'openai:gpt-a'], unrecorded: false });
	assert.deepEqual(params.getAll('model'), ['gpt-a', 'openai:gpt-a']);
	assert.equal(params.has('model_unrecorded'), false);
	const none = new URLSearchParams();
	appendModelFilter(none, { label: 'No model record', models: [], unrecorded: true });
	assert.equal(none.get('model_unrecorded'), 'true');
	appendModelFilter(none, null);
	assert.deepEqual([...none.keys()], ['model_unrecorded']);
	assert.equal(modelFilterKey(null), '');
	assert.equal(modelFilterKey({ label: 'x', models: ['b', 'a'], unrecorded: false }), modelFilterKey({ label: 'y', models: ['a', 'b'], unrecorded: false }));
});

test('every listing request that carries the share mark carries the model filter', () => {
	const sources = [
		{ name: 'historyManagerState.svelte.ts', source: read('./historyManagerState.svelte.ts') },
		{ name: 'components/HistoryManager.svelte', source: read('./components/HistoryManager.svelte') },
		{ name: 'features/history/browsing-state.svelte.ts', source: read('./features/history/browsing-state.svelte.ts') },
	];
	for (const { name, source } of sources) {
		const share = source.match(/params\.set\('for_share',/g)?.length ?? 0;
		const model = source.match(/appendModelFilter\(params, /g)?.length ?? 0;
		assert.ok(share > 0, name);
		assert.equal(model, share, name);
	}
	const manager = read('./components/HistoryManager.svelte');
	// The groups ask again when the filter changes: it is in the query key and
	// read by the effect, as the marks are.
	assert.match(manager, /const queryKey = JSON\.stringify\(\[[^\]]*modelKey\]\);/);
	assert.match(manager, /historyManagerForShareOnly; modelKey; lineageGroupPage;/);
	assert.match(manager, /function arrowQuery\(\): string \{\n\t\treturn JSON\.stringify\(\[[^\]]*modelFilterKey\(historyManagerModelFilter\)\]\);/);
});

test('the library asks again with the filter, and the cached page without it is not reused', async () => {
	const calls: URLSearchParams[] = [];
	const manager = new HistoryManagerState(async (requestPath) => {
		const params = paramsOf(requestPath);
		calls.push(params);
		return json({ items: works(params.has('model') || params.has('model_unrecorded') ? 2 : 5), total: params.has('model') ? 2 : 5 });
	}, () => {});
	manager.libraryInitialized = true;
	manager.open = true;
	manager.pageSize = 5;
	await manager.fetch({ page: 0 });
	refreshDerived(manager);
	manager.setModelFilter({ label: 'GPT A', models: ['gpt-a', 'openai:gpt-a'], unrecorded: false });
	await settle();
	assert.deepEqual(calls.at(-1)!.getAll('model'), ['gpt-a', 'openai:gpt-a']);
	assert.equal(manager.activeTotal, 2);
	refreshDerived(manager);
	// The page in hand belongs to this filter; the unfiltered one no longer answers.
	assert.equal(manager.preloadMatches('active', 0, 5, '', false, false, false, 2), true);
	assert.equal(manager.preloadMatches('active', 0, 5, '', false, false, false, 2, ''), false);
	manager.openWith([], 2, 0, 'anchor');
	await settle();
	const anchored = calls.find((params) => params.has('anchor_id'));
	assert.deepEqual(anchored?.getAll('model'), ['gpt-a', 'openai:gpt-a']);
	manager.setModelFilter(null);
	await settle();
	assert.equal(calls.at(-1)!.has('model'), false);
	manager.setModelFilter({ label: 'No model record', models: [], unrecorded: true });
	manager.clear();
	assert.equal(manager.modelFilter, null);
});

test('the strip carries its own filter, counts as filtered, and does not seed the library', async () => {
	const calls: string[] = [];
	const state = new HistoryBrowsingState({
		apiFetch: async (requestPath) => {
			calls.push(requestPath);
			return json({ items: works(1), total: 1, offset: 0 });
		},
		signedIn: () => true,
		drawing: () => false,
		visible: () => true,
		navigationLocked: () => false,
		currentHistoryId: () => null,
		currentItem: () => null,
		managerPageSize: () => 5,
		now: () => 10_000,
		onStarredFilterCleared: () => {},
		onOtherFilterCleared: () => {},
	});
	state.setModelFilter({ label: 'Claude B', models: ['claude-b'], unrecorded: false });
	await settle();
	assert.equal(state.filtered, true);
	assert.deepEqual(paramsOf(calls.at(-1)!).getAll('model'), ['claude-b']);
	assert.equal(state.manager.activeItems.length, 0, 'a filtered strip page is not the library\'s first page');
	assert.equal(state.manager.modelFilter, null, 'the library keeps its own filter');
	state.clearFilters();
	assert.equal(state.modelFilter, null);
	assert.equal(state.filtered, false);
});
