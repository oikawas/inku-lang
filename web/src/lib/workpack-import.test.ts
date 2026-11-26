import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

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
	assert.match(importer, /historyWorkPackCounts\(plan\.works, plan\.skipped, plan\.refinements\)/);
	assert.match(importer, /\{#each plan\.titles as title\}/);
	assert.match(importer, /if \(disabled \|\| busy \|\| !selected \|\| !plan\?\.works\) return/);
	assert.match(importer, /send\('\/api\/history\/import-workpack', selected\)/);
	assert.match(importer, /onImported\(ids\)/);
	assert.match(page, /onWorkPackImported=\{historyManager\.showImported\}/);
});
