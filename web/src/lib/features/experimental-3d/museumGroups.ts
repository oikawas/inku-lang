// Which marks move as one body, and where each stands. Marks that overlap or
// follow one another keep the spacing they were painted with, in paint order.
import { mayTurn } from './museumMovement';
import { GRID as N, type Part } from './museumRoles';

export type Instruction={arrangement?:unknown};
export type Layout={rows:Set<number>;scattered:Set<number>};

/** The instructions that set out several marks: side by side, or strewn. */
export function layoutOf(instructions:Instruction[],sources:number[]):Layout {
	const rows=new Set<number>(), scattered=new Set<number>(), counts=new Map<number,number>();
	for(const [source,{arrangement}] of instructions.entries()){
		const a=arrangement as {count?:number;resolved?:{recipe?:{kind?:unknown}}}|null|undefined;
		if(!(Number(a?.count)>1)) continue;
		const kind=a?.resolved?.recipe?.kind;
		(typeof kind==='string' && kind && !kind.startsWith('scatter')?rows:scattered).add(source);
	}
	for(const source of sources) counts.set(source,(counts.get(source) ?? 0)+1);
	// Several marks of one instruction without such a record are a tiling.
	for(const [source,n] of counts) if(source>=0 && n>1 && !scattered.has(source)) rows.add(source);
	return {rows,scattered};
}

const smooth=(a:number,b:number,x:number)=>{
	const t=Math.min(1,Math.max(0,(x-a)/(b-a)));
	return t*t*(3-2*t);
};
const area=(b:number[])=>(b[2]-b[0])*(b[3]-b[1]);
const around=(a:number[],b:number[])=>[Math.min(a[0],b[0]),Math.min(a[1],b[1]),Math.max(a[2],b[2]),Math.max(a[3],b[3])];

/** The group of every mark, -1 for a place, numbered in paint order. */
export function groupMarks(parts:Part[],{rows,scattered}:Layout){
	const parent=parts.map((_,i)=>i);
	const root=(i:number)=>{
		while(parent[i]!==i) i=parent[i]=parent[parent[i]];
		return i;
	};
	const held=parts.map(p=>p.hold.reduce((a,b)=>a+b,0));
	const boxes:number[][]=parts.map(p=>p.box), cells=[...held];
	const line=(i:number)=>parts[i].role==='line';
	const strewn=(i:number)=>scattered.has(parts[i].source);
	const loose=(i:number)=>strewn(i) && !line(i);
	const live=parts.flatMap((p,i)=>p.role==='place'?[]:[i]);
	function link(i:number,j:number){
		const a=root(i), b=root(j);
		if(a===b) return;
		boxes[b]=around(boxes[a],boxes[b]);
		cells[b]+=cells[a];
		parent[a]=b;
	}
	// Without a limit on the joint box, most pictures end up as one group.
	function join(i:number,j:number,always:boolean,room=.12,grow=1.6){
		const a=boxes[root(i)], b=boxes[root(j)];
		if(always || area(around(a,b))<=Math.max(room,grow*Math.max(area(a),area(b)))) link(i,j);
	}
	const alike=(p:Part,q:Part)=>p.primitive===q.primitive && (
		(Math.abs(p.size[0]-q.size[0])<=.1*p.size[0] && Math.abs(p.size[1]-q.size[1])<=.1*p.size[1]) ||
		// The same shape at another angle.
		(p.face>0 && Math.abs(p.face-q.face)<=.1*p.face));

	const first=new Map<number,number>();
	for(const i of live) if(rows.has(parts[i].source)){
		const lead=first.get(parts[i].source);
		if(lead===undefined) first.set(parts[i].source,i);
		else link(i,lead);
	}
	// What lies half on another mark belongs to it.
	const owner=new Int32Array(N*N).fill(-1), shallow:[number,number][]=[];
	for(const i of live){
		const on=new Map<number,number>(), hold=parts[i].hold;
		for(let k=0;k<N*N;k++) if(hold[k] && owner[k]>=0){
			const r=root(owner[k]);
			on.set(r,(on.get(r) ?? 0)+1);
		}
		const under=[...on].sort((a,b)=>b[1]-a[1]);
		if(loose(i)){
			if(under.length && under[0][1]>=.7*held[i]) link(i,under[0][0]);
			continue;
		}
		for(const [r,n] of under){
			if(n>=.5*Math.min(held[i],cells[r]) && !(line(i)!==line(r) && n<.5*held[i])) link(i,r);
			else shallow.push([i,r]);
		}
		for(let k=0;k<N*N;k++) if(hold[k]) owner[k]=i;
	}
	for(const [i,r] of shallow) join(i,r,line(i) && line(r),.2,2.2);
	// Lines that touch, or go on in the same colour, are always one.
	for(const far of [1,2,3]) for(let y=0;y<N;y++) for(let x=0;x<N;x++){
		const o=owner[y*N+x];
		if(o<0) continue;
		for(const [dx,dy] of [[1,0],[0,1],[1,1],[1,-1]]){
			const X=x+dx*far, Y=y+dy*far;
			if(X>=N || Y<0 || Y>=N) continue;
			const q=owner[Y*N+X];
			if(q<0 || root(q)===root(o)) continue;
			join(o,q,line(o) && line(q) && (far===1 || (far===2 && parts[o].color===parts[q].color)));
		}
	}
	// The same figure repeated close by is one pattern.
	for(let y=0;y<N;y++) for(let x=0;x<N;x++){
		const o=owner[y*N+x];
		if(o<0 || strewn(o)) continue;
		for(let Y=Math.max(0,y-5);Y<=Math.min(N-1,y+5);Y++) for(let X=x;X<=Math.min(N-1,x+5);X++){
			const q=owner[Y*N+X];
			if(q>=0 && q!==o && !strewn(q) && parts[o].color===parts[q].color && alike(parts[o],parts[q])) link(o,q);
		}
	}
	// Ticks and letters inside the box of a large group belong to it.
	const roots=[...new Set(live.map(root))].sort((a,b)=>area(boxes[a])-area(boxes[b]));
	const drifting=new Map<number,boolean>();
	for(const i of live) drifting.set(root(i),(drifting.get(root(i)) ?? true) && loose(i));
	for(const r of roots){
		if(drifting.get(r) || area(boxes[r])>.02) continue;
		for(const q of [...roots].reverse()){
			if(q===r || drifting.get(q) || root(q)===root(r) || area(boxes[q])<=area(boxes[r])) continue;
			const a=boxes[r], b=boxes[root(q)];
			const w=Math.min(a[2],b[2])-Math.max(a[0],b[0]), h=Math.min(a[3],b[3])-Math.max(a[1],b[1]);
			if(w<0 || h<0 || w*h<.9*area(a)) continue;
			link(r,q);
			break;
		}
	}
	const ids=new Map<number,number>(), groups=parts.map(()=>-1);
	for(const i of live){
		const r=root(i);
		if(!ids.has(r)) ids.set(r,ids.size);
		groups[i]=ids.get(r)!;
	}
	return groups;
}

