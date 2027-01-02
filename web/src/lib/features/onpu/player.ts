// Plays a saved work's Onpu in the page (music-core S5, PLAN §12.1).
//
//   Listen ─▶ AudioContext made and resumed inside the press (Safari needs it)
//          ─▶ GET /api/history/{id}/onpu
//          ─▶ the Worker (inku_onpu.wasm) renders half a second at a time
//          ─▶ each chunk becomes an AudioBufferSourceNode, laid end to end
//             on the audio clock, up to four seconds ahead
//   Pause  ─▶ fade to silence, then suspend the audio clock and its sources
//   Resume ─▶ resume the same clock and fade back in
//
// Generations. Every start, cut and seek takes a new generation number, and
// the Worker stamps each chunk with the one it was rendered for. A chunk of an
// older generation is dropped on arrival. So when the screen moves to another
// work, the four seconds already scheduled are stopped and silenced at once,
// the Worker is told to stop, and a chunk that was already in flight is never
// laid on the output (adopted from the codex plan §6, 2026-12-11).
//
// Plain TypeScript with the browser objects passed in, so node:test drives it
// with stand-ins (player.test.ts). ListenButton.svelte gives it the real ones.

import type { OnpuWorkerReply, OnpuWorkerRequest } from './protocol';
import { StreamResampler } from './resample';

export const SYNTH_RATE = 48_000;
export const CHUNK_FRAMES = 24_000;
export const FADE_IN_SECONDS = 2;
export const FADE_OUT_SECONDS = 1.5;
/** The first chunk starts this far after it arrives, so it is never late. */
export const START_LEAD_SECONDS = 0.1;
/** Developer mode: how far before the seam the seek lands. */
export const SEAM_LEAD_FRAMES = 10 * SYNTH_RATE;
/** The fade after a developer seek: short, it is a jump the developer asked for. */
export const SEEK_FADE_SECONDS = 0.05;
export const PAUSE_FADE_SECONDS = 0.05;
/** As far as the Worker reads ahead (AHEAD_SECONDS in onpu-worker.js). */
const AHEAD_SECONDS = 4;
/** How long one mix passes into another. */
const MIX_FADE_SECONDS = 0.18;

export function formatOnpuPosition(position: number, cycleLength: number): string {
	const seconds = cycleLength / SYNTH_RATE;
	return `${(position * seconds).toFixed(1)} / ${seconds.toFixed(1)} s`;
}

export type OnpuStatus = 'idle' | 'loading' | 'playing' | 'paused' | 'stopping' | 'error';
/** Why the last start failed. */
export type OnpuProblem =
	/** 422: the work cannot make an Onpu. */
	| 'unavailable'
	/** 429: the Server is making as many as it allows. */
	| 'busy'
	/** The Onpu is of another version than this page's synthesizer: reload. */
	| 'reload'
	/** No Web Audio in this browser. */
	| 'audio'
	| 'failed';
/** What the live region says. */
export type OnpuNotice = 'loading' | 'playing' | 'paused' | 'resumed' | 'stopped' | 'interrupted' | null;

export type OnpuSnapshot = Readonly<{
	status: OnpuStatus;
	/** The work playing, loading, or that failed; null when idle. */
	workId: string | null;
	problem: OnpuProblem | null;
	notice: OnpuNotice;
	/** The loop length L, frames at 48 kHz; 0 until the Onpu is read. */
	cycleLength: number;
	/** The rate the output runs at; null with no context. */
	outputRate: number | null;
}>;

