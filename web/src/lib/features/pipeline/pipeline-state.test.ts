import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { compile } from 'svelte/compiler';
import { render } from 'svelte/server';

import { PipelineApi, PipelineApiError, pipelineDiagnostics, type PipelineView } from './api.ts';
import { PipelineController } from './controller.ts';

function view(overrides: Partial<PipelineView> = {}): PipelineView {
	return {
		execution_id: 'execution-1',
		variation_id: 'variation-1',
		authority: { revision: '0', origin: 'stage1_generated', authority: 'description_authoritative' },
		description: 'moon over a mountain',
		document: null,
		phase: { tag: 'running' },
		delivery: null,
		busy: false,
		rendered: null,
		result: null,
		view: { reason: null, message_key: null, reason_stage: null, show_provider_cause: false,
			display_provider_failure: null, proposal: overrides.phase?.tag === 'awaiting_patch_approval' ? overrides.phase : null,
			hole_completion_issues: [], can_cancel: true, running: !!overrides.busy },
		next: { kind: overrides.delivery?.score ? 'render' : 'wait_for_author', cancel_interrupted_send: false,
			render_required_if_not_present: !!overrides.delivery?.score },
		...overrides,
	};
}

test('clear discards only idle unsaved executions', () => {
	const calls: string[] = [];
	const api = { discard: async (id: string) => { calls.push(id); } };
	const controller = new PipelineController(api as never, () => ({}), () => {});
	controller.adopt(view({ busy: true }));
	controller.clear();
	controller.adopt(view({ result: { history_id: 'saved' } as PipelineView['result'] }));
	controller.clear();
	controller.adopt(view());
	controller.clear();
	assert.deepEqual(calls, ['execution-1']);
});

test('the run reports local rendering while the perform response is pending', async () => {
	const ready = view({ phase: { tag: 'ready' }, delivery: { score: {}, upstream_diagnostics: [],
		downstream_diagnostics: [], resource_omissions: [], relation_omissions: [] },
		progress: { run_progress: { current: null, finished: [] }, stage_tokens: {},
			total: { input_tokens: 12, output_tokens: 3, unreported_sends: 0 }, received_bytes: null } });
	let resolvePerform!: (value: PipelineView) => void;
	const held = new Promise<PipelineView>((resolve) => { resolvePerform = resolve; });
	const seen: PipelineView[] = [];
	const api = { start: async () => ready, command: async () => held };
	const controller = new PipelineController(api as never, () => ({}), () => {}, async () => {}, (next) => seen.push(next));
	const running = controller.fromDescription('a circle');
	await new Promise((resolve) => setTimeout(resolve, 0));
	assert.deepEqual(seen.at(-1)?.progress?.run_progress.current, { kind: 'local', action: 'render' });
	assert.equal(seen.at(-1)?.progress?.total.input_tokens, 12);
	resolvePerform(view({ ...ready, result: { svg: '<svg/>' } as PipelineView['result'] }));
	await running;
	assert.equal(seen.at(-1)?.result?.svg, '<svg/>');
});

test('a persisted SVG refusal stops automatic performance and preserves its exact detail', async () => {
	const detail = { code: 'generated_svg_too_large', limit_mib: 3, limit_bytes: 3 * 1024 * 1024 };
	const refused = view({
		phase: { tag: 'ready' },
		delivery: { score: {}, upstream_diagnostics: [], downstream_diagnostics: [], resource_omissions: [], relation_omissions: [] },
		current_render_refusal: detail,
	});
	let commands = 0;
	const api = {
		load: async () => refused,
		command: async () => { commands += 1; return view(); },
	};
	const controller = new PipelineController(api as never, () => ({}), () => {});
	await assert.rejects(controller.loadVariation('variation-1'), (cause: unknown) => {
		assert.ok(cause instanceof PipelineApiError);
		assert.equal(cause.status, 422);
		assert.deepEqual(cause.detail, detail);
		return true;
	});
	assert.equal(commands, 0);
	assert.equal(controller.current?.result, null);
	assert.equal(controller.current?.current_render_refusal, detail);
});

