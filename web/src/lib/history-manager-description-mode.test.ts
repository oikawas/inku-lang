import assert from 'node:assert/strict';
import test from 'node:test';
import { HistoryManagerState, works } from './history-manager-harness.ts';
import { descriptionColumns, descriptionModelColumns, descriptionTimeline, modelHeadParts, workComposition } from './features/library/description-columns.ts';
import { formIds } from './features/composition-record/composition-names.ts';

test('description mode opens without a chronological listing request', async () => {
	const requests: string[] = [];
	const manager = new HistoryManagerState(async (path) => { requests.push(path); return new Response('{}'); }, () => {});
	manager.setDisplayMode('description');
	manager.openWith(works(10), 10, 0, null);
	await manager.fetch();
	assert.deepEqual(requests, []);
});

const used = (form: string, mainLaw: string) => ({ description_ddl: { composition: { state: 'used', answer: { form, main_law: mainLaw } } } });

test('a description\'s works stand in form columns in table order, a child in its ancestor\'s column, no record last', () => {
	const [first, second] = formIds().filter((form) => form !== 'grid').slice(0, 2);
	const items = [
		{ id: 'c', at: 3, ...used(second, 'B1') },
		{ id: 'a', at: 2, ...used(first, 'B6') },
		{ id: 'n', at: 1, description_ddl: null },
		{ id: 'k', at: 4, composition_inherited: { history_id: 'a', at: 2, via: ['tool_change'], answer: { form: first, main_law: 'B6' } } },
		{ id: 'z', at: 0, ...used('a_form_from_a_newer_core', 'B1') }
	];
	const columns = descriptionColumns(items);
	assert.deepEqual(columns.map((column) => column.form), [first, second, 'a_form_from_a_newer_core', null]);
	assert.deepEqual(columns[0].items.map((item) => item.id), ['a', 'k']);
	assert.deepEqual(workComposition(items[3]), { form: first, mainLaw: 'B6', inheritedVia: 'tool_change' });
	assert.deepEqual(workComposition(items[2]), { form: null, mainLaw: null, inheritedVia: null });
});

test('model columns: most works first, equal counts by text, no record last, oldest first inside; timeline newest first by id on ties', () => {
	const items = [
		{ id: 'a', at: 5, stage2_model: 'm-b' }, { id: 'b', at: 1, stage2_model: 'm-b' }, { id: 'c', at: 3, stage2_model: 'm-a' },
		{ id: 'd', at: 2, stage2_model: 'm-z' }, { id: 'e', at: 4, stage2_model: ' ' }, { id: 'f', at: 6, stage2_model: null }, { id: 'g', at: 7 }
	];
	const columns = descriptionModelColumns(items);
	assert.deepEqual(columns.map((column) => column.model), ['m-b', 'm-a', 'm-z', null]);
	assert.deepEqual(columns[0].items.map((item) => item.id), ['b', 'a']);
	assert.deepEqual(columns[3].items.map((item) => item.id), ['e', 'f', 'g']);
	assert.deepEqual(descriptionTimeline([{ id: 'y', at: 2 }, { id: 'x', at: 2 }, { id: 'z', at: 9 }]).map((item) => item.id), ['z', 'x', 'y']);
});

test('the description order is remembered; an unknown value falls back to composition', () => {
	const store = new Map<string, string>();
	(globalThis as Record<string, unknown>).localStorage = { getItem: (key: string) => store.get(key) ?? null, setItem: (key: string, value: string) => void store.set(key, value) };
	try {
		const manager = new HistoryManagerState(async () => new Response('{}'), () => {});
		assert.equal(manager.descriptionOrder, 'composition');
		manager.setDescriptionOrder('model');
		assert.equal(store.get('inku-history-description-order'), 'model');
		assert.equal(new HistoryManagerState(async () => new Response('{}'), () => {}).descriptionOrder, 'model');
		store.set('inku-history-description-order', 'bogus');
		assert.equal(new HistoryManagerState(async () => new Response('{}'), () => {}).descriptionOrder, 'composition');
	} finally { delete (globalThis as Record<string, unknown>).localStorage; }
});

test('model column head splits "provider / model" into two lines; a bare value is the model line only', () => {
	assert.deepEqual(modelHeadParts('Claude API (Cloud) / claude-haiku-5-5'), { model: 'claude-haiku-5-5', provider: 'Claude API (Cloud)' });
	assert.deepEqual(modelHeadParts('gpt-6.1-sol'), { model: 'gpt-6.1-sol', provider: null });
});
