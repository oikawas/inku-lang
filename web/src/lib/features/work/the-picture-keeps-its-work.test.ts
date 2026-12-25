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
		const demo = new DemoState({ apiFetch, describeApiError: String, signedIn: () => true, instructionLang: () => 'auto', uiLang: () => 'ja' } as never);
		const work = createWorkState({
			apiFetch, batch, demo, refinementSession: { gridBusy: false }, session: {},
			describeApiError: (detail: unknown) => JSON.stringify(detail),
			history: () => ({ items: listed, clearSelection() {}, fetchOffset: async () => 'missing', refreshAfterServerSave: async () => {}, refreshAfterRun: async () => {} }),
			canvasViewport: { fit() {} }, canvasAspectId: () => 'square', resetTargetScopedState() {}, showCanvas() {},
			ensureVisibleLineageParentId: async () => 'opened-node', requestConfirmation: (asked: { run: () => void }) => asked.run(),
			workOnCanvas: () => canvas.shown,
			models: { stage1Provider: () => 'openai', stage1Model: () => 'm', stage2Provider: () => 'openai', stage2Model: () => 'm',
				visionProvider: () => 'openai', visionModel: () => 'm', available: () => [] },
			...overrides,
		} as unknown as WorkStateDeps);
		const canvas = new CanvasWork<Item>({ displayed: () => work.displayedHistoryItem, setDisplayed: (item) => { work.displayedHistoryItem = item; },
			result: () => work.result, listed: () => listed });
		done = run({ work, canvas, demo }).finally(() => {
			// A failed assertion must not leave a run or its clock behind.
			if (demo.running) work.stopDemo();
			work.stopTimer();
		});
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

const image = { image_id: 'image', thumbnail: '', original_width: 200, original_height: 100, width: 200, height: 100, nearest_format_id: 'square' };
const imageView = (phase: Record<string, unknown>, more: Record<string, unknown> = {}) => ({ execution_id: 'image-run', variation_id: 'image-variation',
	authority: { revision: '1', origin: 'image', authority: 'ddl_authoritative' }, description: '', image_provenance: 'a.jpg', image_ddl: { original_width: 200 },
	document: null, phase, view: { reason: phase.reason ?? null }, busy: false, result: null, ...more });

/** A server for pictures. `draw` answers the run that writes instructions from one. */
function pictures(draw: (signal?: AbortSignal | null) => Response | Promise<Response>) {
	const sent: { path: string; body: Record<string, unknown> }[] = [];
	const apiFetch: WorkStateDeps['apiFetch'] = async (path, init) => {
		if (path === '/api/pipeline/images') return Response.json(image);
		if (path === '/api/ddl/declared-canvas-ratio') return Response.json({ declared: null });
		if (path.startsWith('/api/pipeline/batches')) return Response.json({}, { status: 404 });
		if (path.endsWith('/discard')) return Response.json({ outcome: 'discarded' });
		sent.push({ path, body: JSON.parse(String(init?.body ?? '{}')) as Record<string, unknown> });
		return draw(init?.signal);
	};
	return { apiFetch, sent };
}
const inFolder = (name: string) => Object.defineProperty(new File(['x'], name), 'webkitRelativePath', { value: `trip/${name}` });
const never = (signal?: AbortSignal | null) => new Promise<Response>((_, reject) => signal?.addEventListener('abort', () => reject(new DOMException('stopped', 'AbortError'))));
const turn = () => new Promise((resolve) => setTimeout(resolve, 0));

function isOpenAgain(work: ReturnType<typeof createWorkState>): void {
	flush();
	assert.equal(work.displayedHistoryItem?.id, 'opened');
	assert.equal(work.result?.svg, opened.svg);
	assert.deepEqual([work.ddl, work.ddlGeneratedBaseline, work.thinking, work.input], ['円を置く。', '円を置く。', '円の考え', '円']);
	assert.equal(work.elapsedTotalMs, 700);
	assert.equal(work.stage1UserPrompt, '円');
	assert.equal(work.nextDrawParentNodeId, 'opened-node');
	assert.equal(work.runHoldsPicture, false);
}

test('drawing from a picture keeps the opened work on the canvas, and stopping gives it back', async () => {
	const server = pictures(never);
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, opened);
		work.inputMode = 'image';
		await work.selectImage(new File(['x'], 'a.jpg'));
		const run = work.submitImage();
		await turn();
		flush();
		assert.equal(work.displayedHistoryItem, null);
		assert.equal(canvas.shown?.id, 'opened');
		assert.equal(work.currentInstructionText, '円', 'the caption belongs to the picture');
		work.stopBatch();
		await run;
		isOpenAgain(work);
		assert.equal(work.error, null);
		assert.ok(work.uploadedImage, 'the chosen picture stays');
	});
});

test('a picture that could not be read, or a server that is away, gives the opened work back and keeps the reason', async () => {
	for (const draw of [() => Response.json(imageView({ tag: 'failed', reason: 'image_ddl_failed' })), () => { throw new Error('offline'); }]) {
		await page(pictures(draw).apiFetch, async ({ work }) => {
			await open(work, opened);
			work.inputMode = 'image';
			await work.selectImage(new File(['x'], 'a.jpg'));
			await work.submitImage();
			assert.ok(work.error);
			isOpenAgain(work);
		});
	}
});