test('an SVG refusal does not display the interrupted-send cancellation action', async () => {
	const refusal = view({ next: { kind: 'stopped', cancel_interrupted_send: null, render_required_if_not_present: false },
		view: { reason: 'svg_output_too_large', message_key: 'svg_output_too_large', reason_stage: null,
			show_provider_cause: false, display_provider_failure: null, proposal: null, hole_completion_issues: [],
			can_cancel: false, running: false } });
	assert.equal(refusal.view?.can_cancel, false);
	assert.notEqual(refusal.next?.kind, 'cancel_interrupted_send');
	const page = readFileSync(new URL('../../../routes/+page.svelte', import.meta.url), 'utf8');
	const status = readFileSync(new URL('../../components/PipelineStatus.svelte', import.meta.url), 'utf8');
	assert.match(page, /interruptedSend=\{work\.pipelineView\?\.next\?\.kind === 'cancel_interrupted_send'\}/);
	assert.match(status, /\{#if interruptedSend\}[\s\S]*onCancelInterrupted/);
	const start = status.indexOf('{#if interruptedSend}');
	const end = status.indexOf('{/if}', start) + '{/if}'.length;
	const harness = `<script>let { interruptedSend } = $props(); const onCancelInterrupted = () => {}; const t = () => ({ pipelineInterruptedSend: 'interrupted', pipelineCancelInterruptedSend: 'cancel' });</script>${status.slice(start, end)}`;
	const code = compile(harness, { generate: 'server', filename: 'pipeline-interruption.svelte' }).js.code
		.replace(/(['"])svelte\/internal\/server\1/g, JSON.stringify(import.meta.resolve('svelte/internal/server')));
	const component = (await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'))).default;
	const body = render(component, { props: { interruptedSend: refusal.next?.kind === 'cancel_interrupted_send' } }).body;
	assert.doesNotMatch(body, /<button|interrupted/);
	assert.match(render(component, { props: { interruptedSend: true } }).body, /<button[^>]*>cancel<\/button>/);
});

test('an answer that did not go through is said once, after the button that was pressed', async () => {
	const status = readFileSync(new URL('../../components/PipelineStatus.svelte', import.meta.url), 'utf8');
	const actions = status.slice(status.indexOf('{#if interruptedSend}'), status.indexOf('{#if completionIssues'));
	const code = compile(`<script>let { interruptedSend = false, patch = null, actionError = null } = $props(); const busy = false, committedDdl = '', getLang = () => 'ja', act = () => {},
		onCancelInterrupted = act, onApprove = act, onDecline = act, t = () => ({ pipelineCancelInterruptedSend: 'cancel', pipelineDecline: 'decline' });</script>${actions}`,
		{ generate: 'server', filename: 'pipeline-actions.svelte' }).js.code
		.replace(/(['"])svelte\/internal\/server\1/g, JSON.stringify(import.meta.resolve('svelte/internal/server')));
	const component = (await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'))).default;
	const patch = { tag: 'awaiting_patch_approval', candidate: { source: 'proposal' } };
	for (const [props, button] of [[{ patch }, 'decline'], [{ interruptedSend: true }, 'cancel'], [{ patch, interruptedSend: true }, 'cancel'], [{}, '']] as const) {
		const body = render(component, { props: { ...props, actionError: 'refused' } }).body;
		assert.equal(body.split('refused').length, 2);
		assert.match(body, /role="alert"[^>]*>refused/);
		assert.ok(body.indexOf(button) < body.indexOf('refused'));
		assert.doesNotMatch(render(component, { props }).body, /role="alert"/);
	}
});

test('a poll returning HTTP 422 cannot return the preceding successful result', async () => {
	const detail = { code: 'generated_svg_too_large', limit_mib: 2, limit_bytes: 2097152 };
	const transport = new PipelineApi(async () => Response.json({ detail }, { status: 422 }));
	const api = {
		authorDdl: async () => view({ busy: true }),
		load: (variationId: string) => transport.load(variationId),
	};
	const controller = new PipelineController(api as never, () => ({}), () => {}, async () => {});
	controller.adopt(view({ result: { svg: '<svg>previous</svg>' } as PipelineView['result'] }));
	await assert.rejects(controller.fromDdl('circle'), (cause: unknown) => {
		assert.ok(cause instanceof PipelineApiError);
		assert.deepEqual(cause.detail, detail);
		return true;
	});
	assert.equal(controller.current?.result, null);
});

test('polling retries transient failures and continues following', async () => {
	let calls = 0;
	const waits: number[] = [];
	const api = { start: async () => view({ busy: true }), load: async () => {
		calls += 1;
		if (calls <= 2) throw new PipelineApiError(503, { code: 'unavailable' });
		return view({ phase: { tag: 'ready' } });
	} };
	const controller = new PipelineController(api as never, () => ({}), () => {}, async (ms) => { waits.push(ms); });
	assert.equal((await controller.fromDescription('circle')).phase.tag, 'ready');
	assert.equal(calls, 3);
	assert.deepEqual(waits, [250, 500, 1000]);
});

test('polling stops retrying after its bounded transient failures', async () => {
	let calls = 0;
	const api = { start: async () => view({ busy: true }), load: async () => {
		calls += 1;
		throw new PipelineApiError(503, { code: 'unavailable' });
	} };
	const controller = new PipelineController(api as never, () => ({}), () => {}, async () => {});
	await assert.rejects(controller.fromDescription('circle'), PipelineApiError);
	assert.equal(calls, 6);
});

test('polling retries a browser fetch network failure', async () => {
	let calls = 0;
	const api = { start: async () => view({ busy: true }), load: async () => {
		if (++calls === 1) throw new TypeError('fetch failed');
		return view({ phase: { tag: 'ready' } });
	} };
	const controller = new PipelineController(api as never, () => ({}), () => {}, async () => {});
	assert.equal((await controller.fromDescription('circle')).phase.tag, 'ready');
	assert.equal(calls, 2);
});

test('new authoring clears a failed view while retaining its parent and the newly selected model', async () => {
	let model = 'chatgpt:luna';
	const failed = view({ phase: { tag: 'failed', reason: 'stage1_failed' },
		provider_failure: { failure: 'provider_rejected', stage: 'stage1', attempt: 1 } });
	const observed: Array<PipelineView | null> = [];
	let rejectStart = true;
	const api = {
		forkDescription: async (parent: PipelineView, description: string, options: { stage1_model: string }) => {
			assert.equal(observed.at(-1), null);
			assert.equal(parent, failed);
			assert.equal(options.stage1_model, 'openai:other');
			if (rejectStart) throw new Error('request unavailable');
			return view({ execution_id: 'new-execution', variation_id: 'new-variation', description, phase: { tag: 'ready' } });
		},
	};
	const controller = new PipelineController(api as never, () => ({ stage1_model: model }), (next) => observed.push(next));
	controller.adopt(failed);
	model = 'openai:other';
	await assert.rejects(controller.fromDescription('red circle'), /request unavailable/);
	assert.equal(controller.current, failed);
	assert.equal(observed.at(-1), null);
	rejectStart = false;
	const next = await controller.fromDescription('red circle');
	assert.equal(controller.current, next);
	assert.equal(controller.current?.provider_failure, undefined);
});

test('normal authoring keeps approval, fork, stale CAS, and legacy parent on the shared pipeline', async () => {
	const calls: Array<{ method: string; value?: unknown }> = [];
	const patch = view({ busy: false, document: { source: 'circle', language: 'ja' }, phase: {
		tag: 'awaiting_patch_approval',
		candidate: { source: 'circle\nbackground' },
		proposal_digest: 'proposal-1',
	} });
	const ready = view({
		authority: { revision: '1', origin: 'stage1_generated', authority: 'ddl_authoritative' },
		document: { source: 'circle\nbackground', language: 'ja' },
		phase: { tag: 'ready' },
		delivery: { score: {}, upstream_diagnostics: [], downstream_diagnostics: [], resource_omissions: [], relation_omissions: [] },
	});
	const rendered = view({
		...ready,
		result: {
			svg: '<svg/>', score: { instructions: [] }, history_id: 'history-new',
			elapsed_stage1_ms: 1, elapsed_stage2_ms: 2, elapsed_total_ms: 3,
			tokens_in_stage1: null, tokens_out_stage1: null,
			tokens_in_stage2: null, tokens_out_stage2: null,
		},
	});
	const forked = view({
		execution_id: 'execution-2', variation_id: 'variation-2',
		authority: { revision: '0', origin: 'stage1_generated', authority: 'description_authoritative' },
		result: rendered.result,
	});
	let loadCount = 0;
	let rejectNextCommand = false;
	let historyLinked = true;
	let holdHistoryLink = false;
	let historyLinkFailureStatus: number | null = null;
	let releaseHistoryLink: (() => void) | null = null;
	const api = {
		start: async () => { calls.push({ method: 'start' }); return view({ busy: true }); },
		load: async () => { calls.push({ method: 'load' }); return loadCount++ === 0 ? patch : ready; },
		command: async (_active: PipelineView, command: unknown) => {
			calls.push({ method: 'command', value: command });
			if (rejectNextCommand) throw new PipelineApiError(409, { code: 'authority_conflict', current_revision: '7' });
			return (command as { tag: string }).tag === 'approve_patch' ? view({ ...ready, busy: true }) : rendered;
		},
		authorDdl: async (_active: PipelineView, source: string, options: unknown) => {
			calls.push({ method: 'authorDdl', value: { source, options } });
			if (rejectNextCommand) throw new PipelineApiError(409, { code: 'authority_conflict', current_revision: '7' });
			return rendered;
		},
		historyLink: async (historyId: string) => {
			calls.push({ method: 'historyLink', value: historyId });
			if (holdHistoryLink) await new Promise<void>((resolve) => { releaseHistoryLink = resolve; });
			if (historyLinkFailureStatus !== null) throw new PipelineApiError(historyLinkFailureStatus, { code: 'pipeline_history_lookup_failed' });
			if (!historyLinked) throw new PipelineApiError(404, { code: 'pipeline_history_not_found' });
			return { variation_id: 'variation-history', revision: '1' };
		},
		forkDescription: async (_active: PipelineView, _description: string, options: unknown) => {
			calls.push({ method: 'forkDescription', value: options });
			return forked;
		},
		forkHistory: async (historyId: string, _kind: string, _text: string, options: unknown) => {
			calls.push({ method: 'forkHistory', value: { historyId, options } });
			return forked;
		},
		forkLegacy: async (historyId: string) => { calls.push({ method: 'forkLegacy', value: historyId }); return forked; },
	};
	const observed: Array<PipelineView | null> = [];
	const controller = new PipelineController(
		api as never,
		() => ({ canvas_aspect: 'square' }),
		(next) => observed.push(next),
		async () => undefined,
	);

	const waiting = await controller.fromDescription('moon over a mountain');
	assert.equal(waiting.phase.tag, 'awaiting_patch_approval');
	assert.equal(calls.some((call) => call.method === 'command' && (call.value as { tag?: string })?.tag === 'perform'), false);

	const completed = await controller.approvePatch();
	assert.equal(completed.result?.history_id, 'history-new');
	assert.deepEqual(calls.filter((call) => call.method === 'command').map((call) => call.value), [
		{ tag: 'approve_patch', expected_revision: '0', proposal_digest: 'proposal-1' },
		{ tag: 'perform' },
	]);

	await controller.fromDescription('moon over a mountain');
	assert.equal(calls.at(-1)?.method, 'forkDescription');
	assert.deepEqual(calls.at(-1)?.value, { canvas_aspect: 'square' });
	rejectNextCommand = true;
	await assert.rejects(controller.fromDdl('edited circle'), (error: unknown) =>
		error instanceof PipelineApiError && error.status === 409 && error.detail.current_revision === '7');
	assert.deepEqual(calls.at(-1), {
		method: 'authorDdl',
		value: { source: 'edited circle', options: { canvas_aspect: 'square' } },
	});
	assert.equal(controller.current?.variation_id, 'variation-2');
	assert.equal(observed.at(-2)?.variation_id, 'variation-2');
	assert.equal(observed.at(-1), null, 'new authoring hides the preceding status even when CAS rejects it');

	rejectNextCommand = false;
	const loadsBeforeHistorySelection = calls.filter((call) => call.method === 'load').length;
	controller.markLinkedHistory('history-revision-1');
	assert.equal(controller.current, null);
	assert.equal(calls.filter((call) => call.method === 'load').length, loadsBeforeHistorySelection);
	await controller.fromDdl('managed history edit');
	assert.deepEqual(calls.at(-1), {
		method: 'forkHistory',
		value: { historyId: 'history-revision-1', options: { canvas_aspect: 'square' } },
	});

	await controller.selectHistory('history-managed-without-list-hint');
	assert.deepEqual(calls.at(-1), {
		method: 'historyLink',
		value: 'history-managed-without-list-hint',
	});
	await controller.fromDdl('managed lineage edit');
	assert.deepEqual(calls.at(-1), {
		method: 'forkHistory',
		value: { historyId: 'history-managed-without-list-hint', options: { canvas_aspect: 'square' } },
	});

	historyLinked = false;
	await controller.selectHistory('history-old');
	await controller.fromDdl('legacy edit');
	assert.deepEqual(calls.at(-1), { method: 'forkLegacy', value: 'history-old' });

	controller.markLinkedHistory('history-reopened');
	assert.deepEqual(pipelineDiagnostics(controller.current, {
		upstream_diagnostics: [{ kind: 'upstream' }],
		downstream_diagnostics: [{ kind: 'downstream' }],
		resource_omissions: [{ kind: 'resource' }],
		relation_omissions: [{ kind: 'relation' }],
		render_diagnostics: {
			rendered_instruction_indices: [0],
			diagnostics: [{ instruction_index: 2, reason: 'fill_clip_limit_exceeded', disposition: 'omitted' }],
		},
		resource_execution: {
			omissions: [{ owner: { instruction_index: 3 }, failure: 'budget_exceeded', disposition: 'omitted' }],
			relation_omissions: [{ instruction_index: 4, reason: 'target_omitted' }],
		},
	}).map((diagnostic) => diagnostic.channel), [
		'upstream',
		'downstream',
		'resource',
		'relation',
		'render',
		'resource',
		'relation',
	]);

	let requestPath = '';
	let requestBody: Record<string, unknown> = {};
	const transport = new PipelineApi(async (path, init) => {
		requestPath = path;
		requestBody = JSON.parse(String(init?.body)) as Record<string, unknown>;
		return new Response(JSON.stringify(ready), {
			headers: { 'Content-Type': 'application/json' },
		});
	});
	await transport.authorDdl(ready, 'edited with new paper', { canvas_aspect: 'hd_monitor', wild: true });
	assert.equal(requestPath, '/api/pipeline/executions/execution-1/author-ddl');
	assert.deepEqual(requestBody, {
		source: 'edited with new paper',
		expected_revision: '1',
		options: { canvas_aspect: 'hd_monitor', wild: true },
	});

	historyLinked = true;
	holdHistoryLink = true;
	const waitingSelection = controller.selectHistory('history-waiting');
	const waitingAuthoring = controller.fromDdl('edit while history lookup waits');
	await Promise.resolve();
	assert.deepEqual(calls.at(-1), { method: 'historyLink', value: 'history-waiting' });
	releaseHistoryLink?.();
	assert.equal(await waitingSelection, true);
	await waitingAuthoring;
	assert.deepEqual(calls.at(-1), {
		method: 'forkHistory',
		value: { historyId: 'history-waiting', options: { canvas_aspect: 'square' } },
	});

	holdHistoryLink = false;
	historyLinkFailureStatus = 503;
	await assert.rejects(controller.selectHistory('history-lookup-failed'), (error: unknown) =>
		error instanceof PipelineApiError && error.status === 503);
	const callsBeforeFailedAuthoring = calls.length;
	await assert.rejects(controller.fromDescription('must not become new work'), (error: unknown) =>
		error instanceof PipelineApiError && error.status === 503);
	assert.equal(calls.length, callsBeforeFailedAuthoring);

	historyLinkFailureStatus = null;
	holdHistoryLink = true;
	const canceledSelection = controller.selectHistory('history-authoring-canceled');
	const authoringAbort = new AbortController();
	const canceledAuthoring = controller.fromDdl('must not fork after cancel', {}, authoringAbort.signal);
	const callsBeforeCanceledRelease = calls.length;
	authoringAbort.abort();
	releaseHistoryLink?.();
	assert.equal(await canceledSelection, true);
	await assert.rejects(canceledAuthoring, (error: unknown) => error instanceof DOMException && error.name === 'AbortError');
	assert.equal(calls.length, callsBeforeCanceledRelease);

	const expiredAfterLookup = controller.selectHistory('history-expired-after-lookup');
	const authoringAfterExpiredLookup = controller.fromDdl('must not start in the resume gap');
	const expireBeforeAuthoringResumes = expiredAfterLookup.then(() => controller.clear());
	const callsBeforeExpiredLookupRelease = calls.length;
	releaseHistoryLink?.();
	assert.equal(await expiredAfterLookup, true);
	await expireBeforeAuthoringResumes;
	await assert.rejects(authoringAfterExpiredLookup, /pipeline_history_selection_superseded/);
	assert.equal(calls.length, callsBeforeExpiredLookupRelease);

	const superseded = controller.selectHistory('history-superseded');
	const supersededAuthoring = controller.fromDescription('must not start after selection expires');
	const callsBeforeSupersededRelease = calls.length;
	controller.clear();
	releaseHistoryLink?.();
	assert.equal(await superseded, false);
	await assert.rejects(supersededAuthoring, /pipeline_history_selection_superseded/);
	assert.equal(controller.current, null);
	assert.equal(calls.length, callsBeforeSupersededRelease);
});

// 2026-10-26: opening a saved work while a description was drawn moved the
// request ordinal, and the run returned half-way, never performed or saved.
// The drawing read as cancelled.
function drawingInFlight(onPoll: (poll: number, controller: PipelineController) => void) {
	const delivered = view({ phase: { tag: 'ready' }, delivery: {
		score: {}, upstream_diagnostics: [], downstream_diagnostics: [], resource_omissions: [], relation_omissions: [] } });
	const saved = view({ phase: { tag: 'ready' }, result: { history_id: 'new-work' } as PipelineView['result'] });
	const commands: string[] = [];
	const shown: Array<PipelineView | null> = [];
	const progressed: PipelineView[] = [];
	let polls = 0;
	const api = {
		start: async () => view({ busy: true }),
		load: async () => {
			polls += 1;
			onPoll(polls, controller);
			return polls < 3 ? view({ busy: true }) : delivered;
		},
		command: async (_active: PipelineView, command: { tag: string }) => {
			commands.push(command.tag);
			return command.tag === 'perform' ? saved : view({ phase: { tag: 'cancelled' } });
		},
		historyLink: async () => undefined,
	};
	const controller: PipelineController = new PipelineController(
		api as never, () => ({}), (next) => shown.push(next), async () => {}, (next) => progressed.push(next));
	return { controller, commands, shown, progressed };
}

test('a drawing goes on to be drawn and saved while the author opens another work', async () => {
	const { controller, commands, shown, progressed } = drawingInFlight((poll, controller) => {
		if (poll === 1) void controller.selectHistory('another-work', 'variation-9');
	});
	const ended = await controller.fromDescription('moon');
	assert.deepEqual(commands, ['perform']);
	assert.equal(ended.result?.history_id, 'new-work');
	assert.equal(controller.lastRunWasShown, false);
	// The screen keeps the opened work; the run's progress is still followed.
	assert.equal(shown.at(-1), null);
	assert.equal(controller.current, null);
	assert.equal(progressed.at(-1)?.result?.history_id, 'new-work');
});

test('the stop still stops a drawing the author no longer looks at', async () => {
	const { controller, commands } = drawingInFlight((poll, controller) => {
		if (poll === 1) controller.clear();
		if (poll === 2) void controller.cancel();
	});
	const ended = await controller.fromDescription('moon');
	assert.deepEqual(commands, ['cancel']);
	assert.equal(ended.result, null);
	assert.equal(controller.current, null);
});

test('a drawing the author keeps looking at is shown to its end', async () => {
	const { controller, commands, shown } = drawingInFlight(() => {});
	const ended = await controller.fromDescription('moon');
	assert.deepEqual(commands, ['perform']);
	assert.equal(controller.lastRunWasShown, true);
	assert.equal(shown.at(-1), ended);
});

test('a plugin explanation replaces the generic compiler entry for the same sentence', () => {
	const listed = pipelineDiagnostics(null, {
		upstream_diagnostics: [
			{ reason: 'macro_resolution_missing_lock', span: { start_byte: 28, end_byte: 42 } },
			{ reason: 'unresolved_clause', span: { start_byte: 0, end_byte: 9 } },
		],
		downstream_diagnostics: [],
		resource_omissions: [],
		relation_omissions: [],
		render_diagnostics: null,
		resource_execution: null,
		plugin_diagnostics: [
			{ name: 'Nature.若菜', reason: 'plugin_name_mismatch', suggestion: 'Nature.若葉', start_byte: 28, end_byte: 42 },
		],
	});
	assert.deepEqual(listed.map((item) => item.channel), ['plugin', 'upstream']);
	assert.equal((listed[1].value as { reason: string }).reason, 'unresolved_clause');
});

// P9 (2026-12-06): the process words go only with a new work without a
// parent. Every request under a parent leaves them out, so the Server carries
// the parent's record to the child.
test('the process words go only with a new work without a parent', async () => {
	const calls: Array<{ method: string; options: Record<string, unknown> }> = [];
	const answer = (method: string) => async (...args: unknown[]) => {
		calls.push({ method, options: args.find((arg) => typeof arg === 'object' && arg !== null && 'kind_marker' in arg) as Record<string, unknown> });
		return view({ phase: { tag: 'ready' } });
	};
	const api = { start: answer('start'), forkDescription: answer('forkDescription'), forkHistory: answer('forkHistory'),
		forkLegacy: answer('forkLegacy'), authorDdl: answer('authorDdl'), discard: async () => undefined,
		historyLink: async () => ({ variation_id: 'v', revision: '1' }) };
	let parent: string | undefined;
	const controller = new PipelineController(api as never,
		() => ({ kind_marker: true, kotei: 'on', ...(parent ? { lineage_parent_node_id: parent } : {}) }) as never, () => undefined);
	await controller.fromDescription('moon');
	assert.equal(calls.at(-1)?.method, 'start');
	assert.equal(calls.at(-1)?.options.kotei, 'on');
	await controller.fromDescription('moon');
	assert.equal(calls.at(-1)?.method, 'forkDescription');
	assert.equal('kotei' in (calls.at(-1)?.options ?? {}), false);
	await controller.forkDescription();
	assert.equal('kotei' in (calls.at(-1)?.options ?? {}), false);
	await controller.fromDdl('circle');
	assert.equal(calls.at(-1)?.method, 'authorDdl');
	assert.equal('kotei' in (calls.at(-1)?.options ?? {}), false);
	controller.markLinkedHistory('history-1');
	await controller.fromDescription('moon');
	assert.equal(calls.at(-1)?.method, 'forkHistory');
	assert.equal('kotei' in (calls.at(-1)?.options ?? {}), false);
	controller.clear();
	parent = 'node-1';
	await controller.fromDescription('moon');
	assert.equal(calls.at(-1)?.method, 'start');
	assert.equal('kotei' in (calls.at(-1)?.options ?? {}), false);
});

test('reposition uses the saved work, reports progress and cancels its own run', async () => {
	const seen:PipelineView[]=[];
	const calls:unknown[]=[];
	const api={
		reposition:async(...args:unknown[])=>{calls.push(args);return view({busy:true});},
		command:async(v:PipelineView,cmd:unknown)=>{calls.push([v.execution_id,cmd]);return view({phase:{tag:'cancelled'}});}
	};
	const controller=new PipelineController(api as never,()=>({}),()=>{},async()=>{await controller.cancel();},v=>seen.push(v));
	await controller.reposition('work','text',2,'reader','signed',true);
	assert.deepEqual(calls,[['work','text',[2],'reader','signed',true],['execution-1',{tag:'cancel'}]]);
	assert.equal(seen[0].busy,true);
});
for (const [recorded, wild] of [['on', true], ['off', false], [null, false]] as const) {
	test(`placing phrases again sends the work's recorded stroke limit: ${recorded}`, async () => {
		const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
		const page = read('../../../routes/+page.svelte');
		// The page's own function reads the record; the editor hands its answer to the request.
		const recordedWild = page.match(/function recordedWild\([^\n]*\{\n([^}]*)\}/)?.[1];
		assert.ok(recordedWild);
		const answer = new Function('item', recordedWild)({ draw_options: recorded && { wild: recorded } }) as boolean;
		assert.match(page, /repositionWild=\{recordedWild\(statusHistoryItem\?\.draw_options \? statusHistoryItem : work\.result\)\}/);
		assert.match(read('../../components/DdlViewer.svelte'), /<DdlEditor[^>]*\{repositionWild\}/);
		assert.match(read('../../components/DdlEditor.svelte'), /controller\.reposition\(historyId,source,index,placementModel,placements\.draft,repositionWild\)/);
		const bodies: Array<Record<string, unknown>> = [];
		const api = new PipelineApi(async (path, init) => {
			assert.equal(path, '/api/pipeline/history/work/reposition');
			bodies.push(JSON.parse(String(init?.body)));
			return Response.json(view({ phase: { tag: 'failed', reason: 'placement_failed' } }));
		});
		await new PipelineController(api, () => ({}), () => {}).reposition('work', 'text', 2, 'reader', undefined, answer);
		assert.deepEqual(bodies, [{ interactive: true, source: 'text', indices: [2], stage1_model: 'reader', wild }]);
	});
}
test('reposition returns a rejected attempt without rendering a child', async()=>{
	const result=view({phase:{tag:'failed',reason:'placement_failed'}});
	const controller=new PipelineController({reposition:async()=>result} as never,()=>({}),()=>{});
	assert.equal((await controller.reposition('saved','text',-1)).phase.reason,'placement_failed');
});
