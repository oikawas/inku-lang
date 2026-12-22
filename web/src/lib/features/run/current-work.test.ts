import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import type { LangPack } from '../../i18n/types.ts';
import { ConnectionFailure } from '../../transport/connection-failure.ts';
import { runCurrentWork } from './current-work.ts';
import { recordedKotei } from '../draw-options.ts';

const strings = {
	stageSketching: 'sketching',
	stageInterpreting: 'interpreting',
	stageStructuring: () => 'structuring',
	stagePerforming: 'performing'
} as LangPack;

function paintStream(events: Array<Record<string, unknown>>): Response {
	return new Response(`${events.map((event) => JSON.stringify(event)).join('\n')}\n`, {
		status: 200,
		headers: { 'Content-Type': 'application/x-ndjson' }
	});
}

function doneEvent(overrides: Record<string, unknown> = {}): Record<string, unknown> {
	return {
		event: 'done',
		ddl: 'circle',
		thinking: null,
		svg: '<svg/>',
		score: {},
		elapsed_stage1_ms: 11,
		elapsed_stage2_ms: 12,
		elapsed_total_ms: 23,
		tokens_in_stage1: 2,
		tokens_out_stage1: 3,
		tokens_in_stage2: 4,
		tokens_out_stage2: 5,
		result_marker: 'same done payload',
		...overrides
	};
}

test('T-259: one current-work run owns the paint request and preserves caller overrides', async () => {
	const controller = new AbortController();
	const calls: Array<{ path: string; init?: RequestInit }> = [];
	const labels: string[] = [];
	let attachments = 0;

	const result = await runCurrentWork(
		'\u0085\ufeffa red circle\u200b\ufeff',
		{
			historyInput: '\u0085original words\ufeff',
			saveHistory: false,
			saveArtifacts: false,
			countGeneration: false,
			canvasAspectId: 'vertical',
			renderSeed: 17,
			compositionSeed: 19,
			sourceText: '\ufeffsource words\u0085',
			displayLabel: 'line 2',
			batchLineNumber: 2,
			batchRunId: 'batch-1',
			lineageParentNodeId: 'parent-1',
			derivationKind: 'layout_change',
			derivationMetadata: { source: 'test' },
			sketchMode: 'on',
			sketchText: 'observed prose',
			stage1Model: 'provider/one',
			stage2Model: 'provider/two',
			signal: controller.signal
		},
		{
			uiLang: 'en',
			strings,
			stage1Model: 'default/stage-1',
			stage2Model: 'default/stage-2',
			instructionLang: 'auto',
			canvasAspectId: 'square',
			ddlAutoRepairEnabled: true,
			sketchMode: 'off',
			renderPayload: { render_wild: true }
		},
		{
			apiFetch: async (path, init) => {
				calls.push({ path, init });
				return paintStream([doneEvent({ ddl_version: '41', ddl_engine_version: '88' })]);
			},
			describeApiError: () => 'request failed',
			setStage1UserPrompt: () => undefined,
			setStageLabel: (label) => labels.push(label),
			setActiveRunTokens: () => undefined,
			attachSavedLineage: () => { attachments += 1; },
			updateGenerationCount: () => undefined
		}
	);

	assert.equal(calls[0]?.path, '/api/paint/stream');
	assert.equal(calls[0]?.init?.signal, controller.signal);
	const body = JSON.parse(String(calls[0]?.init?.body)) as Record<string, unknown>;
	assert.deepEqual(body, {
		description: 'a red circle\u200b',
		sketch: true,
		sketch_text: 'observed prose',
		stage1_model: 'provider/one',
		stage2_model: 'provider/two',
		instruction_lang: 'auto',
		ui_lang: 'en',
		canvas_aspect: 'vertical',
		render_seed: 17,
		composition_seed: 19,
		save_history: false,
		save_artifacts: false,
		count_generation: false,
		history_input: 'original words',
		history_source_text: 'source words',
		history_display_label: 'line 2',
		batch_line_number: 2,
		batch_run_id: 'batch-1',
		lineage_parent_node_id: 'parent-1',
		derivation_kind: 'layout_change',
		derivation_metadata: { source: 'test' },
		render_wild: true
	});
	assert.equal(result.ddl, 'circle');
	assert.equal(result.ddl_version, '41');
	assert.equal(result.ddl_engine_version, '88');
	assert.equal((result as unknown as { result_marker: string }).result_marker, 'same done payload');
	assert.deepEqual(labels, ['sketching']);
	assert.equal(attachments, 0);
});

