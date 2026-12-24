export type MuseumStyle = 'quiet' | 'beat' | 'festival';
const key = 'inku.ddl3d.museum.style';
let session: MuseumStyle | undefined;

function style(value: string | null): MuseumStyle {
	return value === 'beat' || value === 'festival' ? value : 'quiet';
}

export function readStyle(): MuseumStyle {
	if (session) return session;
	try { return style(localStorage.getItem(key)); }
	catch { return 'quiet'; }
}

export function setStyle(value: string) {
	session = style(value);
	try {
		localStorage.setItem(key, session);
		session = undefined;
	} catch { /* Keep the selection for this session. */ }
}

type Attack = { at: number; dur: number; velocity_milli: number };
type Layer = {
	role: string;
	voice_id: string;
	gain_cdb: number;
	pan_milli: number;
	send_milli?: number;
	events: Attack[];
};

function section(layer: Layer) {
	const id = layer.voice_id;
	if (id === 'membrane.low') return 'drum';
	if (id === 'modal.wood') return 'wood';
	if (id.startsWith('fm.metallophone')) return 'metal';
	if (id.startsWith('formant.solo')) return 'solo';
	if (id.startsWith('formant.choir')) return 'choir';
	if (id === 'strings.low') return 'bass';
	if (id.startsWith('strings.')) return 'strings';
	if (layer.role === 'Pulse' || layer.role === 'Ostinato') return 'pulse';
	if (id.startsWith('pluck.') || id === 'keys.soft' || id === 'modal.soft_keys') return 'attack';
	return 'other';
}

// Relative gain (hundredths of a dB), stereo width and reverb send multiplier.
// Bass and solo stay near the centre. The room opens up around them in Festival.
type Faders = Record<ReturnType<typeof section>, [number, number, number]>;
const beat: Faders = {
	drum: [2100, .6, .18], wood: [2620, .8, .12], metal: [850, .85, .32],
	pulse: [840, .85, .24], attack: [630, .8, .2],
	solo: [390, .2, .52], choir: [240, 1.3, .85],
	bass: [260, .65, .65], strings: [100, 1.2, .8], other: [0, 1, 1]
};
const festival: Faders = {
	drum: [2350, .6, .55], wood: [2250, 1.55, .55], metal: [800, 1.65, .75],
	pulse: [700, 1.45, .55], attack: [-150, 1.65, .85],
	solo: [710, .15, .72], choir: [1050, 2.65, 1.55],
	bass: [740, .6, 1], strings: [490, 2.5, 1.6], other: [0, 1.4, 1]
};

// Merge overlapping solo phrases once, including tails across the loop seam.
// An accompaniment attack inside a phrase can then be found in logarithmic time.
function soloActivity(layers: Layer[], length: number) {
	const spans: [number,number][] = [];
	for (const layer of layers) {
		if (section(layer) !== 'solo') continue;
		for (const e of layer.events) {
			if (!e.velocity_milli) continue;
			const end = e.at + e.dur;
			spans.push([e.at, end]);
			if (end > length) spans.push([0, end - length]);
		}
	}
	spans.sort((a,b) => a[0]-b[0]);
	const merged: [number,number][] = [];
	for (const span of spans) {
		const last = merged.at(-1);
		if (last && last[1] >= span[0]) last[1] = Math.max(last[1],span[1]);
		else merged.push(span);
	}
	return (at:number) => {
		let lo=0, hi=merged.length;
		while (lo < hi) {
			const mid=(lo+hi) >>> 1;
			if (merged[mid][1] <= at) lo=mid+1;
			else hi=mid;
		}
		return lo < merged.length && merged[lo][0] <= at;
	};
}

// Only edit levels, placement and space on a fresh exhibition copy. The
// original score, note timings, voices, pitches and decimal seed stay intact.
export function exhibitionMix(text: string, mode: MuseumStyle): string {
	if (mode === 'quiet') return text;
	const score: {layers: Layer[]; cycle?: {length_samples: number}} = JSON.parse(text);
	const sections = score.layers.map(section);
	const drums = sections.includes('drum') || sections.includes('wood');
	const solo = soloActivity(score.layers, score.cycle?.length_samples ?? Infinity);
	const mix = mode === 'beat' ? beat : festival;
	const levels = score.layers.map((l, i) => {
		const part = sections[i];
		// Let existing keys and plucks carry the beat when there is no drum.
		const repeating = l.role === 'Pulse' || l.role === 'Ostinato';
		const boost = mode === 'beat' && part === 'attack' && !drums ? 700
			: mode === 'beat' && repeating && (part === 'strings' || part === 'bass') ? 650
			: mix[part][0];
		return l.gain_cdb + boost;
	});
	// A common trim preserves relative levels before the synth normalizes loudness.
	const trim = Math.max(0, ...levels);
	for (const [i, layer] of score.layers.entries()) {
		const part = sections[i];
		const [, width, room] = mix[part];
		layer.gain_cdb = Math.max(-12000, levels[i] - trim);
		if (room !== 1) layer.send_milli = Math.min(1000, Math.round((layer.send_milli ?? 1000) * room));
		layer.pan_milli = Math.max(-1000, Math.min(1000, Math.round(layer.pan_milli * width)));
		if (part === 'strings' || part === 'choir' || part === 'attack') {
			for (const e of layer.events) {
				if (e.velocity_milli && solo(e.at)) {
					e.velocity_milli = Math.max(1, Math.round(e.velocity_milli * (mode === 'festival' ? .62 : .75)));
				}
			}
		}
	}
	return JSON.stringify(score);
}

// Modify only the per-shape pulse, leaving camera, brush and dialogue timing intact.
export function accentMotion(data: Float32Array, count: number, mode: MuseumStyle) {
	if (mode === 'quiet') return;
	for (let i = 9; i < 9 + count; i++) {
		const pulse = data[i];
		data[i] = mode === 'beat' ? 1.25 * pulse * pulse : 1.5 * pulse;
	}
}
