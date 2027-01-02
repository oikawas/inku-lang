// Run with: npm run test:unit  (node:test, no test dependency)
//
// The Onpu player (music-core S5) with stand-ins for Web Audio, the Worker
// and the Server. The browser itself is checked on 5173 after deployment
// (S5/RESULT.md); these pin the decisions:
//
// P-1: idle → loading → playing → stopping → idle, and the live region's words.
// P-2: a failed fetch, a 422 and a 429 end in error with their own problem.
// P-3: an Onpu of another version asks for a reload, and the Synth's own
//      version refusal from the Worker does too.
// P-4: four seconds read ahead, A → B: A's sources stop and leave the output
//      at once, and a chunk of A's generation that was already in flight is
//      never laid on it (adopted from the codex plan §6).
// P-5: an unsaved candidate (no work) stops the parent's sound.
// P-6: no 48 kHz context: the default-rate context plays, 44.1 kHz buffers,
//      continuous across chunks.
// P-7: the system interrupting the context stops and says so.
// P-8: leaving the screen (signing out unmounts it) stops without a fade.
// P-9: developer mode's seek lands ten seconds before the seam, with what was
//      scheduled taken off the output first.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
	CHUNK_FRAMES,
	FADE_OUT_SECONDS,
	formatOnpuPosition,
	OnpuPlayer,
	PAUSE_FADE_SECONDS,
	SEAM_LEAD_FRAMES,
	START_LEAD_SECONDS,
	type AudioBufferLike,
	type AudioContextLike,
	type BufferSourceLike,
	type GainNodeLike,
	type OnpuPlayerDeps,
	type OnpuResponse,
	type WorkerLike
} from './player.ts';
import type { OnpuWorkerReply, OnpuWorkerRequest } from './protocol.ts';
import { StreamResampler } from './resample.ts';

const EXPECTED = { schema: 'inku.onpu.v1', engineVersion: 0, voicesAssetSha256: 'a'.repeat(64) };
const CYCLE = 8_640_000; // 180 s

function onpuJson(overrides: Record<string, unknown> = {}): string {
	return JSON.stringify({
		schema: 'inku.onpu.v1',
		engine_version: 0,
		cycle: { sample_rate: 48000, length_samples: CYCLE },
		provenance: { voices_asset_sha256: 'a'.repeat(64) },
		...overrides
	});
}

class FakeParam {
	value = 1;
	events: string[] = [];
	setValueAtTime(value: number, time: number) {
		this.events.push(`set ${value}@${time.toFixed(3)}`);
		this.value = value;
	}
	linearRampToValueAtTime(value: number, time: number) {
		this.events.push(`ramp ${value}@${time.toFixed(3)}`);
	}
	cancelScheduledValues(time: number) {
		this.events.push(`cancel@${time}`);
	}
}

class FakeNode {
	connectedTo: unknown = null;
	connect(destination: unknown) {
		this.connectedTo = destination;
		return destination;
	}
	disconnect() {
		this.connectedTo = null;
	}
}

class FakeGain extends FakeNode implements GainNodeLike {
	readonly gain = new FakeParam();
}

class FakeBuffer implements AudioBufferLike {
	readonly length: number;
	readonly sampleRate: number;
	readonly channels: Float32Array[] = [];
	constructor(length: number, sampleRate: number) {
		this.length = length;
		this.sampleRate = sampleRate;
	}
	copyToChannel(source: Float32Array, channel: number) {
		this.channels[channel] = Float32Array.from(source);
	}
}

class FakeSource extends FakeNode implements BufferSourceLike {
	buffer: FakeBuffer | null = null;
	onended: (() => void) | null = null;
	startedAt: number | null = null;
	stopped = false;
	start(when: number) {
		this.startedAt = when;
	}
	stop() {
		this.stopped = true;
	}
}

