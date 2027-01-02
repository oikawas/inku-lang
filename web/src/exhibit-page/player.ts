// The exhibition's player, with the shell's answer in the place of the Server's.
// The rest is what ListenButton.svelte gives the player, except the context:
// the page keeps its place when the sound is taken, where the player would stop.
import { ONPU_WEB_BUILD } from '../lib/features/onpu/build.generated';
import { OnpuPlayer, type AudioContextLike, type OnpuPlayerDeps, type WorkerLike } from '../lib/features/onpu/player';

/** The text the shell answers; anything else means the work has no Onpu. */
export function onpuAnswer(ask: (workId: string) => Promise<unknown>): OnpuPlayerDeps['fetchOnpu'] {
	return async workId => {
		let text: unknown;
		try { text = await ask(workId); }
		catch { return { ok: false, status: 500, text: async () => '' }; }
		return typeof text === 'string'
			? { ok: true, status: 200, text: async () => text }
			: { ok: false, status: 422, text: async () => '' };
	};
}

/** `playback` keeps an iPhone or iPad sounding when it is set to silent, as the
 * app's Listen does. WebKit has `navigator.audioSession`; elsewhere nothing. */
export function soundOverSilentSwitch(navigator: object) {
	const { audioSession } = navigator as { audioSession?: { type: string } };
	if (audioSession) audioSession.type = 'playback';
}

/** Tells `on` when the performance starts to sound or to be made ready, and
 * again when it no longer does: a shell keeps the screen lit between the two. */
export function tellPlaying(player: Pick<OnpuPlayer, 'subscribe'>, told: (on: boolean) => void) {
	let last = false;
	player.subscribe(({ status }) => {
		const on = status === 'loading' || status === 'playing';
		if (on === last) return;
		last = on;
		told(on);
	});
}

/** Pauses, and a performance still being made ready pauses as soon as it sounds. */
export function pauseNowOrOnceStarted(player: Pick<OnpuPlayer, 'snapshot' | 'subscribe' | 'pause'>) {
	if (player.snapshot.status !== 'loading') return player.pause();
	const off = player.subscribe(({ status }) => {
		if (status === 'loading') return;
		off();
		if (status === 'playing') player.pause();
	});
}

/** The context as the player sees it: it hears only that the sound runs. An
 * interruption, or a suspension nobody here asked for, goes to `taken`. */
export function holdContext(real: AudioContextLike, taken: () => void): AudioContextLike {
	let heard: (() => void) | null = null;
	let ran = real.state === 'running';
	let asked = false;
	real.onstatechange = () => {
		if (real.state === 'running') {
			ran = true;
			heard?.();
		} else if (real.state === 'interrupted' || (real.state === 'suspended' && ran && !asked)) taken();
	};
	return {
		getOutputTimestamp: real.getOutputTimestamp && (() => real.getOutputTimestamp!()),
		get sampleRate() { return real.sampleRate; },
		get currentTime() { return real.currentTime; },
		get state() { return real.state; },
		get destination() { return real.destination; },
		get onstatechange() { return heard; },
		set onstatechange(next) { heard = next; },
		createGain: () => real.createGain(),
		createBuffer: (channels, length, rate) => real.createBuffer(channels, length, rate),
		createBufferSource: () => real.createBufferSource(),
		// Neither refusal ends the performance: it stays where it is, paused.
		resume: () => {
			asked = false;
			return real.resume().catch(taken);
		},
		suspend: () => {
			asked = true;
			return real.suspend().catch(() => undefined);
		},
		close: () => real.close()
	};
}

/** `lost`: the sound was taken before the performance began. */
export function exhibitPlayer(ask: (workId: string) => Promise<unknown>, lost: () => void) {
	const assets = '/' + ONPU_WEB_BUILD.directory;
	let context: AudioContextLike | undefined;
	const player: OnpuPlayer = new OnpuPlayer({
		createContext: options => {
			soundOverSilentSwitch(navigator);
			return context = holdContext(
				new AudioContext(options) as unknown as AudioContextLike, () => takeSound(player, lost));
		},
		createWorker: () => new Worker(`${assets}/onpu-worker.js`) as unknown as WorkerLike,
		fetchOnpu: onpuAnswer(ask),
		wasmUrl: `${assets}/inku_onpu.wasm`,
		expected: ONPU_WEB_BUILD,
		setTimer: (action, ms) => setTimeout(action, ms),
		clearTimer: handle => clearTimeout(handle as ReturnType<typeof setTimeout>)
	});
	return { player, contextState: () => context?.state ?? null };
}

export function takeSound(player: Pick<OnpuPlayer, 'snapshot' | 'pause'>, lost: () => void) {
	const { status } = player.snapshot;
	if (status === 'playing') player.pause();
	else if (status === 'loading') lost();
}

/** Calls `done` once, when the player has let go of the sound or after `limit`. */
export function whenSilent(player: Pick<OnpuPlayer, 'snapshot' | 'subscribe'>, done: () => void, limit = 2000) {
	const silent = (status: string) => status === 'idle' || status === 'error';
	if (silent(player.snapshot.status)) return done();
	let over = false;
	const finish = () => {
		if (over) return;
		over = true;
		clearTimeout(timer);
		off();
		done();
	};
	const timer = setTimeout(finish, limit);
	const off = player.subscribe(({ status }) => { if (silent(status)) finish(); });
}