test('instructions written from a picture that drew nothing stay, and are no child of the work on the canvas', async () => {
	let answer = () => Response.json(imageView({ tag: 'needs_user_edit', reason: 'compiler_diagnostics' }, { document: { source: '四角を置く。', language: 'ja' } }));
	const server = pictures(() => answer());
	await page(server.apiFetch, async ({ work, canvas }) => {
		await open(work, { ...opened, image_ddl: { before_review: '古い指示書。' } } as unknown as Item);
		work.inputMode = 'image';
		await work.selectImage(new File(['x'], 'a.jpg'));
		await work.submitImage();
		flush();
		assert.equal(canvas.shown?.id, 'opened');
		assert.equal(work.displayedHistoryItem, null);
		assert.equal(work.ddl, '四角を置く。');
		assert.equal(work.imageBeforeReviewDdl, null, 'the other picture\'s first instructions are not offered for these');
		assert.equal(work.nextDrawParentNodeId, null);
		// Drawing them fails: they are still no edit of the work on the canvas.
		answer = () => { throw new Error('offline'); };
		await work.replay();
		assert.equal((server.sent.at(-1)?.body.options as Record<string, unknown>).lineage_parent_node_id, undefined);
		assert.deepEqual([work.ddl, work.displayedHistoryItem, work.nextDrawParentNodeId], ['四角を置く。', null, null]);
		// The next picture that cannot be read gives the work back all the same.
		answer = () => Response.json(imageView({ tag: 'failed', reason: 'image_ddl_failed' }));
		await work.submitImage();
		flush();
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.nextDrawParentNodeId, 'opened-node');
	});
});

test('a work drawn from a picture after a new root is the parent of the next drawing', async () => {
	const child = { ...opened, id: 'drawn', lineage_node_id: 'drawn-node' } as Item;
	await page(pictures(() => Response.json(imageView({ tag: 'ready' }, { result: { ...projectHistoryCurrentWork(child).result, history_id: 'drawn' } }))).apiFetch, async ({ work }) => {
		await open(work, opened);
		work.detachLineage();
		work.inputMode = 'image';
		await work.selectImage(new File(['x'], 'a.jpg'));
		await work.submitImage();
		assert.equal(work.error, null);
		assert.equal(work.displayedHistoryItem?.id, 'drawn');
		assert.equal(work.nextDrawParentNodeId, 'drawn-node');
	}, { resuming: false }, { history: () => ({ items: [child], clearSelection() {}, fetchOffset: async () => 'found', refreshAfterServerSave: async () => {} }) });
});

for (const end of ['stopped', 'failed'] as const) {
	test(`a picture folder that ${end} before its first picture gives the opened work back`, async () => {
		const server = pictures(end === 'stopped' ? never : () => Response.json(imageView({ tag: 'failed', reason: 'image_ddl_failed' })));
		await page(server.apiFetch, async ({ work, canvas }) => {
			await open(work, opened);
			work.inputMode = 'batch';
			work.imageFolder.setSource('image');
			work.imageFolder.pick([inFolder('a.jpg')]);
			work.runImageFolder(true);
			await turn();
			if (end === 'stopped') {
				flush();
				assert.equal(canvas.shown?.id, 'opened');
				work.stopBatch();
			}
			for (let i = 0; i < 100 && work.loading; i += 1) await turn();
			assert.equal(work.loading, false);
			isOpenAgain(work);
			if (end === 'failed') assert.equal(work.imageFolder.failures.length, 1, 'the reason stays in the list');
		});
	});
}

test('a picture folder leaves the author\'s unsaved instructions in the box', async () => {
	await page(pictures(() => Response.json(imageView({ tag: 'failed', reason: 'image_ddl_failed' }))).apiFetch, async ({ work }) => {
		await open(work, opened);
		work.ddl = '円を二つ置く。';
		work.inputMode = 'batch';
		work.imageFolder.setSource('image');
		work.imageFolder.pick([inFolder('a.jpg')]);
		work.runImageFolder(true);
		await turn();
		for (let i = 0; i < 100 && work.loading; i += 1) await turn();
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.ddl, '円を二つ置く。');
		assert.deepEqual(work.unfinishedWriting.filter((field) => field === 'instructions'), ['instructions']);
	}, { resuming: false }, { requestConfirmation: (asked: { run: () => void }) => asked.run() });
});

const demoSettings = { save_db: false, save_files: false, prompt_provider: 'openai', prompt_model: 'legacy-model', seed_phrase: '月', interval_seconds: 60, timeout_seconds: 60 };

test('a demo that is stopped before its first picture gives the opened work back, with the reason of its last failure', async () => {
	for (const instruction of [null, Response.json({ detail: 'no model' }, { status: 500 })]) {
		await page(async (_path, init) => instruction ?? never(init?.signal), async ({ work, canvas, demo }) => {
			demo.settings = demoSettings;
			await open(work, opened);
			void work.startDemo();
			await turn();
			await turn();
			flush();
			assert.equal(work.displayedHistoryItem, null);
			assert.equal(canvas.shown?.id, 'opened');
			assert.equal(work.currentInstructionText, '円', 'the caption belongs to the picture');
			work.stopDemo();
			assert.equal(work.loading, false);
			isOpenAgain(work);
			assert.equal(work.error, instruction ? 'no model' : null);
		});
	}
});

