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
const { ja } = await import('../../i18n/ja.ts');

type Item = NonNullable<ReturnType<WorkStateDeps['workOnCanvas']>>;
const opened = { id: 'opened', input: '円', source_text: '円', ddl: '円を置く。', thinking: '円の考え', at: 1, svg: '<svg/>', score: { instructions: [] },
	lineage_node_id: 'opened-node', pipeline_variation_id: 'variation', elapsed_ms: 700 } as unknown as Item;

/** The page's wiring of the drawing, the picture and the work it belongs to. */
async function page(apiFetch: WorkStateDeps['apiFetch'], run: (page: {
	work: ReturnType<typeof createWorkState>; canvas: { shown: Item | null; replace: (item: Item | null) => void }; demo: InstanceType<typeof DemoState>;
}) => Promise<void>, batch: unknown = { resuming: false }, overrides: Record<string, unknown> = {}): Promise<void> {
	let done: Promise<void> | undefined;
	const stop = effect_root(() => {
		const listed: Item[] = [];
		const demo = new DemoState({ apiFetch, describeApiError: String } as never);
		const work = createWorkState({
			apiFetch, batch, demo, refinementSession: { gridBusy: false }, session: {},
			describeApiError: (detail: unknown) => JSON.stringify(detail),
			history: () => ({ items: listed, clearSelection() {}, fetchOffset: async () => 'missing', refreshAfterServerSave: async () => {} }),
			canvasViewport: { fit() {} }, canvasAspectId: () => 'square', resetTargetScopedState() {}, showCanvas() {},
			ensureVisibleLineageParentId: async () => 'opened-node', requestConfirmation: (asked: { run: () => void }) => asked.run(),
			workOnCanvas: () => canvas.shown,
			models: { stage1Provider: () => 'openai', stage1Model: () => 'm', stage2Provider: () => 'openai', stage2Model: () => 'm',
				visionProvider: () => 'openai', visionModel: () => 'm', available: () => [] },
			...overrides,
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
	work.settleWriting();
	work.thinking = item.thinking ?? null;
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

/** A server whose run wrote its instructions, then waits; it records what is sent. */
function writing(phase: Record<string, unknown> | null = null) {
	const view = (busy: boolean, tag: string) => ({ execution_id: 'run', variation_id: 'run-variation', authority: { revision: '1', origin: 'description', authority: 'description_authoritative' },
		description: '四角', document: { source: '四角を置く。', language: 'ja' }, phase: phase ?? { tag }, busy, result: null });
	const sent: { path: string; body: Record<string, unknown> }[] = [];
	let wrote!: () => void, answerCancel!: () => void;
	const written = new Promise<void>((resolve) => { wrote = resolve; });
	const cancelled = new Promise<void>((resolve) => { answerCancel = resolve; });
	const apiFetch: WorkStateDeps['apiFetch'] = async (path, init) => {
		if (path === '/api/ddl/declared-canvas-ratio') return Response.json({ declared: null });
		const body = JSON.parse(String(init?.body ?? '{}')) as Record<string, unknown>;
		sent.push({ path, body });
		if (path.endsWith('/commands')) { await cancelled; return Response.json(view(false, 'cancelled')); }
		setTimeout(wrote, 0);
		return Response.json(view(phase === null, 'running'));
	};
	return { apiFetch, written, answerCancel, sent };
}

for (const edited of [false, true]) {
	test(`stopping a description run after it wrote instructions gives back the saved ones${edited ? ', not the discarded edit' : ''}`, async () => {
		const server = writing();
		await page(server.apiFetch, async ({ work }) => {
			await open(work, opened);
			if (edited) work.ddl = '捨てると答えた編集。';
			work.input = '四角';
			const run = work.submit();
			await server.written;
			assert.equal(work.ddl, '四角を置く。', 'the run wrote its instructions');
			work.stopBatch();
			await run;
			const settled = () => {
				assert.equal(work.displayedHistoryItem?.id, 'opened');
				assert.equal(work.ddl, '円を置く。');
				assert.equal(work.ddlGeneratedBaseline, '円を置く。');
				assert.equal(work.thinking, '円の考え');
				assert.equal(work.stage1UserPrompt, '円');
				assert.equal(work.elapsedTotalMs, 700);
				assert.equal(work.pipelineView, null);
				assert.equal(work.input, '四角');
				assert.deepEqual(work.unfinishedWriting, ['description'], 'only the new description is unsaved');
			};
			settled();
			// The answer to the stop comes after the work is open again.
			server.answerCancel();
			await new Promise((resolve) => setTimeout(resolve, 0));
			settled();
			// The next drawing from the instructions forks the work, not the stopped run.
			const again = work.replay();
			await new Promise((resolve) => setTimeout(resolve, 0));
			const last = server.sent.at(-1)!;
			assert.equal(last.path, '/api/pipeline/history/opened/fork');
			assert.match(JSON.stringify(last.body), /円を置く。/);
			assert.equal((last.body.options as Record<string, unknown>).lineage_parent_node_id, 'opened-node');
			work.stopReplay();
			await again;
		});
	});
}

test('stopping a drawing from edited instructions keeps the edit, as an edit of the saved ones', async () => {
	const server = writing();
	server.answerCancel();
	await page(server.apiFetch, async ({ work }) => {
		await open(work, opened);
		work.ddl = '円を二つ置く。';
		const run = work.replay();
		await server.written;
		work.stopReplay();
		await run;
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.ddl, '円を二つ置く。');
		assert.equal(work.ddlGeneratedBaseline, '円を置く。');
		assert.deepEqual(work.unfinishedWriting, ['instructions']);
	});
});

test('a run that waits for the author keeps its own instructions, and the work is not opened over them', async () => {
	const server = writing({ tag: 'awaiting_patch_approval' });
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		work.input = '四角';
		await work.submit();
		flush();
		assert.equal(work.displayedHistoryItem, null);
		assert.equal(work.ddl, '四角を置く。');
		assert.ok(work.pipelineView);
		assert.equal(canvas.shown?.id, 'opened', 'the picture still names its work');
	});
});

test('a stopped batch gives the opened work back with its instructions', async () => {
	let end!: () => void;
	const ended = new Promise<void>((resolve) => { end = resolve; });
	const server = writing();
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		work.inputMode = 'batch';
		const run = work.submit();
		await new Promise((resolve) => setTimeout(resolve, 0));
		assert.equal(work.ddl, null);
		assert.equal(canvas.shown?.id, 'opened');
		work.stopBatch();
		await run;
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.ddl, '円を置く。');
		assert.equal(work.thinking, '円の考え');
		work.inputMode = 'single';
		const again = work.replay();
		await new Promise((resolve) => setTimeout(resolve, 0));
		assert.equal(server.sent.at(-1)?.path, '/api/pipeline/history/opened/fork');
		work.stopReplay();
		await again;
	}, { resuming: false, nonEmpty: 1, run: () => ended, stop: () => end() });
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

/** A server whose run ends without a picture. */
function ending(phase: Record<string, unknown>, document: unknown = null) {
	const sent: { path: string; body: Record<string, unknown> }[] = [];
	const apiFetch: WorkStateDeps['apiFetch'] = async (path, init) => {
		if (path === '/api/ddl/declared-canvas-ratio') return Response.json({ declared: null });
		if (path.endsWith('/discard')) return Response.json({ outcome: 'discarded' });
		sent.push({ path, body: JSON.parse(String(init?.body ?? '{}')) as Record<string, unknown> });
		return Response.json({ execution_id: 'run', variation_id: 'run-variation', authority: { revision: '1', origin: 'description', authority: 'description_authoritative' },
			description: '四角', document, phase, view: { reason: phase.reason ?? null }, busy: false, result: null });
	};
	return { apiFetch, sent };
}

test('a drawing from the description that could not be read gives the opened work back and keeps the reason', async () => {
	const server = ending({ tag: 'failed', reason: 'stage1_failed' });
	await page(server.apiFetch, async ({ work }) => {
		await open(work, { ...opened, description_locked: false } as Item);
		work.input = '四角';
		await work.submit();
		flush();
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.ddl, '円を置く。');
		assert.equal(work.thinking, '円の考え');
		assert.equal(work.input, '四角');
		assert.deepEqual(work.unfinishedWriting, ['description']);
		assert.equal(work.endedRunView?.view?.reason, 'stage1_failed');
		await work.replay({ ddlEdit: true });
		assert.equal(server.sent.at(-1)?.path, '/api/pipeline/history/opened/fork', 'the next drawing forks the work, not the failed run');
	});
});