/** Where one mark stands. Lengths are in widths of the paper unless noted. */
export type Stand={
	/** Shown as painted, without a body. */
	card:boolean;
	/** The centre of its group on the paper, and the depth of the group. */
	x:number; y:number; z:number;
	/** Its own height within the group. */
	rise:number;
	/** The factor on the thickness of its solid. */
	thin:number;
	/** The farthest it turns from the visitor in degrees; 0 to go all round. */
	limit:number;
	/** The share of its voice's gesture it makes, and whether it turns on the spot. */
	calm:number; turns:boolean;
	/** The share of the room beyond the paper it may use. */
	spread:number;
};

const quantile=(list:number[],q:number)=>list.sort((a,b)=>a-b)[Math.floor(q*(list.length-1))];

/** The height of a round body over its cells, 0 at the rim. Divided by the
 * spread of the cells, so that a tilted ellipse also ends at its rim. */
function dome(cells:number[]){
	let mx=0,my=0,xx=0,xy=0,yy=0;
	const n=cells.length || 1;
	for(const k of cells){mx+=k%N/n;my+=Math.floor(k/N)/n;}
	for(const k of cells){
		const x=k%N-mx,y=Math.floor(k/N)-my;
		xx+=x*x/n; xy+=x*y/n; yy+=y*y/n;
	}
	xx+=.1; yy+=.1;
	const det=xx*yy-xy*xy;
	return (k:number)=>{
		const x=k%N-mx,y=Math.floor(k/N)-my;
		return det>0?Math.sqrt(Math.max(0,1-(yy*x*x-2*xy*x*y+xx*y*y)/det/4)):1;
	};
}

