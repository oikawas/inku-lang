// The Onpu Worker: runs the synthesizer (inku_onpu.wasm) off the page's
// thread and sends the page half a second of 48 kHz stereo at a time.
//
// build-onpu-wasm.mjs copies this file beside the wasm into
// web/static/onpu/<hash>/. The messages are typed in
// web/src/lib/features/onpu/protocol.ts; keep the two together.
//
// The Worker sets its own pace (PLAN §12.1): a timer of the page is slowed in
// a hidden tab, a Worker's is not. It renders one chunk, waits for the page's
// "ack" that says how far ahead the page is scheduled, and renders the next one
// at once while that is under four seconds.
//
// Every message carries the generation it belongs to. The page drops any
// chunk of an older generation, so a reply that was already on its way when the
// work changed is never heard.

/* eslint-env worker */
'use strict';

const AHEAD_SECONDS = 4;
const SKIP_CHUNK = 48000;

let abi = null;
let handle = 0;
let generation = 0;
let chunkFrames = 24000;
let cycleLength = 0;
let timer = 0;

function lastError() {
	const cap = 512;
	const pointer = abi.onpu_alloc(cap);
	const length = Math.min(abi.onpu_last_error(pointer, cap), cap);
	const text = new TextDecoder().decode(new Uint8Array(abi.memory.buffer).slice(pointer, pointer + length));
	abi.onpu_dealloc(pointer, cap);
	return text;
}

async function instantiate(url) {
	const response = await fetch(url);
	if (!response.ok) throw new Error(`wasm ${response.status}`);
	if (typeof WebAssembly.instantiateStreaming === 'function' && response.headers.get('content-type') === 'application/wasm') {
		return (await WebAssembly.instantiateStreaming(response, {})).instance;
	}
	return (await WebAssembly.instantiate(await response.arrayBuffer(), {})).instance;
}

function fail(code, message) {
	self.postMessage({ type: 'error', gen: generation, code, message: String(message) });
}

async function start(message) {
	generation = message.gen;
	chunkFrames = message.chunkFrames;
	cycleLength = message.cycleLength;
	try {
		abi = abi ?? (await instantiate(message.wasmUrl)).exports;
	} catch (error) {
		fail('wasm', error instanceof Error ? error.message : error);
		return;
	}
	if (message.gen !== generation) return;
	const json = new TextEncoder().encode(message.onpu);
	const pointer = abi.onpu_alloc(json.length);
	new Uint8Array(abi.memory.buffer).set(json, pointer);
	handle = abi.onpu_synth_new(pointer, json.length);
	abi.onpu_dealloc(pointer, json.length);
	if (handle === 0) {
		fail('synth', lastError());
		return;
	}
	self.postMessage({ type: 'ready', gen: generation });
	produce();
}

async function exportWav(message) {
	try {
		abi = abi ?? (await instantiate(message.wasmUrl)).exports;
		const json = new TextEncoder().encode(message.onpu);
		const pointer = abi.onpu_alloc(json.length);
		new Uint8Array(abi.memory.buffer).set(json, pointer);
		const wavPointer = abi.onpu_steady_cycle_wav(pointer, json.length);
		abi.onpu_dealloc(pointer, json.length);
		if (!wavPointer) throw new Error(lastError());
		const wav = new Uint8Array(abi.memory.buffer, wavPointer, abi.onpu_wav_len()).slice();
		self.postMessage({ type: 'wav', wav }, [wav.buffer]);
	} catch (error) {
		self.postMessage({ type: 'wav-error', message: String(error) });
	}
}

function produce() {
	timer = 0;
	if (handle === 0) return;
	const cyclePosition = abi.onpu_synth_position(handle);
	const pointer = abi.onpu_synth_render(handle, chunkFrames);
	// slice() copies out of the wasm memory, which the next call reuses.
	const pcm = new Float32Array(abi.memory.buffer, pointer, 2 * chunkFrames).slice();
	self.postMessage({ type: 'chunk', gen: generation, cyclePosition, frames: chunkFrames, pcm }, [pcm.buffer]);
}

function ack(message) {
	if (message.gen !== generation || handle === 0 || timer !== 0) return;
	const wait = Math.max(0, message.ahead - AHEAD_SECONDS);
	timer = setTimeout(produce, Math.round(wait * 1000));
}

// Developer mode only: render forward, without sending, to a loop position.
// Rendering through keeps every voice and the reverb exactly as they would be.
function seek(message) {
	if (timer !== 0) clearTimeout(timer);
	timer = 0;
	generation = message.gen;
	if (handle === 0 || cycleLength <= 0) return;
	let remaining = (message.target - abi.onpu_synth_position(handle) + cycleLength) % cycleLength;
	while (remaining > 0) {
		const count = Math.min(SKIP_CHUNK, remaining);
		abi.onpu_synth_render(handle, count);
		remaining -= count;
	}
	self.postMessage({ type: 'ready', gen: generation });
	produce();
}

function stop() {
	if (timer !== 0) clearTimeout(timer);
	timer = 0;
	if (abi && handle !== 0) abi.onpu_synth_free(handle);
	handle = 0;
	self.close();
}

self.onmessage = (event) => {
	const message = event.data;
	switch (message?.type) {
		case 'export-wav':
			void exportWav(message);
			break;
		case 'start':
			void start(message);
			break;
		case 'ack':
			ack(message);
			break;
		case 'seek':
			seek(message);
			break;
		case 'stop':
			stop();
			break;
	}
};