class FakeContext implements AudioContextLike {
	readonly sampleRate: number;
	currentTime = 0;
	state = 'suspended';
	readonly destination = { name: 'speakers' };
	onstatechange: (() => void) | null = null;
	readonly sources: FakeSource[] = [];
	readonly gains: FakeGain[] = [];
	closed = false;
	constructor(sampleRate: number) {
		this.sampleRate = sampleRate;
	}
	createGain() {
		const gain = new FakeGain();
		this.gains.push(gain);
		return gain;
	}
	createBuffer(_channels: number, length: number, sampleRate: number) {
		return new FakeBuffer(length, sampleRate);
	}
	createBufferSource() {
		const source = new FakeSource();
		this.sources.push(source);
		return source;
	}
	resume() {
		this.become('running');
		return Promise.resolve();
	}
	suspend() {
		this.become('suspended');
		return Promise.resolve();
	}
	close() {
		this.closed = true;
		this.state = 'closed';
		return Promise.resolve();
	}
	become(state: string) {
		this.state = state;
		this.onstatechange?.();
	}
	/** The sources still feeding the speakers. */
	audible(): FakeSource[] {
		return this.sources.filter((source) => !source.stopped && source.connectedTo !== null);
	}
}

class FakeWorker implements WorkerLike {
	readonly sent: OnpuWorkerRequest[] = [];
	onmessage: ((event: { data: OnpuWorkerReply }) => void) | null = null;
	onerror: ((event: unknown) => void) | null = null;
	terminated = false;
	postMessage(message: OnpuWorkerRequest) {
		this.sent.push(message);
	}
	terminate() {
		this.terminated = true;
	}
	get gen(): number {
		const start = this.sent.find((message) => message.type === 'start');
		return start && start.type === 'start' ? start.gen : -1;
	}
	reply(data: OnpuWorkerReply) {
		this.onmessage?.({ data });
	}
	/** A chunk whose every sample is `value`, so its origin can be read back off the output. */
	chunk(gen: number, value: number, cyclePosition = 0): OnpuWorkerReply {
		return { type: 'chunk', gen, cyclePosition, frames: CHUNK_FRAMES, pcm: new Float32Array(2 * CHUNK_FRAMES).fill(value) };
	}
}

type Harness = {
	player: OnpuPlayer;
	contexts: FakeContext[];
	workers: FakeWorker[];
	fetched: string[];
	timers: Array<() => void>;
	respond: (workId: string, response: OnpuResponse | Error) => void;
};

function harness(options: { refuse48k?: boolean; deviceRate?: number } = {}): Harness {
	const contexts: FakeContext[] = [];
	const workers: FakeWorker[] = [];
	const fetched: string[] = [];
	const timers: Array<() => void> = [];
	const pending = new Map<string, { resolve: (r: OnpuResponse) => void; reject: (e: Error) => void }>();
	const deps: OnpuPlayerDeps = {
		createContext(contextOptions) {
			if (contextOptions && options.refuse48k) throw new DOMException('rate', 'NotSupportedError');
			const context = new FakeContext(contextOptions?.sampleRate ?? options.deviceRate ?? 48000);
			contexts.push(context);
			return context;
		},
		createWorker() {
			const worker = new FakeWorker();
			workers.push(worker);
			return worker;
		},
		fetchOnpu(workId, signal) {
			fetched.push(workId);
			return new Promise((resolve, reject) => {
				pending.set(workId, { resolve, reject });
				signal.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError')));
			});
		},
		wasmUrl: '/onpu/test/inku_onpu.wasm',
		expected: EXPECTED,
		setTimer(action) {
			timers.push(action);
			return timers.length;
		},
		clearTimer() {}
	};
	return {
		player: new OnpuPlayer(deps),
		contexts,
		workers,
		fetched,
		timers,
		respond(workId, response) {
			const waiting = pending.get(workId);
			assert.ok(waiting, `nothing asked for ${workId}`);
			if (response instanceof Error) waiting.reject(response);
			else waiting.resolve(response);
		}
	};
}

const ok = (text: string): OnpuResponse => ({ ok: true, status: 200, text: () => Promise.resolve(text) });
const status = (code: number): OnpuResponse => ({ ok: false, status: code, text: () => Promise.resolve('{}') });
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

test('cancelling during exhibition preparation never schedules late audio', async () => {
	const h = harness();
	let release!: () => void;
	const gate = new Promise<void>(resolve => { release = resolve; });
	h.player.play('art', () => gate);
	h.respond('art', ok(onpuJson()));
	await settle();
	assert.equal(h.player.scoreText, onpuJson());
	assert.equal(h.workers.length, 0);
	h.player.endExhibition();
	release();
	await settle();
	assert.equal(h.workers.length, 0);
	assert.equal(h.player.scoreText, '');
	assert.equal(h.contexts[0].closed, true);
});

