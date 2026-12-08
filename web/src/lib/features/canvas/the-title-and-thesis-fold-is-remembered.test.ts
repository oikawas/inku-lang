// Run with: npm run test:unit  (node:test, no DOM dependency)
//
// The work's title and thesis lines open and close by one button at the right
// end of the conditions' row, with the history strip's icons; both folds are
// kept in this browser (author ruling 2026-12-08).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import {
	HISTORY_STRIP_COLLAPSED_KEY,
	parseCollapsed,
	storedCollapsed,
	WORK_HEADER_COLLAPSED_KEY
} from './panel-folds.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const PANEL = read('../../components/CanvasPanel.svelte');
const STRIP = read('../../components/HistoryStrip.svelte');
const SETTINGS = read('./panel-folds-settings.svelte.ts');

test('the keys follow the library display mode\'s naming, one per fold', () => {
	assert.equal(WORK_HEADER_COLLAPSED_KEY, 'inku-work-header-collapsed');
	assert.equal(HISTORY_STRIP_COLLAPSED_KEY, 'inku-history-strip-collapsed');
});

test('only a stored close closes; nothing or anything else is open', () => {
	assert.equal(parseCollapsed(null), false);
	assert.equal(parseCollapsed(''), false);
	assert.equal(parseCollapsed('open'), false);
	assert.equal(parseCollapsed('true'), false);
	assert.equal(parseCollapsed('collapsed'), true);
	assert.equal(parseCollapsed(storedCollapsed(true)), true);
	assert.equal(parseCollapsed(storedCollapsed(false)), false);
});

test('both folds are restored at start-up and every toggle writes its own key', () => {
	assert.match(SETTINGS, /registerPersistedSetting\(\{ id: 'panel-folds', load: panelFoldSettings\.load \}\)/);
	assert.match(SETTINGS, /toggleWorkHeader = \(\) => \{[\s\S]*?write\(WORK_HEADER_COLLAPSED_KEY,/);
	assert.match(SETTINGS, /toggleHistory = \(\) => \{[\s\S]*?write\(HISTORY_STRIP_COLLAPSED_KEY,/);
	assert.match(SETTINGS, /function write[\s\S]*?try \{\s*localStorage\.setItem/);
});

test('the button stands in the tabs\' row past the conditions, on the Work tab only', () => {
	const row = PANEL.slice(PANEL.indexOf('<div class="right-tabs">'), PANEL.indexOf('{#snippet workActions()}'));
	const strip = row.indexOf('<div class="render-meta-strip"');
	const button = row.indexOf('class="ghost-btn work-header-toggle"');
	const lines = row.indexOf('<WorkTitleLine');
	assert.ok(strip >= 0 && strip < button && button < lines, 'the button is not after the conditions and before the lines');
	// Outside the strip, which closes before the button.
	assert.ok(row.lastIndexOf('{/if}', button) > strip);
	assert.match(row, /\{#if outputTab === 'canvas'\}\s*<button\s+class="ghost-btn work-header-toggle"/);
	assert.match(row, /aria-label=\{panelFoldSettings\.workHeaderCollapsed \? t\(\)\.workHeaderExpand : t\(\)\.workHeaderCollapse\}\s*title=\{panelFoldSettings\.workHeaderCollapsed \? t\(\)\.workHeaderExpand : t\(\)\.workHeaderCollapse\}\s*>\s*<InkuIcon name=\{panelFoldSettings\.workHeaderCollapsed \? 'history-expand' : 'history-collapse'\} \/>/);
	// One button folds both lines.
	assert.match(row, /\{#if outputTab === 'canvas' && !panelFoldSettings\.workHeaderCollapsed\}\s*<!--[^\n]*-->\s*<WorkTitleLine[\s\S]*?<WorkThesisLine[^\n]*\/>\s*\{\/if\}/);
});

test('the button has the history strip\'s size and keeps the right end when the conditions wrap', () => {
	const rule = PANEL.slice(PANEL.indexOf('\t.work-header-toggle {'), PANEL.indexOf('}', PANEL.indexOf('\t.work-header-toggle {')));
	assert.match(rule, /width: 28px;/);
	assert.match(rule, /height: 24px;/);
	assert.match(rule, /margin-left: auto;/);
	const narrow = PANEL.slice(PANEL.indexOf('@container canvas-panel (max-width: 45em)'));
	assert.match(narrow, /\.work-header-toggle,\s*\.render-meta-strip \+ \.work-header-toggle \{ order: 1; margin-left: auto; \}/);
	assert.match(narrow, /\.render-meta-strip \{[^}]*order: 2;/);
});

test('the history strip\'s fold is the remembered one, not its own', () => {
	assert.match(STRIP, /const historyCollapsed = \$derived\(panelFoldSettings\.historyCollapsed\);/);
	assert.match(STRIP, /onclick=\{panelFoldSettings\.toggleHistory\}/);
	assert.doesNotMatch(STRIP, /historyCollapsed = \$state|historyCollapsed = !historyCollapsed/);
});
