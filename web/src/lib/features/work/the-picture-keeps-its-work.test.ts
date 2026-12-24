import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { compileModule } from 'svelte/compiler';
import ts from 'typescript';

import type { WorkStateDeps } from './state.svelte.ts';

// Every rune module runs compiled, with the real proxies. A stand-in `$state`
// that returns its argument cannot see a raw object compared with its proxy.
const libRoot = new URL('../../', import.meta.url);
const client = import.meta.resolve('svelte/internal/client');
registerHooks({
	resolve(specifier, context, nextResolve) {
		if (!specifier.startsWith('$lib/')) return nextResolve(specifier, context);
		const file = new URL(`${specifier.slice(5)}.ts`, libRoot);
		return nextResolve((existsSync(file) ? file : new URL(`${specifier.slice(5)}/index.ts`, libRoot)).href, context);
	},
	load(url, context, nextLoad) {
		if (!url.endsWith('.svelte.ts')) return nextLoad(url, context);
		const javascript = ts.transpileModule(readFileSync(fileURLToPath(url), 'utf8'),
			{ compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext } }).outputText;
		const source = compileModule(javascript, { filename: 'module.svelte.js', generate: 'client' }).js.code
			.replace(/(['"])svelte\/internal\/client\1/g, JSON.stringify(client));
		return { format: 'module', source, shortCircuit: true };
	},
});

const { effect_root, flush } = await import(client);
const { CanvasWork } = await import('../history/canvas-work.svelte.ts');
const { DemoState } = await import('../demo/state.svelte.ts');
const { createWorkState } = await import('./state.svelte.ts');
const { projectHistoryCurrentWork } = await import('../history/current-work.ts');

type Item = NonNullable<ReturnType<WorkStateDeps['workOnCanvas']>>;
const opened = { id: 'opened', input: '円', source_text: '円', ddl: '円を置く。', at: 1, svg: '<svg/>', score: { instructions: [] },
	lineage_node_id: 'opened-node' } as unknown as Item;

/** The page's wiring of the drawing, the picture and the work it belongs to. */
async function page(apiFetch: WorkStateDeps['apiFetch'], run: (page: {
	work: ReturnType<typeof createWorkState>; canvas: { shown: Item | null; replace: (item: Item | null) => void }; demo: InstanceType<typeof DemoState>;
}) => Promise<void>): Promise<void> {
	let done: Promise<void> | undefined;
	const stop = effect_root(() => {
		const listed: Item[] = [];
		const demo = new DemoState({ apiFetch, describeApiError: String } as never);
		const work = createWorkState({
			apiFetch, batch: { resuming: false }, demo, refinementSession: { gridBusy: false }, session: {},
			describeApiError: (detail: unknown) => JSON.stringify(detail),
			history: () => ({ items: listed, clearSelection() {}, fetchOffset: async () => 'missing', refreshAfterServerSave: async () => {} }),
			canvasViewport: { fit() {} }, canvasAspectId: () => 'square', resetTargetScopedState() {}, showCanvas() {},
			ensureVisibleLineageParentId: async () => 'opened-node', requestConfirmation: (asked: { run: () => void }) => asked.run(),
			workOnCanvas: () => canvas.shown,
			models: { stage1Provider: () => 'openai', stage1Model: () => 'm', stage2Provider: () => 'openai', stage2Model: () => 'm',
				visionProvider: () => 'openai', visionModel: () => 'm', available: () => [] },
		} as unknown as WorkStateDeps);
		const canvas = new CanvasWork<Item>({ displayed: () => work.displayedHistoryItem, setDisplayed: (item) => { work.displayedHistoryItem = item; },
			result: () => work.result, listed: () => listed });
		done = run({ work, canvas, demo });
	});
	try { await done; } finally { stop(); }
}

async function open(work: ReturnType<typeof createWorkState>, item: Item): Promise<void> {
	work.inputMode = 'single';
	work.displayedHistoryItem = item;
	work.result = projectHistoryCurrentWork(item).result;
	work.input = item.source_text ?? '';
	work.ddl = work.ddlGeneratedBaseline = item.ddl ?? null;
	await work.selectHistoryAuthority(item.id!, 'variation');
	flush();
}

/** A server that holds the drawing until it is answered. */
function drawing() {
	let started!: () => void, answer!: (response: Response) => void;
	const begun = new Promise<void>((resolve) => { started = resolve; });
	const answered = new Promise<Response>((resolve) => { answer = resolve; });
	const apiFetch: WorkStateDeps['apiFetch'] = async (path, init) => {
		if (path === '/api/ddl/declared-canvas-ratio') return Response.json({ declared: null });
		started();
		return Promise.race([answered, new Promise<never>((_, reject) => init?.signal?.addEventListener('abort', () => reject(new DOMException('stopped', 'AbortError'))))]);
	};
	return { apiFetch, begun, answer };
}

test('drawing from the instructions of an opened work keeps it named, and stopping gives it back', async () => {
	const server = drawing();
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		const run = work.replay();
		await server.begun;
		flush();
		assert.equal(work.displayedHistoryItem, null);
		assert.equal(canvas.shown?.id, 'opened', 'its picture is still the one on the canvas');
		canvas.replace({ ...canvas.shown!, starred: true });
		work.stopReplay();
		await run;
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal((work.displayedHistoryItem as Item).starred, true, 'with the marks put on it meanwhile');
		assert.equal(work.runHoldsPicture, false);
	});
});

