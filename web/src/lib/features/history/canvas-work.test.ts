import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { compileModule } from 'svelte/compiler';
import ts from 'typescript';

// The real runes, not a stand-in that returns its argument: `$state` wraps a
// plain object in a proxy, and a proxy is never === the object it wraps.
const client = import.meta.resolve('svelte/internal/client');
async function compiled(source: string, filename: string) {
	const javascript = ts.transpileModule(source, { compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext } }).outputText;
	const code = compileModule(javascript, { filename, generate: 'client' }).js.code
		.replace(/(['"])svelte\/internal\/client\1/g, JSON.stringify(client));
	return import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
}
const { CanvasWork } = await compiled(readFileSync(new URL('./canvas-work.svelte.ts', import.meta.url), 'utf8'), 'canvas-work.svelte.js');
// The page's own cells: the picture is raw state, the opened work and the listing are not.
const { createCells } = await compiled(`export function createCells() {
	let result = $state.raw(null), displayed = $state(null), listed = $state([]);
	return {
		get result() { return result; }, set result(value) { result = value; },
		get displayed() { return displayed; }, set displayed(value) { displayed = value; },
		get listed() { return listed; }, set listed(value) { listed = value; },
	};
}`, 'cells.svelte.js');
const { effect_root, flush } = await import(client);

type Work = { id?: string; starred?: boolean; trashed?: boolean };
type Picture = { history_id?: string | null; svg?: string };
function canvas(run: (cells: { result: Picture | null; displayed: Work | null; listed: Work[] },
	work: { shown: Work | null; replace: (item: Work | null) => void; keepFor: (result: Picture) => void }) => void) {
	const cells = createCells();
	const stop = effect_root(() => {
		const work = new CanvasWork({ displayed: () => cells.displayed, setDisplayed: (item: Work | null) => { cells.displayed = item; },
			result: () => cells.result, listed: () => cells.listed });
		run(cells, work);
	});
	stop();
}

test('a drawing that starts over an opened work leaves that work named while its picture stays', () => {
	canvas((cells, work) => {
		// An opened work leaves no id in the result.
		cells.displayed = { id: 'opened' };
		cells.result = { svg: '<svg/>' };
		flush();
		assert.equal(work.shown?.id, 'opened');
		cells.displayed = null;
		flush();
		assert.equal(work.shown?.id, 'opened', 'the picture did not change');
	});
});

test('another picture, an unsaved one or none lets the work go', () => {
	for (const next of [{ history_id: 'new', svg: '<svg/>' }, { svg: '<svg/>' }, null]) {
		canvas((cells, work) => {
			cells.displayed = { id: 'opened' };
			cells.result = { svg: '<svg/>' };
			flush();
			cells.displayed = null;
			cells.result = next;
			flush();
			assert.equal(work.shown, null);
		});
	}
});

test('a work named by the listing stays named when the listing moves to another page', () => {
	canvas((cells, work) => {
		cells.listed = [{ id: 'drawn' }];
		cells.result = { history_id: 'drawn' };
		flush();
		cells.listed = [{ id: 'older' }];
		flush();
		assert.equal(work.shown?.id, 'drawn');
	});
});

test('marks put on the work while a drawing runs are kept, and a deleted work is let go', () => {
	canvas((cells, work) => {
		cells.displayed = { id: 'opened' };
		cells.result = { svg: '' };
		flush();
		cells.displayed = null;
		work.replace({ ...work.shown, starred: true });
		flush();
		assert.equal(work.shown?.starred, true);
		assert.equal(cells.displayed, null, 'marking does not open the work again');
		const filled = { svg: '<svg/>' };
		work.keepFor(filled);
		cells.result = filled;
		flush();
		assert.equal(work.shown?.starred, true, 'its drawing arrived late');
		work.replace(null);
		assert.equal(work.shown, null);
	});
	canvas((cells, work) => {
		cells.displayed = { id: 'opened' };
		cells.result = { svg: '' };
		flush();
		work.replace(null);
		flush();
		assert.equal(work.shown, null, 'a deleted open work is not held');
	});
});