// P9 (2026-12-06): a drawing without a parent sends the tab's process words or
// the caller's; a drawing under a parent leaves them out (the T-259 body above).
test('the process words go only with a drawing without a lineage parent', async () => {
	const bodies: Array<Record<string, unknown>> = [];
	const run = (options: Record<string, unknown>) => runCurrentWork('a red circle', options, {
		uiLang: 'en', strings, stage1Model: 'a', stage2Model: 'a', instructionLang: 'auto', canvasAspectId: 'square',
		sketchMode: 'off', route: 'read_and_draw', compositionMode: 'off', kotei: 'on', renderPayload: {}
	}, {
		apiFetch: async (_path, init) => { bodies.push(JSON.parse(String(init?.body))); return paintStream([doneEvent()]); },
		describeApiError: () => 'request failed', setStage1UserPrompt: () => undefined, setStageLabel: () => undefined,
		setActiveRunTokens: () => undefined, attachSavedLineage: () => undefined, updateGenerationCount: () => undefined
	});
	await run({});
	await run({ kotei: 'off' });
	await run({ lineageParentNodeId: 'parent-1' });
	assert.deepEqual(bodies.map((body) => body.kotei), ['on', 'off', undefined]);
	assert.equal('kotei' in bodies[2], false);
});

test('T-260/T-261: stream progress and saved-work effects cross named capabilities', async () => {
	const labels: string[] = [];
	const tokenPairs: Array<[number | null, number | null]> = [];
	const prompts: string[] = [];
	const stage1Events: unknown[] = [];
	let attached = 0;
	let generationCount: number | null = null;

	await runCurrentWork(
		'blue square',
		{ onStage1: (event) => stage1Events.push(event) },
		{
			uiLang: 'ja',
			strings,
			stage1Model: 'default/stage-1',
			stage2Model: 'default/stage-2',
			instructionLang: 'ja',
			canvasAspectId: 'square',
			ddlAutoRepairEnabled: false,
			sketchMode: 'on',
			renderPayload: {}
		},
		{
			apiFetch: async () => paintStream([
				{
					event: 'stage1',
					ddl: 'square',
					thinking: null,
					stage1_model: 'default/stage-1',
					stage2_model: 'default/stage-2',
					tokens_in: 7,
					tokens_out: 8,
					elapsed_ms: 9,
					interpret_fallback_used: false
				},
				{ event: 'score', instruction_count: 1, stage2_model: 'default/stage-2', tokens_in: 4, tokens_out: 5, elapsed_ms: 6 },
				doneEvent({ history_id: 'history-1', lineage_node_id: 'lineage-1', user_generation_count: 31 })
			]),
			describeApiError: () => 'request failed',
			setStage1UserPrompt: (prompt) => prompts.push(prompt),
			setStageLabel: (label) => labels.push(label),
			setActiveRunTokens: (tokensIn, tokensOut) => tokenPairs.push([tokensIn, tokensOut]),
			attachSavedLineage: () => { attached += 1; },
			updateGenerationCount: (count) => { generationCount = count; }
		}
	);

	assert.deepEqual(prompts, ['blue square']);
	assert.deepEqual(labels, ['sketching', 'structuring', 'performing']);
	assert.deepEqual(tokenPairs, [[null, null], [7, 8], [null, null]]);
	assert.equal(stage1Events.length, 1);
	assert.equal(attached, 1);
	assert.equal(generationCount, 31);
});

test('T-260: an HTTP failure uses the page-provided error wording', async () => {
	await assert.rejects(
		runCurrentWork(
			'circle',
			{},
			{
				uiLang: 'en',
				strings,
				stage1Model: 'default/stage-1',
				stage2Model: 'default/stage-2',
				instructionLang: 'en',
				canvasAspectId: 'square',
				ddlAutoRepairEnabled: false,
				sketchMode: 'off',
				renderPayload: {}
			},
			{
				apiFetch: async () => new Response(JSON.stringify({ detail: 'provider down' }), { status: 503 }),
				describeApiError: (detail, status) => `${status}: ${String(detail)}`,
				setStage1UserPrompt: () => undefined,
				setStageLabel: () => undefined,
				setActiveRunTokens: () => undefined,
				attachSavedLineage: () => undefined,
				updateGenerationCount: () => undefined
			}
		),
		/503: provider down/
	);
});

function runWith(apiFetch: (path: string, init?: RequestInit) => Promise<Response>, options: { signal?: AbortSignal } = {}) {
	return runCurrentWork(
		'circle',
		options,
		{
			uiLang: 'en',
			strings,
			stage1Model: 'default/stage-1',
			stage2Model: 'default/stage-2',
			instructionLang: 'en',
			canvasAspectId: 'square',
			ddlAutoRepairEnabled: false,
			sketchMode: 'off',
			renderPayload: {}
		},
		{
			apiFetch,
			describeApiError: (detail, status) => `${status}: ${String(detail)}`,
			setStage1UserPrompt: () => undefined,
			setStageLabel: () => undefined,
			setActiveRunTokens: () => undefined,
			attachSavedLineage: () => undefined,
			updateGenerationCount: () => undefined
		}
	);
}