test('a demo that ends by itself without a picture gives the opened work back', async () => {
	await page(async () => Response.json({ detail: 'not allowed' }, { status: 403 }), async ({ work, demo }) => {
		demo.settings = { ...demoSettings, prompt_provider: 'chatgpt' };
		await open(work, opened);
		await work.startDemo();
		isOpenAgain(work);
		assert.equal(work.error, 'not allowed');
	});
});

test('a demo that drew a picture leaves it on the canvas when it is stopped', async () => {
	await page(async (path) => path === '/api/demo/instruction' ? Response.json({ instruction: '月' })
		: path === '/api/paint/stream' ? new Response(`${JSON.stringify({ event: 'done', ddl: '月を置く。', thinking: null, svg: '<svg><path/></svg>', score: { instructions: [] }, elapsed_total_ms: 2,
			tokens_in_stage1: 1, tokens_out_stage1: 1, tokens_in_stage2: 1, tokens_out_stage2: 1 })}\n`)
		: Response.json({}), async ({ work, canvas, demo }) => {
		demo.settings = demoSettings;
		await open(work, opened);
		void work.startDemo();
		for (let i = 0; i < 100 && !demo.latestResult; i += 1) await turn();
		work.stopDemo();
		flush();
		assert.ok(demo.latestResult);
		assert.equal(work.result, demo.latestResult);
		assert.equal(work.ddl, '月を置く。');
		assert.equal(work.displayedHistoryItem, null);
		assert.equal(canvas.shown, null);
		assert.equal(work.showingDemo, true);
		assert.equal(work.currentInstructionText, '月');
	}, { resuming: false }, { session: { updateGenerationCount() {} } });
});

test('an answer to a proposal that does not reach the server says so, and can be given again', async () => {
	const proposal = { tag: 'awaiting_patch_approval', proposal_digest: 'digest', candidate: { source: '四角を二つ置く。' } };
	for (const [act, tag] of [['approvePipelinePatch', 'approve_patch'], ['declinePipelinePatch', 'decline_patch'], ['cancelInterruptedSend', 'cancel']] as const) {
		let down = true;
		const commands: unknown[] = [];
		const answered = { execution_id: 'run', variation_id: 'run-variation', authority: { revision: '1', origin: 'description', authority: 'description_authoritative' },
			description: '四角', document: { source: '四角を置く。', language: 'ja' }, phase: { tag: 'committed' }, busy: false, result: null };
		await page(async (path, init) => {
			if (!path.endsWith('/commands')) return Response.json({ ...answered, phase: proposal, view: { proposal } });
			if (down) return Response.json({}, { status: 503 });
			commands.push((JSON.parse(String(init?.body)) as { tag: string }).tag);
			return Response.json(answered);
		}, async ({ work }) => {
			work.input = '四角';
			await work.submit();
			assert.ok(work.pipelinePatch);
			await work[act]();
			assert.equal(work.pipelineActionError, `${ja.pipelineRequestFailed}\nHTTP 503`, act);
			assert.ok(work.pipelinePatch, 'the proposal is still there to answer');
			assert.equal(work.pipelineBusy, false);
			down = false;
			await work[act]();
			assert.equal(work.pipelineActionError, null);
			assert.deepEqual(commands, [tag]);
			assert.equal(work.pipelinePatch, null);
		}, { resuming: false }, { describeApiError: (_detail: unknown, status: number) => `HTTP ${status}` });
	}
});

test('after starting a new root, the instructions before the review draw a new work', async () => {
	const server = writing();
	server.answerCancel();
	await page(server.apiFetch, async ({ work }) => {
		await open(work, { ...opened, image_ddl: { before_review: '見直す前の円。' } } as unknown as Item);
		work.inputMode = 'image';
		work.detachLineage();
		flush();
		assert.equal(work.imageBeforeReviewDdl, '見直す前の円。');
		const run = work.replayImageBeforeReview();
		await server.written;
		const sent = server.sent.find((request) => JSON.stringify(request.body).includes('見直す前の円。'))!;
		const options = sent.body.options as Record<string, unknown>;
		assert.equal(sent.path, '/api/pipeline/variations');
		assert.equal(options.lineage_parent_node_id, undefined);
		assert.equal(options.derivation_kind, undefined);
		work.stopReplay();
		await run;
	});
});

// ── A session that ends by itself ───────────────────────────
const { SessionState } = await import('../session/state.svelte.ts');
const { KeptOverExpiry } = await import('../session/kept-over-expiry.svelte.ts');
const { BatchState } = await import('../batch/state.svelte.ts');
const { WorkTitleEdit } = await import('../work-title/edit.svelte.ts');

const PAGE = readFileSync(new URL('../../../routes/+page.svelte', import.meta.url), 'utf8');
/** The page's own functions, run over real owners; every other owner of the page answers with nothing. */
function pageFunctions(scope: Record<string, unknown>) {
	const region = (from: string, to: string) => {
		const start = PAGE.indexOf(from), end = PAGE.indexOf(to, start);
		assert.ok(start >= 0 && end > start, from);
		return PAGE.slice(start, end);
	};
	const source = ts.transpileModule(region('async function completeAuthentication(', '// ── Models'), { compilerOptions: { target: ts.ScriptTarget.ESNext } }).outputText;
	const nothing: unknown = new Proxy(function () {}, { get: (_target, key) => key === 'then' ? undefined : key === Symbol.toPrimitive ? () => '' : nothing, apply: () => nothing });
	const names = new Proxy(scope, {
		has: (target, key) => key in target || !(key in globalThis),
		get: (target, key) => key === Symbol.unscopables ? undefined : key in target ? target[key as string] : nothing,
	});
	return new Function('page', `with (page) { ${source}; return { completeAuthentication, keepWritingOverExpiry, resetAfterSignedOut }; }`)(names) as {
		completeAuthentication: (source: 'resume' | 'login') => Promise<void>; keepWritingOverExpiry: (id: string) => void; resetAfterSignedOut: () => void };
}

