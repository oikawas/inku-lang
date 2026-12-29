import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import ts from 'typescript';

import type { BatchFailureReport } from '../batch/failure-report.svelte.ts';
import type { WorkStateDeps } from './state.svelte.ts';
import type { PipelineView } from '../pipeline/api.ts';

const libRoot = new URL('../../', import.meta.url);
registerHooks({
	resolve(specifier, context, nextResolve) {
		if (specifier.startsWith('$lib/')) {
			// A directory module ($lib/plugins/system/canvas-aspect) resolves to its index.
			const file = new URL(`${specifier.slice(5)}.ts`, libRoot);
			const target = existsSync(file) ? file : new URL(`${specifier.slice(5)}/index.ts`, libRoot);
			return nextResolve(target.href, context);
		}
		return nextResolve(specifier, context);
	}
});
const identity = <T>(value: T): T => value;
const stateShim = Object.assign(identity, { raw: identity });
const derivedShim = Object.assign(identity, { by: <T>(read: () => T): T => read() });
const runeHost = globalThis as unknown as Record<string, unknown>;
runeHost.$state = stateShim;
runeHost.$derived = derivedShim;

const { ja } = await import('../../i18n/ja.ts');
const { BatchState } = await import('../batch/state.svelte.ts');
const { batchSettings } = await import('../batch/settings.svelte.ts');
const { createWorkState } = await import('./state.svelte.ts');
const { pipelineAttentionReason } = await import('../pipeline/attention.ts');
const { DRAW_OPTIONS } = await import('../draw-options.ts');
const { projectHistoryCurrentWork } = await import('../history/current-work.ts');

function imageWork(apiFetch: WorkStateDeps['apiFetch'], overrides: Partial<WorkStateDeps> = {}) {
	return createWorkState({
		workOnCanvas: () => null,
		apiFetch, batch: { resuming: false }, demo: { running: false, updateLiveTime: () => {} },
		refinementSession: { gridBusy: false }, session: {},
		describeApiError: (detail: unknown) => (detail as { code: string }).code,
		history: () => ({ clearSelection: () => {} }),
		canvasViewport: { fit: () => {} }, canvasAspectId: () => 'square',
		resetTargetScopedState: () => {}, showCanvas: () => {},
		models: { stage1Provider: () => 'openai', stage1Model: () => 'text-only',
			stage2Provider: () => 'openai', stage2Model: () => 'text-only',
			visionProvider: () => 'chatgpt', visionModel: () => 'vision',
			available: () => [] },
		...overrides,
	} as unknown as WorkStateDeps);
}

const uploaded = (id: string) => ({ image_id: id, thumbnail: 'data:image/jpeg;base64,preview',
	original_width: 200, original_height: 100, width: 200, height: 100, nearest_format_id: 'hd_monitor' });

const beforeReview = '画面比2:1。\n背景を黄で埋める。';
const afterReview = '画面比2:1。\n背景を赤で埋める。';

test('chooseCanvasFit asks only when the declared ratio differs', async () => {
	let questions = 0;
	const work = imageWork(async () => { throw new Error('no request expected'); }, {
		requestConfirmation: (confirmation) => { questions++; confirmation.run(); }
	});
	assert.equal(await work.chooseCanvasFit(null, 'square'), 'inherit');
	assert.equal(await work.chooseCanvasFit({ width: 1, height: 1 }, 'square'), 'inherit');
	assert.equal(await work.chooseCanvasFit({ width: 16, height: 9 }, 'square'), 'fit');
	assert.equal(questions, 1);
});

for (const [declared, choice, expected] of [
	[null, null, undefined],
	[{ width_units: 1, height_units: 1 }, null, undefined],
	[{ width_units: 16, height_units: 9 }, 'stretch', 'none'],
	[{ width_units: 16, height_units: 9 }, 'fit', 'contain'],
] as const) {
	test(`replay sends the canvas fit choice: ${expected ?? 'inherit'}`, async () => {
		const requests: Array<Record<string, unknown>> = [];
		let questions = 0;
		const work = imageWork(async (path, init) => {
			if (path === '/api/ddl/declared-canvas-ratio') return Response.json({ declared });
			assert.equal(path, '/api/pipeline/history/saved/fork');
			requests.push(JSON.parse(String(init?.body)));
			return Response.json({ detail: 'captured before provider' }, { status: 400 });
		}, {
			ensureVisibleLineageParentId: async () => 'parent-node',
			requestConfirmation: (confirmation) => {
				questions++;
				if (choice === 'stretch') confirmation.secondaryRun?.();
				else confirmation.run();
			},
		});
		work.inputMode = 'single';
		work.ddl = '円を置く。';
		work.displayedHistoryItem = { id: 'saved', input: '', at: 1, svg: '<svg/>',
			score: { instructions: [] }, ddl: work.ddl, lineage_node_id: 'parent-node' };
		await work.selectHistoryAuthority('saved', 'parent-variation');
		await work.replay({ ddlEdit: true });
		assert.equal(questions, choice === null ? 0 : 1);
		assert.equal(requests.length, 1);
		const options = requests[0].options as Record<string, unknown>;
		assert.equal(options.canvas_fit, expected);
		assert.equal('canvas_fit' in options, expected !== undefined);
	});
}

for (const [savedLanguage, expectedLanguage, edited] of [
	['en', 'en', false], [null, 'auto', false], ['en', 'ja', true]
] as const) {
	test(`replay resolves the DDL language for saved=${savedLanguage} edited=${edited}`, async () => {
		const source = 'Aspect ratio 16:9. 海。';
		const calls: Array<Record<string, unknown>> = [];
		const work = imageWork(async (path, init) => {
			if (path === '/api/ddl/declared-canvas-ratio') {
				calls.push(JSON.parse(String(init?.body)));
				return Response.json({ declared: null });
			}
			return Response.json({ detail: 'stop after ratio' }, { status: 400 });
		}, { ensureVisibleLineageParentId: async () => 'node' });
		work.inputMode = 'single';
		work.displayedHistoryItem = { id: 'saved', input: '', at: 1, svg: '<svg/>', score: { instructions: [] },
			ddl: source, lineage_node_id: 'node', instruction_lang_resolved: savedLanguage };
		work.ddl = source;
		work.ddlGeneratedBaseline = edited ? 'other' : source;
		await work.replay({ ddlEdit: edited });
		assert.deepEqual(calls, [{ source, language: expectedLanguage }]);
	});
}
test('the next drawing names the displayed parent unless detached', () => {
	const work = imageWork(async () => { throw new Error('no request expected'); });
	work.displayedHistoryItem = { ...recordedImage(), lineage_node_id: 'parent-node' };
	assert.equal(work.nextDrawParentNodeId, 'parent-node');
	work.lineageDetached = true;
	assert.equal(work.nextDrawParentNodeId, null);
});
function recordedImage(ddl = afterReview) {
	return { id: 'image-work', input: '', source_text: '', ddl, at: 1, svg: '<svg/>', score: { instructions: [] },
		lineage_node_id: 'image-node', image_provenance: 'source note', image_ddl: { before_review: beforeReview } };
}
function imageResult(ddl = afterReview) {
	return { ...recordedImage(ddl), history_id: 'image-work', elapsed_stage1_ms: 0, elapsed_stage2_ms: 0,
		elapsed_total_ms: 1, tokens_in_stage1: null, tokens_out_stage1: null, tokens_in_stage2: null, tokens_out_stage2: null };
}

