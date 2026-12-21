// Run with: npm run test:unit  (node:test, no test dependency)
//
// The library's model filter (2026-12-08): its choices, its wire form, and the
// two boxes carrying it. That every place asking for a filtered listing carries
// it, with the marks, is held by the-filters-are-put-on-the-request-in-one-place.test.ts.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { HistoryManagerState, refreshDerived, works } from './history-manager-harness.ts';
import { appendModelFilter, modelFilterChoices, modelFilterKey } from './features/library/model-filter.ts';
import { NO_HISTORY_FILTERS } from './features/library/history-filters.ts';

const { HistoryBrowsingState } = await import('./features/history/browsing-state.svelte.ts');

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
	assert.equal(manager.preloadMatches('active', 0, 5, '', manager.filters, 2), true);
	assert.equal(manager.preloadMatches('active', 0, 5, '', NO_HISTORY_FILTERS, 2), false);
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

test('the library language filter resets its page, carries anchors, and can be cleared', async () => {
	const calls: URLSearchParams[] = [];
	const manager = new HistoryManagerState(async (requestPath) => {
		calls.push(paramsOf(requestPath));
		return json({ items: works(2), total: 2, offset: 0 });
	}, () => {});
	manager.libraryInitialized = true;
	manager.open = true;
	manager.pageSize = 5;
	manager.page = 3;
	manager.setInstructionLang('ja');
	await settle();
	assert.equal(manager.page, 0);
	assert.equal(calls.at(-1)?.get('instruction_lang'), 'ja');
	manager.openWith([], 2, 0, 'anchor');
	await settle();
	assert.equal(calls.find((params) => params.has('anchor_id'))?.get('instruction_lang'), 'ja');
	manager.setInstructionLang(null);
	await settle();
	assert.equal(calls.at(-1)?.has('instruction_lang'), false);
	manager.setInstructionLang('en');
	manager.clear();
	assert.equal(manager.instructionLang, null);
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
		onFiltersCleared: () => {},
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