const newest = { ...opened, id: 'newest', input: '新しい作品', source_text: '新しい作品', ddl: '新しい円。', lineage_node_id: 'newest-node' } as Item;
type Expiry = {
	work: ReturnType<typeof createWorkState>; session: InstanceType<typeof SessionState>; batch: InstanceType<typeof BatchState>;
	title: InstanceType<typeof WorkTitleEdit>; kept: InstanceType<typeof KeptOverExpiry>; scope: Record<string, unknown>;
	/** Every text the page holds, for the reader who must not find another's. */
	seen: () => string; login: (id: string) => Promise<void>; sent: { path: string; body: Record<string, unknown> }[]; gone: Set<string>;
	/** The Server no longer knows the session; `expire` also asks it something. */
	end: () => void; expire: () => Promise<void>;
};

/** The page with an account signed in, whose session the test can end. */
async function signedIn(run: (page: Expiry) => Promise<void>): Promise<void> {
	const gone = new Set<string>(), sent: Expiry['sent'] = [];
	let user = 'author', ended = false;
	const account = (id: string) => ({ id, username: id, email: '', permission_groups: [], permission_group_labels: [], group_id: null, group_name: null, image_generation_count: 0, at: 1 });
	let session!: Expiry['session'];
	const apiFetch: WorkStateDeps['apiFetch'] = async (path, init) => {
		if (ended) { session.expireAfterUnauthorized(); return Response.json({ detail: 'invalid session' }, { status: 401 }); }
		if (path.startsWith('/api/history?')) {
			const id = new URLSearchParams(path.split('?')[1]).get('anchor_id');
			return Response.json({ items: id === 'opened' && !gone.has(id) ? [opened] : [newest] });
		}
		if (path === '/api/pipeline/images') return Response.json({ image_id: 'again', width: 1, height: 1, nearest_format_id: 'square' });
		if (path === '/api/ddl/declared-canvas-ratio') return Response.json({ declared: null });
		if (path === '/api/auth/logout') return Response.json({});
		sent.push({ path, body: typeof init?.body === 'string' ? JSON.parse(init.body) as Record<string, unknown> : {} });
		return Response.json({ detail: 'refused' }, { status: 422 });
	};
	const scope: Record<string, unknown> = {};
	let functions!: ReturnType<typeof pageFunctions>;
	session = new SessionState({ apiFetch, describeApiError: String, applyModelSettings() {}, refreshUserAdministration: async () => {}, onVisibilityChanged() {},
		afterAuthenticated: (source) => functions.completeAuthentication(source), afterSignedOut: () => functions.resetAfterSignedOut(),
		beforeExpired: (id: string) => functions.keepWritingOverExpiry(id) } as never);
	session.currentUser = account('author');
	const batch = new BatchState({ apiFetch, signedIn: () => session.currentUser !== null, paintable: Boolean, setFailureReport() {} } as never);
	const title = new WorkTitleEdit(), kept = new KeptOverExpiry();
	await page(apiFetch, async ({ work, canvas }) => {
		const show = (item: Item) => {
			work.displayedHistoryItem = item;
			work.lineageDetached = false;
			work.input = item.source_text ?? '';
			work.ddl = work.ddlGeneratedBaseline = item.ddl ?? null;
			work.settleWriting();
			work.result = projectHistoryCurrentWork(item).result;
			void work.selectHistoryAuthority(item.id!, 'variation');
		};
		Object.assign(scope, { work, session, batch, titleEdit: title, keptWriting: kept, apiFetch, accountEpoch: 0, historyItems: [newest], ddlDialogOpen: false, descriptionWindow: { toKeep: null }, grab: { toKeep: () => null, forget() {} }, examples: { toKeep: () => null, forget() {} },
			loadIteration: () => show(newest), loadIterationItem: show, tick: async () => flush(),
			loadBatchSavedWork: (_fetch: unknown, id: string) => apiFetch(`/api/history?anchor_id=${id}`).then(async (response) => {
				const found = (await response.json() as { items: Item[] }).items.find((item) => item.id === id);
				if (!found) throw new Error('not there');
				return found;
			}) });
		functions = pageFunctions(scope);
		await open(work, opened);
		const realFetch = globalThis.fetch;
		globalThis.fetch = (async () => Response.json({ user: account(user) })) as typeof fetch;
		try {
			await run({ work, session, batch, title, kept, scope, sent, gone, end: () => { ended = true; }, expire: async () => { ended = true; await apiFetch('/api/anything'); flush(); },
				seen: () => JSON.stringify([work.input, work.ddl, work.thinking, work.stage1UserPrompt, work.imageProvenance, work.imageFileName, work.result, canvas.shown, work.sketchText,
					work.currentInstructionText, work.imageFolder.folderName, work.imageFolder.pictures.map((file) => file.name), batch.input, batch.latestPrompt, title.draft, title.of, scope.ddlDialogInitial ?? '', scope.ddlDialogNode ?? '']),
				login: async (id) => { user = id; ended = false; await session.login(); flush(); } });
		} finally { globalThis.fetch = realFetch; }
	}, batch, { session, titleWriting: () => title.writing });
}

