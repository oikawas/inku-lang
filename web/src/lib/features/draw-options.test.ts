import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { settingsPageOf } from './settings/settings-pages.ts';
import { ja } from '../i18n/ja.ts';
import { en } from '../i18n/en.ts';
import { DRAW_OPTIONS, TEXT_ONLY_OPTIONS, catalogFallbackNote, catalogFallbackRecord, copyDrawOptions, drawOptionRows, stripCatalogMode, type DrawOptions, type RecordedDrawOptions } from './draw-options.ts';

// The one list of options lives in the core's release file; the Web wiring is
// checked against it, so a key added there and not wired here fails.
const release = JSON.parse(readFileSync(new URL('../../../../core/crates/inku-pipeline/data/release-defaults.json', import.meta.url), 'utf8')) as
	{ tabs: Record<string, Record<string, unknown>> };
const coreKeys = Object.keys(release.tabs.describe);
const settings = readFileSync(new URL('./settings/DrawDefaultsSettings.svelte', import.meta.url), 'utf8');
const page = readFileSync(new URL('../../routes/+page.svelte', import.meta.url), 'utf8');
const state = readFileSync(new URL('./work/state.svelte.ts', import.meta.url), 'utf8');

const sample: DrawOptions = { placement: 'numbers', route: 'stages', sketch: 'on', composition: 'on', kotei: 'on', wild: 'on',
	catalog: { id: 'default', mode: 'fixed' }, canvas_aspect: 'square', models: { stage1: 'openai:a', stage2: 'openai:a' } };
const record: RecordedDrawOptions = { placement: 'words', route: 'read_and_draw', sketch: 'on', composition: 'off', kotei: 'on', wild: 'off',
	catalog: { id: 'sumi', mode: 'auto' }, canvas_aspect: 'a4', models: { stage1: 'openai:b', stage2: 'openai:b' } };

test('the Web knows exactly the core\'s options, and every tab of the release names them all', () => {
	assert.deepEqual([...DRAW_OPTIONS].sort(), [...coreKeys].sort());
	for (const options of Object.values(release.tabs)) assert.deepEqual(Object.keys(options).sort(), [...coreKeys].sort());
});

for (const key of coreKeys) {
	test(`${key} is shown on the strip, set in Settings, reset by New and adopted through the core`, () => {
		const rows = drawOptionRows(record, ja);
		assert.notEqual(rows.find((row) => row.key === key)?.text, ja.drawOptionsUnavailable);
		// The four on/off choices are one list of ticks.
		assert.ok(settings.includes(`data-draw-option="${key}"`) || new RegExp(`const switches = [^;]*\\['${key}',`).test(settings));
		assert.deepEqual(copyDrawOptions(sample)[key as keyof DrawOptions], sample[key as keyof DrawOptions]);
	});
}

test('opening a work adopts the core\'s answer whole; the Web keeps no copy of the rule', () => {
	assert.match(page, /\/api\/auth\/me\/draw-options\/for-tab/);
	assert.match(state, /drawChoices\[tab\] = copyDrawOptions\(options\)/);
	assert.doesNotMatch(state + page, /optionsForWork/);
});

test('an unrecorded choice reads N/A; a picture shows no route, sketch or composition row', () => {
	assert.ok(drawOptionRows(null, ja).every((row) => row.text === ja.drawOptionsUnavailable));
	const image = drawOptionRows({ ...record, models: { vision: 'openai:v' } }, ja, { image: true }).map((row) => row.key);
	for (const key of TEXT_ONLY_OPTIONS) assert.ok(!image.includes(key), key);
	assert.ok(image.includes('wild') && image.includes('models'));
});

test('rows name catalogs, canvases and models when told how', () => {
	const rows = drawOptionRows(record, ja, { names: { catalog: () => 'Sumi', canvas: () => 'A4', model: () => 'Model B' } });
	assert.equal(rows.find((row) => row.key === 'catalog')?.text, `Sumi (${ja.colorCatalogAuto})`);
	assert.equal(rows.find((row) => row.key === 'canvas_aspect')?.text, 'A4');
	assert.equal(rows.find((row) => row.key === 'models')?.text, 'Model B');
});

