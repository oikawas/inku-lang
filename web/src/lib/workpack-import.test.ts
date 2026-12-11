import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { ja } from './i18n/ja.ts';
import { en } from './i18n/en.ts';

const library = readFileSync(new URL('./components/HistoryManager.svelte', import.meta.url), 'utf8');
const importer = readFileSync(new URL('./components/WorkPackImport.svelte', import.meta.url), 'utf8');
const page = readFileSync(new URL('../routes/+page.svelte', import.meta.url), 'utf8');

test('the Library header offers a file picker and blocks it while drawing', () => {
	assert.match(library, /class="catalog-modal-title"[^\n]*\n\s*<WorkPackImport disabled=\{workPackImportDisabled\}/);
	assert.match(page, /workPackImportDisabled=\{work\.loading \|\|[^}]*batchRunning/);
	assert.match(importer, /<input type="file" accept="\.inkupack"/);
	assert.match(importer, /disabled=\{disabled \|\| busy\} onclick=\{\(\) => input\.click\(\)\}/);
});

test('preview shows counts and titles before confirmation and reloads the Library on success', () => {
	assert.match(importer, /send\('\/api\/history\/import-workpack\/plan', file\)/);
	assert.match(importer, /historyWorkPackCounts\(plan\.works, plan\.skipped - plan\.skipped_trashed, plan\.refinements\)/);
	assert.match(importer, /\{#if plan\.skipped_trashed > 0\}<p>\{t\(\)\.historyWorkPackTrashed\(plan\.skipped_trashed\)\}<\/p>\{\/if\}/);
	assert.match(importer, /\{#each plan\.titles as title\}/);
	assert.match(importer, /if \(disabled \|\| busy \|\| !selected \|\| !plan\?\.works\) return/);
	assert.match(importer, /send\('\/api\/history\/import-workpack', selected\)/);
	assert.match(importer, /onImported\(ids\)/);
	assert.match(page, /onWorkPackImported=\{historyManager\.showImported\}/);
});

test('works in the trash are counted apart from the works already present', () => {
	assert.equal(ja.historyWorkPackTrashed(2), 'ごみ箱にあるため取り込めない作品 2 件（ごみ箱から戻してください）');
	assert.equal(en.historyWorkPackTrashed(2), 'In the trash, not imported: 2 (restore them from the trash)');
	assert.equal(en.historyWorkPackCounts(1, 3, 0), 'Works to import: 1, already present: 3, refinement records: 0');
});