test('the author who signs in again after an expiry finds the writing on its own work', async () => {
	await signedIn(async ({ work, session, title, kept, login, expire, sent }) => {
		title.open('opened', '円', '円');
		title.draft = '大きな円';
		work.input = '四角';
		work.ddl = '円を二つ置く。';
		await expire();
		assert.equal(session.currentUser, null);
		assert.equal(session.loginStatus, ja.sessionExpiredMessage);
		assert.equal(kept.waiting, true);
		await login('author');
		assert.equal(kept.waiting, false);
		assert.equal(work.displayedHistoryItem?.id, 'opened', 'not the newest one');
		assert.equal(work.input, '四角');
		assert.equal(work.ddl, '円を二つ置く。');
		assert.equal(work.ddlGeneratedBaseline, '円を置く。');
		assert.deepEqual([title.workId, title.draft], ['opened', '大きな円']);
		assert.deepEqual(work.unfinishedWriting, ['description', 'instructions', 'title']);
		assert.equal(work.nextDrawParentNodeId, 'opened-node');
		await work.replay();
		assert.equal(sent.at(-1)?.path, '/api/pipeline/history/opened/fork');
		assert.equal((sent.at(-1)?.body.options as Record<string, unknown>).derivation_kind, 'ddl_edit');
	});
});

test('the drawing that finds the session ended does not lose what it was sent from', async () => {
	for (const send of ['submit', 'replay'] as const) await signedIn(async ({ work, login, end }) => {
		if (send === 'submit') work.input = '四角';
		else work.ddl = '円を二つ置く。';
		end();
		await work[send]();
		assert.equal(work.input, '山の向こうに月が昇る', 'the page is cleared');
		await login('author');
		assert.equal(send === 'submit' ? work.input : work.ddl, send === 'submit' ? '四角' : '円を二つ置く。');
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.equal(work.error, null);
		assert.equal(work.reloadError, null);
	});
});

test('writing whose work no longer opens comes back without a parent', async () => {
	await signedIn(async ({ work, login, expire, gone }) => {
		work.input = '四角';
		work.ddl = '円を二つ置く。';
		await expire();
		gone.add('opened');
		await login('author');
		assert.equal(work.displayedHistoryItem, null);
		assert.equal(work.result, null);
		assert.equal(work.nextDrawParentNodeId, null);
		assert.equal(work.input, '四角');
		assert.equal(work.ddl, '円を二つ置く。');
		assert.deepEqual(work.unfinishedWriting, ['description', 'instructions']);
	});
});

test('a new root asked for before the expiry is still one after it', async () => {
	await signedIn(async ({ work, login, expire }) => {
		work.detachLineage();
		work.input = '四角';
		await expire();
		await login('author');
		assert.equal(work.nextDrawParentNodeId, null);
		assert.equal(work.displayedHistoryItem, null);
		assert.ok(work.result, 'the picture is still on the canvas');
	});
});

test('a picture, its note, a folder and a batch text come back too', async () => {
	await signedIn(async ({ work, batch, login, expire }) => {
		work.inputMode = 'image';
		await work.selectImage(new File(['x'], 'moon.jpg'));
		await turn();
		work.imageProvenance = '祖父の写真';
		work.noteImageProvenanceTyped();
		work.imageFolder.pick([inFolder('a.jpg')]);
		batch.input = '月\n舟';
		await expire();
		assert.equal(work.imageFileName, '');
		await login('author');
		await turn();
		assert.equal(work.inputMode, 'image');
		assert.equal(work.imageFileName, 'moon.jpg');
		assert.equal(work.uploadedImage?.image_id, 'again');
		assert.equal(work.imageProvenance, '祖父の写真');
		assert.equal(work.imageFolder.pictures.length, 1);
		assert.equal(batch.input, '月\n舟');
		assert.deepEqual(work.unfinishedWriting, ['sourceNote', 'batch', 'picture', 'folder']);
	});
});

test('another account never sees the writing, and the author finds none afterwards', async () => {
	await signedIn(async ({ work, batch, title, session, kept, seen, login, expire }) => {
		title.open('opened', '円', '秘密の作品');
		title.draft = '秘密の題';
		work.input = '秘密の記述';
		work.ddl = '秘密の指示書。';
		work.imageFolder.pick([inFolder('秘密.jpg')]);
		batch.input = '秘密のバッチ';
		await expire();
		// Whatever the page shows until the newcomer's own work opens is read here.
		const texts = [seen()];
		const signingIn = login('other');
		for (let step = 0; step < 20; step += 1) { texts.push(seen()); await Promise.resolve(); }
		await signingIn;
		texts.push(seen());
		assert.equal(session.currentUser?.id, 'other');
		for (const text of texts) assert.doesNotMatch(text, /秘密|円を置く/);
		assert.equal(work.displayedHistoryItem?.id, 'newest');
		assert.equal(kept.waiting, false);
		await expire();
		await login('author');
		assert.equal(work.displayedHistoryItem?.id, 'newest');
		assert.doesNotMatch(seen(), /秘密/);
	});
});

