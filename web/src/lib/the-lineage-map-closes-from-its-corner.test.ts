// Run with: npm run test:unit  (node:test, no test dependency)
//
// The lineage map (全体図) closes from one place, a × in its top-right corner,
// and on Esc; opening a work on the canvas by double-clicking its card closes
// it too (the author, 2026-12-07). There is no component renderer here, so this
// reads the sources.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';

const read = (path: string) => fs.readFileSync(new URL(path, import.meta.url), 'utf8');
const PANEL = read('./components/LineagePanel.svelte');
const CANVAS = read('./components/CanvasPanel.svelte');

test('the map closes from a corner × shaped like the presentation close button', () => {
	const start = PANEL.indexOf('<div class="overview-close">');
	assert.ok(start >= 0, 'the corner close is missing');
	const block = PANEL.slice(start, PANEL.indexOf('</Tooltip>', start));
	assert.match(PANEL.slice(PANEL.lastIndexOf('{#if', start), start), /\{#if browsingState\.overviewOpen\}/);
	assert.match(block, /<Tooltip placement="bottom-left" text=\{isJapanese \? '全体図を閉じる' : 'Close map'\}>/);
	assert.match(block, /onclick=\{closeOverview\} aria-label=\{isJapanese \? '全体図を閉じる' : 'Close map'\}/);
	// both draw the shared btn-close icon (2026-12-07-extra-v4)
	assert.match(block, /<InkuIcon name="btn-close" \/>/);
	const overlay = read('./features/canvas/CanvasPresentationOverlay.svelte');
	assert.match(overlay.slice(overlay.indexOf('aria-label={t().canvasPresentationClose}>'), overlay.indexOf('</button>', overlay.indexOf('aria-label={t().canvasPresentationClose}>'))), /<InkuIcon name="btn-close" \/>/);
	assert.match(PANEL, /\.overview-close \{ position: absolute; top: 12px; right: 12px;/);
	assert.match(PANEL, /\.overview-close-btn \{ width: 34px; height: 34px;[^}]*border-radius: 50%;/);
	// the header keeps clear of it
	assert.match(PANEL, /\.lineage-panel\.overview > header \{ padding-right: 36px; \}/);
});

test('the header keeps only the button that opens the map', () => {
	const header = PANEL.slice(PANEL.indexOf('<header>'), PANEL.indexOf('</header>'));
	assert.doesNotMatch(header, /onclick=\{closeOverview\}/);
	assert.doesNotMatch(header, /'全体図を閉じる'/);
	assert.match(header, /onclick=\{openOverview\}><InkuIcon name="btn-lineage-map" \/>\{isJapanese \? '全体図' : 'Map'\}/);
});

test('Esc closes the map last, one layer per press', () => {
	const handler = CANVAS.slice(CANVAS.indexOf("if (event.key !== 'Escape') return;"), CANVAS.indexOf('}}', CANVAS.indexOf("if (event.key !== 'Escape') return;")));
	const order = ['requestCloseRefineModal()', 'closeGenerationInfo()', 'closePresentationMode()', 'lineagePanel?.closeOverviewOnEscape(event)'].map((call) => handler.indexOf(call));
	assert.ok(order.every((at) => at >= 0), `every layer is in the Esc chain: ${order}`);
	assert.deepEqual([...order].sort((a, b) => a - b), order);
	assert.match(handler, /else if \(outputTab === 'lineage'\) lineagePanel\?\.closeOverviewOnEscape\(event\);/);
	assert.match(CANVAS, /<LineagePanel bind:this=\{lineagePanel\}/);
	// the panel's own layers over the map close first
	const own = PANEL.slice(PANEL.indexOf('export function closeOverviewOnEscape'), PANEL.indexOf('closeOverview();', PANEL.indexOf('export function closeOverviewOnEscape')));
	assert.match(own, /if \(!browsingState\.overviewOpen \|\| event\.defaultPrevented\) return false;/);
	for (const layer of ['detailsNodeId', 'okugakiOpen', 'activeEditNode', 'activeSketchNode', 'activeMenuNodeId', 'headerWorkMenuOpen']) {
		assert.match(own, new RegExp(`\\b${layer}\\b`), `${layer} keeps the map open`);
	}
});

test('a double-click opens the work on the canvas and closes the map; a single click does not', () => {
	assert.match(PANEL, /ondblclick=\{\(\) => openNodeInCanvas\(node\)\}/);
	const open = PANEL.slice(PANEL.indexOf('function openNodeInCanvas'), PANEL.indexOf('\n\t}', PANEL.indexOf('function openNodeInCanvas')));
	assert.match(open, /rememberScroll\(\);\s*if \(await onOpenNodeInCanvas\(node\)\) browsingState\.overviewOpen = false;/);
	const select = PANEL.slice(PANEL.indexOf('async function openNode('), PANEL.indexOf('\n\t}', PANEL.indexOf('async function openNode(')));
	assert.doesNotMatch(select, /closeOverview/);
});
