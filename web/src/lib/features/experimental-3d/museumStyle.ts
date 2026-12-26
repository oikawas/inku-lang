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
	origin?: {rule: string};
	window?: [number, number];
	window_fade_samples?: number;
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

type Performance = {
	layers: Layer[];
	cycle?: {length_samples: number; beat_samples: number; beats_per_bar: number; bars: number};
	form?: {bpm_x100: number};
	swell?: {at_milli: number}[];
	tonic_shifts?: {at: number; ramp_samples: number}[];
	space?: {delay?: {time_samples: number}};
};

// Preserve existing performances with regional tunings and their original phrasing.
// The painting arrangement would otherwise overwrite both with a Western circle.
export function keepPerformance(text: string) {
	const {tuning} = JSON.parse(text);
	return Boolean(tuning?.tradition && tuning.tradition !== 'western');
}

// The second swell point of the painting arrangement marks the first full bar.
// Ease the existing accompaniment in over one bar and let the final sustained
// opening release run under the first attack. No notes are added or repitched.
function easeEntry(score: Performance) {
	const cycle = score.cycle;
	const point = score.swell?.[1];
	if (!cycle || !point || !score.layers.some(l => l.origin?.rule === 'exhibition.painting.v1')) return false;
	const bar = cycle.beat_samples * cycle.beats_per_bar;
	const entry = Math.round(point.at_milli * cycle.bars / 1000) * bar;
	if (!(entry > 0 && entry < cycle.length_samples)) return false;
	for (const layer of score.layers) {
		const part = section(layer);
		for (const e of layer.events) {
			if (e.at + e.dur === entry && ['solo','strings','choir'].includes(part)) {
				e.dur += Math.min(Math.round(cycle.beat_samples * .4), 14400);
			}
			if (!e.velocity_milli || e.at < entry || e.at >= entry + bar) continue;
			const step = (e.at - entry) / bar;
			const depth = part === 'bass' || part === 'drum' ? .38 : .27;
			e.velocity_milli = Math.max(1, Math.round(e.velocity_milli * (1 - depth * (1-step)**2)));
		}
	}
	return true;
}

const speeds = {beat: 1.18, festival: 1.09};

// Retime from absolute endpoints so bar lines, loop seams, shifts and windows
// round to the same sample. The synth's pitch and physical decay clocks stay fixed.
function tempo(score: Performance, factor: number) {
	const c = score.cycle;
	if (!c?.beat_samples || c.length_samples !== c.beat_samples*c.beats_per_bar*c.bars) return;
	const beat = Math.max(1, Math.round(c.beat_samples / factor));
	const at = (sample:number) => Math.round(sample * beat / c.beat_samples);
	const length = at(c.length_samples);
	for (const layer of score.layers) {
		if (layer.window) layer.window = [at(layer.window[0]), at(layer.window[1])];
		if (layer.window_fade_samples) layer.window_fade_samples = at(layer.window_fade_samples);
		for (const e of layer.events) {
			const start = Math.min(length - 1, at(e.at));
			e.dur = Math.max(1, at(e.at + e.dur) - start);
			e.at = start;
		}
	}
	for (const shift of score.tonic_shifts ?? []) {
		shift.ramp_samples = at(shift.at + shift.ramp_samples) - at(shift.at);
		shift.at = at(shift.at);
	}
	const delay = score.space?.delay;
	if (delay) delay.time_samples = Math.max(2, at(delay.time_samples));
	c.length_samples = length;
	c.beat_samples = beat;
	if (score.form) score.form.bpm_x100 = Math.floor(288000000 / beat);
}