test('ending from the original comparison closes the paused player', async () => {
	const h = harness();
	const { worker, context } = await started(h, 'art');
	worker.reply(worker.chunk(worker.gen, 1));
	h.player.pause();
	h.player.endExhibition();
	assert.equal(context.closed, true);
	assert.equal(worker.terminated, true);
	assert.equal(h.player.snapshot.status, 'idle');
});

/** Play `workId` until the Worker has been started. */
async function started(h: Harness, workId: string): Promise<{ context: FakeContext; worker: FakeWorker }> {
	h.player.play(workId);
	h.respond(workId, ok(onpuJson()));
	await settle();
	const context = h.contexts.at(-1)!;
	const worker = h.workers.at(-1)!;
	assert.equal(worker.sent[0]?.type, 'start');
	return { context, worker };
}

test('exhibition swaps the mix on the same clock after a late seek, including the loop seam', async () => {
	const h=harness();
	const {worker,context}=await started(h,'art');
	for(let i=0;i<5;i++) worker.reply(worker.chunk(worker.gen,1,(CYCLE-48000+i*CHUNK_FRAMES)%CYCLE));
	context.currentTime=.8;
	const change=h.player.switchMix('second',new AbortController().signal);
	const next=h.workers[1];
	next.reply(next.chunk(next.gen,2));
	assert.deepEqual(next.sent.at(-1),{type:'seek',gen:next.gen,target:CYCLE-10560});
	context.currentTime=1.05;
	next.reply(next.chunk(next.gen,2,CYCLE-10560));
	assert.equal(worker.terminated,false);
	assert.equal(next.sent.at(-1)?.type,'ack');
	next.reply(next.chunk(next.gen,2,13440));
	assert.equal(await change,true);
	assert.equal(h.contexts.length,1);
	assert.equal(h.fetched.length,1);
	assert.equal(worker.terminated,true);
	assert.equal(h.player.scoreText,'second');
	assert.ok(context.gains[1].gain.events.includes('ramp 0@1.560'));
	assert.ok(context.gains[2].gain.events.includes('ramp 1@1.560'));
	assert.ok(Math.abs(context.sources.at(-1)!.startedAt!-1.38)<1e-8);
	context.currentTime=1.48;
	assert.equal(Math.round(h.player.position()!*CYCLE),18240);
	h.player.dispose();
	assert.ok(next.terminated);
});

test('a paused exhibition can change mixes twice without unfreezing or replaying the intro', async () => {
	const h=harness({refuse48k:true,deviceRate:44100});
	const {worker,context}=await started(h,'art');
	for(let i=0;i<4;i++) worker.reply(worker.chunk(worker.gen,1,i*CHUNK_FRAMES));
	context.currentTime=.15;
	h.player.pause();
	h.timers.at(-1)!();
	const before=h.player.position();
	for(const mode of ['second','third']){
		const change=h.player.switchMix(mode,new AbortController().signal);
		const next=h.workers.at(-1)!;
		next.reply(next.chunk(next.gen,2));
		if(next.sent.at(-1)?.type==='ack') next.reply(next.chunk(next.gen,2,CHUNK_FRAMES));
		assert.equal(await change,true);
		assert.equal(h.player.position(),before);
		assert.equal(h.player.snapshot.status,'paused');
		assert.equal(context.state,'suspended');
	}
	h.player.resume();
	assert.equal(h.player.snapshot.status,'playing');
	h.player.dispose();
});

test('a tempo change seeks by bar position and preserves phase while the old buffer drains',async()=>{
	const h=harness();
	const {worker,context}=await started(h,'art');
	for(let i=0;i<5;i++) worker.reply(worker.chunk(worker.gen,1,CYCLE/2+i*CHUNK_FRAMES));
	context.currentTime=.2;
	const length=CYCLE*4/5;
	const change=h.player.switchMix(onpuJson({cycle:{length_samples:length}}),new AbortController().signal);
	const next=h.workers[1];
	next.reply(next.chunk(next.gen,2));
	const target=length/2+6912;
	assert.deepEqual(next.sent.at(-1),{type:'seek',gen:next.gen,target});
	next.reply(next.chunk(next.gen,2,target));
	assert.equal(await change,true);
	assert.equal(h.player.snapshot.cycleLength,length);
	assert.ok(Math.abs(h.player.position()!-(.5+4800/CYCLE))<1e-7);
	context.currentTime=.38;
	assert.ok(Math.abs(h.player.position()!-(target+4800)/length)<1e-7);
	h.player.dispose();
});