// The parts of Web Audio and Worker the player uses.
export interface AudioParamLike {
	value: number;
	setValueAtTime(value: number, time: number): unknown;
	linearRampToValueAtTime(value: number, time: number): unknown;
	cancelScheduledValues(time: number): unknown;
	cancelAndHoldAtTime?(time: number): unknown;
}
export interface AudioNodeLike {
	connect(destination: unknown): unknown;
	disconnect(): void;
}
export interface GainNodeLike extends AudioNodeLike {
	readonly gain: AudioParamLike;
}
export interface AudioBufferLike {
	readonly length: number;
	readonly sampleRate: number;
	copyToChannel(source: Float32Array, channel: number): void;
}
export interface BufferSourceLike extends AudioNodeLike {
	buffer: AudioBufferLike | null;
	onended: (() => void) | null;
	start(when: number): void;
	stop(when?: number): void;
}
export interface AudioContextLike {
	getOutputTimestamp?(): { contextTime?: number };
	readonly sampleRate: number;
	readonly currentTime: number;
	/** `interrupted` is Safari's, when the system takes the audio away. */
	readonly state: string;
	readonly destination: unknown;
	onstatechange: (() => void) | null;
	createGain(): GainNodeLike;
	createBuffer(channels: number, length: number, sampleRate: number): AudioBufferLike;
	createBufferSource(): BufferSourceLike;
	resume(): Promise<void>;
	suspend(): Promise<void>;
	close(): Promise<void>;
}
export interface WorkerLike {
	postMessage(message: OnpuWorkerRequest): void;
	terminate(): void;
	onmessage: ((event: { data: OnpuWorkerReply }) => void) | null;
	onerror: ((event: unknown) => void) | null;
}
export type OnpuResponse = { readonly ok: boolean; readonly status: number; text(): Promise<string> };

export type OnpuPlayerDeps = Readonly<{
	/** Throws where the options cannot be met; called again without them. */
	createContext: (options?: { sampleRate: number }) => AudioContextLike;
	createWorker: () => WorkerLike;
	fetchOnpu: (workId: string, signal: AbortSignal) => Promise<OnpuResponse>;
	wasmUrl: string;
	/** What this page's synthesizer reads (web/static/onpu/<hash>/provenance.json). */
	expected: Readonly<{ schema: string; engineVersion: number; voicesAssetSha256: string }>;
	setTimer: (action: () => void, ms: number) => unknown;
	clearTimer: (handle: unknown) => void;
}>;

type Chunk = Extract<OnpuWorkerReply, { type: 'chunk' }>;
/** `dry`: the samples as the synthesizer made them, kept while nothing colours them. */
type Scheduled = { source: BufferSourceLike; start: number; end: number; cyclePosition: number; length: number; dry?: Float32Array };
export type ColourAudio = (pcm: Float32Array, position: number) => void;

const IDLE: OnpuSnapshot = {
	status: 'idle',
	workId: null,
	problem: null,
	notice: null,
	cycleLength: 0,
	outputRate: null
};

/** The Synth's refusals that mean "this page is older than the Onpu". */
const VERSION_REFUSAL = /^(schema|engine_version|voices_asset):/;

export class OnpuPlayer {
	private readonly deps: OnpuPlayerDeps;
	private state: OnpuSnapshot = IDLE;
	private readonly listeners = new Set<(snapshot: OnpuSnapshot) => void>();
	private generation = 0;
	private context: AudioContextLike | null = null;
	private output: GainNodeLike | null = null;
	private mix: GainNodeLike | null = null;
	private cancelMix?: () => void;
	private transitionEnd = 0;
	private worker: WorkerLike | null = null;
	private request: AbortController | null = null;
	private resampler: StreamResampler | null = null;
	private scheduled: Scheduled[] = [];
	private history: Scheduled[] = [];
	private music = '';
	private colour?: ColourAudio;
	private beforeStart?: (music: string) => Promise<void>;

	get scoreText() { return this.music; }