test('before-review instructions belong only to the displayed completed image work', () => {
	const work = imageWork(async () => { throw new Error('no request expected'); });
	work.inputMode = 'image';
	assert.equal(work.imageBeforeReviewDdl, null);
	work.result = imageResult();
	assert.equal(work.imageBeforeReviewDdl, beforeReview);
	work.displayedHistoryItem = { ...recordedImage(), image_ddl: { rounds: [] } };
	assert.equal(work.imageBeforeReviewDdl, null);
	work.displayedHistoryItem = { ...recordedImage(), image_ddl: null };
	assert.equal(work.imageBeforeReviewDdl, null);
	work.displayedHistoryItem = recordedImage();
	assert.equal(work.imageBeforeReviewDdl, beforeReview);
	work.inputMode = 'single';
	assert.equal(work.imageBeforeReviewDdl, null);
});

for (const unchanged of [false, true]) {
	test(`before-review redraw forks the original through DDL editing (${unchanged ? 'same' : 'different'} final DDL)`, async () => {
		const requests: Array<Record<string, unknown>> = [];
		const original = { ...recordedImage(unchanged ? beforeReview : afterReview), render_wild: !unchanged };
		const work = imageWork(async (path, init) => {
			assert.equal(path, '/api/pipeline/history/image-work/fork');
			requests.push(JSON.parse(String(init?.body)));
			return Response.json({ detail: 'captured before provider' }, { status: 400 });
		}, { ensureVisibleLineageParentId: async () => 'image-node' });
		work.inputMode = 'image'; work.input = '';
		work.drawOptions.wild = unchanged ? 'on' : 'off';
		work.result = imageResult(original.ddl);
		work.displayedHistoryItem = original;
		work.ddl = original.ddl; work.ddlGeneratedBaseline = original.ddl;
		await work.selectHistoryAuthority('image-work', 'image-variation');
		await work.replayImageBeforeReview();
		assert.equal(requests.length, 1);
		assert.equal(requests[0].kind, 'direct_ddl');
		assert.equal(requests[0].text, beforeReview);
		const options = requests[0].options as Record<string, unknown>;
		assert.equal(options.lineage_parent_node_id, 'image-node');
		assert.equal(options.derivation_kind, 'ddl_edit');
		assert.equal(options.canvas_fit, 'contain');
		assert.equal(options.wild, !unchanged);
		assert.equal(original.ddl, unchanged ? beforeReview : afterReview);
		assert.equal(work.ddlGeneratedBaseline, original.ddl);
		assert.equal(work.input, '');
	});
}

for (const wild of [false, true]) {
	test(`new instructions use the current tab's stroke limit (${wild})`, async () => {
		const requests: Array<Record<string, unknown>> = [];
		const work = imageWork(async (path, init) => {
			if (path === '/api/ddl/declared-canvas-ratio') {
				assert.deepEqual(JSON.parse(String(init?.body)), { source: '円を置く。', language: 'ja' });
				return Response.json({ declared: null });
			}
			assert.equal(path, '/api/pipeline/variations');
			requests.push(JSON.parse(String(init?.body)));
			return Response.json({ detail: 'captured before provider' }, { status: 400 });
		}, { ensureVisibleLineageParentId: async () => null });
		work.inputMode = 'single';
		work.drawOptions.wild = wild ? 'on' : 'off';
		work.ddl = '円を置く。';
		await work.replay({ ddlEdit: true });
		assert.equal(requests.length, 1);
		const options = requests[0].options as Record<string, unknown>;
		assert.equal(options.wild, wild);
		assert.equal(options.lineage_parent_node_id, undefined);
	});
}

// The instruction dialog draws an edit through the page's own function, so that
// function runs here over the real work state, up to the request it sends.
async function pageDrawLineageDdlEdit(work: ReturnType<typeof createWorkState>) {
	const page = readFileSync(new URL('../../../routes/+page.svelte', import.meta.url), 'utf8');
	const start = page.indexOf('<script lang="ts">') + '<script lang="ts">'.length;
	const ast = ts.createSourceFile('page.ts', page.slice(start, page.indexOf('</script>', start)), ts.ScriptTarget.Latest, true);
	const functions = ['recordedWild', 'drawLineageDdlEdit'].map((name) => {
		const fn = ast.statements.find((node) => ts.isFunctionDeclaration(node) && node.name?.text === name);
		assert.ok(fn, `no ${name}`);
		return fn.getText(ast);
	});
	const code = ts.transpileModule(`export function setup(work, wildOverride, colorCatalogOverride) {
		const leaveMoved = async () => true, lineageCanvasAspectId = () => 'square', lineageCatalogId = () => 'default';
		const readDeclaredCanvasRatio = async () => null, resolveInstructionLang = () => 'ja', instructionLangOf = () => 'ja', getLang = () => 'ja';
		const apiFetch = null, describeApiError = null, ddlDialogInitial = '', dialogPlacements = {}, showNewLineageChild = async () => {};
		${functions.join('\n')}
		return drawLineageDdlEdit;
	}`, { compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext } }).outputText;
	const { setup } = await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
	const { wildOverride } = await import('../wild/render.ts');
	const { colorCatalogOverride } = await import('../color-catalog/render.ts');
	return setup(work, wildOverride, colorCatalogOverride) as (node: unknown, ddl: string) => Promise<boolean>;
}

for (const [recorded, tab, expected] of [
	['on', 'off', true], ['off', 'on', false], [null, 'on', false],
] as const) {
	test(`edited instructions of a saved work use its recorded stroke limit: recorded=${recorded} tab=${tab}`, async () => {
		const requests: Array<Record<string, unknown>> = [];
		const work = imageWork(async (path, init) => {
			assert.equal(path, '/api/pipeline/history/saved/fork');
			requests.push(JSON.parse(String(init?.body)));
			return Response.json({ detail: 'captured before provider' }, { status: 400 });
		});
		work.inputMode = 'single';
		work.drawOptions.wild = tab;
		const draw = await pageDrawLineageDdlEdit(work);
		await assert.rejects(draw({ id: 'parent-node', history: { id: 'saved', input: '', at: 1, svg: '<svg/>', score: { instructions: [] },
			ddl: '円を置く。', pipeline_variation_id: 'parent-variation', draw_options: recorded && { wild: recorded } } }, '四角を置く。'));
		assert.equal(requests.length, 1);
		const options = requests[0].options as Record<string, unknown>;
		assert.equal(options.wild, expected);
		assert.equal(options.derivation_kind, 'ddl_edit');
		assert.equal(options.lineage_parent_node_id, 'parent-node');
	});
}