test('the reason goes away with the next work or drawing', async () => {
	await page(ending({ tag: 'failed', reason: 'stage1_failed' }).apiFetch, async ({ work }) => {
		await open(work, opened);
		await work.submit();
		assert.ok(work.endedRunView);
		await open(work, { ...opened, id: 'other' } as Item);
		assert.equal(work.endedRunView, null);
	});
});

test('instructions that need mending stay in the box', async () => {
	const server = ending({ tag: 'needs_user_edit', reason: 'compiler_diagnostics' }, { source: '四角を置く。', language: 'ja' });
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		work.input = '四角';
		await work.submit();
		flush();
		assert.equal(work.ddl, '四角を置く。');
		assert.equal(work.displayedHistoryItem, null);
		assert.equal(work.endedRunView?.view?.reason, 'compiler_diagnostics');
		assert.equal(canvas.shown?.id, 'opened');
	});
});

test('a drawing that never began does not answer with the run before it', async () => {
	const server = ending({ tag: 'needs_user_edit', reason: 'compiler_diagnostics' }, { source: '四角を置く。', language: 'ja' });
	let down = false;
	for (const draw of ['submit', 'replay'] as const) await page(async (path, init) => { if (down && path !== '/api/ddl/declared-canvas-ratio') throw new Error('offline'); return server.apiFetch(path, init); }, async ({ work }) => {
		await open(work, opened);
		work.input = '四角';
		await work.submit();
		down = true;
		await work[draw]();
		down = false;
		flush();
		assert.equal(work.error ?? work.reloadError, 'offline');
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.ddl, draw === 'submit' ? '円を置く。' : '四角を置く。');
		assert.equal(work.endedRunView, null);
	});
});