test('an unchanged score enters the exhibition in a room of its own on the worker it has, without a gap or a jump',async()=>{
	for(const [options,rate] of [[{},48000],[{refuse48k:true,deviceRate:44100},44100]] as const) for(const paused of [false,true]){
		const h=harness(options);
		const {worker,context}=await started(h,'art');
		for(let i=0;i<5;i++) worker.reply(worker.chunk(worker.gen,1,(CYCLE-CHUNK_FRAMES+i*CHUNK_FRAMES)%CYCLE));
		context.currentTime=.35;
		if(paused){
			h.player.pause();
			h.timers.at(-1)!();
		}
		const old=[...context.sources], asked=worker.sent.length, before=h.player.position()!, calls:number[]=[];
		const end=old[4].startedAt!+old[4].buffer!.length/rate;
		assert.equal(await h.player.switchMix(h.player.scoreText,new AbortController().signal,(pcm,at)=>{
			calls.push(at);
			pcm.fill(.5);
		}),true);
		assert.equal(h.workers.length,1);
		assert.deepEqual([worker.terminated,worker.sent.length],[false,asked],'the worker hears nothing of it');
		assert.deepEqual(calls,[CYCLE-8160,0,CHUNK_FRAMES,2*CHUNK_FRAMES,3*CHUNK_FRAMES]);
		assert.deepEqual(old.map(source=>source.stopped),[false,true,true,true,true],'only what sounds during the change goes on');
		const laid=context.sources.slice(5);
		assert.ok(laid.every(source=>source.buffer!.channels[0].every(v=>v===.5)) && old[0].buffer!.channels[0][0]===1);
		// What the worker makes next follows on, in the same room.
		worker.reply(worker.chunk(worker.gen,1,4*CHUNK_FRAMES));
		laid.push(context.sources.at(-1)!);
		assert.equal(laid.at(-1)!.buffer!.channels[0][0],.5);
		assert.ok(Math.abs(laid[0].startedAt!-.43)<1e-9);
		for(let i=1;i<laid.length;i++) assert.ok(Math.abs(laid[i].startedAt!-laid[i-1].startedAt!-laid[i-1].buffer!.length/rate)<1e-9);
		assert.ok(Math.abs(laid.at(-1)!.startedAt!-end)<2/rate,'nothing is dropped or laid twice');
		assert.equal(h.player.position(),before);
		if(paused) h.player.resume();
		for(const [at,frames] of [[.42,CYCLE-8640],[.5,CYCLE-4800],[.7,4800]]){
			context.currentTime=at;
			assert.ok(Math.abs(h.player.position()!*CYCLE-frames)<2,`${at}`);
		}
		h.player.dispose();
	}
	// Too little is left to pass over in: another worker makes more of it.
	const h=harness();
	const {worker,context}=await started(h,'art');
	worker.reply(worker.chunk(worker.gen,1));
	context.currentTime=.4;
	void h.player.switchMix(h.player.scoreText,new AbortController().signal,()=>{});
	assert.equal(h.workers.length,2);
	h.player.dispose();
});

test('a pause stops the reading ahead at four seconds, and Resume goes on with it',async()=>{
	const h=harness();
	const {worker,context}=await started(h,'art');
	const acks=()=>worker.sent.filter(message=>message.type==='ack').length;
	let at=0;
	/** The worker makes a chunk for every answer. */
	const answered=()=>{
		const before=acks();
		worker.reply(worker.chunk(worker.gen,1,CHUNK_FRAMES*at++));
		return acks()>before;
	};
	answered();
	context.currentTime=.2;
	h.player.pause();
	h.timers.at(-1)!();
	while(answered()) assert.ok(at<20);
	assert.equal(at,9,'4.4 seconds from .2');
	const before=acks();
	h.player.resume();
	assert.equal(acks(),before+1);
	const ack=worker.sent.at(-1)!;
	assert.ok(ack.type==='ack' && Math.abs(ack.ahead-4.4)<1e-9);
	assert.ok(answered());
	h.player.pause();
	h.player.resume();
	assert.equal(acks(),before+2,'nothing was held back');
	h.player.dispose();
});

