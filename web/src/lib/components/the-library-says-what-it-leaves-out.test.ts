import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { en } from '../i18n/en.ts';
import { ja } from '../i18n/ja.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const LIBRARY = read('./HistoryManager.svelte');
const PAGE = read('../../routes/+page.svelte');

test('grouped thumbnails with nothing to lay out say that groups of one work are left out', () => {
	assert.match(LIBRARY, /groupsEmptyMessage = \$derived\(lineageThumbsMode\s*\? \(byDescription \? t\(\)\.historyDescriptionThumbsEmpty : t\(\)\.historyLineageThumbsEmpty\)/);
	assert.match(LIBRARY, /\{#if conditioned \|\| lineageThumbsMode\}\{@render noMatch\(groupsEmptyMessage\)\}/);
	assert.match(LIBRARY, /\{#if lineageThumbsMode\}<button[^>]*onclick=\{\(\) => setHistoryDisplayMode\('chronological'\)\}>\{t\(\)\.historyShowChronological\}/);
	assert.match(LIBRARY, /\{#if conditioned\}<button[^>]*onclick=\{onClearFilters\}>\{t\(\)\.historyClearConditions\}/);
	for (const text of [ja.historyLineageThumbsEmpty, ja.historyDescriptionThumbsEmpty]) {
		assert.match(text, /2 つ以上/);
		assert.doesNotMatch(text, /ありません/, 'works may well be there');
	}
	for (const text of [en.historyLineageThumbsEmpty, en.historyDescriptionThumbsEmpty]) assert.match(text, /two or more/);
});

test('the number of groups beside the thumbnails says it is not all of them', () => {
	assert.match(LIBRARY, /text=\{byDescription \? t\(\)\.tooltipHistoryDescriptionThumbsCount : t\(\)\.tooltipHistoryLineageThumbsCount\}>\s*<span class="partial-count">/);
	assert.match(ja.tooltipHistoryLineageThumbsCount, /2 作品以上.*リスト/);
	assert.match(en.tooltipHistoryLineageThumbsCount, /two or more.*list/);
});

test('the preview closes when the trash and the works change places, and when its work leaves, not when the Library closes', () => {
	assert.match(LIBRARY, /if \(historyManagerView === previewView\) return;\s*previewView = historyManagerView;\s*untrack\(\(\) => clearPreview\(\)\);/);
	assert.match(LIBRARY, /const gone = removedIds;\s*untrack\(\(\) => \{ if \(previewItem\?\.id && gone\.includes\(previewItem\.id\)\) clearPreview\(\); \}\);/);
	assert.match(PAGE, /if \(path !== '\/api\/history\/restore'\) libraryRemovedIds = ids;/);
	assert.match(LIBRARY, /if \(remembered\?\.id\) void untrack\(\(\) => openPreview\(remembered\)\);/);
});

test('no number is shown as the place of a work the listing does not hold', () => {
	assert.match(PAGE, /const navPos\s*= \$derived\(historyCursor < 0 \? null : historyOffset \+ historyCursor \+ 1\);/);
	for (const path of ['./CanvasPanel.svelte', '../features/canvas/CanvasPresentationOverlay.svelte']) assert.match(read(path), /navPos === null \? '–' : groupDigits\(navPos\)/);
});

test('the strip marks by the work on the canvas, and the start opens the head of the listing itself', () => {
	assert.match(PAGE, /void canvasHistoryId;\s*untrack\(\(\) => history\.markDisplayed\(\)\);/);
	assert.match(PAGE, /canvasHistoryId: string \| null = \$derived\(work\.displayedHistoryItem\?\.id \?\? work\.result\?\.history_id \?\? statusHistoryItem\?\.id \?\? null\);/);
	assert.match(PAGE, /currentHistoryId: \(\) => canvasHistoryId,/);
	assert.match(PAGE, /activeHistoryId: \(\) => canvasHistoryId,/);
	assert.match(PAGE, /if \(historyItems\.length > 0\) loadIteration\(0\);/);
	assert.match(PAGE, /function loadIteration\(idx: number\) \{\s*if \(demoRunning\) return;\s*const item = history\.select\(idx\);/);
});
