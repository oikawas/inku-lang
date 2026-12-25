// Close-miked one-shots, 48 kHz signed little-endian mono. Only colour
// audible strikes already present in the exhibition's percussion tracks.
import type { ColourAudio } from '../onpu/player';

type Skin = 'drum' | 'wood';
type Strike = { at:number; skin:Skin; strength:number; pan:number; short:boolean };
const cache = new Map<Skin, Promise<Float32Array>>();

// Rebalance the existing one-shots once on load, keeping their total energy.
// Leave the first contact clear, then bring up the drum's lower resonance.
// Blend a slower copy of the wood into the knock without adding a new hit.
export function body(skin:Skin, input:Float32Array) {
	const out=new Float32Array(input.length);
	let low=0,sub=0,original=0,shaped=0;
	const pole=(hz:number)=>1-Math.exp(-2*Math.PI*hz/48000);
	const top=pole(104),bottom=pole(36);
	for(let i=0;i<input.length;i++) {
		const x=input[i];
		const blend=Math.min(1,i/320);
		if(skin==='drum') {
			low+=top*(x-low);
			sub+=bottom*(low-sub);
			// Let the first 140 Hz impact settle near the body's 70 Hz mode.
			// Fade the lowered copy before the natural decay drops another octave.
			const half=(input[i>>1]+input[(i+1)>>1])*.5;
			const impact=Math.max(0,1-i/14400);
			out[i]=x+blend*(2.1*(low-sub)-.45*sub+2.4*impact*impact*half);
		} else {
			const p=i*.72, j=Math.floor(p);
			const slower=input[j]+((input[j+1]??0)-input[j])*(p-j);
			out[i]=x*(1-.63*blend)+slower*.78*blend;
		}
		original+=x*x;
		shaped+=out[i]*out[i];
	}
	const gain=shaped ? Math.sqrt(original/shaped) : 1;
	for(let i=0;i<out.length;i++) out[i]*=gain;
	return out;
}

async function load(skin:Skin) {
	const url = skin === 'drum' ? new URL('./drum.pcm', import.meta.url) : new URL('./wood.pcm', import.meta.url);
	const response = await fetch(url, {signal:AbortSignal.timeout(5000)});
	if (!response.ok) throw Error('percussion');
	const view = new DataView(await response.arrayBuffer());
	if (view.byteLength !== (skin === 'drum' ? 160000 : 29800)) throw Error('percussion size');
	return body(skin,Float32Array.from({length:view.byteLength/2}, (_,i)=>view.getInt16(i*2,true)/32768));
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
		const short=l.role==='Pulse' && l.voice_id.startsWith('fm.metallophone');
		const skin = short || l.voice_id === 'membrane.low' ? 'drum' : l.voice_id === 'modal.wood' ? 'wood' : undefined;
		if (!skin || l.procedural || l.reverse_attack || l.gain_cdb <= -12000 || !l.window) continue;
		const [start,end]=l.window;
		if(!short && (start!==0 || end!==length)) continue;
		const span=end>start ? end-start : length-start+end;
		for (const event of l.events) {
			const age=(event.at+length-start)%length;
			if (!event.velocity_milli || age>=span) continue;
			const fade=l.window_fade_samples || 0;
			const gate=fade ? Math.min(1,(age+Math.min(event.dur,4800))/fade,(span-age)/fade) : 1;
			strikes.push({skin,short,at:event.at,pan:l.pan_milli/1000*(skin==='drum' ? .38 : 1),
				strength:gate*event.velocity_milli/1000 * 10**(Math.min(0,l.gain_cdb+800)/2000)});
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
		for (const {skin,at,strength,pan,short} of strikes) {
			const clip = sounds.get(skin)!;
			const duration=short ? Math.min(clip.length,9600) : clip.length;
			let offset = at-position;
			if (offset >= frames) offset -= length;
			if (offset + duration <= 0) offset += length;
			if (offset >= frames || offset + duration <= 0) continue;
			const left = Math.sqrt(1-pan), right = Math.sqrt(1+pan);
			const decay = short ? 6400 : skin === 'drum' ? 12000 : 2200;
			for (let j=Math.max(0,-offset); j<Math.min(duration,frames-offset); j++) {
				const i = 2*(offset+j);
				const dry = 1 - (short ? .28 : skin==='drum' ? .36 : .23)*strength*Math.min(1,j/64)*Math.max(0,1-j/decay)**2;
				const weight=short ? .86*Math.min(1,j/140)*(1-j/duration)**2 : skin==='drum' ? .72 : .24;
				const wet = clip[j]*strength*weight;
				pcm[i] = Math.max(-1, Math.min(1, pcm[i]*dry + wet*left));
				pcm[i+1] = Math.max(-1, Math.min(1, pcm[i+1]*dry + wet*right));
			}
		}
	};
}
