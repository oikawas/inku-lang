import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { scheduleGroupSearch } from './group-search-delay.ts';

test('grouped search waits for typing and for IME composition to finish', (context) => {
	context.mock.timers.enable({ apis: ['setTimeout'] });
	const applied: string[] = [];
	const first = scheduleGroupSearch('a', false, (value) => applied.push(value));
	context.mock.timers.tick(100);
	first();
	const composition = scheduleGroupSearch('あ', true, (value) => applied.push(value));
	context.mock.timers.tick(500);
	assert.deepEqual(applied, []);
	composition();
	scheduleGroupSearch('青い空', false, (value) => applied.push(value));
	context.mock.timers.tick(249);
	assert.deepEqual(applied, []);
	context.mock.timers.tick(1);
	assert.deepEqual(applied, ['青い空']);
	scheduleGroupSearch('', false, (value) => applied.push(value));
	context.mock.timers.tick(1);
	assert.deepEqual(applied, ['青い空', '']);
});

test('the grouped requests use the settled query and abort stale work', () => {
	const owner = readFileSync(new URL('../../components/HistoryManager.svelte', import.meta.url), 'utf8');
	assert.match(owner, /oncompositionstart=.*groupSearchComposing = true/);
	assert.match(owner, /oncompositionend=.*groupSearchComposing = false/);
	assert.match(owner, /scheduleGroupSearch\(query, groupSearchComposing/);
	assert.match(owner, /lineageRequestId \+= 1;[\s\S]*?lineageGroupController\?\.abort\(\)/);
	assert.equal((owner.match(/q: groupSearch/g) ?? []).length, 2);
});