test('before-review redraw confirms draft replacement and ignores a confirmation for another work', async () => {
	let confirmation: Parameters<WorkStateDeps['requestConfirmation']>[0] | null = null;
	const work = imageWork(async () => { throw new Error('no request before confirmation'); }, {
		requestConfirmation: (value) => { confirmation = value; },
	});
	work.inputMode = 'image'; work.result = imageResult(); work.displayedHistoryItem = recordedImage();
	work.ddlGeneratedBaseline = afterReview; work.ddl = 'unfinished author edit';
	await work.replayImageBeforeReview();
	assert.ok(confirmation);
	assert.equal(work.ddl, 'unfinished author edit');
	work.displayedHistoryItem = { ...recordedImage(), id: 'another-work' };
	confirmation.run();
	assert.equal(work.ddl, 'unfinished author edit');
	work.reloading = true;
	work.ddl = afterReview;
	await work.replayImageBeforeReview();
	assert.equal(work.ddl, afterReview);
});

test('before-review action leaves ordinary unedited replay on its saved-Score path', async () => {
	const requests: string[] = [];
	const work = imageWork(async (path) => {
		requests.push(path);
		return Response.json({ detail: 'captured before rendering' }, { status: 400 });
	}, { ensureVisibleLineageParentId: async () => 'image-node' });
	work.inputMode = 'image'; work.result = imageResult(); work.displayedHistoryItem = recordedImage();
	work.ddl = afterReview; work.ddlGeneratedBaseline = afterReview;
	await work.replay();
	assert.deepEqual(requests, ['/api/render-canvas-fit']);
});

test('image authoring keeps provenance out of description and reuploads consumed images for a second draw', async () => {
	const file = new File(['browser memory only'], 'source.tiff', { type: 'image/tiff' });
	let uploads = 0;
	const starts: Array<Record<string, unknown>> = [];
	const work = imageWork(async (path, init) => {
		if (path === '/api/pipeline/images') {
			assert.equal(init?.body, file);
			assert.deepEqual(init?.headers, { 'Content-Type': 'application/octet-stream' });
			return Response.json(uploaded(`image-${++uploads}`));
		}
		assert.equal(path, '/api/pipeline/variations');
		const body = JSON.parse(String(init?.body));
		starts.push(body);
		return Response.json({ ...failedView('must not become a description'),
			phase: { tag: 'ready' }, image_provenance: body.text, image_ddl: { original_width: 200 } });
	});
	work.inputMode = 'image';
	// Typed by the author before choosing the image: the image leaves it alone.
	work.imageProvenance = '# Source and private notes';
	work.noteImageProvenanceTyped();
	work.sketchMode = 'on';
	await work.selectImage(file);
	await work.submitImage();
	await work.submitImage();
	assert.equal(uploads, 2);
	assert.deepEqual(starts.map((body) => body.image_id), ['image-1', 'image-2']);
	for (const body of starts) {
		assert.equal(body.kind, 'image');
		assert.equal(body.text, '# Source and private notes');
		assert.equal(body.canvas_format_id, 'image');
		const options = body.options as Record<string, unknown>;
		assert.equal(options.stage1_model, 'chatgpt:vision');
		assert.equal(options.stage2_model, 'chatgpt:vision');
		// A picture never sends the sketch, whatever the describe tab's switch says.
		assert.equal(options.sketch, 'off');
		assert.equal(options.sketch_text, undefined);
		assert.equal(options.wild, false);
		assert.equal(options.canvas_fit, 'contain');
		assert.equal(options.instruction_lang, 'auto');
		assert.equal(options.ui_lang, 'ja');
	}
	assert.equal(work.input, '');
	assert.equal(work.currentInstructionText, '');
	assert.equal(work.imageProvenance, '# Source and private notes');
	work.clearImage();
	assert.equal(work.uploadedImage, null);
	assert.equal(work.imageProvenance, '');
});

test('a failed image upload says what went wrong without the name of the exception', async () => {
	const work = imageWork(async () => { throw new Error('The network is away'); });
	await work.selectImage(new File(['x'], 'a.png', { type: 'image/png' }));
	assert.equal(work.error, 'The network is away');
});

test('a chosen image fills an empty or untouched source note, and keeps one the author typed', async () => {
	let uploads = 0;
	const work = imageWork(async () => Response.json(uploaded(`image-${++uploads}`)));
	const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
	work.inputMode = 'image';
	await work.selectImage(new File(['no exif'], 'first.tiff', { type: 'image/tiff' }));
	await settle();
	assert.equal(work.imageProvenance, 'ファイル名: first.tiff');
	// The note was filled, not typed, so the next image replaces it.
	await work.selectImage(new File(['no exif'], 'second.png', { type: 'image/png' }));
	await settle();
	assert.equal(work.imageProvenance, 'ファイル名: second.png');
	work.imageProvenance = '美術館の図録から';
	work.noteImageProvenanceTyped();
	await work.selectImage(new File(['no exif'], 'third.png', { type: 'image/png' }));
	await settle();
	assert.equal(work.imageProvenance, '美術館の図録から');
	// Typed and then emptied: filled again.
	work.imageProvenance = '';
	await work.selectImage(new File(['no exif'], 'fourth.png', { type: 'image/png' }));
	await settle();
	assert.equal(work.imageProvenance, 'ファイル名: fourth.png');
	// Clearing the image forgets that the note was typed.
	work.imageProvenance = 'typed';
	work.noteImageProvenanceTyped();
	work.clearImage();
	await work.selectImage(new File(['no exif'], 'fifth.png', { type: 'image/png' }));
	await settle();
	assert.equal(work.imageProvenance, 'ファイル名: fifth.png');
});

test('a delayed image upload cannot replace a later choice or return after sign-out', async () => {
	const pending: Array<(response: Response) => void> = [];
	const work = imageWork(async () => new Promise<Response>((resolve) => pending.push(resolve)));
	const first = work.selectImage(new File(['a'], 'first.png'));
	const second = work.selectImage(new File(['b'], 'second.png'));
	pending[1](Response.json(uploaded('second')));
	await second;
	pending[0](Response.json(uploaded('first')));
	await first;
	assert.equal(work.uploadedImage?.image_id, 'second');
	assert.equal(work.imageFileName, 'second.png');
	const third = work.selectImage(new File(['c'], 'third.png'));
	work.clearImage();
	pending[2](Response.json(uploaded('third')));
	await third;
	assert.equal(work.uploadedImage, null);
	assert.equal(work.imageUploading, false);
});

function failedView(description: string): PipelineView {
	return {
		execution_id: `execution-${description}`, variation_id: `variation-${description}`,
		authority: { revision: '0', origin: 'stage1_generated', authority: 'description_authoritative' },
		description, document: null, delivery: null, rendered: null, result: null, busy: false,
		phase: { tag: 'failed', reason: 'stage1_failed' },
		provider_failure: { failure: 'schema_violation', stage: 'stage1', attempt: 4 }
	};
}

