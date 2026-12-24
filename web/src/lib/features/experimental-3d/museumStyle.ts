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

type Layer = {
	role: string;
	voice_id: string;
	gain_cdb: number;
	pan_milli: number;
	send_milli?: number;
};

// Mix only the exhibition copy. Preserve note times, pitches and the decimal seed.
// Keep the synth's loudness estimate and peak protection downstream of the mix.
export function exhibitionMix(text: string, mode: MuseumStyle): string {
	if (mode === 'quiet') return text;
	const score: {layers: Layer[]} = JSON.parse(text);
	const festival = mode === 'festival';
	const hasRhythm = score.layers.some(l => l.role === 'Pulse' || l.role === 'Ostinato'
		|| l.voice_id === 'membrane.low' || l.voice_id === 'modal.wood' || l.voice_id.startsWith('fm.metallophone'));
	for (const layer of score.layers) {
		const drum = layer.voice_id === 'membrane.low' || layer.voice_id === 'modal.wood';
		const metal = layer.voice_id.startsWith('fm.metallophone');
		const pulse = layer.role === 'Pulse' || layer.role === 'Ostinato';
		const attack = !hasRhythm && (layer.voice_id.startsWith('pluck.') || layer.voice_id === 'keys.soft'
			|| layer.voice_id === 'modal.soft_keys');
		const boost = drum ? (festival ? 900 : 650)
			: metal ? (festival ? 600 : pulse ? 350 : 150)
			: attack ? (festival ? 300 : 200)
			: pulse ? (festival ? 450 : 350)
			: festival && layer.voice_id.startsWith('pluck.') ? 300 : 0;
		if (boost) layer.gain_cdb = Math.min(0, layer.gain_cdb + boost);
		if (drum || pulse || attack) {
			layer.send_milli = Math.round((layer.send_milli ?? 1000) * (festival ? .75 : .45));
		}
		if (festival) layer.pan_milli = Math.max(-1000, Math.min(1000, Math.round(layer.pan_milli * 1.4)));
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
