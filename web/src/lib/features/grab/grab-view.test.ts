import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { ja } from '../../i18n/ja.ts';
import { hasOwnEscape } from './keys.ts';
import { grabBlockedBy } from './words.ts';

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
	assert.ok(at('escapeIsOwn') < at('event.preventDefault()'));
	assert.ok(at('event.preventDefault()') < at('grab.cancelPull()'), 'the browser would close the question this press opens');
	assert.match(PANEL, /onkeydowncapture=\{\(event\) => \{ escapeIsOwn = [^\n]*hasOwnEscape\(event\)/, 'before a menu closes itself with the same press');
	assert.ok(at('grab.cancelPull()') < at('closeList()') && at('closeList()') < at('quitGrab()'));
});

test('while things are moved, nothing takes away or stands for the saved picture', () => {
	assert.match(PANEL, /available=\{!interactionLocked && !generationLocked && !grab\.open\}/);
	assert.match(PANEL, /onPointCanvas=\{grab\.open \? null : onPointCanvas\}/);
	// What cannot be used meanwhile is not shown over the picture; what can be stays.
	const [left, right] = ['canvas-corner-left', 'canvas-corner-right'].map((name) => {
		const from = WORKSPACE.indexOf(`canvas-corner-controls ${name}`);
		return WORKSPACE.slice(from, WORKSPACE.indexOf('\n				</div>', from));
	});
	const shown = (part: string) => part.replace(/\n\t{5}\{#if !moving\}[\s\S]*?\n\t{5}\{\/if\}/g, '');
	for (const name of ['caption', 'star', 'revision', 'share', 'placement']) { assert.ok(left.includes(`canvas-${name}-btn`)); assert.ok(!shown(left).includes(`canvas-${name}-btn`), name); }
	for (const name of ['replay', 'export', 'clipboard', 'presentation']) { assert.ok(right.includes(`canvas-${name}-btn`)); assert.ok(!shown(right).includes(`canvas-${name}-btn`), name); }
	assert.ok(shown(left).includes('canvas-grab-btn'));
	for (const kept of ['listenControl', 'canvas-hash-btn', 'canvas-provenance-btn', 'canvas-saijiki-btn']) assert.ok(shown(right).includes(kept), kept);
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

test('an Escape with a use of its own does not end the moving of things', () => {
	type Target = { closest: (selector: string) => unknown } | null;
	/** What is at an element, itself and around it, by the words its selector is made of. */
	const inside = (...is: string[]): Target => ({ closest: (selector) => selector.split(', ').some((part) => is.includes(part)) || null });
	const opened: { checkVisibility?: () => boolean; getClientRects?: () => unknown[] }[] = [];
	const page = { querySelectorAll: () => opened } as unknown as Document;
	const pressed = (target: Target, more: Partial<KeyboardEvent> = {}) => hasOwnEscape({ key: 'Escape', defaultPrevented: false, isComposing: false, keyCode: 27, target, ...more } as unknown as KeyboardEvent, page);
	assert.equal(pressed(inside()), false);
	assert.equal(pressed(null), false);
	assert.equal(pressed(inside(), { defaultPrevented: true }), true);
	for (const field of ['input:not([type="radio"])', 'textarea', 'select', '[contenteditable]:not([contenteditable="false"])', '[role="menu"]', '[role="listbox"]', 'dialog', '[role="dialog"]']) assert.equal(pressed(inside(field)), true, field);
	assert.equal(pressed(inside('select', '.grab-list')), false, 'the things\' own list closes as a whole');
	assert.equal(pressed(inside(), { isComposing: true }), true);
	assert.equal(pressed(inside(), { keyCode: 229 }), true);
	opened.push({ checkVisibility: () => false });
	assert.equal(pressed(inside()), false);
	opened.push({ getClientRects: () => [] });
	assert.equal(pressed(inside()), false, 'a browser without checkVisibility');
	opened.push({ getClientRects: () => [{}] });
	assert.equal(pressed(inside()), true, 'a browser without checkVisibility');
	opened.pop();
	opened.push({ checkVisibility: () => true });
	assert.equal(pressed(inside()), true, 'an open menu closes first, wherever the focus is');
});

test('a work whose things cannot be moved says why, in the menus too', () => {
	assert.equal(grabBlockedBy({ id: 'work' }, false, ja), null);
	assert.equal(grabBlockedBy({ id: 'work' }, true, ja), ja.grabBlockedDrawing);
	for (const none of [null, undefined, {}, { id: null }]) assert.equal(grabBlockedBy(none, false, ja), ja.grabBlockedUnsaved);
	assert.equal(grabBlockedBy({ id: 'work', trashed: true, shared: true }, false, ja), ja.grabBlockedTrashed);
	assert.equal(grabBlockedBy({ id: 'work', shared: true }, false, ja), ja.grabBlockedShared);
	const menu = read('../../components/WorkActionMenu.svelte'), lineage = read('../../components/LineagePanel.svelte');
	assert.match(menu, /aria-disabled=\{!!grabBlocked\}[^\n]*select\('grab'/);
	assert.match(menu, /action === 'grab' && grabBlocked\) return;/);
	assert.match(PANEL, /grabBlocked=\{grabBlockedReason\}/);
	assert.equal(lineage.match(/grabBlocked=\{grabBlockedBy\(/g)?.length, 2);
});

test('the saved picture takes the canvas as large, and where, the moved one was', () => {
	const from = PAGE.indexOf('function showGrabbedWork');
	assert.match(PAGE.slice(from, from + 300), /keepView: true/);
	const load = PAGE.slice(PAGE.indexOf('function loadIterationItem'), PAGE.indexOf('const currentRenderedAt'));
	assert.equal(load.match(/canvasViewport\.fit\(\)/g)?.length, load.match(/if \(!(options\.)?keepView\) canvasViewport\.fit\(\)/g)?.length);
});