/** `short`: the short side of the canvas in the units of its meshes. */
export function standMarks(parts:Part[],groups:number[],short:number):Stand[] {
	const cellsOf=(list:Uint8Array)=>{
		const cells:number[]=[];
		for(let k=0;k<N*N;k++) if(list[k]) cells.push(k);
		return cells;
	};
	const painted=parts.map(p=>cellsOf(p.mask));
	const half=parts.map(p=>p.reach/short);
	// Small paint on a large body is its pattern, not another body.
	const body=new Uint8Array(N*N);
	const stands=parts.map((p,i):Stand=>{
		const [x0,y0,x1,y1]=p.box, card=p.role==='sheet' || (p.role==='line' && p.spill>.3);
		let t=half[i];
		if(p.role==='solid' && p.width>0 && p.primitive!=='circle') t=Math.min(t,p.width/2);
		if(p.role==='mass') t=Math.min(t,.022);
		if(p.role==='solid' && painted[i].length && painted[i].filter(k=>body[k]).length>.7*painted[i].length) t=Math.min(t,.018);
		if(p.role==='mass' || (p.role==='sheet' && p.area>.06)) for(const k of painted[i]) body[k]=1;
		const thin=half[i]>0?t/half[i]:1, calm=1-.9*smooth(.012,.06,Math.max(p.area,.3*Math.max(x1-x0,y1-y0)**2));
		half[i]=card?.004:half[i]*thin;
		return {card,x:0,y:0,z:0,rise:0,thin,limit:0,calm,turns:false,spread:1};
	});
	const count=Math.max(-1,...groups)+1, members=Array.from({length:count},():number[]=>[]);
	for(const [i,g] of groups.entries()) if(g>=0) members[g].push(i);
	for(const [g,list] of members.entries()){
		const box=list.map(i=>parts[i].box as number[]).reduce(around);
		const size=Math.max(box[2]-box[0],box[3]-box[1]), many=list.length>1;
		if(many) for(const i of list) if(parts[i].role==='solid' && half[i]>.06){
			const t=.06+(half[i]-.06)*.35;
			stands[i].thin*=t/half[i];
			half[i]=t;
		}
		// Each mark is set on the face of what it covers; its back half sinks in.
		const height=new Float32Array(N*N), plane=new Float32Array(N*N).fill(-1);
		let top=0;
		for(const i of list){
			const p=parts[i], stand=stands[i], cells=painted[i].length?painted[i]:cellsOf(p.hold);
			const own=new Set(cells);
			const outline=stand.card && cells.length<.35*area(p.box)*N*N;
			const base=cells.length?quantile(cells.map(k=>height[k]),outline?.5:.95):0;
			let z=base>0?base+.004:0;
			if(z && (p.role==='line' || stand.card)){
				// Flat marks that only meet at their ends share a plane, so that a
				// curve made of several has no steps from the side.
				const on=cells.filter(k=>plane[k]>=0);
				if(on.length<.5*cells.length && on.every(k=>height[k]-plane[k]<=.01))
					z=on.map(k=>plane[k]).sort((a,b)=>a-b)[on.length>>1];
			}
			// A mark that lies on nothing takes the plane of its nearest neighbour.
			if(!z && many) for(let d=1;d<=5;d++){
				const near:number[]=[];
				for(const k of cells) for(let v=-d;v<=d;v++) for(let u=-d;u<=d;u+=Math.abs(v)===d?1:2*d){
					const x=k%N+u, y=Math.floor(k/N)+v, at=y*N+x;
					if(x>=0 && y>=0 && x<N && y<N && !own.has(at) && plane[at]>=0) near.push(plane[at]);
				}
				if(!near.length) continue;
				z=near.sort((a,b)=>a-b)[near.length>>1];
				break;
			}
			stand.rise=z;
			const over=!stand.card && /circle|ellipse/.test(p.primitive)?dome(cells):()=>1;
			for(const k of cells){
				plane[k]=z;
				height[k]=Math.max(height[k],z+half[i]*over(k));
			}
			top=Math.max(top,z+half[i]);
		}
		// Too deep a pile is pressed together, bodies and gaps alike.
		const most=Math.min(.6*size,.15,Math.max(.03,3*Math.max(...list.map(i=>half[i]))));
		const press=top>most?Math.max(.06,most/top):1;
		for(const i of list){
			const p=parts[i], stand=stands[i], [x0,y0,x1,y1]=p.box;
			stand.rise=(stand.rise-top/2)*press;
			if(many && !stand.card) stand.thin*=press;
			[stand.x,stand.y]=many?[(box[0]+box[2])/2,(box[1]+box[3])/2]:p.mid;
			if(count>1) stand.z=(g/(count-1)-.5)*.8*Math.min(1,(count-1)/6)*(1-.92*smooth(.12,.5,size));
			stand.spread=1-smooth(.15,.45,size);
			const small=p.role==='solid' && Math.max(x1-x0,y1-y0)<.12;
			stand.turns=(!many || small) && mayTurn(x1-x0,y1-y0);
			stand.limit=many || p.role==='mass' || stand.card?38:0;
		}
	}
	return stands;
}