test('an automatic choice that fell back says so on the strip and, by its source, in the record (I-730)', () => {
	const fell = { ...record, catalog: { id: 'default', mode: 'auto', fallback: true } };
	const catalogText = (options: RecordedDrawOptions, pack = ja) =>
		drawOptionRows(options, pack, { names: { catalog: () => 'inku Default' } }).find((row) => row.key === 'catalog')?.text;
	assert.equal(catalogText(fell), 'inku Default (自動に失敗し、既定)');
	assert.equal(catalogText(fell, en), 'inku Default (auto failed, default)');
	assert.equal(catalogText(record), `inku Default (${ja.colorCatalogAuto})`);
	assert.equal(catalogFallbackNote(fell, false, ja), '記述からの自動選択に失敗し、既定にした');
	assert.equal(catalogFallbackNote(fell, true, ja), '画像からの自動選択に失敗し、既定にした');
	assert.equal(catalogFallbackNote(fell, false, en), 'automatic selection from the description failed, so the default was used');
	assert.equal(catalogFallbackNote(fell, true, en), 'automatic selection from the image failed, so the default was used');
	assert.equal(catalogFallbackNote(record, false, ja), null);
	assert.equal(catalogFallbackNote({ ...record, catalog: { id: 'default', mode: 'fixed', fallback: true } }, false, ja), null);
	assert.equal(catalogFallbackNote(null, false, ja), null);
	// The record is the author's sample: the name, then why; the strip's mode is not in it.
	const name = () => 'inku Default';
	assert.equal(catalogFallbackRecord(fell, false, ja, name), 'inku Default — 記述からの自動選択に失敗し、既定にした');
	assert.equal(catalogFallbackRecord(fell, true, ja, name), 'inku Default — 画像からの自動選択に失敗し、既定にした');
	assert.equal(catalogFallbackRecord(fell, false, en, name), 'inku Default — automatic selection from the description failed, so the default was used');
	assert.equal(catalogFallbackRecord(fell, true, en, name), 'inku Default — automatic selection from the image failed, so the default was used');
	assert.equal(catalogFallbackRecord(record, false, ja, name), null);
	const panel = readFileSync(new URL('../components/CanvasPanel.svelte', import.meta.url), 'utf8');
	const info = readFileSync(new URL('./canvas/CanvasGenerationInfo.svelte', import.meta.url), 'utf8');
	// The strip's mode is short; the full words are in its title.
	assert.match(panel, /title=\{`\$\{name\} \(\$\{catalogModeText\(catalog, t\(\)\)\}\)`\}>\{name\} \(\{stripCatalogMode\(catalog, t\(\)\)\}\)/);
	assert.equal(stripCatalogMode({ id: 'default', mode: 'auto' }, en), 'auto');
	assert.equal(stripCatalogMode(fell.catalog, en), 'auto failed, default');
	assert.match(info, /catalogFallbackRecord\(statusHistoryItem\?\.draw_options \?\? result\?\.draw_options, !!detailImageRecord, t\(\),\s*\(\) => statusCatalogName\)/);
	assert.match(info, /<dd>\{catalogFallback \?\? optionText\('catalog'\)\}<\/dd>/);
});

test('the old browser stroke-limit default is only removed, never saved', () => {
	assert.match(page, /localStorage\.removeItem\(LEGACY_WILD_DEFAULT_KEY\)/);
	assert.doesNotMatch(page, /migrateLegacyWild|saveDrawDefaults\(defaults\)\.then/);
});

test('settings expose a separate page and use the existing model picker', () => {
	const modal = readFileSync(new URL('../components/SettingsModal.svelte', import.meta.url), 'utf8');
	const nav = readFileSync(new URL('./settings/navigation-state.svelte.ts', import.meta.url), 'utf8');
	assert.deepEqual(settingsPageOf('draw_defaults'), { tab: 'draw_defaults', icon: 'btn-change', headingIcon: 'btn-change', name: 'settingsNavDrawDefaults', hint: 'drawDefaultsHint' });
	assert.match(modal, /settingsTab === 'draw_defaults'[^]*<DrawDefaultsSettings/);
	assert.match(nav, /BROWSER_ONLY_SETTINGS_TABS[^]*'draw_defaults'/);
	assert.match(settings, /<ModelSelectionSettings/);
	assert.match(modal, /<DrawDefaultsSettings[^>]*providerGroups=\{drawingProviderGroups\}/);
	assert.match(page, /drawingProviderGroups=\{availableModelCatalog\}/);
	// Ticks and pairs of choices only: nothing on the page is typed, so nothing waits for a Save.
	assert.deepEqual([...new Set([...settings.matchAll(/<input type="(\w+)"/g)].map((match) => match[1]))].sort(), ['checkbox', 'radio']);
	assert.equal((settings.match(/<input/g) ?? []).length, (settings.match(/<input type="(?:checkbox|radio)"/g) ?? []).length);
	assert.match(settings, /\{#if !image\}[^]*data-draw-option="route"[^]*data-draw-option="placement"[^]*\{#each switches[^]*\{\/if\}/);
	assert.match(settings, /<option value="auto">\{t\(\)\.colorCatalogAuto\}<\/option>/);
});

test('drawing defaults explain autosave and offer retry only for a failed save', () => {
	// Said once, under the page's title.
	assert.match(ja.drawDefaultsHint, /変えるとすぐ保存し/);
	assert.match(en.drawDefaultsHint, /saved right away/);
	assert.match(settings, /pendingTab = tab;\s*message = null;/);
	assert.match(settings, /try \{ await onSave\(copyDrawDefaults\(draft\)\); \}\s*catch \{\s*if \(pendingTab === null\) message = \{ tab: savingTab, kind: 'save' \};/);
	assert.equal(settings.match(/kind: 'model' \}/g)?.length, 2);
	assert.match(settings, /class="draw-defaults-fields" onchange=\{\(\) => void save\(tab\)\}[^]*\n\t\t<\/div>\s*\{#if message\?\.tab === tab\}[^]*role="alert"[^]*drawDefaultsSaveFailed[^]*\{#if message.kind === 'save'\}\s*<button[^>]*onclick=\{\(\) => void save\(tab\)\}[^>]*><InkuIcon name="btn-save" \/>\{t\(\)\.drawDefaultsSaveRetry\}/);
	assert.equal(settings.match(/drawDefaultsSaveFailed\b/g)?.length, 1);
	assert.equal(settings.match(/drawDefaultsSaveRetry\b/g)?.length, 1);
	assert.doesNotMatch(settings, /drawDefaultsSaved\b/);
});

test('position notation shows only an explicit description choice, independently of current defaults', () => {
	const row = (options: RecordedDrawOptions) => drawOptionRows(options, en).find((r) => r.key === 'placement');
	assert.equal(row(record)?.text, 'Words and coordinates');
	assert.equal(row({ ...record, placement: 'numbers' })?.text, 'Coordinates only');
	assert.equal(row({ ...record, placement: null }), undefined);
	assert.equal(row({ ...record, route: 'stages' }), undefined);
	assert.equal(copyDrawOptions({ ...sample, placement: undefined } as unknown as DrawOptions).placement, 'words');
});