test('the edit in the open editor window comes back with it, or as a new work once its work is gone', async () => {
	const edit = { value: '円を三つ置く。', opened: '円を置く。', plugins: [], names: [], edits: null };
	for (const there of [true, false]) await signedIn(async ({ kept, scope, login, expire, gone }) => {
		const node = { id: 'opened-node', history: opened }, placements = { draft: 'draft' };
		Object.assign(scope, { ddlDialogOpen: true, ddlDialogMode: 'edit', ddlDialogNode: node, ddlDialogInitial: '円を置く。', ddlDialogRestored: null,
			ddlDialogError: null, dialogPlacements: placements, ddlDialogComponent: { editToKeep: () => edit } });
		await expire();
		assert.equal(kept.waiting, true);
		assert.deepEqual([scope.ddlDialogOpen, scope.ddlDialogNode, scope.ddlDialogInitial], [false, null, '']);
		if (!there) gone.add('opened');
		await login('author');
		assert.equal(scope.ddlDialogOpen, true);
		assert.equal(scope.ddlDialogRestored, edit);
		assert.deepEqual([scope.ddlDialogMode, scope.ddlDialogNode], there ? ['edit', node] : ['new', null]);
		assert.equal(scope.dialogPlacements, placements);
	});
});

test('unsaved example descriptions wait for their author too', async () => {
	await signedIn(async ({ kept, scope, login, expire }) => {
		const texts = { ja: ['梅'] }, back: unknown[] = [];
		scope.examples = { toKeep: () => texts, forget() {}, putWritingBack: (value: unknown) => { back.push(value); } };
		await expire();
		assert.equal(kept.waiting, true);
		await login('author');
		assert.deepEqual([back, kept.waiting], [[texts], false]);
	});
});

test('the choices for the next drawing come back over the opened work, and are not called writing', async () => {
	await signedIn(async ({ work, kept, login, expire, scope }) => {
		// The opened work's own choices arrive after its opening, as on the page.
		const show = scope.loadIterationItem as (item: Item) => void;
		let arrive = () => {};
		scope.loadIterationItem = (item: Item) => {
			show(item);
			const sequence = work.beginWorkOptions('describe'), options = { ...work.drawDefaults.describe, wild: 'off' as const };
			arrive = () => work.adoptWorkOptions(sequence, 'describe', options);
		};
		work.drawOptions.canvas_aspect = '16:9';
		work.drawOptions.wild = 'on';
		work.drawOptions.catalog = { id: 'sumi', mode: 'fixed' };
		work.drawOptions.models = { stage1: 'openai:chosen' };
		work.pendingCanvasAspectDerivation = { parentNodeId: 'opened-node', fromAspectId: 'square', toAspectId: '16:9' };
		await expire();
		assert.equal(kept.waiting, false, 'nothing to warn about');
		work.setDrawDefaults('author', { ...work.drawDefaults, describe: { ...work.drawDefaults.describe, placement: 'numbers' } });
		await login('author');
		arrive();
		assert.equal(work.displayedHistoryItem?.id, 'opened');
		assert.deepEqual([work.drawOptions.canvas_aspect, work.drawOptions.wild, work.drawOptions.catalog.id, work.tabModelRef('stage1')], ['16:9', 'on', 'sumi', 'openai:chosen']);
		assert.equal(work.drawOptions.placement, 'numbers', 'only the settings choose this one');
		assert.equal(work.pendingCanvasAspectDerivation?.toAspectId, '16:9');
		assert.deepEqual(work.unfinishedWriting, []);
		await expire();
		await login('someone-else');
		assert.equal(work.displayedHistoryItem?.id, 'newest');
	});
});

test('a changed description in its own window comes back in that window', async () => {
	const edit = { node: { id: 'opened-node', history: opened }, text: '円を三つ', opened: '円', wild: true, model: 'openai:chosen' };
	for (const there of [true, false]) await signedIn(async ({ kept, scope, login, expire, gone }) => {
		Object.assign(scope, { restoredDescription: null, descriptionWindow: { toKeep: () => edit } });
		await expire();
		assert.equal(kept.waiting, true);
		assert.equal(scope.restoredDescription, null);
		if (!there) gone.add('opened');
		await login('author');
		assert.equal(scope.restoredDescription, edit);
		assert.equal(kept.waiting, false);
	});
	await signedIn(async ({ kept, scope, login, expire }) => {
		Object.assign(scope, { restoredDescription: null, descriptionWindow: { toKeep: () => edit } });
		await expire();
		await login('someone-else');
		assert.equal(scope.restoredDescription, null);
		assert.equal(kept.waiting, false);
	});
});

test('signing out, also of a session that has ended, and an expiry with nothing unfinished keep nothing', async () => {
	for (const how of ['logout', 'logout-ended', 'nothing'] as const) await signedIn(async ({ work, session, kept, login, expire, end }) => {
		if (how !== 'nothing') work.input = '四角';
		if (how === 'nothing') await expire();
		else { if (how === 'logout-ended') end(); await session.logout(); }
		assert.equal(kept.waiting, false, how);
		assert.equal(session.currentUser, null);
		await login('author');
		assert.equal(work.displayedHistoryItem?.id, 'newest');
		assert.equal(work.input, '新しい作品');
	});
});