test('aborting or failing a mix change keeps the original playing', async () => {
	const h=harness();
	const {worker,context}=await started(h,'art');
	worker.reply(worker.chunk(worker.gen,1));
	const original=h.player.scoreText;
	for(const reason of ['abort','error']){
		const controller=new AbortController();
		const change=h.player.switchMix('alternate',controller.signal);
		const next=h.workers.at(-1)!;
		if(reason==='abort') controller.abort();
		else next.onerror?.(new Error('unavailable'));
		assert.equal(await change,false);
		assert.ok(next.terminated);
		assert.equal(worker.terminated,false);
		assert.equal(h.player.scoreText,original);
		assert.equal(context.audible().length,1);
	}
	h.player.dispose();
});

test('P-1: Listen loads, plays, and Stop fades to idle', async () => {
	const h = harness();
	const seen: string[] = [];
	h.player.subscribe((snapshot) => {
		const step = `${snapshot.status}:${snapshot.notice}`;
		if (seen.at(-1) !== step) seen.push(step);
	});
	h.player.play('work-a');
	assert.equal(h.player.snapshot.status, 'loading');
	assert.equal(h.contexts[0].state, 'running', 'the context is resumed inside the press');
	assert.equal(h.contexts[0].sampleRate, 48000);
	assert.deepEqual(h.fetched, ['work-a']);
	h.respond('work-a', ok(onpuJson()));
	await settle();
	const worker = h.workers[0];
	const startMessage = worker.sent[0];
	assert.ok(startMessage.type === 'start');
	assert.equal(startMessage.cycleLength, CYCLE);
	assert.equal(startMessage.wasmUrl, '/onpu/test/inku_onpu.wasm');

	worker.reply({ type: 'ready', gen: worker.gen });
	worker.reply(worker.chunk(worker.gen, 0.25));
	assert.equal(h.player.snapshot.status, 'playing');
	const context = h.contexts[0];
	assert.equal(context.sources.length, 1);
	assert.equal(context.sources[0].startedAt, 0.1);
	const gain = context.gains[0];
	assert.ok(gain.gain.events.includes('ramp 1@2.100'), 'a two-second fade in from the first frame');
	const ack = worker.sent.at(-1);
	assert.ok(ack?.type === 'ack' && Math.abs(ack.ahead - 0.6) < 1e-9, 'the Worker hears how far ahead the page is');

	context.currentTime = 1;
	h.player.stop();
	assert.equal(h.player.snapshot.status, 'stopping');
	assert.ok(gain.gain.events.includes(`ramp 0@${(1 + FADE_OUT_SECONDS).toFixed(3)}`), 'a 1.5 s fade out');
	assert.equal(worker.sent.at(-1)?.type, 'stop');
	assert.equal(context.closed, false, 'the context stays while the fade sounds');
	h.timers.at(-1)!();
	assert.equal(h.player.snapshot.status, 'idle');
	assert.equal(context.closed, true);
	assert.equal(worker.terminated, true);
	assert.deepEqual(seen, ['loading:loading', 'playing:playing', 'stopping:null', 'idle:stopped']);
});

test('Pause and Resume fade on the same clock and keep the work and its queue', async () => {
	const h = harness();
	const { context, worker } = await started(h, 'work-a');
	worker.reply(worker.chunk(worker.gen, 0.25, 73 * 48_000));
	const recordedSource = context.sources[0];
	context.currentTime = START_LEAD_SECONDS + 0.3;
	h.player.pause();
	assert.equal(h.player.snapshot.status, 'paused');
	assert.equal(h.player.snapshot.notice, 'paused');
	assert.ok(context.gains[0].gain.events.includes('ramp 0@0.450'));

	context.currentTime = START_LEAD_SECONDS + 0.3 + PAUSE_FADE_SECONDS + 0.02;
	h.timers.at(-1)!();
	assert.equal(context.state, 'suspended');
	assert.equal(h.player.snapshot.status, 'paused', 'our suspend is not an interruption');
	const paused = h.player.position()!;
	assert.equal(formatOnpuPosition(paused, CYCLE), '73.4 / 180.0 s');
	assert.equal(recordedSource.stopped, false);
	assert.equal(worker.terminated, false);

	h.player.resume();
	assert.equal(context.state, 'running');
	assert.equal(h.player.snapshot.status, 'playing');
	assert.equal(h.player.snapshot.notice, 'resumed');
	assert.equal(h.player.position(), paused);
	assert.ok(context.gains[0].gain.events.includes('ramp 1@0.520'));
	assert.deepEqual(h.fetched, ['work-a']);
	assert.deepEqual(context.sources, [recordedSource]);
	assert.equal(worker.sent.some((message) => message.type === 'seek'), false);
	context.currentTime += 0.02;
	assert.ok(h.player.position()! > paused);
});

