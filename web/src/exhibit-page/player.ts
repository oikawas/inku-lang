// The exhibition's player, with the Onpu the shell already holds in the place of
// the Server's answer. The rest is what ListenButton.svelte gives the player.
import { ONPU_WEB_BUILD } from '../lib/features/onpu/build.generated';
import { OnpuPlayer, type AudioContextLike, type OnpuPlayerDeps, type WorkerLike } from '../lib/features/onpu/player';

export function onpuAnswer(onpu: string | null): OnpuPlayerDeps['fetchOnpu'] {
	return async () => ({ ok: onpu !== null, status: onpu === null ? 422 : 200, text: async () => onpu ?? '' });
}

export function exhibitPlayer(onpu: string | null) {
	const assets = '/' + ONPU_WEB_BUILD.directory;
	return new OnpuPlayer({
		createContext: options => new AudioContext(options) as unknown as AudioContextLike,
		createWorker: () => new Worker(`${assets}/onpu-worker.js`) as unknown as WorkerLike,
		fetchOnpu: onpuAnswer(onpu),
		wasmUrl: `${assets}/inku_onpu.wasm`,
		expected: ONPU_WEB_BUILD,
		setTimer: (action, ms) => setTimeout(action, ms),
		clearTimer: handle => clearTimeout(handle as ReturnType<typeof setTimeout>)
	});
}
