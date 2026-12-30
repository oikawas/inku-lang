// Plan once per mix. Sampling a planned track never advances the music.
import type { Member } from './museumBody';
import type { Cycle } from './museumStage';

type Note={at:number;weight:number};
export type Tracks=ReadonlyMap<number,readonly Note[]>;
type Timing={beat:number;start:number;returnAt:number;end:number};
type Point={x:number;y:number;z:number};
type Slide={at:number;span:number;delta:number[];reverse:boolean};
type Row={beads:Member[];home:number[];target:number[];moves:Slide[];gap:number;
	angle:number;notes:Note[];random:()=>number};
type Arc={at:number;span:number;origin:Point;tangent:Point;angle:number;end:Point};
type Ball={member:Member;home:Point;radius:number;size:number;notes:Note[];path:Arc[];random:()=>number};

function randomFor(index:number){
	let state=Math.imul(index+1,0x9e3779b1);
	return ()=>{
		state^=state<<13;
		state^=state>>>17;
		state^=state<<5;
		return (state>>>0)/2**32;
	};
}

function progress(u:number){
	if(u<=0) return 0;
	if(u>=1) return 1;
	const v=1-(1-u)**1.7;
	return v*v*(3-2*v);
}

function ranked(tracks:Tracks){
	const weights=[...tracks.values()].flat().map(n=>n.weight).sort((a,b)=>a-b);
	const ranks=new Map<number,number>();
	weights.forEach((w,i)=>{if(!ranks.has(w)) ranks.set(w,i/Math.max(1,weights.length-1));});
	return (id:number)=>(tracks.get(id)??[]).map(({at,weight})=>({at,weight:ranks.get(weight)!}));
}

function gather(members:(Member|undefined)[],sources:number[],tracks:Tracks){
	const notes=ranked(tracks);
	const groups=new Map<number,number[]>(),balls:Ball[]=[],bare:Note[]=[];
	members.forEach((m,i)=>{
		if(m?.kind==='bead' && m.line){
			const key=m.line.index;
			if(!groups.has(key)) groups.set(key,[]);
			groups.get(key)!.push(i);
		}
		if(m?.kind==='surface'){
			const home={x:m.x,y:m.y,z:m.depth},radius=Math.hypot(m.x,m.y,m.depth);
			balls.push({member:m,home,radius,size:m.rho*Math.exp(m.perspective*radius),
				notes:notes(sources[i]),path:[],random:randomFor(i)});
		}
	});
	// A stroke without beads can still cue an otherwise silent globe.
	members.forEach((m,i)=>{
		if(m?.kind==='line' && !groups.has(i)) bare.push(...notes(sources[i]));
	});
	const rows:Row[]=[];
	for(const [index,ids] of groups){
		const beads=ids.map(i=>members[i]!).sort((a,b)=>a.fraction!-b.fraction!);
		const home=beads.map(b=>b.fraction!);
		const {dx,dy}=beads[0].line!;
		const gap=Math.min(.6/beads.length,3*Math.max(...beads.map(b=>b.rho))/Math.hypot(dx,dy));
		const attacks=[...new Set([index,...ids].map(i=>sources[i]))].flatMap(notes);
		rows.push({beads,home,target:home,moves:[],gap,angle:(Math.atan2(dy,dx)+Math.PI)%Math.PI,
			notes:attacks.sort((a,b)=>a.at-b.at || b.weight-a.weight),random:randomFor(index)});
	}
	return {rows:rows.sort((a,b)=>a.angle-b.angle),balls,bare};
}

function destination(row:Row,amount:number){
	const {random,gap,target}=row,n=target.length,space=.94-gap*(n-1);
	let best=target,furthest=-1;
	for(let i=0;i<10;i++){
		const width=n===1?0:space*(.12+.88*Math.sqrt((i+random())/10));
		const margin=random()*.3,left=.03+(space-width)*(random()<.5?margin:1-margin);
		const gaps=Array.from({length:n-1},()=>.15+random()**2);
		const total=gaps.reduce((a,b)=>a+b,0);
		const next=[left];
		for(const g of gaps) next.push(next.at(-1)!+gap+g*width/total);
		const distance=next.reduce((sum,p,j)=>sum+Math.abs(p-target[j]),0);
		if(distance>furthest){furthest=distance;best=next;}
	}
	return target.map((x,i)=>x+amount*(best[i]-x));
}