	/** Prepare a different balance of this same score on a second worker.
	 * The old worker remains audible until the replacement has caught up.
	 * Both gains are upstream of the pause/stop envelope. */
	switchMix(text: string, signal: AbortSignal, colour?: ColourAudio): Promise<boolean> {
		const context = this.context;
		const length = this.state.cycleLength;
		if (!context || !this.output || !this.mix || signal.aborted || !length ||
			!['playing','paused'].includes(this.state.status)) return Promise.resolve(false);
		this.cancelMix?.();
		if (text === this.music && colour === this.colour) return Promise.resolve(true);
		if (text === this.music && colour && !this.colour && this.recolour(context, colour)) return Promise.resolve(true);
		// Keep the same musical position when the new performance has a different tempo.
		const nextLength = text.startsWith('{') ? JSON.parse(text).cycle?.length_samples ?? length : length;
		if (!Number.isSafeInteger(nextLength) || nextLength <= 0) return Promise.resolve(false);
		const gen = this.generation;
		const worker = this.deps.createWorker();
		return new Promise(resolve => {
			let start: number | undefined;
			let target = 0;
			const cleanup = () => {
				this.cancelMix = undefined;
				signal.removeEventListener('abort', cancel);
				this.deps.clearTimer(timeout);
			};
			const cancel = () => {
				worker.onmessage = worker.onerror = null;
				worker.terminate();
				cleanup();
				resolve(false);
			};
			const timeout = this.deps.setTimer(cancel, 30000);
			this.cancelMix = cancel;
			signal.addEventListener('abort', cancel, { once: true });
			worker.onerror = cancel;
			worker.onmessage = ({data}) => {
				if (data.gen !== gen || this.generation !== gen || data.type === 'error') return cancel();
				if (data.type !== 'chunk') return;
				const now = context.currentTime;
				let chunk = data;
				if (start === undefined) {
					// Seek once. Subsequent late chunks advance normally, even across the seam.
					const anchor = this.scheduled.find(entry => entry.end > now && entry.length === length);
					if (!anchor) return cancel();
					start = Math.max(now + .08, anchor.start, this.transitionEnd);
					const at = anchor.cyclePosition + Math.round((start-anchor.start)*SYNTH_RATE);
					target = Math.round(at * nextLength / length) % nextLength;
					// Seeking backwards within the first buffer would render a whole loop.
					if (target < data.frames && data.cyclePosition === 0) {
						chunk = {...data, cyclePosition:target, frames:data.frames-target, pcm:data.pcm.subarray(2*target)};
					} else {
						worker.postMessage({type:'seek',gen,target});
						return;
					}
				}
				if (chunk.cyclePosition !== target) return cancel();
				if (start < now + .025 || chunk.frames < .25*SYNTH_RATE) {
					start += chunk.frames * length / (SYNTH_RATE * nextLength);
					target = (target + chunk.frames) % nextLength;
					worker.postMessage({type:'ack',gen,ahead:0});
					return;
				}
				const end = start + MIX_FADE_SECONDS;
				// A stalled original run may have re-anchored while we were seeking.
				const anchor = this.scheduled.find(entry => entry.length === length && entry.start <= start! && entry.end > start!);
				if (!anchor || this.runBase + this.runFrames/context.sampleRate < end) return cancel();
				const at = Math.round((anchor.cyclePosition + (start-anchor.start)*SYNTH_RATE) * nextLength / length) % nextLength;
				if (Math.min(Math.abs(at-target),nextLength-Math.abs(at-target)) > 2) return cancel();
				this.passTo(context, start, end);
				cleanup();
				const old = this.worker!;
				old.onmessage = old.onerror = null;
				old.terminate();
				this.worker = worker;
				this.unanswered = null;
				this.music = text;
				this.colour = colour;
				if (length !== nextLength) {
					this.lastPosition *= nextLength / length;
					if (this.pausedSeek !== null) this.pausedSeek = Math.round(this.pausedSeek * nextLength / length);
					this.set({ ...this.state, cycleLength: nextLength });
				}
				worker.onmessage = event => { if (this.worker === worker) this.onReply(event.data); };
				worker.onerror = () => { if (this.worker === worker) this.fail(gen,'failed'); };
				this.lay(chunk);
				resolve(true);
			};
			worker.postMessage({type:'start',gen,wasmUrl:this.deps.wasmUrl,onpu:text,
				chunkFrames:CHUNK_FRAMES,cycleLength:nextLength});
		});
	}