function failureResponse(description: string): Response {
	return new Response(JSON.stringify({ detail: {
		code: 'pipeline_author_action_required', current_view: failedView(description)
	} }), { status: 409, headers: { 'Content-Type': 'application/json' } });
}

test('a batch drops the old single-work failure and retains its own line failures', async () => {
	let work: ReturnType<typeof createWorkState>;
	const paints: string[] = [];
	const reports: Array<BatchFailureReport | null> = [];
	const heartbeats: Array<{ lease: string; completed: number; state: string }> = [];
	const apiFetch: WorkStateDeps['apiFetch'] = async (path, init) => {
		if (path === '/api/pipeline/batches' && init?.method === 'POST') {
			const body = JSON.parse(String(init.body)) as { run_id: string; total: number; prompt: string };
			assert.deepEqual({ run_id: body.run_id, total: body.total, prompt: body.prompt },
				{ run_id: 'batch-test', total: 2, prompt: 'drawn line\nfailed line' });
			return new Response(JSON.stringify({ lease: 'test-lease' }), { headers: { 'Content-Type': 'application/json' } });
		}
		if (path === '/api/pipeline/batches/batch-test/heartbeat') {
			heartbeats.push(JSON.parse(String(init?.body)));
			return new Response('{}', { headers: { 'Content-Type': 'application/json' } });
		}
		if (path === '/api/pipeline/batches' && !init?.method) {
			return new Response(JSON.stringify({ batches: [] }), { headers: { 'Content-Type': 'application/json' } });
		}
		assert.equal(path, '/api/paint/stream');
		const body = JSON.parse(String(init?.body)) as { description: string };
		paints.push(body.description);
		if (body.description !== 'single failure') {
			assert.equal(pipelineAttentionReason(work.pipelineView?.phase), null);
		}
		if (body.description !== 'drawn line') return failureResponse(body.description);
		return new Response(`${JSON.stringify({
			event: 'done', ddl: 'drawn line', thinking: null, svg: '<svg/>', score: { instructions: [] },
			elapsed_stage1_ms: 1, elapsed_stage2_ms: 0, elapsed_total_ms: 1,
			tokens_in_stage1: 2, tokens_out_stage1: 3,
			tokens_in_stage2: null, tokens_out_stage2: null
		})}\n`, { headers: { 'Content-Type': 'application/x-ndjson' } });
	};
	const batch = new BatchState({
		apiFetch, signedIn: () => true, paintable: (text) => text.trim().length > 0,
		setFailureReport: (report) => reports.push(report), createRunId: () => 'batch-test'
	});
	batch.input = 'drawn line\nfailed line';
	batchSettings.maxRetries = 0;
	work = createWorkState({
		workOnCanvas: () => null,
		apiFetch, batch,
		describeApiError: () => 'schema_violation: 4 attempts',
		session: { updateGenerationCount: () => {} },
		demo: { latestResult: null, updateLiveTime: () => {} },
		refinementSession: { gridBusy: false },
		canvasViewport: { fit: () => {} },
		history: () => ({
			clearSelection: () => {}, refreshAfterServerSave: async () => {}, refreshAfterRun: async () => {}
		}),
		models: {
			stage1Provider: () => 'local-mlx', stage1Model: () => 'mlx-community/gemma-4-12B-it-4bit',
			stage2Provider: () => 'local-mlx', stage2Model: () => 'mlx-community/gemma-4-12B-it-4bit',
			available: () => []
		},
		canvasAspectId: () => 'square', resetTargetScopedState: () => {},
		ensureVisibleLineageParentId: async () => null, showCanvas: () => {},
		requestConfirmation: () => {}, displayLatestBatchRender: () => {}, pushHistory: async () => null
	} as unknown as WorkStateDeps);

	await work.pipelineCompatibilityError(failureResponse('old single failure'));
	assert.equal(pipelineAttentionReason(work.pipelineView?.phase), 'stage1_failed');
	work.inputMode = 'batch';
	await work.submitBatch({});
	assert.equal(work.pipelineView, null);
	assert.equal(batch.success, 1);
	const report = reports.at(-1);
	assert.ok(report);
	assert.deepEqual({ success: report.success, total: report.total, failures: report.failures }, {
		success: 1, total: 2,
		failures: [{ line: 2, input: 'failed line', message: 'schema_violation: 4 attempts' }]
	});
	assert.equal(report.retry?.prompt, undefined);
	assert.equal(report.retry?.runId, 'batch-test');
	assert.deepEqual(report.retry?.failedLines, [2]);
	assert.deepEqual(report.retry?.pendingLines, [2]);
	assert.deepEqual(paints, ['drawn line', 'failed line']);
	assert.deepEqual(heartbeats.at(-1), { lease: 'test-lease', completed: 1, state: 'finished_with_failures' });

	work.inputMode = 'single';
	await assert.rejects(work.paintOne('single failure'), /schema_violation: 4 attempts/);
	assert.equal(work.pipelineView?.description, 'single failure');
	assert.equal(pipelineAttentionReason(work.pipelineView?.phase), 'stage1_failed');
});

test('a new drawing uses the changed model and clears the preceding failure without reloading', async () => {
	let model = 'chatgpt:luna';
	let work: ReturnType<typeof createWorkState>;
	const models: string[] = [];
	const apiFetch: WorkStateDeps['apiFetch'] = async (path, init) => {
		assert.equal(path, '/api/paint/stream');
		const body = JSON.parse(String(init?.body)) as { description: string; stage1_model: string; stage2_model: string };
		models.push(body.stage1_model);
		assert.equal(body.stage2_model, model);
		if (models.length === 1) return failureResponse(body.description);
		assert.equal(pipelineAttentionReason(work.pipelineView?.phase), null);
		return new Response(`${JSON.stringify({
			event: 'done', ddl: 'red circle', thinking: null, svg: '<svg><circle/></svg>', score: { instructions: [] },
			elapsed_stage1_ms: 1, elapsed_stage2_ms: 0, elapsed_total_ms: 1,
			tokens_in_stage1: 2, tokens_out_stage1: 3, tokens_in_stage2: null, tokens_out_stage2: null
		})}\n`, { headers: { 'Content-Type': 'application/x-ndjson' } });
	};
	work = createWorkState({
		workOnCanvas: () => null,
		apiFetch, batch: {}, describeApiError: () => 'the previous model failed',
		session: { updateGenerationCount: () => {} }, demo: { latestResult: null }, refinementSession: { gridBusy: false },
		canvasViewport: { fit: () => {} }, history: () => ({}),
		models: { stage1Provider: () => null, stage2Provider: () => null, stage1Model: () => model,
			stage2Model: () => model, available: () => [] },
		canvasAspectId: () => 'square', resetTargetScopedState: () => {}, showCanvas: () => {},
	} as unknown as WorkStateDeps);
	await assert.rejects(work.paintOne('red circle', { saveHistory: false }), /previous model failed/);
	assert.equal(pipelineAttentionReason(work.pipelineView?.phase), 'stage1_failed');
	model = 'openai:other';
	assert.equal((await work.paintOne('red circle', { saveHistory: false })).svg, '<svg><circle/></svg>');
	assert.equal(work.pipelineView, null);
	assert.deepEqual(models, ['chatgpt:luna', 'openai:other']);
});