// Only change the exhibition copy. Keep the original pitches, rhythm and
// source attribution even when a different instrument plays a repeated line.
function balanceVoices(score: Performance, mode: MuseumStyle) {
	const length = score.cycle?.length_samples;
	if (!length) return false;
	const bed = (l: Layer) => l.role === 'Drone' || l.voice_id.startsWith('drone.');
	const hasMusic = score.layers.some(l => !bed(l) && !['Rest','Noise'].includes(l.role)
		&& l.gain_cdb > -12000 && l.events.some(e => e.velocity_milli > 0));
	let changed = false;
	let line = 0;
	for (const layer of score.layers) {
		if (bed(layer) && hasMusic && layer.events.some(e => e.dur >= length / 2 || e.dur >= 8*48000)) {
			// Don't leave an inaudible oscillator occupying a voice or driving motion.
			layer.events = [];
			changed = true;
		}
		if (layer.voice_id === 'strings.low' && layer.role === 'Texture' &&
			layer.events.reduce((n,e) => n+e.dur,0) > length/2) {
			layer.gain_cdb = Math.max(-12000,layer.gain_cdb-550);
			for (const e of layer.events) e.dur = Math.max(1,Math.round(e.dur*.72));
			changed = true;
		}
		if (!layer.voice_id.startsWith('pluck.') || !['Melody','Ostinato'].includes(layer.role) || !layer.events.length) continue;
		changed = true;
		const attacks = layer.events.length;
		if (attacks < 12) {
			layer.gain_cdb = Math.max(-12000,layer.gain_cdb-450);
			continue;
		}
		// A bowed attack needs time to speak. Use the soft keyboards for rapid runs.
		const long = layer.events.filter(e => e.dur >= 18000 && e.dur < 96000).length > attacks/2;
		const index = line++;
		// A line that occupies most of the loop would turn into another sustained bed.
		const space = layer.events.reduce((n,e) => n+e.dur,0) < length*.55;
		const bowed = long && space && (mode === 'festival' || (mode === 'quiet' && index%2 === 0));
		const keyboard = (index + Number(mode === 'beat'))%2 ? 'keys.soft' : 'modal.soft_keys';
		layer.voice_id = bowed ? 'strings.soft' : keyboard;
		const octave = layer.origin?.rule === 'form.min_layers.octave';
		layer.gain_cdb = Math.max(-12000, layer.gain_cdb-(octave ? 680 : 260));
	}
	return changed;
}

// A song is balanced when it is written: its tune, chords, bass and strikes
// have their levels, and its waves and wind are placed where the music opens.
// Tell its parts by what the composer says they are, never by the voice that
// plays them: any voice can carry the tune. Nature has a rule of its own.
const SONG = 'song.melody.v1';
type SongPart = 'tune' | 'strike' | 'backing';
export function songPart(layer: {role: string; origin?: {rule: string}}): SongPart | undefined {
	if (layer.origin?.rule !== SONG) return undefined;
	if (layer.role === 'Melody' || layer.role === 'Vocal') return 'tune';
	return layer.role === 'Pulse' ? 'strike' : 'backing';
}

// Gain (hundredths of a dB) and reverb send. The synth sets the loudness from
// the tune and its backing, so what the backing gives up brings the tune and
// the strikes forward. The heaviest strikes are near the ceiling already: in
// Beat only the lighter ones between them are struck harder.
const songFaders: Record<Exclude<MuseumStyle, 'quiet'>, Record<SongPart, [number, number]>> = {
	beat: {tune: [100, .6], strike: [-30, .4], backing: [-150, .5]},
	festival: {tune: [100, 1.1], strike: [0, 1.3], backing: [0, 1.4]}
};
// Spread the backing without reordering it. The bass, in the centre, stays.
const spread = (pan: number) => Math.sign(pan) * Math.round(1000 * (Math.abs(pan) / 1000) ** .6);

function mixSong(score: Performance, mode: Exclude<MuseumStyle, 'quiet'>) {
	for (const layer of score.layers) {
		const part = songPart(layer);
		if (!part) continue;
		const [gain, room] = songFaders[mode][part];
		layer.gain_cdb += gain;
		layer.send_milli = Math.min(1000, Math.round((layer.send_milli ?? 1000) * room));
		if (mode === 'festival' && part === 'backing') layer.pan_milli = spread(layer.pan_milli);
		if (mode === 'beat' && part === 'strike') {
			for (const e of layer.events) e.velocity_milli = Math.round(1000 * (e.velocity_milli / 1000) ** .6);
		}
	}
	// The synth takes nothing above 0. Lower everything alike, nature too.
	const trim = Math.max(0, ...score.layers.map(l => l.gain_cdb));
	for (const layer of score.layers) layer.gain_cdb = Math.max(-12000, layer.gain_cdb - trim);
	// Waves and wind follow the tempo: each note keeps its place among the others.
	tempo(score, speeds[mode]);
}

export function exhibitionMix(text: string, mode: MuseumStyle): string {
	const score: Performance = JSON.parse(text);
	if (score.layers.some(songPart)) {
		if (mode === 'quiet') return text;
		mixSong(score, mode);
		return JSON.stringify(score);
	}
	const balanced = balanceVoices(score,mode);
	if (mode === 'quiet') return easeEntry(score) || balanced ? JSON.stringify(score) : text;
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
	// The release overlap is not part of the sung line. Apply it after ducking.
	easeEntry(score);
	tempo(score, speeds[mode]);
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