	/** The same performance in a room of its own: what is scheduled is laid again
	 * through `colour`, and the Worker goes on as it was. False when too little is
	 * scheduled to pass over in. */
	private recolour(context: AudioContextLike, colour: ColourAudio): boolean {
		const now = context.currentTime;
		const start = Math.max(now + .08, this.scheduled[0]?.start ?? 0, this.transitionEnd), end = start + MIX_FADE_SECONDS;
		const rest = this.scheduled.filter(entry => entry.end > start);
		if (!rest.length || rest[0].start > start || rest.at(-1)!.end < end || rest.some(entry => !entry.dry)) return false;
		const again = rest.map((entry, i): Chunk => {
			const skip = i ? 0 : Math.round((start - entry.start) * SYNTH_RATE), pcm = entry.dry!.subarray(2 * skip);
			return { type: 'chunk', gen: this.generation, cyclePosition: (entry.cyclePosition + skip) % entry.length, frames: pcm.length / 2, pcm };
		});
		this.passTo(context, start, end);
		for (const entry of this.scheduled) entry.dry = undefined;
		this.colour = colour;
		for (const chunk of again) this.schedule(context, chunk);
		return true;
	}

	/** From `start` to `end` what is scheduled gives way to a new mix, whose run begins at `start`. */
	private passTo(context: AudioContextLike, start: number, end: number): void {
		const prior = this.mix!, next = context.createGain();
		next.connect(this.output!);
		next.gain.setValueAtTime(0, context.currentTime);
		next.gain.setValueAtTime(0, start);
		next.gain.linearRampToValueAtTime(1, end);
		prior.gain.setValueAtTime(1, start);
		prior.gain.linearRampToValueAtTime(0, end);
		this.transitionEnd = end;
		for (const entry of this.scheduled) {
			if (entry.start >= end) {
				entry.source.onended = null;
				entry.source.stop();
				entry.source.disconnect();
			} else {
				if (entry.end > end) entry.source.stop(end);
				entry.end = Math.min(start, entry.end);
			}
		}
		this.scheduled = this.scheduled.filter(entry => entry.start < end);
		this.mix = next;
		this.runBase = start;
		this.runFrames = 0;
		this.resampler = new StreamResampler(SYNTH_RATE, context.sampleRate);
	}

	endExhibition() {
		if (this.state.status === 'paused') this.cut('stopped');
		else this.stop();
	}
	/** Context time of the current run's first frame, and output frames laid since. */
	private runBase = 0;
	private runFrames = 0;
	private runStarted = false;
	private fadeIn = FADE_IN_SECONDS;
	private stopTimer: unknown = null;
	private pauseTimer: unknown = null;
	private pauseEpoch = 0;
	private manualSuspend = false;
	private pausedSeek: number | null = null;
	private lastPosition = 0;
	private contextRan = false;
	/** The generation of a chunk the Worker still waits to hear about, held back in a pause. */
	private unanswered: number | null = null;

	constructor(deps: OnpuPlayerDeps) {
		this.deps = deps;
	}

	get snapshot(): OnpuSnapshot {
		return this.state;
	}

	subscribe(listener: (snapshot: OnpuSnapshot) => void): () => void {
		this.listeners.add(listener);
		return () => this.listeners.delete(listener);
	}