test('a detached candidate neither clears nor adopts the main pipeline', async () => {
	const work = imageWork(async () => failureResponse('candidate'), { describeApiError: () => 'candidate failed' });
	await work.pipelineCompatibilityError(failureResponse('main'));
	const main = work.pipelineView;
	assert.ok(main);
	await assert.rejects(work.paintOne('candidate', { detached: true }), /candidate failed/);
	assert.equal(work.pipelineView, main);
});

test('an author choice made while a work opens prevents the older options from replacing it', () => {
	const work = imageWork(async () => { throw new Error('no request expected'); });
	const sequence = work.beginWorkOptions('describe');
	const old = { ...work.drawOptions, models: { ...work.drawOptions.models }, catalog: { ...work.drawOptions.catalog } };
	work.sketchMode = work.sketchMode === 'off' ? 'on' : 'off';
	const chosen = work.sketchMode;
	work.adoptWorkOptions(sequence, 'describe', old);
	assert.equal(work.sketchMode, chosen);
});

test('a new direct DDL result without recorded models keeps the chosen drawing model', async () => {
	let sent: Record<string, unknown> | undefined;
	const work = imageWork(async (path, init) => {
		assert.equal(path, '/api/pipeline/variations');
		sent = JSON.parse(String(init?.body)) as Record<string, unknown>;
		return Response.json({
			execution_id: 'execution', variation_id: 'variation', authority: { revision: '1', origin: 'user_authored_ddl', authority: 'ddl_authoritative' },
			description: '', document: { source: 'circle', language: 'en' }, phase: { tag: 'score_ready' }, busy: false,
			result: { svg: '<svg/>', score: { instructions: [] }, stage1_model: null, stage2_model: null,
				elapsed_total_ms: 0, tokens_in_stage1: 0, tokens_out_stage1: 0, tokens_in_stage2: 0, tokens_out_stage2: 0 },
		});
	});
	work.drawOptions.models.stage1 = 'openai:chosen';
	work.drawOptions.models.stage2 = 'openai:chosen';
	await work.authorDdl('circle');
	assert.equal(work.result?.stage1_model, null);
	assert.equal(work.result?.stage2_model, null);
	assert.equal(work.tabModelRef('stage1'), 'openai:chosen');
	assert.equal(work.tabModelRef('stage2'), 'openai:chosen');
	assert.equal((sent?.options as Record<string, unknown>).stage1_model, 'openai:chosen');
});

test('a saved sketch reaches authoring only for its description with sketching on', async () => {
	const requests: Array<{ text: string; options: { sketch: string; sketch_text?: string } }> = [];
	const work = createWorkState({
		workOnCanvas: () => null,
		apiFetch: async (path: string, init?: RequestInit) => {
			assert.equal(path, '/api/pipeline/variations');
			requests.push(JSON.parse(String(init?.body)));
			return new Response(JSON.stringify({ detail: 'request captured' }), { status: 400 });
		},
		batch: {}, demo: {}, refinementSession: { gridBusy: false },
		describeApiError: () => 'request captured', session: {}, history: () => ({}),
		canvasViewport: {}, canvasAspectId: () => 'square',
		models: { stage1Provider: () => 'openai', stage1Model: () => 'drawing',
			stage2Provider: () => 'openai', stage2Model: () => 'drawing' },
	} as unknown as WorkStateDeps);
	work.adoptSketch('original sketch', null, 'same description', 'generated');
	await assert.rejects(work.authorDescription('same description'));
	assert.equal(requests.at(-1)?.options.sketch_text, 'original sketch');
	assert.equal(work.sketchText, 'original sketch');

	work.sketchMode = 'off';
	await assert.rejects(work.authorDescription('same description'));
	assert.equal(requests.at(-1)?.options.sketch, 'off');
	assert.equal(requests.at(-1)?.options.sketch_text, undefined);
	work.sketchMode = 'on';
	await assert.rejects(work.authorDescription('another description'));
	assert.equal(requests.at(-1)?.options.sketch_text, undefined);

	work.adoptSketch('new work sketch', null, 'new description', 'generated');
	assert.equal(work.sketchText, 'new work sketch');
	await assert.rejects(work.authorDescription('new description'));
	assert.equal(requests.at(-1)?.options.sketch_text, 'new work sketch');
});

test('the four tabs retain independent choices and new work restores its default', () => {
	const work = imageWork(async () => { throw new Error('no request expected'); });
	const options = (canvas_aspect: string) => ({ route: 'read_and_draw' as const, sketch: 'on' as const,
		composition: 'off' as const, wild: 'off' as const, catalog: { id: 'default', mode: 'fixed' as const },
		canvas_aspect, models: { stage1: 'openai:a', stage2: 'openai:a', vision: 'openai:v' } });
	work.setDrawDefaults('owner', { describe: options('square'), image: options('image'),
		batch_text: options('a4'), batch_image: options('hd_monitor') });
	work.drawOptions.composition = 'on';
	work.inputMode = 'batch';
	assert.equal(work.drawOptions.canvas_aspect, 'a4');
	work.drawOptions.composition = 'on';
	// Opening a work takes the core's answer into the describe tab only, and
	// only the latest opening's answer counts.
	const stale = work.beginWorkOptions();
	const latest = work.beginWorkOptions();
	work.adoptWorkOptions(latest, 'describe', { ...options('square'), composition: 'off', wild: 'on' });
	work.adoptWorkOptions(stale, 'describe', { ...options('square'), composition: 'on' });
	assert.equal(work.drawOptions.composition, 'on', 'opening a work does not alter batch selection');
	work.inputMode = 'single';
	assert.equal(work.drawOptions.composition, 'off', 'the latest answer is the one adopted');
	assert.equal(work.drawOptions.wild, 'on');
	work.drawOptions.wild = 'on';
	work.clearInput();
	for (const key of DRAW_OPTIONS) assert.deepEqual(work.drawOptions[key], work.drawDefaults.describe[key], `${key} resets to its default`);
	work.inputMode = 'image';
	assert.equal(work.drawOptions.canvas_aspect, 'image');
	work.inputMode = 'batch';
	work.imageFolder.setSource('image');
	assert.equal(work.drawOptions.canvas_aspect, 'hd_monitor');
});

