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

test('the first work opens once the strip is read, without waiting for the model list (2026-12-03)', () => {
	const body = completeAuthentication();
	const readStrip = body.indexOf('const historyLoaded = Promise.all([history.fetchOffset(0), history.fetchTrashPage()])');
	const formats = body.indexOf('await loadCanvasFormats()');
	const loads = body.indexOf('const loads = Promise.all([');
	const models = body.indexOf('loadAvailableModels()');
	const waitStrip = body.indexOf('await historyLoaded');
	const open = body.indexOf('loadIteration(0)');
	const waitLoads = body.indexOf('await loads');
	assert.ok(readStrip >= 0, 'the strip read should start once');
	assert.ok(readStrip < formats && formats < loads && loads < models, 'the strip read starts before the paper sizes and the loads');
	assert.ok(models < waitStrip && waitStrip < open && open < waitLoads, 'the first work opens before the loads are awaited');
	assert.equal(body.split('await Promise.all([').length - 1, 0, 'the loads are not awaited in one block before the work opens');
	assert.equal(body.split('history.fetchOffset(0)').length - 1, 1, 'the strip is read once');
	assert.ok(body.indexOf('demo.reconcilePromptModel', waitLoads) > waitLoads, 'the demo prompt model is reconciled after the loads');
});

test('the model list does not replace an opened work\'s draw choices (2026-12-03)', () => {
	// The user's draw defaults are applied from /api/auth/me before sign-in
	// completes, so the list's repeat only refreshes the defaults.
	const state = readFileSync(new URL('../lib/features/work/state.svelte.ts', import.meta.url), 'utf8');
	const fn = state.slice(state.indexOf('function setDrawDefaults'), state.indexOf('function beginWorkOptions'));
	assert.match(fn, /if \(defaultsOwner !== owner\) \{\s*drawChoices = copyDrawDefaults\(defaults\);/);
	const session = readFileSync(new URL('../lib/features/session/state.svelte.ts', import.meta.url), 'utf8');
	assert.ok(session.indexOf('this.applyActorPreferences(actor)') < session.indexOf("afterAuthenticated('resume')"));
});
