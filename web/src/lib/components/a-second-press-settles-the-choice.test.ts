import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

test('leaving the color catalog window is a cancel, and a second press on a catalog settles on it', () => {
	const source = read('./ColorCatalogModal.svelte');
	assert.match(source, /class="modal-backdrop" onclick=\{onCancel\}/);
	assert.match(source, /class="catalog-close" onclick=\{onCancel\}/);
	assert.match(source, /if \(id === selectedCatalog\) onConfirm\(\);\s*else onSelectCatalog\(id\);/);
	assert.equal((source.match(/onclick=\{\(\) => choose\(/g) ?? []).length, 2);
});

test('a second press on a model settles on it, once the list is ready, wherever the window is used', () => {
	const source = read('../features/settings/ModelSelectionSettings.svelte');
	assert.match(source, /if \(!modelSelected\(provider, model\)\) selectGenerationModel\(provider, model\);\s*else if \(catalogReady\) onConfirm\(\);/);
	assert.match(source, /onclick=\{\(\) => choose\(provider\.id, model\.id\)\}/);
	assert.match(read('./SettingsModal.svelte'), /<ModelSelectionSettings[\s\S]*?onConfirm=\{onConfirmModelSelection\}/);
	assert.match(read('../features/settings/DrawDefaultsSettings.svelte'), /<ModelSelectionSettings[\s\S]*?onConfirm=\{confirmModel\}/);
});

test('Escape closes the canvas list alone and returns to its button', () => {
	const source = read('./CanvasAspectPlugin.svelte');
	assert.match(source, /<svelte:window onkeydowncapture=\{closeOnEscape\} \/>/);
	assert.match(source, /if \(!open \|\| event\.key !== 'Escape'[^\n]*\n\s*event\.preventDefault\(\);\s*event\.stopPropagation\(\);\s*onToggle\(\);\s*trigger\?\.focus\(\);/);
});

test('offered plugins follow the comment, and a work none was offered to has no such section', () => {
	const source = read('../features/canvas/CanvasGenerationInfo.svelte');
	const order = ["t().imageTab} · {t().imageProvenanceLabel}", 'id="generation-info-comment-heading"', "'提示したプラグイン'"].map((word) => source.indexOf(word));
	assert.ok(order[0] >= 0 && order[0] < order[1] && order[1] < order[2]);
	assert.match(source, /\{#if detailPluginOffers\?\.some\(\(record\) => record\.offered\.length > 0\)\}/);
});
