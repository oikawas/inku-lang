import type { MuseumStyle } from './museumStyle';

type Cue = {at:number; span:number; weight:number; kind:number; sign:number};
type Line = {
	role:string; gain_cdb:number; origin:{instruction_index:number|null};
	window:[number,number]; events:{at:number;dur:number;degree:number;velocity_milli:number}[];
};

type Gesture={x:number;y:number;z:number;angle:number;scale:number;opacity:number};
/** Past this share of the paper's sides a mark is too large to turn on the spot. */
const LARGE=.4;
export const mayTurn=(w:number,h:number)=>Math.max(w,h)<=LARGE;

/** A large mark makes a smaller gesture. It turns all the way or not at all. */
export function soften(path:Gesture|undefined,calm:number,turns:boolean):Gesture|undefined {
	return path && {x:path.x*calm,y:path.y*calm,z:path.z*calm,angle:turns?path.angle:0,
		scale:1+(path.scale-1)*calm,opacity:1+(path.opacity-1)*calm};
}

type Turn={at:number;sign:number};
const RATE=48000;

/** Whole beats that one turn takes: never hurried, and slower in the quiet style. */
export function turnBeats(beat:number,style:MuseumStyle) {
	const [beats,seconds]=style==='quiet'?[4,3]:[3,2];
	return Math.max(beats,Math.ceil(seconds*RATE/beat-1e-6));
}

// One beat in four may start a turn. A turn always runs to its end, and is
// followed by twice its length without another, also across the loop seam.
// Within `still` samples of the seam the original shows, so nothing is turned.
function turnsOf(cues:Cue[],id:number,span:number,length:number,still:number) {
	const turns:Turn[]=[];
	for(const [i,c] of cues.entries()) {
		if((i+id+Math.floor(i/4))%4 || c.at<still) continue;
		if(still>0 && c.at+span>length-still) break;
		const last=turns.at(-1);
		if(last && c.at<last.at+3*span) continue;
		if(c.at+3*span>(turns[0]?.at??c.at)+length) break;
		turns.push({at:c.at,sign:c.sign});
	}
	return turns;
}

function turned(turns:Turn[],t:number,span:number,length:number) {
	for(const turn of turns) {
		const u=(t-turn.at+length)%length/span;
		if(u<1) return turn.sign*2*Math.PI*u*u*(3-2*u);
	}
	return 0;
}

export function movementTracks(score:{layers:Line[];cycle:{length_samples:number}}){
	const length=score.cycle.length_samples;
	const tracks=new Map<number,Cue[]>();
	for(const l of score.layers) {
		const id=l.origin.instruction_index;
		if(id==null || l.role==='Rest') continue;
		const cues=tracks.get(id)??[];
		tracks.set(id,cues);
		const [start,end]=l.window;
		const span=end>start?end-start:length-start+end;
		const gain=10**(l.gain_cdb/2000);
		for(const e of l.events) {
			const weight=gain*e.velocity_milli/1000;
			if(weight<.015 || !e.dur || (e.at+length-start)%length>=span) continue;
			const kind=l.role==='Pulse'?0:l.role==='Vocal'?2:l.role==='Ostinato'?1:3;
			cues.push({at:e.at,span:Math.max(12000,Math.min(36000,e.dur)),weight,
				kind,sign:(e.degree+id)%2?-1:1});
		}
	}
	for(const cues of tracks.values()) cues.sort((a,b)=>a.at-b.at);
	return tracks;
}

// Express the core's per-object pulse as a path. Compute from score time,
// never frame deltas: seeking and film export must land in the same place.
export function movement(text:string, style:MuseumStyle, still=0) {
	const score:{layers:Line[];cycle:{length_samples:number;beat_samples:number}}=JSON.parse(text);
	const length=score.cycle.length_samples;
	const tracks=movementTracks(score);
	const span=score.cycle.beat_samples*turnBeats(score.cycle.beat_samples,style);
	const turns=new Map([...tracks].map(([id,cues])=>[id,turnsOf(cues,id,span,length,still)]));
	const size=style==='quiet'?.65:style==='beat'?1:1.25;
	return (id:number,frame:number,energy:number)=>{
		const cues=tracks.get(id);
		if(!cues?.length) return;
		const t=frame%length;
		// The turn belongs to the score, not to the strength of the sound.
		const angle=turned(turns.get(id)!,t,span,length);
		const rest=angle?{x:0,y:0,z:0,angle,scale:1,opacity:1}:undefined;
		if(!energy) return rest;
		let lo=0,hi=cues.length;
		while(lo<hi) {
			const mid=(lo+hi)>>>1;
			if(cues[mid].at<=t) lo=mid+1;
			else hi=mid;
		}
		let x=0,y=0,z=0,total=0;
		let contraction=0,fade=0;
		for(let i=lo-1;i>=0 && t-cues[i].at<36000;i--) {
			const c=cues[i], u=(t-c.at)/c.span;
			if(u>=1) continue;
			const a=Math.PI*u, w=c.weight*Math.sin(a)**2;
			// Crossfade overlapping gestures, so a second hit cannot snap a
			// moving object to a new path. Melodies alternate on successive notes.
			const kind=c.kind===3?(i+id)%4:c.kind;
			const s=c.sign;
			if(kind===0) { // rebound
				y-=w*.105*Math.sin(1.55*a);
				z+=w*.12*Math.cos(a);
			} else if(kind===1) { // sweep
				x+=w*s*.11*Math.cos(a);
				y-=w*.04*Math.sin(a);
			} else if(kind===2) { // rising arc
				x+=w*s*.07*Math.sin(a);
				y-=w*.12*u;
				z+=w*.08*Math.sin(a);
			} else { // turn through depth
				x+=w*s*.075*Math.cos(2*a);
				y+=w*.06*Math.sin(2*a);
				z+=w*.1*Math.sin(a);
			}
			// Keep one unadorned beat in four. The accent and trajectory
			// cycles shift against each other after each group of four.
			const accent=(i+id+Math.floor(i/4))%4;
			const envelope=w*Math.sin(a)**2;
			if(accent===1) contraction+=envelope;
			if(accent===2) fade+=envelope;
			total+=w;
		}
		if(total<=0) return rest;
		const k=energy*size/total;
		const strength=Math.min(1,Math.sqrt(energy)*size*1.35)/total;
		const shrink=contraction*strength;
		return {x:x*k,y:y*k,z:z*k,angle,
			scale:(1+energy*.22)*(1-shrink)+.22*shrink,
			opacity:1-.92*fade*strength};
	};
}
