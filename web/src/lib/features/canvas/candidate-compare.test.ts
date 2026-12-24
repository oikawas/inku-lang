import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { candidateSeedLine } from './candidate-seeds.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const grid = read('./RefinementCandidateGrid.svelte');

test('a card names a seed only when it tells the options apart', () => {
	const options = [{ result: { render_seed: 7, composition_seed: 1 } }, { result: { render_seed: 7, composition_seed: null } }] as Parameters<typeof candidateSeedLine>[1];
	assert.equal(candidateSeedLine(options[0].result, options, 'base'), 'v 1');
	assert.equal(candidateSeedLine(options[1].result, options, 'base'), 'v base');
	assert.equal(candidateSeedLine(options[0].result, [options[0]], 'base'), '');
	assert.equal(candidateSeedLine(options[0].result, [options[0], options[0]], 'base'), '');
});

test('an option is picked and stepped through while it is compared', () => {
	const compare = grid.slice(grid.indexOf('class="compare-grid"'), grid.indexOf('class="variation-grid"'));
	assert.match(compare, /class="compare-pick"[^>]*aria-pressed=\{pressed\.selected\}[^>]*disabled=\{pressed\.saved \|\| refinementSession\.gridBusy\}/);
	assert.match(compare, /pressed\.saved \? t\(\)\.refineOptionSaved : pressed\.selected \? t\(\)\.refineOptionPicked : t\(\)\.refinePickOption/);
	assert.match(compare, /disabled=\{pressedIndex <= 0\} aria-label=\{t\(\)\.refinePreviousOption\}/);
	assert.match(compare, /disabled=\{pressedIndex >= refinementSession\.candidates\.length - 1\} aria-label=\{t\(\)\.refineNextOption\}/);
	assert.match(grid, /refinePickOptionNumber\(refinementSession\.candidates\.indexOf\(candidate\) \+ 1\)/);
});

test('the arrows stay with the options while one is compared', () => {
	assert.match(grid, /<svelte:window onkeydowncapture=\{stepByKey\} \/>/);
	const handler = grid.slice(grid.indexOf('function stepByKey'), grid.indexOf('const summaryOf'));
	assert.match(handler, /if \(!comparing \|\|/);
	assert.match(handler, /closest\('input, textarea, select/);
	assert.match(handler, /preventDefault\(\);\s*event\.stopPropagation\(\);\s*step\(/, 'stopped at the ends too');
});

test('four options wear the paint, one the frame, on one row; leaving is framed and saving filled', () => {
	const adjust = read('./RefinementAdjustView.svelte'), form = read('./RefinementCompositionView.svelte'), css = read('./refinement-workspace.css');
	assert.equal((adjust.match(/<PaintButton outline/g) ?? []).length, 1);
	assert.match(form, /<PaintButton outline=\{fourAllowed\} onclick=\{\(\) => onGenerateCandidates\(change, 1/);
	for (const view of [adjust, form]) assert.match(view, /class="refine-option-counts"/);
	assert.match(css, /\.refine-option-counts \{[^}]*grid-template-columns: minmax\(0, 1fr\) minmax\(0, 1fr\)/);
	assert.match(css, /\.refine-preview-back, \.refine-discard-btn \{[^}]*background: var\(--panel\)/);
	assert.match(css, /\.refine-save-btn \{[^}]*background: var\(--action-bg\)/);
});