function planRows(rows:Row[],clock:Timing){
	const {start,end,returnAt,beat}=clock;
	const calls=rows.flatMap((row,i)=>row.notes.filter(n=>n.at>=start && n.at<returnAt)
		.map(n=>({...n,i}))).sort((a,b)=>a.at-b.at);
	const heard:Note[]=[];
	const move=(r:Row,at:number,to:number[],weight:number)=>{
		const delta=to.map((p,j)=>p-r.target[j]);
		const seconds=(2.2+4*Math.max(...delta.map(Math.abs)))*(1.15-.35*weight);
		const duration=beat*Math.max(3,Math.round(seconds*48000/beat));
		const span=Math.min(duration,end-at-.9*beat);
		if(span<=0) return;
		r.moves.push({at,span,delta,reverse:delta.reduce((a,b)=>a+b,0)>0});
		r.target=to;
	};
	// Interleave echoes with the calls that actually started a move.
	const echoes:{at:number;row:Row;amount:number}[]=[];
	const playUntil=(time:number)=>{
		echoes.sort((a,b)=>a.at-b.at);
		while(echoes.length && echoes[0].at<=time){
			const {row,at,amount}=echoes.shift()!;
			if(at-(row.moves.at(-1)?.at??-Infinity)>2*beat)
				move(row,at,destination(row,amount),.3);
		}
	};
	for(const call of calls){
		const {i,at,weight}=call,r=rows[i];
		playUntil(at);
		if(at-(r.moves.at(-1)?.at??-Infinity)<=beat) continue;
		heard.push(call);
		const amount=.85+.15*weight;
		move(r,at,destination(r,amount),weight);
		for(let n=1;n<=Math.min(6,Math.floor(rows.length/2));n++){
			const when=at+n*beat/2;
			if(when>=returnAt) break;
			for(const step of [n,-n]){
				echoes.push({at:when,row:rows[(i+step+rows.length)%rows.length],amount:amount*.95**n});
				if(2*n===rows.length) break;
			}
		}
	}
	playUntil(returnAt);
	const slides=new Map<Member,(t:number)=>number>();
	for(const row of rows){
		if(!row.moves.length) continue;
		const earliest=Math.max(returnAt,row.moves.at(-1)!.at+beat);
		const last=end-4*beat;
		const at=row.notes.find(n=>n.at>=earliest && n.at<=last)?.at ??
			Math.ceil(earliest/beat)*beat+beat*Math.floor(row.random()*Math.max(0,(last-earliest)/beat));
		move(row,at,row.home,.3);
		const {moves,home}=row,n=home.length;
		// Later destinations cannot overtake earlier ones. Bound the stagger
		// by the preceding bead too, even on reversals with mixed directions.
		let sampled=-1;
		const positions=home.slice();
		const spacing=Math.min(row.gap,...home.slice(1).map((p,i)=>p-home[i]));
		row.beads.forEach((bead,i)=>slides.set(bead,t=>{
			if(t<=moves[0].at || t>=end) return 0;
			if(t!==sampled){
				sampled=t;
				for(let j=0;j<n;j++){
					let p=home[j],limit=1;
					for(const step of moves){
						const lag=.9*beat*(step.reverse?n-1-j:j)/Math.max(1,n-1);
						if(t<=step.at+lag) break;
						limit=Math.min(limit,progress((t-step.at-lag)/step.span));
						p+=limit*step.delta[j];
					}
					positions[j]=Math.max(j?positions[j-1]+spacing:0,Math.min(1-spacing*(n-1-j),p));
				}
			}
			return positions[i]-home[i];
		}));
	}
	return {slides,heard};
}