test('New on a text batch with a resume panel asks first, and only the confirmation clears it', () => {
	let cleared = 0;
	let asked: { message: string; run: () => void } | null = null;
	const batch = { resuming: false, resume: { runId: 'stopped' }, interrupted: false, clearInput: () => { cleared += 1; } };
	const work = imageWork(async () => { throw new Error('no request expected'); },
		{ batch, requestConfirmation: (confirmation) => { asked = confirmation; } } as unknown as Partial<WorkStateDeps>);
	work.inputMode = 'batch';
	work.imageFolder.setSource('text');
	work.clearInput();
	assert.ok(asked, 'a confirmation is requested');
	assert.equal(cleared, 0, 'nothing is cleared before the answer');
	(asked as unknown as { run: () => void }).run();
	assert.equal(cleared, 1);
	batch.resume = null as unknown as { runId: string };
	asked = null;
	work.clearInput();
	assert.equal(asked, null, 'without a resume panel New clears at once');
	assert.equal(cleared, 2);
});

test('demo drawing sends its shared model to both stages even with a legacy stage 2 value', async () => {
	let body: { stage1_model: string; stage2_model: string } | null = null;
	const work = createWorkState({
		workOnCanvas: () => null,
		apiFetch: async (path: string, init?: RequestInit) => {
			assert.equal(path, '/api/paint/stream');
			body = JSON.parse(String(init?.body));
			return new Response(`${JSON.stringify({
				event: 'done', ddl: 'circle', thinking: null, svg: '<svg/>', score: { instructions: [] },
				elapsed_stage1_ms: 1, elapsed_stage2_ms: 1, elapsed_total_ms: 2,
				tokens_in_stage1: 1, tokens_out_stage1: 1, tokens_in_stage2: 1, tokens_out_stage2: 1,
			})}\n`, { headers: { 'Content-Type': 'application/x-ndjson' } });
		},
		batch: { resuming: false }, refinementSession: { gridBusy: false },
		demo: {
			clearInput: () => {}, latestResult: null,
			start: async (options: Parameters<WorkStateDeps['demo']['start']>[0]) => {
				try { await options.paintInstruction('demo prompt', { saveHistory: false }); }
				finally { options.onRunFinished(); }
			},
		},
		describeApiError: () => '', session: { updateGenerationCount: () => {} }, history: () => ({ clearSelection: () => {} }),
		canvasViewport: { fit: () => {} }, canvasAspectId: () => 'square', resetTargetScopedState: () => {}, showCanvas: () => {},
		models: { stage1Provider: () => 'chatgpt', stage1Model: () => 'drawing',
			stage2Provider: () => 'openai', stage2Model: () => 'legacy-other',
			available: () => [] },
	} as unknown as WorkStateDeps);
	await work.startDemo();
	assert.equal(body?.stage1_model, 'chatgpt:drawing');
	assert.equal(body?.stage2_model, 'chatgpt:drawing');
});

test('a pipeline error while preparing a drawing is described for the author', async () => {
	const { PipelineApiError } = await import('../pipeline/api.ts');
	const work = imageWork(async () => { throw new Error('no network request expected'); }, {
		ensureVisibleLineageParentId: async () => { throw new PipelineApiError(403, {code:'model_not_offered', message:'model not offered'}); },
		describeApiError: () => 'translated failure',
	});
	work.input = 'a line';
	await work.submit();
	assert.equal(work.error, 'translated failure');
});

test('description authoring sends core-trimmed text and compares sketch sources by that rule', async () => {
	let sent: Record<string, unknown> | null = null;
	const work = imageWork(async (_path, init) => {
		sent = JSON.parse(String(init?.body));
		return Response.json({ detail: 'captured' }, { status: 400 });
	});
	work.adoptSketch('sketch', null, '\u0085雪\ufeff');
	assert.equal(work.sketchTextFor('\ufeff雪\u0085'), 'sketch');
	assert.equal(work.sketchTextFor('\u200b雪'), null);
	await assert.rejects(work.authorDescription('\u0085\ufeff雪\u200b\ufeff', { sketchMode: 'off' }));
	assert.equal(sent?.text, '雪\u200b');
});

test('a work opened from the history shows its own numbers, not those of the drawing before it', () => {
	// 2026-12-10, prediction 7: the result log takes the opened work's times and
	// tokens; a number the work did not keep is null, never the last drawing's.
	const work = imageWork(async () => { throw new Error('no request expected'); });
	work.elapsedStage1Ms = 9000; work.elapsedStage2Ms = 800; work.elapsedTotalMs = 9800;
	work.tokensInStage1 = 70; work.tokensOutStage1 = 7; work.tokensInStage2 = 60; work.tokensOutStage2 = 6;
	const kept = { id: 'kept', input: '赤', source_text: '赤', elapsed_ms: 1900, elapsed_stage1_ms: 1200,
		elapsed_stage2_ms: 700, tokens_in_stage1: 4000, tokens_out_stage1: 900, tokens_in_stage2: 0, tokens_out_stage2: 0,
		ddl: '赤い円', svg: '<svg/>', score: { instructions: [] } } as unknown as Parameters<typeof projectHistoryCurrentWork>[0];
	work.showSavedWorkNumbers(projectHistoryCurrentWork(kept).result);
	assert.deepEqual([work.elapsedStage1Ms, work.elapsedStage2Ms, work.elapsedTotalMs,
		work.tokensInStage1, work.tokensOutStage1, work.tokensInStage2, work.tokensOutStage2],
	[1200, 700, 1900, 4000, 900, 0, 0]);
	const older = { id: 'older', input: '青', source_text: '青', elapsed_ms: 500,
		ddl: '青い円', svg: '<svg/>', score: { instructions: [] } } as unknown as Parameters<typeof projectHistoryCurrentWork>[0];
	work.showSavedWorkNumbers(projectHistoryCurrentWork(older).result);
	assert.deepEqual([work.elapsedStage1Ms, work.elapsedStage2Ms, work.elapsedTotalMs,
		work.tokensInStage1, work.tokensOutStage1, work.tokensInStage2, work.tokensOutStage2],
	[null, null, 500, null, null, null, null]);
});

test('a saved notation change survives a late work opening, applies to a child and stays out of stages', async () => {
	const requests: Array<{ options: { placement?: string } }> = [];
	const work = imageWork(async (_path, init) => {
		requests.push(JSON.parse(String(init?.body)));
		return Response.json({ detail: 'captured' }, { status: 400 });
	});
	work.inputMode = 'single';
	work.setDrawDefaults('owner', work.drawDefaults);
	const opening = work.beginWorkOptions('describe');
	const saved = { ...work.drawDefaults, describe: { ...work.drawDefaults.describe, placement: 'numbers' as const } };
	work.setDrawDefaults('owner', saved);
	work.adoptWorkOptions(opening, 'describe', { ...saved.describe, placement: 'words' });
	assert.equal(work.drawOptions.placement, 'numbers');
	assert.equal(work.batchTextOptions.placement, 'words');
	await assert.rejects(work.authorDescription('child', { route: 'read_and_draw', lineageParentNodeId: 'parent' }));
	assert.equal(requests.at(-1)?.options.placement, 'numbers');
	await assert.rejects(work.authorDescription('plan', { route: 'stages' }));
	assert.equal('placement' in requests.at(-1)!.options, false);
});

