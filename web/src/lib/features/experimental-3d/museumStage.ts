// Broad movements that belong to a whole work, on top of each voice's own
// gesture. Everything follows from the sample position in the score, so
// seeking, the loop seam and film export all land in the same place.

export type Gesture={x:number;y:number;z:number;angle:number;scale:number;glow:number};
/** `yaw` is added to the viewpoint in degrees. Lengths are in widths of the room. */
export type Stage={yaw(frame:number):number;at(order:number,frame:number):Gesture|undefined};
export type Cycle={bars:number;beats_per_bar:number;beat_samples:number;length_samples:number};
export type Piece={
	source:number; w:number; h:number;
	mesh:{axis?:Float32Array;positions:Float32Array;layerZ:number}|null;
};
type Instruction={arrangement?:unknown};
export type Movement='wave'|'scatter'|'block';

const second=48000;
function smooth(x:number){
	x=Math.min(1,Math.max(0,x));
	return x*x*x*(x*(6*x-15)+10);
}
function hash(a:number,b=0){
	let x=Math.imul(a+1,0x9E3779B1)^Math.imul(b+7,0x85EBCA6B);
	x=Math.imul(x^x>>>15,0x2C1B3C6D);
	x=Math.imul(x^x>>>12,0x297A2D39);
	return ((x^x>>>15)>>>0)/2**32;
}

/** How an instruction places its marks. Older works have no such record. */
function placing(instruction:Instruction|undefined){
	const a=instruction?.arrangement as {type?:unknown;resolved?:{recipe?:{kind?:unknown}}}|null|undefined;
	const kind=a?.resolved?.recipe?.kind??a?.type;
	return typeof kind==='string'?kind:null;
}

const small=(p:Piece)=>!!p.mesh && p.w*p.h<.04;

/** Which movement suits the making of a work, if any. */
export function chooseMovement(pieces:Piece[],instructions:Instruction[]):Movement|null {
	if(!instructions.some(placing)) return null;
	const marks=pieces.filter(p=>p.mesh);
	if(!marks.length) return null;
	if(marks.filter(p=>p.mesh!.axis).length>=.8*marks.length) return 'wave';
	if(marks.filter(small).length<20) return null;
	const counts=new Map<number,number>();
	for(const p of marks) counts.set(p.source,(counts.get(p.source)??0)+1);
	let scattered=0,placed=0;
	for(const [source,n] of counts){
		const kind=placing(instructions[source]);
		if(n<2 || !kind) continue;
		if(kind.startsWith('scatter')) scattered+=n;
		else placed+=n;
	}
	if(!scattered && !placed) return null;
	return scattered>=placed?'scatter':'block';
}

/** The first wanted number of bars that divides the cycle, else the whole cycle.
 * Counted in bars, so a phrase starts on a bar line in any metre. */
export function phrase(c:Cycle,wanted:number[]){
	const bars=wanted.find(n=>c.bars%n===0)??c.bars;
	return {length:c.length_samples*bars/c.bars,count:c.bars/bars,beats:bars*c.beats_per_bar};
}

/** Where a returning phrase holds the viewpoint still. */
export function findHolds(view:(frame:number)=>{open:number;yaw:number;blend:number},length:number){
	const step=second/20,holds:[number,number][]=[];
	let last=view(0);
	for(let frame=step;frame<length;frame+=step){
		const next=view(frame);
		if(next.open>0 && last.open>0 && next.yaw===last.yaw && next.blend===last.blend){
			// The change lies somewhere inside the neighbouring steps.
			const previous=holds.at(-1);
			if(previous && previous[1]>=frame-step) previous[1]=frame+step;
			else holds.push([frame-2*step,frame+step]);
		}
		last=next;
	}
	return holds;
}

/** 0 while the viewpoint is held, 1 away from it. */
export function freedom(holds:[number,number][],frame:number){
	let free=1;
	for(const [start,end] of holds)
		free=Math.min(free,smooth(Math.max(start-frame,frame-end)/(1.5*second)));
	return free;
}

/** A crest runs along the lines in the order they were drawn, faster and
 * faster, until every line springs at the head of the next phrase. */
function wave(pieces:Piece[],cycle:Cycle,holds:[number,number][]):Stage {
	const lines=pieces.flatMap((p,i)=>p.mesh?.axis?[i]:[]);
	const place=new Map(lines.map((order,k)=>[order,k/lines.length]));
	const long=new Set(lines.filter(i=>Math.max(pieces[i].w,pieces[i].h)>.45));
	const {length,count}=phrase(cycle,[4,3,5,2]);
	return {
		yaw(frame){
			const f=frame%cycle.length_samples,u=f%length/length;
			return -38*(u-u**3)*freedom(holds,f);
		},
		at(order,frame){
			const along=place.get(order);
			if(along===undefined) return;
			const t=frame%length,u=t/length,turn=Math.floor(frame/length)%count;
			const front=5*u**2.3;
			let distance=front-along;
			distance-=Math.round(distance);
			// The first crest enters at the first line, not also at the last.
			if(front<.5 && distance<-front) distance=-1;
			const height=(.35+.65*u)*smooth(u*12)*(1-smooth((u-.965)/.035));
			const crest=height*Math.exp(-((distance/.075)**2));
			const s=t/second,spring=(1-Math.exp(-s/.035))*Math.exp(-s/.42);
			const away=2*Math.PI*hash(order,turn),whole=long.has(order);
			return {
				x:.05*spring*Math.cos(away),
				y:.05*spring*Math.sin(away)-.085*crest,
				z:.36*crest+.26*spring*(hash(order,turn+99)*2-1),
				angle:whole?0:1.1*crest*Math.sin(distance/.075)+.9*spring*(hash(order,5)-.5),
				scale:1+(whole?.1:1.3)*crest+.35*spring,
				glow:1.2*crest+.6*spring
			};
		}
	};
}