test('an error in a drawing from the description gives the opened work back', async () => {
	const server = drawing();
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		work.input = '四角';
		const run = work.submit();
		await server.begun;
		server.answer(Response.json({ detail: { code: 'no' } }, { status: 500 }));
		await run;
		flush();
		assert.ok(work.error);
		assert.equal(canvas.shown?.id, 'opened');
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.ddl, '円を置く。');
	});
});

test('a detached work that could not be drawn from stays detached', async () => {
	const server = ending({ tag: 'failed', reason: 'stage1_failed' });
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		flush();
		work.detachLineage();
		work.input = '四角';
		for (const _ of [1, 2]) {
			await work.submit();
			flush();
			assert.equal(server.sent.at(-1)?.path, '/api/pipeline/variations', 'a new root is no fork of the work on the canvas');
			assert.equal('lineage_parent_node_id' in (server.sent.at(-1)?.body.options as object), false);
			assert.equal(work.nextDrawParentNodeId, null);
			assert.equal(canvas.shown?.id, 'opened');
			assert.equal(work.ddl, '円を置く。');
		}
	});
});

test('after a batch shows its last work, the next drawing forks that work and not the one opened before', async () => {
	const server = ending({ tag: 'failed', reason: 'stage1_failed' });
	const last = { ...opened, id: 'last', input: '#2 月', source_text: '月', ddl: '月を置く。', lineage_node_id: 'last-node', pipeline_variation_id: 'last-variation' } as Item;
	const painted = { ...projectHistoryCurrentWork(last).result, history_id: 'last', thinking: '月の考え' };
	let work!: ReturnType<typeof createWorkState>;
	let duringRun: () => Promise<void> = async () => {};
	const batch = { resuming: false, nonEmpty: 1, autoFollowLatest: true, latestResult: painted, unsavedInput: null, stop() {},
		run: async (options: { refreshAfterServerSave: () => Promise<void>; onLatestResult: (result: unknown) => void }) => {
			await duringRun();
			await options.refreshAfterServerSave();
			options.onLatestResult(painted);
		} };
	await page(server.apiFetch, async (made) => {
		work = made.work;
		work.lineageDetached = true;
		work.inputMode = 'batch';
		duringRun = async () => { work.displayedHistoryItem = opened; await work.selectHistoryAuthority('opened', 'variation'); };
		await work.submit();
		flush();
		assert.equal(work.error, null);
		assert.equal(work.displayedHistoryItem?.id, 'last');
		work.inputMode = 'single';
		work.input = '四角';
		assert.equal(work.nextDrawParentNodeId, 'last-node');
		await work.submit();
		assert.equal(server.sent.at(-1)?.path, '/api/pipeline/history/last/fork');
	}, batch, { loadBatchSavedWork: async () => last, displayLatestBatchRender: () => { work.result = painted as never; work.ddl = work.ddlGeneratedBaseline = last.ddl; } });
});