test('a sign-out that did not reach the server says so until it does, or someone signs in', async () => {
	let answer = (): Response => { throw new TypeError('Failed to fetch'); };
	const session = new SessionState({ apiFetch: async () => answer(), describeApiError: String, applyModelSettings() {}, afterAuthenticated: async () => {}, afterSignedOut() {},
		refreshUserAdministration: async () => {}, onVisibilityChanged() {} } as never);
	const signIn = () => { session.currentUser = { id: 'u', username: 'u' } as never; };
	signIn();
	await session.logout();
	assert.deepEqual([session.currentUser, session.logoutUnsent], [null, true]);
	answer = () => Response.json({}, { status: 502 });
	await session.logoutAgain();
	assert.equal(session.logoutUnsent, true);
	answer = () => Response.json({ ok: true });
	await session.logoutAgain();
	assert.equal(session.logoutUnsent, false);
	signIn();
	answer = () => Response.json({ detail: 'invalid session' }, { status: 401 });
	await session.logout();
	assert.deepEqual([session.logoutUnsent, session.loginStatus], [false, null], 'the session had already ended');
	signIn();
	answer = () => { throw new TypeError('Failed to fetch'); };
	await session.logout();
	const realFetch = globalThis.fetch;
	globalThis.fetch = (async () => Response.json({ user: { id: 'next', username: 'next' } })) as typeof fetch;
	try { await session.login(); } finally { globalThis.fetch = realFetch; }
	assert.equal(session.logoutUnsent, false);
});

// ── Choices that could not be saved ─────────────────────────
const { SettingSaveNotice } = await import('../session/setting-save-notice.ts');
const { CopyOutcome } = await import('../../copy-outcome.svelte.ts');

/** The notices of a page whose settings saves the test refuses or lets through. */
function saving() {
	const shown: string[] = [], server = { down: true };
	const actor = { id: 'u', username: 'u', email: '', permission_groups: [], permission_group_labels: [], group_id: null, group_name: null, image_generation_count: 0, at: 1,
		ui_theme: 'dark' as const, tooltips_enabled: true, download_folder_enabled: true, download_folder_name: 'A' };
	const apiFetch: WorkStateDeps['apiFetch'] = async (_path, init) => server.down ? Response.json({}, { status: 503 })
		: Response.json({ ...actor, ...JSON.parse(String(init?.body)) as object });
	let session!: InstanceType<typeof SessionState>;
	const notice = new SettingSaveNotice({ labels: () => ja, signedIn: () => session.currentUser !== null, show: (heading, message) => shown.push(`${heading}\n${message}`) });
	session = new SessionState({ apiFetch, describeApiError: (_detail, status) => `HTTP ${status}`, applyModelSettings() {}, afterAuthenticated: async () => {}, afterSignedOut() {},
		refreshUserAdministration: async () => {}, onVisibilityChanged() {}, settingWentBack: (setting, cause) => notice.wentBack(setting, cause) });
	session.currentUser = actor;
	return { shown, server, session, notice, apiFetch };
}

test('a theme, tooltips or folder choice that was not saved goes back and says so at each press', async () => {
	const { shown, server, session } = saving();
	const presses = [() => session.updateUiTheme(false), () => session.updateTooltipsEnabled(false), async () => { await session.updateDownloadFolder({ enabled: false, name: null }); }];
	const names = [ja.settingNameTheme, ja.settingNameTooltips, ja.settingsDownloadFolderLabel];
	for (const [index, press] of presses.entries()) {
		for (let round = 0; round < 2; round += 1) {
			await press();
			assert.deepEqual(shown.splice(0), [`${ja.settingSaveFailed}\n${ja.settingSaveWentBack(names[index])}\nHTTP 503`]);
		}
	}
	assert.deepEqual([session.darkMode, session.tooltipsEnabled, session.currentUser?.download_folder_name], [true, true, 'A']);
	server.down = false;
	await session.updateUiTheme(false);
	assert.deepEqual(shown, []);
	assert.equal(session.darkMode, false);
});

test('a headnote or automatic title choice that was not saved stays, and says so once until a save goes through', async () => {
	const { shown, server, session, notice, apiFetch } = saving();
	const region = (from: string, to: string) => PAGE.slice(PAGE.indexOf(from), PAGE.indexOf(to, PAGE.indexOf(from)));
	const source = ts.transpileModule(region('async function persistInstructionCaptionVisible(', 'async function persistOkugakiModel(') + region('async function persistGenerationInfoSettings(', 'bindTextSizePersist('),
		{ compilerOptions: { target: ts.ScriptTarget.ESNext } }).outputText;
	const writers: Record<string, (fields: Record<string, unknown>) => void> = {};
	const bind = (name: string) => (write: (fields: Record<string, unknown>) => void) => { writers[name] = write; };
	const visible = new Function('session', 'apiFetch', 'settingSaveNotice', 'bindGenerationInfoSettingsPersist', 'bindAutoTitleSettingsPersist', 'bindCaptionSettingsPersist',
		`let instructionCaptionVisible = true; ${source}; return async (visible) => { await persistInstructionCaptionVisible(visible); return instructionCaptionVisible; };`)(
		session, apiFetch, notice, bind('info'), bind('title'), bind('caption')) as (visible: boolean) => Promise<boolean>;
	const caption = `${ja.settingSaveFailed}\n${ja.settingSaveStays(ja.settingNameCaption)}\nHTTP 503`;
	assert.equal(await visible(false), false, 'as the author chose it');
	writers.caption({ instruction_caption_writing_mode: 'vertical' });
	await visible(true);
	await turn();
	assert.deepEqual(shown.splice(0), [caption], 'one press of the button may save two things');
	writers.title({ auto_title: true });
	writers.title({ auto_title: false });
	await turn();
	assert.deepEqual(shown.splice(0), [`${ja.settingSaveFailed}\n${ja.settingSaveStays(ja.autoTitleLabel)}\nHTTP 503`]);
	writers.info({ generation_info_token_detail: true });
	await turn();
	assert.deepEqual(shown, [], 'a view preference stays quiet, as decided');
	server.down = false;
	await visible(false);
	server.down = true;
	await visible(true);
	assert.deepEqual(shown.splice(0), [caption], 'told again after a save went through');
	session.currentUser = null;
	notice.wentBack('theme', new Error('late'));
	assert.deepEqual(shown, [], 'nothing waits over the sign-in screen');
});