	/** Call inside the press: the context is made and resumed synchronously. */
	play(workId: string, beforeStart?: (music: string) => Promise<void>, arrange?: (music:string)=>Promise<string>,
		colour?: ColourAudio): void {
		if (this.context || this.state.status === 'error') this.cut(null);
		this.beforeStart = beforeStart;
		this.colour = colour;
		const gen = ++this.generation;
		let context: AudioContextLike;
		try {
			context = this.deps.createContext({ sampleRate: SYNTH_RATE });
		} catch {
			// 44.1 kHz path: a browser that cannot run a 48 kHz context plays at its
			// own rate, and the page converts (resample.ts).
			try {
				context = this.deps.createContext();
			} catch {
				this.set({ ...IDLE, status: 'error', workId, problem: 'audio' });
				return;
			}
		}
		this.context = context;
		this.contextRan = context.state === 'running';
		context.onstatechange = () => this.onContextState(context);
		void context.resume().catch(() => undefined);
		const output = context.createGain();
		output.gain.value = 0;
		output.connect(context.destination);
		this.output = output;
		this.mix = context.createGain();
		this.mix.connect(output);
		this.resampler = new StreamResampler(SYNTH_RATE, context.sampleRate);
		this.fadeIn = FADE_IN_SECONDS;
		this.runStarted = false;
		this.lastPosition = 0;
		this.set({ ...IDLE, status: 'loading', workId, notice: 'loading', outputRate: context.sampleRate });
		this.request = new AbortController();
		void this.load(gen, workId, this.request.signal, arrange);
	}

	/** The reader's Stop: fade out, then let go of everything. */
	stop(): void {
		if (this.state.status === 'loading') {
			this.cut('stopped');
			return;
		}
		if (this.state.status !== 'playing' || !this.context || !this.output) return;
		const gen = ++this.generation;
		this.cancelMix?.();
		this.worker?.postMessage({ type: 'stop' });
		const now = this.context.currentTime;
		this.holdGain(now);
		this.output.gain.linearRampToValueAtTime(0, now + FADE_OUT_SECONDS);
		this.set({ ...this.state, status: 'stopping', notice: null });
		this.stopTimer = this.deps.setTimer(() => {
			if (this.generation === gen) this.cut('stopped');
		}, FADE_OUT_SECONDS * 1000 + 50);
	}

	/** Fade down before freezing the clock. Scheduled chunks stay in place. */
	pause(): void {
		const context = this.context;
		const output = this.output;
		if (this.state.status !== 'playing' || !context || !output) return;
		const epoch = ++this.pauseEpoch;
		const now = context.currentTime;
		this.holdGain(now);
		output.gain.linearRampToValueAtTime(0, now + PAUSE_FADE_SECONDS);
		this.set({ ...this.state, status: 'paused', notice: 'paused' });
		this.pauseTimer = this.deps.setTimer(() => {
			if (epoch !== this.pauseEpoch) return;
			this.pauseTimer = null;
			this.manualSuspend = true;
			void context.suspend().catch(() => {
				if (epoch === this.pauseEpoch) this.fail(this.generation, 'audio');
			});
		}, PAUSE_FADE_SECONDS * 1000 + 20);
	}

	/** Call from the user's press so Safari can resume its audio context. */
	resume(): void {
		const context = this.context;
		if (this.state.status !== 'paused' || !context || !this.output) return;
		const epoch = ++this.pauseEpoch;
		if (this.pauseTimer !== null) this.deps.clearTimer(this.pauseTimer);
		this.pauseTimer = null;
		const now = context.currentTime;
		this.holdGain(now);
		this.output.gain.linearRampToValueAtTime(1, now + PAUSE_FADE_SECONDS);
		this.set({ ...this.state, status: 'playing', notice: 'resumed' });
		void context.resume().catch(() => {
			if (epoch === this.pauseEpoch) this.fail(this.generation, 'audio');
		});
		if (this.pausedSeek !== null) {
			const target = this.pausedSeek;
			this.pausedSeek = null;
			this.seek(target);
		} else if (this.unanswered !== null) this.answer(context, this.unanswered);
	}

	/**
	 * The work the screen shows now, or null when it shows nothing that can be
	 * listened to (an unsaved candidate, nothing drawn). Another work than the
	 * one sounding stops the sound at once (Q7: opening another work stops it).
	 */
	follow(workId: string | null): void {
		if (this.state.workId === null || this.state.workId === workId) return;
		if (this.state.status === 'error') this.set(IDLE);
		else this.cut('stopped');
	}

