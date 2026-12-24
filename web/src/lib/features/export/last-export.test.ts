import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { offeredLastExport, readLastExport, rememberLastExport, type LastExport } from './last-export.ts';

function store(initial: string | null = null) {
	let value = initial;
	return { getItem: () => value, setItem: (_key: string, next: string) => { value = next; } };
}
const menu = { templates: [{ id: 'a4' }, { id: 'mine' }], card: true, ddl: true, workpack: true };

test('the last form comes back as it was kept', () => {
	for (const last of [{ form: 'png', template: 'mine' }, { form: 'svg', profile: 'compat' }, { form: 'card' }, { form: 'wav' }] as LastExport[]) {
		const kept = store();
		rememberLastExport(last, kept);
		assert.deepEqual(readLastExport(kept), last);
	}
	for (const broken of [null, '', '{', '7', '{"form":"tiff"}', '{"form":"png"}', '{"form":"svg","profile":"old"}']) {
		assert.equal(readLastExport(store(broken)), null, String(broken));
	}
	const refusing = { getItem: () => { throw new Error('refused'); }, setItem: () => { throw new Error('refused'); } };
	assert.equal(readLastExport(refusing), null);
	assert.doesNotThrow(() => rememberLastExport({ form: 'card' }, refusing));
});

test('it is offered only where the menu can still make it', () => {
	assert.equal(offeredLastExport(null, menu), null);
	assert.deepEqual(offeredLastExport({ form: 'png', template: 'mine' }, menu), { form: 'png', template: 'mine' });
	assert.equal(offeredLastExport({ form: 'png', template: 'removed' }, menu), null, 'the size left the settings');
	assert.equal(offeredLastExport({ form: 'card' }, { ...menu, card: false }), null);
	assert.deepEqual(offeredLastExport({ form: 'wav' }, { ...menu, card: false }), { form: 'wav' });
});

test('one work shows its forms first; several keep their four entries', () => {
	const source = readFileSync(new URL('../../components/SavedWorkExportMenu.svelte', import.meta.url), 'utf8');
	const one = source.slice(source.indexOf('{#if single && onDownloadSVG && onDownloadPNG}'), source.indexOf('{#if error && !fallbackReason}'));
	const several = one.slice(one.indexOf('\t\t\t{:else}'));
	const order = ['savedWorkExportSameAsLast', "section('png'", "section('svg'", "form: 'card'", "form: 'animation'", "section('more'", "form: 'ddl'", "form: 'wav'", "form: 'workpack'"].map((word) => one.indexOf(word));
	assert.ok(order.every((at) => at >= 0));
	assert.deepEqual(order, [...order].sort((a, b) => a - b));
	assert.match(one, /role="menuitem" class="saved-work-export-section"[^>]*aria-expanded=\{openSection === id\}/);
	assert.match(one, /\{#each pngTemplates as template \(template\.id\)\}/, 'the sizes the author added are in the list');
	for (const word of ['savedWorkExportWorkPack', 'savedWorkExportTransitionAnimation', 'savedWorkExportContactSheet', 'savedWorkExportAiContactSheet']) assert.ok(several.includes(word), word);
	assert.doesNotMatch(several, /openSection|exportAs/);
});