test('a cut connection is told apart from a failure the Server answered (2026-10-21)', async () => {
	// A gateway answering for a Server that is away carries no detail of the Server's own.
	await assert.rejects(runWith(async () => new Response('', { status: 502 })),
		(error) => error instanceof ConnectionFailure && error.kind === 'gateway' && error.message === '502: undefined');
	// The Server's own 503 keeps its detail and stays a failure.
	await assert.rejects(runWith(async () => new Response(JSON.stringify({ detail: 'provider down' }), { status: 503 })),
		(error) => !(error instanceof ConnectionFailure) && /503: provider down/.test(String(error)));
	await assert.rejects(runWith(async () => { throw new TypeError('Failed to fetch'); }),
		(error) => error instanceof ConnectionFailure && error.kind === 'unreachable');
	// A stream that ends before its done event was cut; the Server ends a failed run with `error`.
	await assert.rejects(runWith(async () => paintStream([{ event: 'stage1', tokens_in: 1, tokens_out: 1 }])),
		(error) => error instanceof ConnectionFailure && error.kind === 'cut');
	await assert.rejects(runWith(async () => paintStream([{ event: 'error', detail: 'stage 1 failed', status: 500 }])),
		(error) => !(error instanceof ConnectionFailure) && /500: stage 1 failed/.test(String(error)));
});

test('a request the caller stopped stays the caller\'s, not a cut connection', async () => {
	const controller = new AbortController();
	controller.abort();
	await assert.rejects(runWith(async () => { throw new DOMException('aborted', 'AbortError'); }, { signal: controller.signal }),
		(error) => !(error instanceof ConnectionFailure) && (error as Error).name === 'AbortError');
});

test('T-263/T-264: the operation stays stateless and Work keeps outer-run ownership', () => {
	const owner = readFileSync(new URL('./current-work.ts', import.meta.url), 'utf8');
	const page = readFileSync(new URL('../../../routes/+page.svelte', import.meta.url), 'utf8');
	const work = readFileSync(new URL('../work/state.svelte.ts', import.meta.url), 'utf8');

	assert.equal((owner.match(/\/api\/paint\/stream/g) ?? []).length, 1);
	assert.doesNotMatch(page, /\/api\/paint\/stream/);
	assert.doesNotMatch(owner, /\$state|new AbortController|currentUser|lineageDetached/);
	assert.match(work, /new AbortController/);
	assert.match(work, /return runCurrentWork\(/);
	assert.match(owner, /type CurrentWorkCapabilities = \{/);
	assert.match(owner, /setActiveRunTokens:/);
	assert.match(owner, /attachSavedLineage:/);
	assert.match(owner, /updateGenerationCount:/);
});

// P9 (2026-12-06): a redrawing on the paint stream names its parent's record,
// since the stream reads no parent: "1" (on) sends on, unrecorded sends off.
test('a redrawing under a parent sends the parent\'s process words', async () => {
	const bodies: Array<Record<string, unknown>> = [];
	const run = (kotei: 'on' | 'off') => runCurrentWork('a red circle', { lineageParentNodeId: 'parent-1', kotei }, {
		uiLang: 'en', strings, stage1Model: 'a', stage2Model: 'a', instructionLang: 'auto', canvasAspectId: 'square',
		sketchMode: 'off', route: 'read_and_draw', compositionMode: 'off', kotei: 'off', renderPayload: {}
	}, {
		apiFetch: async (_path, init) => { bodies.push(JSON.parse(String(init?.body))); return paintStream([doneEvent()]); },
		describeApiError: () => 'request failed', setStage1UserPrompt: () => undefined, setStageLabel: () => undefined,
		setActiveRunTokens: () => undefined, attachSavedLineage: () => undefined, updateGenerationCount: () => undefined
	});
	const parent = { route: 'read_and_draw', sketch: 'on', composition: 'off', wild: 'off', catalog: null,
		canvas_aspect: null, models: null } as const;
	await run(recordedKotei({ ...parent, kotei: 'on' }));
	await run(recordedKotei({ ...parent, kotei: null }));
	await run(recordedKotei(null));
	assert.deepEqual(bodies.map((body) => [body.kotei, body.lineage_parent_node_id]),
		[['on', 'parent-1'], ['off', 'parent-1'], ['off', 'parent-1']]);
	const page = readFileSync(new URL('../../../routes/+page.svelte', import.meta.url), 'utf8');
	const sketchGrain = page.slice(page.indexOf('async function drawLineageSketchGrain'));
	assert.match(sketchGrain.slice(0, sketchGrain.indexOf('\n}\n')), /lineageParentNodeId: node\.id,[^]*kotei: recordedKotei\(node\.history\.draw_options\)/);
});