	/** Developer mode: jump to ten seconds before the loop's seam. */
	skipToSeam(): void {
		this.seek(Math.max(0, this.state.cycleLength - SEAM_LEAD_FRAMES));
	}

	/** Developer mode: advance ten seconds from the heard position, wrapping. */
	skipForward(): void {
		const length = this.state.cycleLength;
		const position = this.position();
		if (position === null || length <= 0) return;
		this.seek((Math.round(position * length) + SEAM_LEAD_FRAMES) % length);
	}

	private seek(target: number): void {
		if (!this.worker || !this.context) return;
		if (this.state.status === 'paused') {
			this.pausedSeek = target;
			return;
		}
		if (this.state.status !== 'playing') return;
		const gen = ++this.generation;
		this.cancelMix?.();
		this.transitionEnd = 0;
		this.mix?.gain.cancelScheduledValues(0);
		if (this.mix) this.mix.gain.value = 1;
		this.silenceScheduled();
		this.unanswered = null;
		this.resampler = new StreamResampler(SYNTH_RATE, this.context.sampleRate);
		this.runStarted = false;
		this.fadeIn = SEEK_FADE_SECONDS;
		this.lastPosition = target;
		this.set({ ...this.state, status: 'loading', notice: 'loading' });
		this.worker.postMessage({ type: 'seek', gen, target });
	}

	/** Leaving the screen, signing out: stop without a fade and forget. */
	dispose(): void {
		this.cut(null);
		this.listeners.clear();
	}

	/** Where in the loop the output is now, including when paused. */
	position(audible = false): number | null {
		const context = this.context;
		const length = this.state.cycleLength;
		if (!context || length <= 0 || (this.state.status !== 'playing' && this.state.status !== 'paused' && this.state.status !== 'stopping')) return null;
		if (this.pausedSeek !== null) return this.pausedSeek / length;
		const time = audible && this.state.status === 'playing' ? context.getOutputTimestamp?.().contextTime : undefined;
		const now = time && time > 0 ? Math.min(time, context.currentTime) : context.currentTime;
		let current: Scheduled | null = null;
		if (audible) for (const entry of this.history) if (entry.start <= now) current = entry;
		for (const entry of this.scheduled) if (entry.end > entry.start && entry.start <= now && (!current || entry.start >= current.start)) current = entry;
		const frames = current
			? current.cyclePosition + (Math.min(now, current.end) - current.start) * SYNTH_RATE
			: this.lastPosition;
		const period = current?.length ?? length;
		return (((frames % period) + period) % period) / period;
	}

	private async load(gen: number, workId: string, signal: AbortSignal, arrange?: (music:string)=>Promise<string>): Promise<void> {
		let text: string;
		try {
			const response = await this.deps.fetchOnpu(workId, signal);
			if (gen !== this.generation) return;
			if (!response.ok) {
				this.fail(gen, response.status === 422 ? 'unavailable' : response.status === 429 ? 'busy' : 'failed');
				return;
			}
			text = await response.text();
		} catch {
			this.fail(gen, 'failed');
			return;
		}
		if (gen !== this.generation) return;
		let onpu: { schema?: unknown; engine_version?: unknown; cycle?: { length_samples?: unknown }; provenance?: { voices_asset_sha256?: unknown } };
		try {
			onpu = JSON.parse(text);
		} catch {
			this.fail(gen, 'failed');
			return;
		}
		const expected = this.deps.expected;
		if (
			onpu?.schema !== expected.schema ||
			onpu?.engine_version !== expected.engineVersion ||
			onpu?.provenance?.voices_asset_sha256 !== expected.voicesAssetSha256
		) {
			this.fail(gen, 'reload');
			return;
		}
		if (arrange) {
			try {
				text = await arrange(text);
				if (gen !== this.generation) return;
				const next = JSON.parse(text);
				if (next?.schema !== expected.schema || next?.engine_version !== expected.engineVersion ||
					!onpu.provenance || !next.provenance ||
					Object.keys(next.provenance).length !== Object.keys(onpu.provenance).length ||
					Object.entries(onpu.provenance).some(([key,value]) => next.provenance[key] !== value)) {
					this.fail(gen, 'reload');
					return;
				}
				onpu = next;
			} catch {
				this.fail(gen, 'failed');
				return;
			}
		}
		const cycleLength = Number(onpu.cycle?.length_samples);
		if (!Number.isSafeInteger(cycleLength) || cycleLength <= 0) {
			this.fail(gen, 'failed');
			return;
		}
		this.set({ ...this.state, cycleLength });
		this.music = text;
		const prepare = this.beforeStart;
		this.beforeStart = undefined;
		if (prepare) {
			try { await prepare(text); }
			catch { this.fail(gen, 'failed'); return; }
			if (gen !== this.generation) return;
		}
		const worker = this.deps.createWorker();
		this.worker = worker;
		worker.onmessage = (event) => { if (this.worker === worker) this.onReply(event.data); };
		worker.onerror = () => {
			if (this.worker === worker) this.fail(this.generation, 'failed');
		};
		worker.postMessage({ type: 'start', gen, wasmUrl: this.deps.wasmUrl, onpu: text, chunkFrames: CHUNK_FRAMES, cycleLength });
	}