test('only the author\'s own unsaved writing counts as unfinished', async () => {
	let answer = () => failureResponse('月と舟');
	const work = imageWork(async () => answer(), { ensureVisibleLineageParentId: async () => null } as unknown as Partial<WorkStateDeps>);
	const opened = (text: string, ddl: string) => { work.input = text; work.ddl = ddl; work.ddlGeneratedBaseline = ddl; work.settleWriting(); };
	assert.deepEqual(work.unfinishedWriting, [], 'the text the page starts with is not the author\'s');
	opened('月', '白い円');
	assert.deepEqual(work.unfinishedWriting, []);
	work.input = '月と舟';
	assert.deepEqual(work.unfinishedWriting, ['description']);
	// Sent, but no work was saved from it: still only here.
	await work.submit();
	assert.equal(work.input, '月と舟');
	assert.deepEqual(work.unfinishedWriting, ['description']);
	// Saved: nothing of it would be lost.
	const saved = { ...failedView('月と舟'), phase: { tag: 'ready' }, document: { source: '青い円' }, result: { history_id: 'saved' } } as unknown as PipelineView;
	const listed = imageWork(async () => Response.json(saved), { ensureVisibleLineageParentId: async () => null,
		history: () => ({ clearSelection: () => {}, fetchOffset: async () => 'found', items: [] }) } as unknown as Partial<WorkStateDeps>);
	listed.input = '月と舟';
	await listed.submit();
	assert.equal(listed.error, null);
	assert.deepEqual(listed.unfinishedWriting, []);
	listed.ddl = '赤い円';
	assert.deepEqual(listed.unfinishedWriting, ['instructions']);
	// The next opened work is not asked about a second time.
	opened('花', '黄の円');
	assert.deepEqual(work.unfinishedWriting, []);
	work.inputMode = 'image';
	work.showImageProvenance('図録');
	assert.deepEqual(work.unfinishedWriting, []);
	work.imageProvenance = '図録 12 頁';
	assert.deepEqual(work.unfinishedWriting, ['sourceNote']);
});

test('an example starts a new work as New does, draws nothing, and asks before unsaved writing goes', () => {
	const asked: { heading: string; run: () => void }[] = [];
	const work = imageWork(async () => { throw new Error('no request expected'); },
		{ requestConfirmation: (confirmation) => { asked.push(confirmation); } });
	let started = 0;
	work.ddl = '赤い円'; work.ddlGeneratedBaseline = '赤い円';
	work.drawOptions.wild = work.drawDefaults.describe.wild === 'on' ? 'off' : 'on';
	work.startFromExample('月と舟', () => { started += 1; });
	assert.deepEqual([asked.length, started, work.input, work.ddl], [0, 1, '月と舟', null]);
	assert.equal(work.nextDrawParentNodeId, null, 'a new work has no parent');
	assert.equal(work.drawOptions.wild, work.drawDefaults.describe.wild, 'the choices go back to their defaults, as with New');
	assert.deepEqual(work.unfinishedWriting, [], 'the example is not the author\'s writing');
	work.startFromExample('花', () => { started += 1; });
	assert.deepEqual([asked.length, work.input], [0, '花']);

	work.input = '花と蝶';
	work.startFromExample('月と舟', () => { started += 1; });
	assert.deepEqual([asked.length, started, work.input], [1, 2, '花と蝶'], 'nothing changes before the answer');
	asked[0].run();
	assert.deepEqual([started, work.input], [3, '月と舟']);
});

test('New asks once about unsaved writing, and staying keeps everything', () => {
	const asked: { heading: string; run: () => void; cancelRun?: () => void }[] = [];
	const work = imageWork(async () => { throw new Error('no request expected'); },
		{ requestConfirmation: (confirmation) => { asked.push(confirmation); } });
	work.input = '月と舟';
	work.clearInput();
	assert.equal(asked.length, 1);
	assert.equal(work.input, '月と舟', 'nothing is cleared before the answer');
	asked[0].run();
	assert.equal(work.input, '');
	work.clearInput();
	assert.equal(asked.length, 1, 'an empty box is not asked about');
	// The resume panel's own question is the only one on its tab.
	const batch = { resuming: false, resume: { runId: 'stopped' }, interrupted: false, clearInput: () => {} };
	const both = imageWork(async () => { throw new Error('no request expected'); },
		{ batch, requestConfirmation: (confirmation: { heading: string; run: () => void }) => { asked.push(confirmation); } } as unknown as Partial<WorkStateDeps>);
	both.ddl = '赤い円'; both.ddlGeneratedBaseline = '白い円';
	both.inputMode = 'batch';
	both.imageFolder.setSource('text');
	both.clearInput();
	assert.equal(asked.length, 2);
	asked[1].run();
	assert.equal(asked.length, 2);
	assert.equal(both.ddl, null);
});

test('file removal and New risk only an undrawn file; leaving and expiry track both inputs', () => {
	const asked: Parameters<WorkStateDeps['requestConfirmation']>[0][] = [];
	const batch = new BatchState({
		apiFetch: async () => { throw new Error('no request expected'); },
		signedIn: () => true, paintable: Boolean, setFailureReport: () => {},
	});
	const work = imageWork(async () => { throw new Error('no request expected'); }, {
		batch: batch as unknown as WorkStateDeps['batch'],
		requestConfirmation: (confirmation) => { asked.push(confirmation); },
	});
	work.inputMode = 'batch';
	const file = { filename: 'picked.txt', prompt: 'file line', encoding: 'UTF-8' as const,
		characters: 9, lines: [{ line: 1, input: 'file line' }] };
	batch.textFile = file;
	batch.input = 'box draft';
	assert.deepEqual(batch.writingLostByRemovingTextFile(), ['batchFile']);
	assert.deepEqual(work.unfinishedWriting, ['batch', 'batchFile']);
	const kept = work.writingToKeep();
	assert.equal(kept.batch, 'box draft');
	assert.equal(kept.batchFile, file);
	work.clearInput();
	assert.equal(asked.length, 1);
	assert.equal(asked[0].message, '選んだテキストファイルは、まだ描いていません。');
	asked[0].run();
	assert.equal(batch.textFile, null);
	assert.equal(batch.input, 'box draft');

	work.putWritingBack(kept, true);
	assert.equal(batch.textFile, file);
	assert.deepEqual(work.unfinishedWriting, ['batch', 'batchFile']);
	batch.textFileStarted = true;
	assert.deepEqual(batch.writingLostByRemovingTextFile(), []);
	assert.deepEqual(work.unfinishedWriting, ['batch']);
	work.clearInput();
	assert.equal(asked.length, 1);
	assert.equal(batch.textFile, null);
	assert.equal(batch.input, 'box draft');
});

