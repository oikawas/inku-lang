import type { ColourAudio } from '../onpu/player';
import type { MuseumStyle } from './museumStyle';
import { percussion } from './museumPercussion';

// All times refer to the synth's stereo 48 kHz stream, before device resampling.
const rate = 48000;
const rooms = {
	quiet:    { decay:2.45, size:1,    wet:.34, beats:.75, echo:.11, feedback:.21, tone:.64, attack:.36, cutoff:3900 },
	beat:     { decay:.82,  size:.62,  wet:.19, beats:.5,  echo:.14, feedback:.16, tone:.32, attack:.13, cutoff:5300 },
	festival: { decay:3.25, size:1.24, wet:.39, beats:.75, echo:.21, feedback:.38, tone:.52, attack:.28, cutoff:4400 }
};
const coefficient = (hz:number) => 1-Math.exp(-2*Math.PI*hz/rate);

// Smooth only the last part of the available headroom.
function ceiling(x:number) {
	return Math.abs(x)<.86 ? x : Math.sign(x)*(.86+.14*Math.tanh((Math.abs(x)-.86)/.14));
}

export function roomProcessor(style:MuseumStyle, beat:number, length:number):ColourAudio {
	const room=rooms[style];
	const delays=[1213,1451,1601,1867,2081,2333,2621,2939].map(n=>
		new Float32Array(Math.round(n*room.size)|1));
	const gains=delays.map(line=>10**(-3*line.length/(rate*room.decay)));
	const indices=new Uint32Array(8), damped=new Float64Array(8);
	const echo=new Float32Array(2*Math.max(1,Math.round(Math.min(rate*2,beat)*room.beats)));
	const highCut=coefficient(room.cutoff), bassCut=coefficient(200), treble=coefficient(1900);
	const rise=coefficient(16), release=coefficient(4);
	const wide=style==='festival';
	let head=0, expected=-1,repeatL=0,repeatR=0;
	let toneL=0,toneR=0,bassL=0,bassR=0,sendL=0,sendR=0,level=0;

	return (pcm,position)=>{
		if(position!==expected && expected!==-1) {
			// A seek must not replay a tail from the previous location.
			for(const line of delays) line.fill(0);
			indices.fill(0); damped.fill(0); echo.fill(0);
			head=repeatL=repeatR=toneL=toneR=bassL=bassR=sendL=sendR=level=0;
		}
		expected=(position+pcm.length/2)%length;
		for(let i=0;i<pcm.length;i+=2) {
			const l=pcm[i], r=pcm[i+1];
			// Linked transient attenuation keeps the stereo image stationary.
			const peak=Math.max(Math.abs(l),Math.abs(r));
			const trim=1-room.attack*Math.max(0,peak-level)/(.025+peak);
			level+=(peak-level)*(peak>level?rise:release);
			toneL+=treble*(l-toneL);
			toneR+=treble*(r-toneR);
			const dryL=(l+room.tone*(toneL-l))*trim;
			const dryR=(r+room.tone*(toneR-r))*trim;

			// Filter the return on every pass. Bass stays in the direct sound.
			const tapL=echo[head],tapR=echo[head+1];
			bassL+=bassCut*(dryL-bassL);
			bassR+=bassCut*(dryR-bassR);
			sendL+=highCut*(dryL-bassL-sendL);
			sendR+=highCut*(dryR-bassR-sendR);
			repeatL+=highCut*(tapR-repeatL);
			repeatR+=highCut*(tapL-repeatR);
			// For Festival inject the first reflection on just one side.
			echo[head]=(wide ? .5*(sendL+sendR) : sendL)+room.feedback*repeatL;
			echo[head+1]=(wide?0:sendR)+room.feedback*repeatR;
			head+=2;
			if(head===echo.length) head=0;

			// Eight differently sized paths. Householder reflection mixes their
			// energy without amplifying it. Each path decays by 60 dB in decay seconds.
			let sum=0;
			for(let j=0;j<8;j++) {
				damped[j]+=highCut*(delays[j][indices[j]]-damped[j]);
				sum+=damped[j];
			}
			const lateL=(damped[0]-damped[2]+damped[4]-damped[6])*.5;
			const lateR=(damped[1]-damped[3]+damped[5]-damped[7])*.5;
			for(let j=0;j<8;j++) {
				const line=delays[j], at=indices[j];
				const input=(j&1)?sendR:sendL;
				line[at]=((j&4)?-.5:.5)*input+gains[j]*(damped[j]-sum*.25);
				indices[j]=at+1===line.length?0:at+1;
			}
			pcm[i]=ceiling(dryL+room.echo*tapL+room.wet*lateL);
			pcm[i+1]=ceiling(dryR+room.echo*tapR+room.wet*lateR);
		}
	};
}

// Each performance (including an export or a crossfade target) owns its tails.
export async function exhibitionAudio(text:string,style:MuseumStyle):Promise<ColourAudio> {
	const {cycle}=JSON.parse(text);
	const strikes=await percussion(text);
	const space=roomProcessor(style,cycle.beat_samples,cycle.length_samples);
	return (pcm,position)=>{
		strikes?.(pcm,position);
		space(pcm,position);
	};
}
