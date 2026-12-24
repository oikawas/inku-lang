import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const PANEL = read('../../components/CanvasPanel.svelte');
const WORKSPACE = read('../canvas/CanvasArtworkWorkspace.svelte');
const LAYER = read('./GrabLayer.svelte');
const BAND = read('./GrabBand.svelte');
const PAGE = read('../../../routes/+page.svelte');

test('Escape closes one thing at a time, and its question is not closed by the same press', () => {
	const from = PANEL.indexOf('grab.cancelPull()');
	const branch = PANEL.slice(PANEL.lastIndexOf('else if', from), PANEL.indexOf('lineagePanel?.closeOverviewOnEscape', from));
	const at = (words: string) => { const index = branch.indexOf(words); assert.ok(index >= 0, words); return index; };
	assert.ok(at('event.defaultPrevented') < at('event.preventDefault()'));
	assert.ok(at('event.preventDefault()') < at('grab.cancelPull()'), 'the browser would close the question this press opens');
	assert.ok(at('grab.cancelPull()') < at('closeList()') && at('closeList()') < at('quitGrab()'));
});

test('while things are moved, nothing takes away or stands for the saved picture', () => {
	assert.match(PANEL, /available=\{!interactionLocked && !generationLocked && !grab\.open\}/);
	assert.match(PANEL, /onPointCanvas=\{grab\.open \? null : onPointCanvas\}/);
	assert.match(PANEL, /clipboardBusy=\{clipboardBusy \|\| grab\.open\}/);
	assert.match(PANEL, /cardExportBusy=\{cardExportBusy \|\| grab\.open\}/);
	assert.match(PAGE, /const rangeEditingLocked = .*\|\| grab\.open\);/);
	assert.match(PAGE, /<CompositionSection[\s\S]*?busy=\{grab\.open\}/);
});

test('the pictures are images, and only the held one moves, on a layer of its own', () => {
	assert.doesNotMatch(LAYER + BAND, /\{@html|innerHTML/);
	assert.equal((LAYER.match(/<img /g) ?? []).length, 4);
	assert.match(LAYER, /\.moving \{[^}]*will-change: transform;/);
	assert.match(LAYER, /prefers-reduced-motion: reduce\) \{\s*\.back \.moving \{ transition: none; \}/);
	assert.match(WORKSPACE, /canvas-grab-btn/);
});

test('a button that waits keeps the focus, and what happened is read out', () => {
	assert.doesNotMatch(BAND, / disabled=/);
	assert.match(BAND, /role="status">\{said\}/);
});
