// Run with: npm run test:unit  (node:test, no test dependency)
// The Library's time-ordered cards and list (2026-12-06): a description shows its
// first line with a pressable "…", the top-left number of a card is the work's
// number in its batch, and the generation sits right of "#" as "G3".
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';

import { descriptionFirstLine } from './historyDescriptionLine.ts';

const here = path.dirname(new URL(import.meta.url).pathname);
const read = (file: string) => fs.readFileSync(path.join(here, file), 'utf8');
const DESCRIPTION = read('components/HistoryDescription.svelte');
const MANAGER = read('components/HistoryManager.svelte');

test('a folded description shows only its first line, and "…" when more follows', () => {
	assert.deepEqual(descriptionFirstLine('one line'), { firstLine: 'one line', hasMoreLines: false });
	assert.deepEqual(descriptionFirstLine('first\nsecond'), { firstLine: 'first', hasMoreLines: true });
	assert.deepEqual(descriptionFirstLine('first\r\nsecond'), { firstLine: 'first', hasMoreLines: true });
	// Trailing blank lines are not a second line: "…" would open the same text.
	assert.deepEqual(descriptionFirstLine('first\n  \n'), { firstLine: 'first', hasMoreLines: false });
	assert.match(DESCRIPTION, /<span class="history-description-line">\{folded\.firstLine\}<\/span>/);
	// "…" shows when the first line overflows the row or a second line exists.
	assert.match(DESCRIPTION, /\{#if clipped \|\| folded\.hasMoreLines\}<button/);
	assert.match(DESCRIPTION, /clipped = line\.scrollWidth > row\.clientWidth \+ 1/);
	assert.match(DESCRIPTION, /new ResizeObserver\(update\)/);
	// One line cut by overflow, not by a line clamp or an unpressable CSS ellipsis.
	assert.doesNotMatch(DESCRIPTION, /line-clamp:/);
	assert.doesNotMatch(DESCRIPTION, /text-overflow:/);
});

test('"…" opens the full text with "▴" at its end, and "▴" folds it again', () => {
	const open = /aria-expanded="false"\s+title=\{t\(\)\.historyDescriptionExpandTitle\}\s+aria-label=\{t\(\)\.historyDescriptionExpandTitle\}\s+onclick=\{\(\) => \(expanded = true\)\}\s+>…<\/button>/;
	const fold = /<span class="history-description-text">\{text\}<button[^>]*aria-expanded="true"\s+title=\{t\(\)\.historyDescriptionCollapseTitle\}\s+aria-label=\{t\(\)\.historyDescriptionCollapseTitle\}\s+onclick=\{\(\) => \(expanded = false\)\}\s+>▴<\/button><\/span>/;
	assert.match(DESCRIPTION, open);
	assert.match(DESCRIPTION, fold);
	assert.match(DESCRIPTION, /\.history-description-text \{[^}]*white-space: pre-wrap;[^}]*overflow-wrap: anywhere;/);
	assert.match(DESCRIPTION, /\.history-description-toggle \{[^}]*color: var\(--accent\);/);
});

test('the words "Full text" and "Collapse" are gone from the packs', () => {
	for (const file of ['i18n/types.ts', 'i18n/en.ts', 'i18n/ja.ts', 'components/HistoryDescription.svelte']) {
		const source = read(file);
		assert.doesNotMatch(source, /historyDescriptionExpand(?!Title)/, file);
		assert.doesNotMatch(source, /historyDescriptionCollapse(?!Title)/, file);
	}
	assert.doesNotMatch(read('i18n/ja.ts'), /'全文'/);
	assert.match(read('i18n/ja.ts'), /historyBatchLineNumberTitle: 'バッチの通し番号',/);
	assert.match(read('i18n/en.ts'), /historyBatchLineNumberTitle: 'Number in the batch',/);
});

test('the top-left number of a time-ordered card is its number in the batch', () => {
	assert.match(
		MANAGER,
		/\{#if it\.batch_run_id != null && it\.batch_line_number != null\}\s*<span class="manager-batch-line" title=\{t\(\)\.historyBatchLineNumberTitle\}>\{it\.batch_line_number\}<\/span>\s*\{\/if\}/
	);
	assert.doesNotMatch(MANAGER, /manager-generation/);
	assert.doesNotMatch(MANAGER, /<span class="manager-batch-line"[^>]*>\{it\.lineage_generation\}/);
});

test('"G" and the generation follow "#" only from the second generation', () => {
	const generation = /\{#if \(it\.lineage_generation \?\? 0\) >= 2\}<span class="hash-generation[^"]*" title=\{t\(\)\.historyGenerationTitle\} aria-label=\{t\(\)\.historyGenerationTitle\}>G\{it\.lineage_generation\}<\/span>\{\/if\}/g;
	assert.equal(MANAGER.match(generation)?.length, 2, 'the card row and the list');
	// Both sit inside the {#if it.id} that shows "#", right after its tooltip.
	const afterHash = /aria-label=\{t\(\)\.historyIdCopyTitle\}>#<\/button>\s*<\/Tooltip>\s*\{#if \(it\.lineage_generation \?\? 0\) >= 2\}/g;
	assert.equal(MANAGER.match(afterHash)?.length, 2);
	assert.match(MANAGER, /\.hash-generation \{[^}]*color: var\(--fg2\);/);
});
