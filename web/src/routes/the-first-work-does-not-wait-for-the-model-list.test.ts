import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const PAGE = readFileSync(new URL('./+page.svelte', import.meta.url), 'utf8');

function completeAuthentication(): string {
	const start = PAGE.indexOf("async function completeAuthentication(source: 'resume' | 'login')");
	const end = PAGE.indexOf('function resetAfterSignedOut()', start);
	assert.ok(start >= 0 && end > start, 'completeAuthentication should be found');
	return PAGE.slice(start, end);
}

test('the strip is read alongside the sign-in loads, and the first work opens after both (11-28 review E3)', () => {
	const body = completeAuthentication();
	const readStrip = body.indexOf('const historyLoaded = Promise.all([history.fetchOffset(0), history.fetchTrashPage()])');
	const formats = body.indexOf('await loadCanvasFormats()');
	const models = body.indexOf('loadAvailableModels()');
	const waitStrip = body.indexOf('await historyLoaded');
	const open = body.indexOf('loadIteration(0)');
	assert.ok(readStrip >= 0, 'the strip read should start once');
	assert.ok(readStrip < formats && formats < models, 'the strip read starts before the paper sizes and the model list');
	assert.ok(models < waitStrip && waitStrip < open, 'the first work opens after the loads and the strip');
	assert.equal(body.split('history.fetchOffset(0)').length - 1, 1, 'the strip is read once');
});