test('Resume during the fade cancels suspension, and switching works still stops a pause', async () => {
	const h = harness();
	const { context, worker } = await started(h, 'work-a');
	worker.reply(worker.chunk(worker.gen, 0.25));
	h.player.pause();
	const pendingSuspend = h.timers.at(-1)!;
	h.player.resume();
	pendingSuspend();
	assert.equal(context.state, 'running');
	h.player.pause();
	h.player.follow(null);
	h.timers.at(-1)!();
	assert.equal(context.closed, true);
	assert.equal(worker.terminated, true);
	assert.equal(h.player.snapshot.status, 'idle');
});

test('+10s uses the heard loop position, wraps, and defers a paused seek until Resume', async () => {
	const h = harness();
	const { context, worker } = await started(h, 'work-a');
	worker.reply(worker.chunk(worker.gen, 0.25, 175 * 48_000));
	context.currentTime = START_LEAD_SECONDS + 0.25;
	h.player.skipForward();
	const seek = worker.sent.at(-1);
	assert.deepEqual(seek, { type: 'seek', gen: worker.gen + 1, target: 5.25 * 48_000 });
	worker.reply(worker.chunk(worker.gen + 1, 0.5, 5.25 * 48_000));
	context.currentTime += START_LEAD_SECONDS + 0.125;
	h.player.pause();
	h.timers.at(-1)!();
	const previousMessage = worker.sent.at(-1);
	h.player.skipForward();
	assert.equal(worker.sent.at(-1), previousMessage);
	assert.equal(formatOnpuPosition(h.player.position()!, CYCLE), '15.4 / 180.0 s');
	h.player.resume();
	assert.deepEqual(worker.sent.at(-1), { type: 'seek', gen: worker.gen + 2, target: 15.375 * 48_000 });
});

test('P-2: a failed fetch, a 422 and a 429 end in error with their own problem', async () => {
	for (const [response, problem] of [
		[status(422), 'unavailable'],
		[status(429), 'busy'],
		[status(500), 'failed'],
		[new Error('offline'), 'failed']
	] as const) {
		const h = harness();
		h.player.play('work-a');
		h.respond('work-a', response);
		await settle();
		assert.equal(h.player.snapshot.status, 'error');
		assert.equal(h.player.snapshot.problem, problem);
		assert.equal(h.contexts[0].closed, true, `${problem}: the context is let go`);
		assert.equal(h.workers.length, 0);
	}
});

test('P-3: an Onpu of another version asks for a reload', async () => {
	for (const changed of [{ engine_version: 1 }, { engine_version: 2 }, { schema: 'inku.onpu.v2' }, { provenance: { voices_asset_sha256: 'b'.repeat(64) } }]) {
		const h = harness();
		h.player.play('work-a');
		h.respond('work-a', ok(onpuJson(changed)));
		await settle();
		assert.equal(h.player.snapshot.problem, 'reload', JSON.stringify(changed));
		assert.equal(h.workers.length, 0);
	}
	const h = harness();
	const { worker } = await started(h, 'work-a');
	worker.reply({ type: 'error', gen: worker.gen, code: 'synth', message: 'engine_version: engine 1 is not 0' });
	assert.equal(h.player.snapshot.problem, 'reload');
	assert.equal(worker.terminated, true);
});