/** Gather small marks that overlap, so a figure made of several stays whole.
 * Compare the solids: a picture's frame also holds the margin of the brush. */
export function clusters(pieces:Piece[]){
	const ids=pieces.flatMap((p,i)=>small(p)?[i]:[]);
	const parent=new Map(ids.map(i=>[i,i])),size=new Map(ids.map(i=>[i,1]));
	const root=(i:number)=>{
		while(parent.get(i)!==i) i=parent.get(i)!;
		return i;
	};
	const boxes=new Map(ids.map(i=>{
		const p=pieces[i].mesh!.positions;
		let left=Infinity,right=-Infinity,low=Infinity,high=-Infinity;
		for(let k=0;k<p.length;k+=3){
			left=Math.min(left,p[k]); right=Math.max(right,p[k]);
			low=Math.min(low,p[k+1]); high=Math.max(high,p[k+1]);
		}
		return [i,{left,right,low,high,area:(right-left)*(high-low)}];
	}));
	for(const [k,i] of ids.entries()) for(const j of ids.slice(k+1)){
		const a=boxes.get(i)!,b=boxes.get(j)!;
		const w=Math.min(a.right,b.right)-Math.max(a.left,b.left),h=Math.min(a.high,b.high)-Math.max(a.low,b.low);
		if(w<=0 || h<=0 || w*h<.25*Math.min(a.area,b.area)) continue;
		const to=root(i),from=root(j),total=size.get(to)!+size.get(from)!;
		if(to===from || total>24) continue;
		parent.set(from,to);
		size.set(to,total);
	}
	return new Map(ids.map(i=>[i,root(i)]));
}

/** Units trade places in depth. `block` moves the marks of one instruction
 * together. `scatter` breaks the order for one phrase and restores it in the next. */
function exchange(pieces:Piece[],short:number,cycle:Cycle,kind:'scatter'|'block'):Stage {
	const unit=new Map([...clusters(pieces)].map(([order,group])=>[order,kind==='block'?pieces[order].source:group]));
	const ids=[...new Set(unit.values())].sort((a,b)=>a-b),index=new Map(ids.map((id,k)=>[id,k]));
	const home=ids.map(()=>0),members=ids.map(()=>0);
	for(const [order,id] of unit){
		home[index.get(id)!]+=pieces[order].mesh!.layerZ/short;
		members[index.get(id)!]++;
	}
	for(const k of home.keys()) home[k]/=members[k];
	const slots=[...home].sort((a,b)=>a-b);
	const {length,count,beats}=phrase(cycle,[2,4,3,5]);
	const plans=new Map<number,number[]>();
	function depths(turn:number){
		turn%=count;
		if(kind==='scatter' && turn%2===0) return home;
		let plan=plans.get(turn);
		if(!plan){
			plan=[...home];
			const mixed=ids.map((_,k)=>k).sort((a,b)=>hash(a,turn)-hash(b,turn));
			for(const [rank,k] of mixed.entries()) plan[k]=slots[rank];
			plans.set(turn,plan);
		}
		return plan;
	}
	const reach=kind==='block'?.09:.05,travel=Math.min(2.5,beats);
	return {yaw:()=>0,at(order,frame){
		const k=index.get(unit.get(order)??-1);
		if(k===undefined) return;
		const turn=Math.floor(frame/length)%count;
		// Each unit leaves on a beat of the first half and arrives in the phrase.
		const start=Math.floor(hash(k,turn+300)*Math.max(0,beats/2-1));
		const u=Math.min(1,Math.max(0,(frame%length/length*beats-start)/travel));
		const e=smooth(u**1.4),from=depths(turn)[k],to=depths(turn+1)[k];
		const arc=Math.sin(Math.PI*e),away=2*Math.PI*hash(k,turn+500);
		return {x:reach*arc*Math.cos(away),y:reach*arc*Math.sin(away),
			z:from+(to-from)*e-home[k],angle:0,scale:1+.25*arc,glow:.6*arc};
	}};
}

export function makeStage(kind:Movement,pieces:Piece[],short:number,cycle:Cycle,holds:[number,number][]):Stage {
	return kind==='wave'?wave(pieces,cycle,holds):exchange(pieces,short,cycle,kind);
}