test('next drawing conditions use the display name of the qualified model', () => {
	const work = imageWork(async () => { throw new Error('no request expected'); });
	work.inputMode = 'batch';
	work.batchTextOptions.models.stage1 = 'chatgpt:model';
	work.batchTextOptions.models.stage2 = 'chatgpt:model';
	assert.equal(work.drawingConditionModelName(), 'SIWC / model');
});

test('a trashed work leaves unfinished writing in its box, and the next drawing from it is a new work', async () => {
	const requests: { path: string; body: Record<string, unknown> }[] = [];
	const work = imageWork(async (path, init) => {
		requests.push({ path: String(path), body: JSON.parse(String(init?.body ?? '{}')) });
		return failureResponse('月と舟');
	}, { ensureVisibleLineageParentId: async () => work.nextDrawParentNodeId } as unknown as Partial<WorkStateDeps>);
	work.displayedHistoryItem = { id: 'trashed', input: '月', at: 1, svg: '<svg/>', score: { instructions: [] }, ddl: '白い円', lineage_node_id: 'trashed-node' };
	work.input = '月'; work.ddl = '白い円'; work.ddlGeneratedBaseline = '白い円'; work.settleWriting();
	await work.selectHistoryAuthority('trashed', 'its-variation');
	work.input = '月と舟';
	work.dropDisplayedWork();
	assert.equal(work.input, '月と舟');
	assert.equal(work.ddl, null, 'the trashed work\'s own instructions go with it');
	assert.equal(work.nextDrawParentNodeId, null);
	await work.submit();
	const start = requests.find(({ path }) => path.startsWith('/api/pipeline'))!;
	assert.doesNotMatch(start.path, /history|fork/, 'not forked from the trashed work');
	assert.ok(!(start.body.options as Record<string, unknown>).lineage_parent_node_id);
	// Rewritten instructions stay as well.
	work.ddl = '赤い円'; work.ddlGeneratedBaseline = '白い円';
	work.dropDisplayedWork();
	assert.equal(work.ddl, '赤い円');
});

test('a view shown for a run that was not drawn from the boxes keeps what is unfinished in them', async () => {
	const saved = { ...failedView('別の作品の記述'), phase: { tag: 'ready' }, document: { source: '青い円' }, result: { history_id: 'child' } } as unknown as PipelineView;
	const work = imageWork(async () => Response.json(saved), { history: () => ({ clearSelection: () => {}, fetchOffset: async () => 'found', items: [] }) } as unknown as Partial<WorkStateDeps>);
	const write = () => { work.input = '月'; work.ddl = '白い円'; work.ddlGeneratedBaseline = '白い円'; work.settleWriting(); work.input = '月と舟'; work.ddl = '赤い円'; };
	write();
	await work.keepWriting(() => work.authorDescription('別の作品の記述'));
	assert.deepEqual([work.input, work.ddl], ['月と舟', '赤い円']);
	assert.deepEqual(work.unfinishedWriting, ['description', 'instructions'], 'still asked about');
	// Instructions the window took over are the drawn ones.
	write();
	await work.keepWriting(() => work.authorDdl('青い円'), ['instructions']);
	assert.deepEqual([work.input, work.ddl], ['月と舟', '青い円']);
	// A run from the boxes themselves shows its own text.
	write();
	await work.authorDescription('別の作品の記述');
	assert.deepEqual([work.input, work.ddl], ['別の作品の記述', '青い円']);
});

test('what is typed while a drawing runs is not put back by its views', async () => {
	const saved = { ...failedView('月'), phase: { tag: 'ready' }, document: { source: '青い円' }, result: { history_id: 'saved' } } as unknown as PipelineView;
	const work = imageWork(async () => { work.input = '月と舟'; return Response.json(saved); }, { ensureVisibleLineageParentId: async () => null,
		history: () => ({ clearSelection: () => {}, fetchOffset: async () => 'found', items: [] }) } as unknown as Partial<WorkStateDeps>);
	work.input = '月';
	await work.submit();
	assert.equal(work.input, '月と舟');
	assert.equal(work.ddl, '青い円');
	assert.deepEqual(work.unfinishedWriting, ['description']);
});

test('what is written over an example chosen while a drawing runs is asked about', async () => {
	const seen: unknown[] = [];
	let questions = 0;
	const work = imageWork(async (path) => {
		if (!String(path).includes('/api/pipeline/variations')) return Response.json({});
		seen.push([...work.unfinishedWriting]);
		work.startFromExample('花', () => {});
		seen.push([...work.unfinishedWriting]);
		work.input = '花と舟';
		seen.push([...work.unfinishedWriting]);
		work.startFromExample('山', () => {});
		seen.push(work.input);
		return Response.json({ detail: { code: 'provider_failed', current_view: failedView('月') } }, { status: 409 });
	}, { ensureVisibleLineageParentId: async () => null, requestConfirmation: () => { questions += 1; } } as unknown as Partial<WorkStateDeps>);
	work.input = '月';
	await work.submit();
	assert.deepEqual(seen, [[], [], ['description'], '花と舟']);
	assert.equal(questions, 1);
	assert.equal(work.input, '花と舟');
});

test('a run that fails after another work was opened leaves that work and its boxes alone', async () => {
	const work = imageWork(async (path) => {
		if (!String(path).includes('/api/pipeline/variations')) return Response.json({});
		work.input = '開いた作品'; work.ddl = '黄の円'; work.ddlGeneratedBaseline = '黄の円'; work.settleWriting();
		await work.selectHistoryAuthority('opened', 'its-variation');
		work.input = '開いた作品に書き足す';
		return Response.json({ detail: { code: 'provider_failed', current_view: failedView('月') } }, { status: 409 });
	}, { ensureVisibleLineageParentId: async () => null } as unknown as Partial<WorkStateDeps>);
	work.input = '月';
	await work.submit();
	assert.ok(work.error);
	assert.deepEqual([work.input, work.ddl], ['開いた作品に書き足す', '黄の円']);
});

test('one press asks once: the picture upload warning names the writing a folder run replaces', () => {
	const asked: { heading: string; message: string }[] = [];
	const work = imageWork(async () => { throw new Error('no request expected'); }, {
		imageUploadNotice: { due: () => true, acknowledge: () => {} },
		requestConfirmation: (confirmation) => { asked.push(confirmation); },
	});
	work.inputMode = 'batch';
	work.ddl = '赤い円'; work.ddlGeneratedBaseline = '白い円';
	work.runImageFolder(true);
	assert.equal(asked.length, 1);
	assert.ok(asked[0].message.startsWith(ja.imageUploadNoticeMessage));
	assert.ok(asked[0].message.includes('指示書'));
});

test('a chosen picture counts as unfinished until a work is saved from it', async () => {
	const work = imageWork(async () => Response.json(uploaded('p')));
	work.inputMode = 'image';
	await work.selectImage(new File([new Uint8Array(4)], 'a.jpg'));
	assert.deepEqual(work.unfinishedWriting, ['picture']);
	work.clearImage();
	assert.deepEqual(work.unfinishedWriting, []);
});