test('P-4: four seconds ahead, A → B: A is silenced at once and its late chunk is never laid', async () => {
	const h = harness();
	const a = await started(h, 'work-a');
	// Capture A's handler as a reply already queued would reach it.
	const lateA = a.worker.onmessage!;
	for (let i = 0; i < 8; i += 1) a.worker.reply(a.worker.chunk(a.worker.gen, 0.5));
	const ack = a.worker.sent.at(-1);
	assert.ok(ack?.type === 'ack' && ack.ahead >= 4, 'four seconds are scheduled');
	assert.equal(a.context.audible().length, 8);

	a.context.currentTime = 1.2;
	h.player.follow('work-b');
	assert.equal(h.player.snapshot.status, 'idle', 'another work stops the sound (Q7)');
	assert.equal(a.context.audible().length, 0, 'every scheduled chunk of A is stopped and off the output');
	assert.ok(a.context.gains[0].gain.events.includes('set 0@1.200'), 'the output is silenced at the moment of the switch');
	assert.equal(a.worker.terminated, true);
	assert.equal(a.context.closed, true);

	const b = await started(h, 'work-b');
	assert.notEqual(b.worker.gen, a.worker.gen);
	lateA({ data: a.worker.chunk(a.worker.gen, 0.5) });
	b.worker.reply(b.worker.chunk(b.worker.gen, -0.25));
	assert.equal(a.context.sources.length, 8, "A's late chunk made no source on A's output");
	const laid = b.context.sources.map((source) => source.buffer?.channels[0][0]);
	assert.deepEqual(laid, [-0.25], "only B's samples reach B's output");
	assert.equal(h.player.snapshot.workId, 'work-b');
});

test('P-5: an unsaved candidate on screen stops the parent work', async () => {
	const h = harness();
	const { context, worker } = await started(h, 'parent');
	worker.reply(worker.chunk(worker.gen, 0.5));
	h.player.follow('parent');
	assert.equal(h.player.snapshot.status, 'playing', 'the same work keeps playing');
	h.player.follow(null);
	assert.equal(h.player.snapshot.status, 'idle');
	assert.equal(context.audible().length, 0);
});

test('P-6: without a 48 kHz context the device rate plays, continuous across chunks', async () => {
	const h = harness({ refuse48k: true, deviceRate: 44100 });
	const { context, worker } = await started(h, 'work-a');
	assert.equal(context.sampleRate, 44100);
	assert.equal(h.player.snapshot.outputRate, 44100);
	// A slow ramp across three chunks: 48 kHz in, its value at each frame.
	const total = 3 * CHUNK_FRAMES;
	for (let c = 0; c < 3; c += 1) {
		const pcm = new Float32Array(2 * CHUNK_FRAMES);
		for (let i = 0; i < CHUNK_FRAMES; i += 1) pcm[2 * i] = pcm[2 * i + 1] = (c * CHUNK_FRAMES + i) / total;
		worker.reply({ type: 'chunk', gen: worker.gen, cyclePosition: c * CHUNK_FRAMES, frames: CHUNK_FRAMES, pcm });
	}
	const buffers = context.sources.map((source) => source.buffer!);
	assert.ok(buffers.every((buffer) => buffer.sampleRate === 44100));
	const out = buffers.flatMap((buffer) => [...buffer.channels[0]]);
	assert.ok(Math.abs(out.length - total * 44100 / 48000) <= 2, `${out.length} frames at 44.1 kHz`);
	for (let i = 1; i < out.length; i += 1) {
		const step = out[i] - out[i - 1];
		assert.ok(Math.abs(step - 48000 / 44100 / total) < 1e-6, `frame ${i}: a step of ${step} breaks the ramp`);
	}
	// Each chunk starts where the previous ended, on the output's own clock.
	for (let i = 1; i < context.sources.length; i += 1) {
		const previous = context.sources[i - 1];
		const expected = previous.startedAt! + previous.buffer!.length / 44100;
		assert.ok(Math.abs(context.sources[i].startedAt! - expected) < 1e-9);
	}
});

test('P-6: the converter is exact at 48 kHz and keeps its place across any chunking', () => {
	const same = new StreamResampler(48000, 48000);
	const [left, right] = same.push(Float32Array.from([0.1, 0.2, 0.3, 0.4]));
	assert.deepEqual([...left].map((v) => +v.toFixed(6)), [0.1, 0.3]);
	assert.deepEqual([...right].map((v) => +v.toFixed(6)), [0.2, 0.4]);
	const signal = Float32Array.from({ length: 2 * 1000 }, (_, i) => Math.sin(Math.floor(i / 2) / 7));
	const whole = new StreamResampler(48000, 44100).push(signal)[0];
	const pieces: number[] = [];
	const chunked = new StreamResampler(48000, 44100);
	for (const [from, to] of [[0, 333], [333, 334], [334, 1000]]) pieces.push(...chunked.push(signal.subarray(2 * from, 2 * to))[0]);
	assert.equal(pieces.length, whole.length);
	pieces.forEach((value, i) => assert.ok(Math.abs(value - whole[i]) < 1e-6, `frame ${i}`));
});