	private onReply(reply: OnpuWorkerReply): void {
		// An older generation: rendered for a work, a run or a position that is
		// no longer on the output. It is never heard.
		if (reply.gen !== this.generation) return;
		switch (reply.type) {
			case 'ready':
				return;
			case 'error':
				this.fail(reply.gen, reply.code === 'synth' && VERSION_REFUSAL.test(reply.message) ? 'reload' : 'failed');
				return;
			case 'chunk':
				this.lay(reply);
				return;
		}
	}

	private lay(chunk: Chunk): void {
		const context = this.context;
		const output = this.output;
		if (!context || !output || !this.resampler) return;
		if (this.state.status !== 'loading' && this.state.status !== 'playing' && this.state.status !== 'paused') return;
		const now = context.currentTime;
		if (!this.runStarted || this.runBase + this.runFrames / context.sampleRate < now) {
			// The first chunk of a run, or the output ran dry (a stall): start a
			// little ahead of the clock. A gap, never two chunks on top of each other.
			const fresh = !this.runStarted;
			this.runStarted = true;
			this.runBase = now + START_LEAD_SECONDS;
			this.runFrames = 0;
			if (fresh) {
				output.gain.cancelScheduledValues(0);
				output.gain.setValueAtTime(0, this.runBase);
				output.gain.linearRampToValueAtTime(1, this.runBase + this.fadeIn);
			}
		}
		this.schedule(context, chunk);
		if (this.state.status === 'loading') this.set({ ...this.state, status: 'playing', notice: 'playing' });
		this.answer(context, chunk.gen);
	}

	/** Lay a chunk at the end of the current run. */
	private schedule(context: AudioContextLike, chunk: Chunk): void {
		const rate = context.sampleRate;
		this.colour?.(chunk.pcm, chunk.cyclePosition);
		const [left, right] = this.resampler!.push(chunk.pcm);
		if (left.length > 0) {
			const start = this.runBase + this.runFrames / rate;
			const buffer = context.createBuffer(2, left.length, rate);
			buffer.copyToChannel(left, 0);
			buffer.copyToChannel(right, 1);
			const source = context.createBufferSource();
			source.buffer = buffer;
			source.connect(this.mix!);
			const entry: Scheduled = { source, start, end: start + left.length / rate,
				cyclePosition: chunk.cyclePosition, length: this.state.cycleLength, dry: this.colour ? undefined : chunk.pcm };
			source.onended = () => {
				if (entry.end <= entry.start) {
					this.scheduled = this.scheduled.filter(other => other !== entry);
					source.disconnect();
					return;
				}
				entry.dry = undefined;
				this.history.push(entry);
				if (this.history.length > 4) this.history.shift();
				this.lastPosition = (entry.cyclePosition + (entry.end - entry.start) * SYNTH_RATE)
					* (this.state.cycleLength / entry.length);
				this.scheduled = this.scheduled.filter((other) => other !== entry);
				source.disconnect();
			};
			source.start(start);
			this.scheduled.push(entry);
			this.runFrames += left.length;
		}
	}