test('a batch that could not start gives the opened work back', async () => {
	await page(async () => { throw new Error('no request expected'); }, async ({ work }) => {
		await open(work, opened);
		work.inputMode = 'batch';
		await work.submit();
		assert.equal(work.error, 'no lease');
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.ddl, '円を置く。');
	}, { resuming: false, nonEmpty: 1, unsavedInput: null, run: async () => { throw new Error('no lease'); } });
});

test('a batch line drawn while the author looks at another work leaves its thinking alone', async () => {
	const batch = { resuming: false, nonEmpty: 1, autoFollowLatest: false, unsavedInput: null, stop() {},
		run: async (options: { onLatestResult: (result: unknown) => void }) => {
			await duringRun();
			options.onLatestResult({ thinking: '行の考え' });
		} };
	let duringRun: () => Promise<void> = async () => {};
	await page(async () => { throw new Error('no request expected'); }, async ({ work }) => {
		work.inputMode = 'batch';
		duringRun = () => open(work, opened);
		await work.submit();
		assert.equal(work.thinking, '円の考え');
	}, batch);
});

test('a saved work fitted into another paper is the work shown, and the parent of the next drawing', async () => {
	const child = { ...opened, id: 'child', lineage_node_id: 'child-node', pipeline_variation_id: null } as unknown as Item;
	await page(async (path) => {
		if (path === '/api/ddl/declared-canvas-ratio') return Response.json({ declared: { width_units: 16, height_units: 9 } });
		if (path === '/api/render-canvas-fit') return Response.json({ svg: '<svg><g/></svg>', score: { instructions: [] } });
		return Response.json({}, { status: 404 });
	}, async ({ work, canvas }) => {
		await open(work, opened);
		await work.replay();
		flush();
		assert.equal(work.reloadError, null);
		assert.equal(work.result?.history_id, 'child');
		assert.equal(canvas.shown?.id, 'child');
		assert.equal(work.nextDrawParentNodeId, 'child-node');
	}, { resuming: false }, { pushHistory: async () => child });
});

type Asked = { message: string; run: () => void; secondaryRun?: () => void };

test('one press asks once: the overwrite question also says that the work lost its words', async () => {
	for (const start of ['requestSubmit', 'forkPipelineDescription'] as const) {
		const asked: Asked[] = [];
		const server = ending({ tag: 'failed', reason: 'stage1_failed' });
		await page(server.apiFetch, async ({ work }) => {
			await open(work, { ...opened, interpret_fallback: 'provider_failed', description_locked: start === 'forkPipelineDescription' } as unknown as Item);
			work.ddl = '円を二つ置く。';
			await work[start]();
			assert.equal(asked.length, 1);
			assert.ok(asked[0].message.includes(ja.confirmRefineFromFallbackMessage), start);
			asked[0].run();
			await new Promise((resolve) => setTimeout(resolve, 0));
			assert.equal(asked.length, 1, start);
			assert.equal(server.sent.length, 1, start);
		}, { resuming: false }, { requestConfirmation: (question: Asked) => asked.push(question) });
	}
});

test('the first picture after a sign-in is asked about once, with the edited instructions it replaces', async () => {
	const asked: Asked[] = [];
	let acknowledged = 0;
	await page(async () => { throw new Error('no request expected'); }, async ({ work }) => {
		await open(work, opened);
		work.inputMode = 'image';
		work.ddl = '円を二つ置く。';
		work.requestSubmitImage();
		assert.equal(asked.length, 1);
		assert.equal(asked[0].message, [ja.imageUploadNoticeMessage, ja.confirmDdlOverwriteMessage].join('\n'));
		assert.ok(asked[0].secondaryRun, 'drawing from the instructions is still offered');
		assert.equal(acknowledged, 0);
		asked[0].run();
		assert.equal(acknowledged, 1);
		assert.equal(asked.length, 1);
	}, { resuming: false }, { requestConfirmation: (question: Asked) => asked.push(question),
		imageUploadNotice: { due: () => acknowledged === 0, acknowledge: () => { acknowledged += 1; } } });
});