test('P-7: the system interrupting the audio stops and says so', async () => {
	for (const state of ['interrupted', 'suspended']) {
		const h = harness();
		const { context, worker } = await started(h, 'work-a');
		worker.reply(worker.chunk(worker.gen, 0.5));
		context.become(state);
		assert.equal(h.player.snapshot.status, 'idle', state);
		assert.equal(h.player.snapshot.notice, 'interrupted');
		assert.equal(context.audible().length, 0);
	}
});

test('P-8: leaving the screen stops without a fade, and a late reply changes nothing', async () => {
	const h = harness();
	const { context, worker } = await started(h, 'work-a');
	const late = worker.onmessage!;
	worker.reply(worker.chunk(worker.gen, 0.5));
	h.player.dispose();
	assert.equal(context.audible().length, 0);
	assert.equal(context.closed, true);
	late({ data: worker.chunk(worker.gen, 0.5) });
	assert.equal(context.sources.length, 1);
	assert.equal(h.player.snapshot.status, 'idle');

	// Signing out while the Onpu is still being fetched: the request is aborted.
	const h2 = harness();
	h2.player.play('work-b');
	h2.player.dispose();
	await settle();
	assert.equal(h2.workers.length, 0);
	assert.equal(h2.player.snapshot.status, 'idle');
});

test('P-9: developer mode seeks to ten seconds before the seam', async () => {
	const h = harness();
	const { context, worker } = await started(h, 'work-a');
	worker.reply(worker.chunk(worker.gen, 0.5));
	worker.reply(worker.chunk(worker.gen, 0.5, CHUNK_FRAMES));
	const before = worker.gen;
	context.currentTime = 0.3;
	h.player.skipToSeam();
	const seek = worker.sent.at(-1);
	assert.ok(seek?.type === 'seek');
	assert.equal(seek.target, CYCLE - SEAM_LEAD_FRAMES);
	assert.notEqual(seek.gen, before);
	assert.equal(context.audible().length, 0, 'what was scheduled leaves the output');
	assert.equal(h.player.snapshot.status, 'loading');
	worker.onmessage!({ data: worker.chunk(before, 0.5) });
	assert.equal(context.sources.length, 2, 'a chunk from before the seek is dropped');
	worker.reply(worker.chunk(seek.gen, 0.75, CYCLE - SEAM_LEAD_FRAMES));
	assert.equal(h.player.snapshot.status, 'playing');
	assert.equal(context.sources.at(-1)?.startedAt, 0.4);
	context.currentTime = 0.75;
	const fraction = h.player.position()!;
	assert.ok(Math.abs(fraction - (CYCLE - SEAM_LEAD_FRAMES + 0.35 * 48000) / CYCLE) < 1e-9, 'the ring reads the new place');
	context.currentTime = 1.4;
	assert.ok(Math.abs(h.player.position()! - (CYCLE - SEAM_LEAD_FRAMES + CHUNK_FRAMES) / CYCLE) < 1e-9, 'a silent gap cannot advance the position');
});

test('exhibition uses the arranged clock and music for both sound and film', async () => {
	const h = harness();
	const song = onpuJson({ cycle: { length_samples: 9216000 } });
	let prepared = '';
	h.player.play('art', async text => { prepared = text; }, async () => song);
	h.respond('art', ok(onpuJson()));
	await settle();
	assert.equal(h.player.scoreText, song);
	assert.equal(prepared, song);
	assert.equal(h.player.snapshot.cycleLength, 9216000);
	const start = h.workers[0].sent[0];
	assert.ok(start.type === 'start');
	assert.equal(start.onpu, song);
	assert.equal(start.cycleLength, 9216000);
	h.player.endExhibition();
});

test('arranging cannot swap provenance or revive a closed exhibition', async () => {
	const h = harness();
	h.player.play('art', undefined, async () => onpuJson({ provenance: { score_digest: 'other' } }));
	h.respond('art', ok(onpuJson()));
	await settle();
	assert.equal(h.workers.length, 0);
	assert.equal(h.player.snapshot.status, 'error');
	const next = harness();
	let release!: (text:string)=>void;
	next.player.play('art', undefined, () => new Promise<string>(resolve => { release=resolve; }));
	next.respond('art',ok(onpuJson()));
	await settle();
	next.player.endExhibition();
	release(onpuJson());
	await settle();
	assert.equal(next.workers.length,0);
	assert.equal(next.player.scoreText,'');
});