test('demo settings that were not saved, or never read, stay and say so once; a running demo does not', async () => {
	const { shown, server, notice, apiFetch } = saving();
	const from = PAGE.indexOf('async function saveDemoSettings('), source = ts.transpileModule(PAGE.slice(from, PAGE.indexOf('async function completeAuthentication(', from)),
		{ compilerOptions: { target: ts.ScriptTarget.ESNext } }).outputText;
	const change = (demo: unknown) => new Function('demo', 'settingSaveNotice', `${source}; return saveDemoSettings;`)(demo, notice) as (next: unknown) => Promise<void>;
	const demo = new DemoState({ apiFetch, describeApiError: (_detail: unknown, status: number) => `HTTP ${status}`, signedIn: () => true, instructionLang: () => 'auto', uiLang: () => 'ja', warn() {} } as never);
	const told = `${ja.settingSaveFailed}\n${ja.settingSaveStays(ja.settingNameDemo)}\nHTTP 503`;
	await demo.loadSettings();
	await change(demo)({ ...demoSettings, seed_phrase: '海' });
	assert.deepEqual(shown.splice(0), [told], 'the settings could not be read, so none is sent');
	notice.forget();
	demo.settingsLoaded = true;
	await demo.saveSettings({ ...demoSettings, seed_phrase: '山' });
	assert.deepEqual(shown, [], 'the demo saves by itself');
	await change(demo)({ ...demoSettings, seed_phrase: '山と' });
	await change(demo)({ ...demoSettings, seed_phrase: '山と海' });
	assert.deepEqual(shown.splice(0), [told], 'not at every letter');
	assert.equal(demo.settings.seed_phrase, '山と海');
	server.down = false;
	await change(demo)({ ...demoSettings, seed_phrase: '川' });
	server.down = true;
	await change(demo)({ ...demoSettings, seed_phrase: '川と' });
	assert.deepEqual(shown, [told]);
});

test('a model picked for comparison that was not saved stays picked and says so', async () => {
	const { createModelInspection } = await import('../model-inspection/state.svelte.ts');
	const { shown, server, session, notice, apiFetch } = saving();
	let picker!: ReturnType<typeof createModelInspection>;
	const stop = effect_root(() => {
		picker = createModelInspection({ availableModelCatalog: () => [], result: () => null, stage1Provider: () => 'openai', stage1Model: () => 'm', stage2Provider: () => 'openai', stage2Model: () => 'm',
			currentUser: () => session.currentUser, setCurrentUser() {}, beginSettingsUpdate: () => session.beginSettingsUpdate(), acceptSettingsUpdate: () => true, apiFetch,
			describeApiError: (_detail, status) => `HTTP ${status}`, selectionSaved: () => notice.saved('model-compare'), selectionNotSaved: (cause) => notice.stays('model-compare', cause) });
	});
	try {
		picker.toggleModel('openai:a');
		picker.toggleModel('openai:b');
		await turn();
		assert.deepEqual([...picker.selectedModels], ['openai:a', 'openai:b']);
		assert.deepEqual(shown.splice(0), [`${ja.settingSaveFailed}\n${ja.settingSaveStays(ja.settingNameModelCompare)}\nHTTP 503`]);
		server.down = false;
		picker.toggleModel('openai:a');
		await turn();
		assert.deepEqual(shown, []);
	} finally { stop(); }
});

test('a copy button says that the copy failed, where it says that it copied', async (context) => {
	context.mock.timers.enable({ apis: ['setTimeout'] });
	let allowed = false;
	const navigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator')!;
	Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { clipboard: undefined } });
	Object.defineProperty(globalThis, 'document', { configurable: true, value: { createElement: () => ({ style: {}, setAttribute() {}, select() {} }),
		body: { appendChild() {}, removeChild() {} }, execCommand: () => allowed } });
	try {
		const copies = new CopyOutcome();
		await copies.copy('hash', 'abc');
		assert.deepEqual([copies.label('hash', ja.promptCopy), copies.label('score', ja.promptCopy), copies.done], [ja.promptCopyFailed, ja.promptCopy, null]);
		allowed = true;
		await copies.copy('hash', 'abc');
		assert.equal(copies.label('hash', ja.promptCopy), ja.promptCopied);
		context.mock.timers.tick(1200);
		assert.equal(copies.label('hash', ja.promptCopy), ja.promptCopy);
	} finally {
		Object.defineProperty(globalThis, 'navigator', navigator);
		delete (globalThis as { document?: unknown }).document;
	}
});
