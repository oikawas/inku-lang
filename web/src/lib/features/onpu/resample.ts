// From the synthesizer's 48 kHz to the rate the audio output really runs at.
//
// The synthesizer always makes 48 kHz (the Onpu is defined at that rate and
// its golden PCM is frozen there). Most browsers honour
// `new AudioContext({ sampleRate: 48000 })` and convert the whole graph to the
// device themselves. Where that context cannot be made, or comes back at
// another rate (44.1 kHz hardware on an older Safari), the page converts here.
//
// Why not hand the browser 48 kHz AudioBuffers in a 44.1 kHz context: each
// AudioBufferSourceNode is converted on its own, so the half-second chunks
// would meet at edges the converter never saw together, and the join could
// tick twice a second. This converter keeps its place across chunks, so the
// output is one continuous signal cut wherever the chunks happen to end.
//
// Linear interpolation: the synthesizer leaves out partials above 0.45 × 48 kHz
// (21.6 kHz), under 44.1 kHz's Nyquist, so little folds back.

export class StreamResampler {
	readonly from: number;
	readonly to: number;
	private readonly step: number;
	/** The next output's place, in input frames from the start of the next chunk (−1..0 reads `previous`). */
	private position = 0;
	private previousLeft = 0;
	private previousRight = 0;
	private started = false;

	constructor(from: number, to: number) {
		this.from = from;
		this.to = to;
		this.step = from / to;
	}

	/** Interleaved stereo in, two channels out. */
	push(interleaved: Float32Array): [Float32Array, Float32Array] {
		const frames = interleaved.length / 2;
		if (this.from === this.to) {
			const left = new Float32Array(frames);
			const right = new Float32Array(frames);
			for (let i = 0; i < frames; i += 1) {
				left[i] = interleaved[2 * i];
				right[i] = interleaved[2 * i + 1];
			}
			return [left, right];
		}
		if (!this.started) {
			this.started = true;
			this.position = 0;
		}
		const left: number[] = [];
		const right: number[] = [];
		const at = (index: number, channel: 0 | 1) =>
			index < 0 ? (channel === 0 ? this.previousLeft : this.previousRight) : interleaved[2 * index + channel];
		while (this.position <= frames - 1) {
			const base = Math.floor(this.position);
			const fraction = this.position - base;
			const next = Math.min(base + 1, frames - 1);
			left.push(at(base, 0) + (at(next, 0) - at(base, 0)) * fraction);
			right.push(at(base, 1) + (at(next, 1) - at(base, 1)) * fraction);
			this.position += this.step;
		}
		this.position -= frames;
		if (frames > 0) {
			this.previousLeft = interleaved[2 * (frames - 1)];
			this.previousRight = interleaved[2 * (frames - 1) + 1];
		}
		return [Float32Array.from(left), Float32Array.from(right)];
	}
}