const dot=(a:Point,b:Point)=>a.x*b.x+a.y*b.y+a.z*b.z;
const distance2=(a:Point,b:Point)=>(a.x-b.x)**2+(a.y-b.y)**2+(a.z-b.z)**2;
const combine=(a:Point,b:Point,c:number,s:number)=>({x:c*a.x+s*b.x,y:c*a.y+s*b.y,z:c*a.z+s*b.z});
function cross(a:Point,b:Point):Point{
	return {x:a.y*b.z-a.z*b.y,y:a.z*b.x-a.x*b.z,z:a.x*b.y-a.y*b.x};
}
function scaled(p:Point,r:number){
	const f=r/Math.hypot(p.x,p.y,p.z);
	return {x:p.x*f,y:p.y*f,z:p.z*f};
}

function onArc(arc:Arc,t:number){
	if(t>=arc.at+arc.span) return arc.end;
	const angle=arc.angle*progress((t-arc.at)/arc.span);
	return combine(arc.origin,arc.tangent,Math.cos(angle),Math.sin(angle));
}
function position(ball:Ball,t:number){
	for(let i=ball.path.length-1;i>=0;i--){
		const a=ball.path[i];
		if(t>=a.at) return onArc(a,t);
	}
	return ball.home;
}
function available(ball:Ball){
	const a=ball.path.at(-1);
	return a?a.at+a.span:0;
}

function duration(angle:number,weight:number,beat:number){
	return beat*Math.max(2,Math.round((1.3+1.9*angle)*(1.15-.45*weight)*48000/beat));
}

// Compare squared clearances in units of the two apparent radii. Each
// candidate shares the same sample times, so project the neighbours once.
function clearance(balls:Ball[],ball:Ball,at:number,span:number){
	// Include the known starting point for the first chord.
	const samples=[0,.1,.2,.32,.47,.65,1,1.4].map(u=>{
		const time=at+span*u;
		return {time,others:balls.filter(b=>b!==ball).map(b=>({
			point:position(b,time),factor:1/(ball.size+b.size)**2
		}))};
	});
	return (arc:Arc,best:number)=>{
		let gap=Infinity;
		let prior=arc.origin;
		for(let i=1;i<samples.length;i++){
			const {time,others}=samples[i], point=onArc(arc,time);
			for(let j=0;j<others.length;j++){
				const peer=others[j].point;
				let d=distance2(point,peer);
				// A crossing can fall between samples. Check the closest
				// approach along the relative chord as well.
				if(d<ball.radius**2){
					const prev=samples[i-1].others[j].point;
					const x=prior.x-prev.x,y=prior.y-prev.y,z=prior.z-prev.z;
					const dx=point.x-peer.x-x,dy=point.y-peer.y-y,dz=point.z-peer.z-z;
					const u=-(x*dx+y*dy+z*dz)/(dx*dx+dy*dy+dz*dz);
					if(u>0 && u<1) d=(x+u*dx)**2+(y+u*dy)**2+(z+u*dz)**2;
				}
				gap=Math.min(gap,d*others[j].factor);
				if(gap<=best) return gap;
			}
			prior=point;
		}
		return gap;
	};
}

function axes(origin:Point,radius:number){
	const axis=Math.abs(origin.y)<.9*radius?{x:0,y:1,z:0}:{x:1,y:0,z:0};
	const a=scaled(cross(origin,axis),radius);
	return [a,scaled(cross(origin,a),radius)];
}

function depart(balls:Ball[],ball:Ball,clock:Timing,at:number,angle:number,w:number){
	const origin=position(ball,at),span=duration(angle,w,clock.beat);
	if(at+span>clock.end-2*clock.beat) return;
	const [a,b]=axes(origin,ball.radius);
	const score=clearance(balls,ball,at,span);
	let best=-1,choice:Arc|undefined;
	const offset=ball.random();
	for(let i=0;i<20;i++){
		const direction=(offset+i/20)*2*Math.PI;
		const tangent=combine(a,b,Math.cos(direction),Math.sin(direction));
		const end=combine(origin,tangent,Math.cos(angle),Math.sin(angle));
		const arc={origin,tangent,end,angle,at,span};
		const gap=score(arc,best);
		if(gap>best){best=gap;choice=arc;}
	}
	if(choice) ball.path.push(choice);
}