test('stopping a drawing from the description gives the opened work back', async () => {
	const server = drawing();
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		work.input = '四角';
		const run = work.submit();
		await server.begun;
		flush();
		assert.equal(work.displayedHistoryItem, null);
		assert.equal(canvas.shown?.id, 'opened');
		assert.equal(work.currentInstructionText, '円', 'the caption belongs to the picture');
		work.stopBatch();
		await run;
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.input, '四角', 'the new description stays in its box');
	});
});

test('a failed drawing from the instructions gives the opened work back', async () => {
	const server = drawing();
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		const run = work.replay();
		await server.begun;
		server.answer(Response.json({ detail: { code: 'no' } }, { status: 500 }));
		await run;
		flush();
		assert.ok(work.reloadError);
		assert.equal(canvas.shown?.id, 'opened');
		assert.equal(work.displayedHistoryItem?.id, 'opened');
	});
});

for (const gone of [{ ...opened, trashed: true }, null]) {
	test(`a work ${gone ? 'moved to the trash' : 'deleted'} while a drawing runs leaves the canvas when the drawing is stopped`, async () => {
		const server = drawing();
		await page(server.apiFetch, async ({ work, canvas }) => {
			await open(work, opened);
			const run = work.replay();
			await server.begun;
			assert.equal(work.runHoldsPicture, true);
			canvas.replace(gone);
			work.stopReplay();
			await run;
			flush();
			assert.equal(work.result, null);
			assert.equal(canvas.shown, null);
			assert.equal(work.nextDrawParentNodeId, null, 'the next drawing is no child of it');
		});
	});
}

test('a finished drawing replaces the work the picture belonged to', async () => {
	const server = drawing();
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		const run = work.replay();
		await server.begun;
		server.answer(Response.json({
			execution_id: 'e', variation_id: 'v', authority: { revision: '1', origin: 'user_authored_ddl', authority: 'ddl_authoritative' },
			description: '円', document: { source: '円を置く。', language: 'ja' }, phase: { tag: 'score_ready' }, busy: false,
			result: { svg: '<svg><circle/></svg>', score: { instructions: [] }, history_id: 'new', elapsed_total_ms: 0,
				tokens_in_stage1: 0, tokens_out_stage1: 0, tokens_in_stage2: 0, tokens_out_stage2: 0 },
		}));
		await run;
		flush();
		assert.equal(work.reloadError, null);
		assert.equal(work.result?.history_id, 'new');
		assert.equal(canvas.shown, null, 'the old work is not named over the new picture');
	});
});

test('the demo picture is still the demo\'s after the demo has ended', async () => {
	await page(async () => { throw new Error('no request expected'); }, async ({ work, demo }) => {
		const painted = { svg: '<svg/>', ddl: 'circle' } as never;
		demo.latestResult = painted;
		work.result = painted;
		assert.equal(work.showingDemo, true);
	});
});

test('a picture drawn in this sitting offers its instructions from before the review', async () => {
	await page(async () => { throw new Error('no request expected'); }, async ({ work }) => {
		work.inputMode = 'image';
		const failed = (result: unknown) => new Response(JSON.stringify({ detail: { code: 'x', current_view: {
			execution_id: 'e', variation_id: 'v', authority: { revision: '1', origin: 'image', authority: 'ddl_authoritative' },
			description: '', document: null, phase: { tag: 'score_ready' }, busy: false, image_ddl: { before_review: '円を置く。' }, result,
		} } }), { status: 422 });
		await work.pipelineCompatibilityError(failed({ svg: '<svg/>', score: { instructions: [] }, elapsed_total_ms: 0 }));
		assert.equal(work.imageBeforeReviewDdl, '円を置く。');
	});
});
