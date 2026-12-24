import assert from 'node:assert/strict';
import { test } from 'node:test';

const identity = <T>(value: T): T => value;
const stateShim = identity as (<T>(value: T) => T) & { raw: <T>(value: T) => T };
stateShim.raw = identity;
Object.assign(globalThis, { $state: stateShim, $derived: identity });

const { PipelineApi, PipelineApiError } = await import('./api.ts');
const { PipelineController } = await import('./controller.ts');
const { StopNotice } = await import('./stop-notice.ts');
const { BatchState } = await import('../batch/state.svelte.ts');

const turn = () => new Promise<void>((resolve) => { setTimeout(resolve, 0); });

function notices() {
	const asked: { cause: unknown; again: () => void; leave: () => void }[] = [];
	const page = { signedIn: true };
	const notice = new StopNotice({ signedIn: () => page.signedIn, ask: (cause, again, leave) => asked.push({ cause, again, leave }), warn() {} });
	return { asked, page, notice };
}

/** A run under way at the Server, whose stop the test answers. */
function running(answer: () => Response, started: Promise<void> = Promise.resolve()) {
	const sent: string[] = [];
	const view = { execution_id: 'e', variation_id: 'v', authority: { revision: '1' }, busy: true, sequence: '1', phase: { tag: 'authoring' }, next: { kind: 'wait' } };
	let tick = () => {};
	const api = new PipelineApi(async (path, init) => {
		if (!path.endsWith('/commands')) { await started; return Response.json(view); }
		sent.push(String((JSON.parse(String(init?.body)) as { tag: string }).tag));
		return answer();
	});
	const controller = new PipelineController(api, () => ({}), () => {}, () => new Promise<void>((resolve) => { tick = resolve; }));
	const run = controller.fromDescription('円');
	return { controller, run, sent, tick: () => tick() };
}

test('a stop that did not arrive is told and sent again, until it does', async () => {
	const { asked, notice } = notices();
	let answer = (): Response => { throw new TypeError('Failed to fetch'); };
	const { controller, run, sent, tick } = running(() => answer());
	await turn();
	notice.watch(controller.cancel());
	await turn();
	tick();
	await run;
	assert.equal(asked.length, 1);
	assert.match(String(asked[0].cause), /Failed to fetch/);
	answer = () => Response.json({ detail: 'gateway' }, { status: 502 });
	asked[0].again();
	await turn();
	assert.equal(asked.length, 2, 'still not there');
	answer = () => Response.json({ execution_id: 'e', phase: { tag: 'cancelled' } });
	asked[1].again();
	await turn();
	assert.equal(asked.length, 2);
	assert.deepEqual(sent, ['cancel', 'cancel', 'cancel']);
});

test('a stop pressed before the run answered is told too when its cancel does not arrive', async () => {
	const { asked, notice } = notices();
	let start = () => {};
	const { controller, run } = running(() => { throw new TypeError('Failed to fetch'); }, new Promise((resolve) => { start = resolve; }));
	await turn();
	notice.watch(controller.cancel());
	start();
	await assert.rejects(run);
	await turn();
	assert.equal(asked.length, 1);
});

test('the Server\'s own refusal and an ended session are not told as a lost stop', async () => {
	for (const status of [401, 404]) {
		const { asked, page, notice } = notices();
		const { controller, run, tick } = running(() => { if (status === 401) page.signedIn = false; return Response.json({ detail: { code: 'x' } }, { status }); });
		await turn();
		const stop = controller.cancel();
		notice.watch(stop);
		await assert.rejects(stop, PipelineApiError);
		tick();
		await run;
		assert.deepEqual(asked, [], String(status));
	}
});

test('options stopped together make one window, and signing out leaves none', async () => {
	const { asked, notice } = notices();
	let sent = 0;
	const lost = () => notice.failed(new TypeError('Failed to fetch'), async () => { sent += 1; });
	lost(); lost(); lost();
	await turn();
	assert.equal(asked.length, 1);
	asked[0].again();
	await turn();
	assert.equal(sent, 3);
	lost();
	await turn();
	asked[1].leave();
	lost();
	notice.forget();
	await turn();
	assert.deepEqual([asked.length, sent], [2, 3]);
});

test('a stopped batch whose end did not arrive stops its own line at the Server when asked again', async () => {
	const { asked, notice } = notices();
	const calls: string[] = [];
	let down = false, reached = () => {};
	const painting = new Promise<void>((resolve) => { reached = resolve; });
	const batch = new BatchState({
		signedIn: () => true, paintable: Boolean, setFailureReport() {}, createRunId: () => 'mine', warn() {},
		stopNotDelivered: (cause: unknown, again: () => Promise<void>) => notice.failed(cause, again),
		apiFetch: async (path: string, init?: RequestInit) => {
			if (down) throw new TypeError('Failed to fetch');
			calls.push(`${init?.method ?? 'GET'} ${path}`);
			if (path === '/api/pipeline/activity') return Response.json({ executions: [{ execution_id: 'other', batch_run_id: null }, { execution_id: 'line', batch_run_id: 'mine' }] });
			return Response.json(init?.method === 'POST' ? { lease: 'lease' } : { batches: [] });
		},
	} as never);
	batch.input = '月';
	const run = batch.run({ canvasAspectId: 'square', maxRetries: 0, onLatestResult() {}, refreshAfterServerSave: async () => {}, refreshAfterRun: async () => {},
		paintLine: (_text: string, options: { signal: AbortSignal }) => new Promise((_resolve, reject) => {
			options.signal.addEventListener('abort', () => reject(new Error('stopped')));
			reached();
		}) } as never);
	await painting;
	down = true;
	batch.stop();
	await run;
	await turn();
	assert.equal(asked.length, 1);
	down = false;
	calls.length = 0;
	asked[0].again();
	await turn(); await turn();
	assert.deepEqual(calls.slice(0, 3), ['GET /api/pipeline/activity', 'POST /api/pipeline/executions/line/commands', 'POST /api/pipeline/batches/mine/heartbeat']);
	assert.equal(asked.length, 1);
});
