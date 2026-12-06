// Run with: npm run test:unit  (node:test, no test dependency)
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';

const here = path.dirname(new URL(import.meta.url).pathname);
const MANAGER = fs.readFileSync(path.join(here, 'components/HistoryManager.svelte'), 'utf8');

function thumbCardText(): string {
	const start = MANAGER.indexOf('<div class="manager-thumb-actions">');
	assert.ok(start >= 0, 'the thumbnail card text block');
	const end = MANAGER.indexOf('<div class="thumb-action-row">', start);
	assert.ok(end > start, 'the thumbnail card action row');
	return MANAGER.slice(start, end);
}

function batchLineLabelPattern(): RegExp {
	const fn = MANAGER.match(/function isBatchLineLabel\(label: string\): boolean \{\s*return \/(.+)\/\.test\(label\);\s*\}/);
	assert.ok(fn, 'isBatchLineLabel reads the batch line mark');
	return new RegExp(fn[1]);
}

test('a Library thumbnail card hides the batch line label but keeps the other labels', () => {
	const card = thumbCardText();
	assert.match(card, /\{#if it\.display_label && !isBatchLineLabel\(it\.display_label\)\}<span class="history-display-label">\{it\.display_label\}<\/span>\{\/if\}/);
	const batchLine = batchLineLabelPattern();
	const shown = (label: string) => !!label && !batchLine.test(label);
	assert.equal(shown('#12'), false, '#12 is the batch line mark');
	assert.equal(shown('#3'), false);
	assert.equal(shown('[demo]'), true);
	assert.equal(shown('DDL'), true);
	assert.equal(shown('#12 note'), true, 'only the bare mark is hidden');
	// The number stays on the image.
	assert.match(MANAGER, /<span class="manager-batch-line" title=\{t\(\)\.historyBatchLineNumberTitle\}>\{it\.batch_line_number\}<\/span>/);
});

test('a Library thumbnail card shows no comment on the work', () => {
	const card = thumbCardText();
	assert.doesNotMatch(card, /it\.note/);
	assert.doesNotMatch(card, /historyPreviewCommentLabel/);
	assert.doesNotMatch(MANAGER, /thumb-note/);
	// The preview still edits the comment.
	assert.match(MANAGER, /<label for="history-preview-note-input">\{t\(\)\.historyPreviewCommentLabel\}<\/label>/);
});

test('the three Library switches are pressed segments with exactly one chosen', () => {
	const groups = [...MANAGER.matchAll(/<div class="library-segments [^"]*" role="group" aria-label=\{t\(\)\.(\w+)\}>([\s\S]*?)\n\t*<\/div>/g)];
	assert.deepEqual(groups.map((g) => g[1]), ['historyDisplayFormat', 'historyGrouping', 'historyDescriptionOrder']);
	for (const [, label, body] of groups) {
		const buttons = [...body.matchAll(/<button type="button" class:selected=\{(\w+) === '(\w+)'\} aria-pressed=\{(\w+) === '(\w+)'\}/g)];
		assert.equal(buttons.length, (body.match(/<button\b/g) ?? []).length, `${label}: every button is pressed or not`);
		assert.ok(buttons.length >= 2, label);
		const state = buttons[0][1];
		for (const [, selVar, selValue, pressVar, pressValue] of buttons) {
			assert.equal(selVar, state, `${label}: one state`);
			assert.equal(pressVar, state, `${label}: aria-pressed reads the same state`);
			assert.equal(pressValue, selValue, `${label}: aria-pressed and the fill agree`);
		}
		const values = buttons.map((b) => b[2]);
		for (const chosen of values) {
			assert.equal(values.filter((v) => v === chosen).length, 1, `${label}: only ${chosen} is pressed`);
		}
		assert.equal((body.match(/<Tooltip placement="bottom-right"/g) ?? []).length, buttons.length, `${label}: tooltips kept`);
	}
	assert.doesNotMatch(MANAGER, /settings-tabs|class:active=\{(?:historyManagerTab|historyDisplayMode|descriptionOrder)/);
});

test('the Library segments look like the 描き方 segments', () => {
	const draw = fs.readFileSync(path.join(here, 'components/DrawConditions.svelte'), 'utf8');
	const rule = (source: string, selector: string) => {
		const start = source.indexOf(`\t${selector} {`);
		assert.ok(start >= 0, `no rule for ${selector}`);
		return Object.fromEntries(
			source.slice(source.indexOf('{', start) + 1, source.indexOf('}', start))
				.split(';').map((d) => d.trim()).filter(Boolean)
				.map((d) => { const [k, ...v] = d.split(':'); return [k.trim(), v.join(':').trim()]; })
		);
	};
	const pairs: [string, string, string[]][] = [
		['.library-segments', '.route-segments', ['gap', 'padding', 'border', 'border-radius', 'background']],
		['.library-segments button', '.route-segments button', ['height', 'padding', 'border', 'border-radius', 'background', 'color', 'font-size']],
		['.library-segments button.selected', '.route-segments button.selected', ['background', 'color', 'font-weight']],
		['.library-segments button:focus-visible', '.route-segments button:focus-visible', ['outline', 'outline-offset']]
	];
	for (const [own, model, keys] of pairs) {
		const a = rule(MANAGER, own);
		const b = rule(draw, model);
		for (const key of keys) assert.equal(a[key], b[key], `${own} ${key}`);
	}
	assert.match(MANAGER, /\.library-segments button:hover:not\(\.selected\) \{ color: var\(--fg\); \}/);
});

test('a Library thumbnail card names the model without its provider; the list and preview keep it', () => {
	const between = (from: string, to: string) => {
		const start = MANAGER.indexOf(from);
		assert.ok(start >= 0, from);
		const end = MANAGER.indexOf(to, start);
		assert.ok(end > start, `${from} … ${to}`);
		return MANAGER.slice(start, end);
	};
	assert.match(MANAGER, /import \{ modelShortName \} from '\$lib\/models';/);
	// compact goes through the passed namer, which defaults to shortModel; full stays historyModelFull.
	const fn = between('function modelLines(', '\n\t}\n');
	assert.match(fn, /compactName: \(model: string\) => string = shortModel\)/);
	assert.doesNotMatch(fn, /compact: (?:\w+ \? )?shortModel\(/);
	assert.equal((fn.match(/compactName\(/g) ?? []).length, 3);
	assert.equal((fn.match(/full: (?:\w+ \? )?historyModelFull\(/g) ?? []).length, 3);
	// Exactly three uses: the thumbnail card passes modelShortName, the list and preview pass nothing.
	assert.equal((MANAGER.match(/modelLines\(/g) ?? []).length, 4, 'one definition and three uses');
	assert.match(between('<div class="thumb-model">', '{/each}'), /\{#each modelLines\(it, modelShortName\) as model\}/);
	assert.match(between('<td class="table-model">', '{/each}'), /\{#each modelLines\(it\) as model\}/);
	assert.match(between('<section class="history-preview-details"', '</section>'), /\{#each modelLines\(previewItem\) as model\}/);
});
