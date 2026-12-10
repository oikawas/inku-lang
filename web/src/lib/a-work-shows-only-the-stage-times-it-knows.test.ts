// Run with: npm run test:unit  (node:test, no test dependency)
//
// 2026-12-10: a paint sent again with its Idempotency-Key, and a work opened
// from the history, return the stage times the work kept when it was drawn, or
// null when it kept none. The result log shows a time only when it is known:
// the interpretation row only for a Stage 1 time above 0, and the composition
// row's time only when there is one, the row itself only when it has a time or
// a token count. The projection is tested in history/current-work.test.ts;
// the wiring is read out of the sources here.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const PAGE = read('../routes/+page.svelte');
const WORK = read('./features/work/state.svelte.ts');
const RESULT = read('./features/run/current-work.ts');

test('the drawing result names an unknown stage time as null', () => {
	assert.match(RESULT, /elapsed_stage1_ms\?: number \| null;/);
	assert.match(RESULT, /elapsed_stage2_ms\?: number \| null;/);
});

test('the work keeps an unknown stage time as null, not as 0', () => {
	assert.match(WORK, /let elapsedStage1Ms = \$state<number \| null>\(null\);/);
	assert.match(WORK, /let elapsedStage2Ms = \$state<number \| null>\(null\);/);
	assert.match(WORK, /elapsedStage1Ms = painted\.elapsed_stage1_ms \?\? null;/);
	assert.match(WORK, /elapsedStage2Ms = painted\.elapsed_stage2_ms \?\? null;/);
	assert.doesNotMatch(WORK, /elapsedStage[12]Ms = 0/);
});

test('the result log shows a stage time only when it is known', () => {
	assert.match(PAGE, /\{#if work\.elapsedStage1Ms != null && work\.elapsedStage1Ms > 0\}/);
	const row = PAGE.slice(PAGE.indexOf('{t().statsStruct}') - 400, PAGE.indexOf('{t().statsTotal}'));
	assert.match(row, /\{#if work\.elapsedStage2Ms != null \|\| work\.tokensInStage2 != null \|\| work\.tokensOutStage2 != null\}/);
	assert.match(row, /\{#if work\.elapsedStage2Ms != null\}[\s\S]*?\(work\.elapsedStage2Ms \/ 1000\)\.toFixed\(1\)[\s\S]*?\{\/if\}/);
});
