// The messages between the page and the Onpu Worker
// (web/scripts/onpu-worker.js, copied into web/static/onpu/<hash>/).
// The Worker is plain JavaScript; these types are its contract.

/** Page → Worker. Every message names the generation it belongs to. */
export type OnpuWorkerRequest =
	| {
			type: 'start';
			gen: number;
			wasmUrl: string;
			/** The Onpu JSON as the Server sent it. */
			onpu: string;
			/** Frames per chunk at 48 kHz (half a second). */
			chunkFrames: number;
			/** The loop length L, frames. */
			cycleLength: number;
	  }
	/** How far ahead of the audio clock the page has scheduled, seconds. */
	| { type: 'ack'; gen: number; ahead: number }
	/** Developer mode: render forward to this loop position, then go on as `gen`. */
	| { type: 'seek'; gen: number; target: number }
	| { type: 'stop' };

/** Worker → page. */
export type OnpuWorkerReply =
	| { type: 'ready'; gen: number }
	| {
			type: 'chunk';
			gen: number;
			/** The loop position of the chunk's first frame (0..L). */
			cyclePosition: number;
			frames: number;
			/** Interleaved stereo, 2 × frames, 48 kHz. */
			pcm: Float32Array;
	  }
	| { type: 'error'; gen: number; code: 'wasm' | 'synth'; message: string };