function returnHome(balls:Ball[],ball:Ball,clock:Timing){
	if(!ball.path.length) return;
	const {beat,returnAt,end}=clock;
	const origin=ball.path.at(-1)!.end;
	const cos=Math.min(1,Math.max(-1,dot(origin,ball.home)/ball.radius**2));
	const angle=Math.acos(cos);
	const tangent=Math.abs(cos)>.999999999?axes(origin,ball.radius)[0]:
		scaled(combine(ball.home,origin,1,-cos),ball.radius);
	const first=Math.max(returnAt,available(ball));
	const span=Math.min(duration(angle,.3,beat),end-first);
	const times=ball.notes.filter(n=>n.at>=first && n.at+span<=end).map(n=>n.at);
	for(let at=Math.ceil(first/beat)*beat;at+span<=end;at+=beat) times.push(at);
	if(!times.length) times.push(first);
	let best=-1,choice:Arc|undefined;
	const offset=Math.floor(ball.random()*times.length);
	for(let i=0;i<times.length;i++){
		const at=times[(i+offset)%times.length];
		const arc={at,span,angle,origin,tangent,end:ball.home};
		const score=clearance(balls,ball,at,span)(arc,best);
		if(score>best){choice=arc;best=score;}
	}
	if(choice) ball.path.push(choice);
}

function planSurface(balls:Ball[],clock:Timing,heard:Note[]){
	const {start,returnAt,beat}=clock;
	const pulses=balls.flatMap(ball=>ball.notes.map(note=>({...note,ball})));
	if(!pulses.length && balls.length){
		for(const {at,weight} of heard){
			const when=at+beat/2;
			if(when>=returnAt) break;
			const free=balls.filter(b=>available(b)<=when);
			if(!free.length) continue;
			const ball=free[Math.floor(balls[0].random()*free.length)];
			depart(balls,ball,clock,when,.35+.6*weight,.4);
		}
	}
	const echoes:typeof pulses=[];
	const playUntil=(time:number)=>{
		echoes.sort((a,b)=>a.at-b.at);
		while(echoes.length && echoes[0].at<=time){
			const {ball,weight,at}=echoes.shift()!;
			if(available(ball)>at || ball.notes.some(n=>n.at>=at && n.at<=at+4*beat)) continue;
			depart(balls,ball,clock,at,1.4*(.5+weight)*(.7+.6*ball.random()),weight*.6);
		}
	};
	for(const {at,weight,ball} of pulses.sort((a,b)=>a.at-b.at)){
		if(at<start || at>=returnAt) continue;
		playUntil(at);
		if(available(ball)>at) continue;
		const power=.8+.2*weight,origin=position(ball,at);
		depart(balls,ball,clock,at,.4+1.5*power*(.7+.3*ball.random()),weight);
		const neighbours=balls.filter(b=>b!==ball).map(b=>({b,gap:distance2(origin,position(b,at))}));
		neighbours.sort((a,b)=>a.gap-b.gap).slice(0,16).forEach(({b},k)=>{
			const when=at+(.5+.5*Math.floor(k/2))*beat;
			if(when<returnAt) echoes.push({at:when,ball:b,weight:power*(1-.5*k/16)});
		});
	}
	playUntil(returnAt);
	const arcs=new Map<Member,(t:number)=>Point>();
	for(const ball of balls){
		returnHome(balls,ball,clock);
		arcs.set(ball.member,t=>position(ball,t));
	}
	return arcs;
}

export function songPaths(cycle:Cycle,members:(Member|undefined)[],sources:number[],tracks:Tracks,still:number){
	const {beat_samples:beat,length_samples:length,beats_per_bar:meter}=cycle;
	const end=length-still;
	const clock={beat,start:still,end,returnAt:end-6*beat*meter};
	const {rows,balls,bare}=gather(members,sources,tracks);
	const {slides,heard}=planRows(rows,clock);
	if(bare.length){
		heard.push(...bare.filter(n=>n.at>=still && n.at<clock.returnAt));
		heard.sort((a,b)=>a.at-b.at);
	}
	return {slides,arcs:planSurface(balls,clock,heard)};
}