	/** Tell the Worker how far ahead the page is. In a pause the clock stands still,
	 * and a Worker that heard it could never stop rendering. */
	private answer(context: AudioContextLike, gen: number): void {
		const ahead = this.runBase + this.runFrames / context.sampleRate - context.currentTime;
		const held = this.state.status === 'paused' && ahead >= AHEAD_SECONDS;
		this.unanswered = held ? gen : null;
		if (!held) this.worker?.postMessage({ type: 'ack', gen, ahead });
	}

	private onContextState(context: AudioContextLike): void {
		if (this.context !== context) return;
		if (context.state === 'running') {
			this.contextRan = true;
			if (this.state.status !== 'paused') this.manualSuspend = false;
			return;
		}
		// The system took the audio (a call, another app, a locked phone). The
		// clock stops under the schedule; rather than leave a button that says
		// Stop over silence, stop and say so. Listen starts again from the top.
		if (context.state === 'interrupted' || (context.state === 'suspended' && this.contextRan && !this.manualSuspend)) {
			this.cut('interrupted');
		}
	}

	private holdGain(now: number): void {
		const gain = this.output?.gain;
		if (!gain) return;
		if (typeof gain.cancelAndHoldAtTime === 'function') {
			gain.cancelAndHoldAtTime(now);
		} else {
			const value = gain.value;
			gain.cancelScheduledValues(0);
			gain.setValueAtTime(value, now);
		}
	}

	/** Silence the output now and take every scheduled chunk off it. */
	private silenceScheduled(): void {
		const context = this.context;
		const output = this.output;
		if (context && output) {
			output.gain.cancelScheduledValues(0);
			output.gain.setValueAtTime(0, context.currentTime);
			output.gain.value = 0;
		}
		for (const entry of this.scheduled) {
			entry.source.onended = null;
			try {
				entry.source.stop();
			} catch {
				// Already ended.
			}
			entry.source.disconnect();
		}
		this.scheduled = [];
		this.history = [];
	}

	/** Stop at once: no fade, nothing late is heard. */
	private cut(notice: OnpuNotice): void {
		this.cancelMix?.();
		this.transitionEnd = 0;
		this.mix?.disconnect();
		this.mix = null;
		this.music = '';
		this.colour = undefined;
		this.beforeStart = undefined;
		this.generation += 1;
		if (this.stopTimer !== null) this.deps.clearTimer(this.stopTimer);
		this.stopTimer = null;
		this.pauseEpoch += 1;
		if (this.pauseTimer !== null) this.deps.clearTimer(this.pauseTimer);
		this.pauseTimer = null;
		this.manualSuspend = false;
		this.pausedSeek = null;
		this.unanswered = null;
		this.request?.abort();
		this.request = null;
		const worker = this.worker;
		this.worker = null;
		if (worker) {
			worker.onmessage = null;
			worker.onerror = null;
			worker.postMessage({ type: 'stop' });
			worker.terminate();
		}
		this.silenceScheduled();
		this.output?.disconnect();
		this.output = null;
		const context = this.context;
		this.context = null;
		if (context) {
			context.onstatechange = null;
			void context.close().catch(() => undefined);
		}
		this.resampler = null;
		this.runStarted = false;
		this.set({ ...IDLE, notice });
	}

	private fail(gen: number, problem: OnpuProblem): void {
		if (gen !== this.generation) return;
		const workId = this.state.workId;
		this.cut(null);
		this.set({ ...IDLE, status: 'error', workId, problem });
	}

	private set(next: OnpuSnapshot): void {
		this.state = next;
		for (const listener of this.listeners) listener(next);
	}
}
