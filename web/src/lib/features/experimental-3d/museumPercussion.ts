// Close-miked one-shots, 48 kHz signed little-endian mono. Only colour
// audible strikes already present in the exhibition's percussion tracks.
import type { ColourAudio } from '../onpu/player';

type Skin = 'drum' | 'wood';
type Strike = { at:number; skin:Skin; strength:number; pan:number };
const cache = new Map<Skin, Promise<Float32Array>>();

async function load(skin:Skin) {
	const url = skin === 'drum' ? new URL('./drum.pcm', import.meta.url) : new URL('./wood.pcm', import.meta.url);
	const response = await fetch(url, {signal:AbortSignal.timeout(5000)});
	if (!response.ok) throw Error('percussion');
	const view = new DataView(await response.arrayBuffer());
	if (view.byteLength !== (skin === 'drum' ? 160000 : 29800)) throw Error('percussion size');
	return Float32Array.from({length:view.byteLength/2}, (_,i)=>view.getInt16(i*2,true)/32768);
}

function sample(skin:Skin) {
	const found = cache.get(skin);
	if (found) return found;
	const pending = load(skin).catch(error => {cache.delete(skin); throw error;});
	cache.set(skin,pending);
	return pending;
}

export async function percussion(text:string, read = sample):Promise<ColourAudio | undefined> {
	const score = JSON.parse(text);
	const length = score.cycle?.length_samples;
	if (!Number.isSafeInteger(length) || length < 96000) return;
	const strikes:Strike[] = [];
	const sounds = new Map<Skin, Float32Array>();
	for (const l of score.layers) {
		const skin = l.voice_id === 'membrane.low' ? 'drum' : l.voice_id === 'modal.wood' ? 'wood' : undefined;
		// Leave procedural sounds and gated windows entirely to the synth.
		if (!skin || l.procedural || l.reverse_attack || l.gain_cdb <= -12000 ||
			l.window?.[0] !== 0 || l.window?.[1] !== length) continue;
		for (const event of l.events) {
			if (!event.velocity_milli) continue;
			strikes.push({skin,at:event.at,pan:l.pan_milli/1000,
				strength:event.velocity_milli/1000 * 10**(Math.min(0,l.gain_cdb+800)/2000)});
		}
	}
	if (!strikes.length) return;
	try {
		await Promise.all([...new Set(strikes.map(s=>s.skin))].map(async skin=>sounds.set(skin,await read(skin))));
	} catch { return; } // Offline or interrupted: keep the entire original performance.
	// Mix by absolute sample, including decay across chunk and cycle boundaries.
	// Exchange some dry signal for the skin/wood rather than boosting the fader.
	return (pcm,position)=>{
		const frames = pcm.length/2;
		for (const {skin,at,strength,pan} of strikes) {
			const clip = sounds.get(skin)!;
			let offset = at-position;
			if (offset >= frames) offset -= length;
			if (offset + clip.length <= 0) offset += length;
			if (offset >= frames || offset + clip.length <= 0) continue;
			const left = Math.sqrt(1-pan), right = Math.sqrt(1+pan);
			const decay = skin === 'drum' ? 12000 : 2200;
			for (let j=Math.max(0,-offset); j<Math.min(clip.length,frames-offset); j++) {
				const i = 2*(offset+j);
				const dry = 1 - .23*strength*Math.min(1,j/64)*Math.max(0,1-j/decay)**2;
				const wet = clip[j]*strength*(skin === 'drum' ? .42 : .24);
				pcm[i] = Math.max(-1, Math.min(1, pcm[i]*dry + wet*left));
				pcm[i+1] = Math.max(-1, Math.min(1, pcm[i+1]*dry + wet*right));
			}
		}
	};
}
