// What each mark is to the picture: part of the place it shows, or a thing in
// it. Pure arithmetic over the measurements of museumMeasure.ts.
import type { Solid } from './relief';

/** Marks are compared on this many cells along each side of the paper. */
export const GRID=64;
type Box=[number,number,number,number];
/** Lengths and places are in widths and heights of the paper, areas in papers. */
export type Look={
	/** Cells with paint, and cells the mark holds with its paint or its solid. */
	mask:Uint8Array; hold:Uint8Array;
	cover:number;
	/** The share of the painted cells that are more than half opaque. */
	firm:number;
	/** The painted share of the left, right, top and bottom edges. */
	edge:Box; acrossX:boolean; acrossY:boolean;
	/** How far the upper outline rises and falls. */
	relief:number;
	/** The solid seen from the front: on the paper, and its share outside it. */
	front:number; beyond:number;
	/** Mean paint under the solid; the same per face, relative to its colour. */
	filling:number; density:number;
	face:number;
	/** The share of a line's paint outside its tube. */
	spill:number;
	width:number;
	/** The widest gap left between the solid and an edge it almost reaches. */
	margin:number;
	/** Left, top, right, bottom. */
	box:Box;
	/** The middle of its solid and of its frame, and the heart of its paint. */
	mid:[number,number]; heart:[number,number];
	/** The solid's extent, and its reach from the picture plane, in the canvas
	 * units of its mesh. */
	size:[number,number,number]; reach:number;
};

/** `place` belongs to the exhibition space, `mass` is a large body in low relief,
 * `sheet` stands as painted, `solid` keeps its own thickness. */
export type Role='place'|'mass'|'sheet'|'solid'|'line';
export type PlaceKind='air'|'ground'|'across'|'upright'|'cut'|'laid'|'streak';
export type Part=Look & {
	order:number; source:number; role:Role;
	/** Which kind of place, for a mark that is one. */
	kind?:PlaceKind;
	/** An object's local drawing, which has no body to give up. */
	drawing?:boolean;
	area:number; primitive:string; color:string; filled:boolean; stroke:boolean; opacity:number;
};
export type RoleMark={source:number; mesh:Pick<Solid,'primitive'|'color'|'filled'|'opacity'|'axis'|'drawing'>|null};

function roleOf(p:Part):[Role,PlaceKind?] {
	const [left,right,top,bottom]=p.edge, [x0,y0,x1,y1]=p.box;
	if(!p.primitive) return ['place','air'];
	if(p.drawing) return ['sheet'];
	if(p.stroke) return p.acrossX && y1-y0<=.08?['place','streak']:['line'];
	if(p.area>=.5) return ['place','ground'];
	const mountain=p.relief>=.16 && bottom<.5 && top<.5 && left<.15 && right<.15 && y1<.97;
	// Cut by the lower edge, tall and dense: a torso, a monument, a near tree.
	const rising=p.filled && p.density>=.6 && y1>=.98 && x1-x0<.5 && y1-y0>=.35 && y1-y0>=x1-x0;
	if((mountain || rising) && p.area>=.08) return [p.filled?'mass':'sheet'];
	const aspect=p.size[0] && p.size[1]?p.size[0]/p.size[1]:1;
	if(p.primitive==='circle' && p.filled && p.opacity>=.6 && aspect>.8 && aspect<1.25 && p.density>=.5) return ['solid'];
	if(p.acrossX && p.area>=.015) return ['place','across'];
	if(p.acrossY && p.area>=.05) return ['place','upright'];
	const touch=Math.max(...p.edge);
	if(p.area>=(p.filled?.08:.01) && touch>=.04 && (p.beyond>=.12 || !p.filled)) return ['place','cut'];
	if(!p.filled) return ['sheet'];
	// Faint, or the thin figure of a brush: a solid would paint over its gaps.
	if(p.area>=.01?p.filling<.5*p.opacity:p.density<.5 && touch<.04) return ['sheet'];
	return [p.area>=.08?'mass':'solid'];
}

function nested(a:Part,b:Part){
	if(a===b || a.primitive!==b.primitive || (a.primitive==='line' && (a.stroke || b.stroke || !a.filled || !b.filled))) return false;
	if(Math.hypot(a.mid[0]-b.mid[0],a.mid[1]-b.mid[1])>=.03) return false;
	const [aw,ah]=a.size,[bw,bh]=b.size;
	if(!(aw*ah*bw*bh>0)) return false;
	const ratio=Math.abs(Math.log(aw/bw));
	return Math.abs(Math.log(aw/ah*bh/bw))<.08 && ratio>.02 && ratio<.6;
}

/** `rows`: instructions that set several marks out next to each other. */
export function assignRoles(marks:RoleMark[],looks:Look[],rows:Set<number>):Part[] {
	const parts=marks.map(({source,mesh},order):Part=>{
		const look=looks[order], stroke=!!mesh?.axis, filled=!!mesh?.filled;
		const part:Part={...look,order,source,role:'solid',stroke,filled,primitive:mesh?.primitive ?? '',color:mesh?.color ?? '',opacity:mesh?.opacity ?? 1,
			drawing:mesh?.drawing,area:Math.max(look.cover,filled && !stroke && !mesh?.drawing?look.front:0)};
		[part.role,part.kind]=roleOf(part);
		return part;
	});
	// Marks set out by one instruction are also seen as one surface.
	const laid=new Map<number,Part[]>();
	for(const p of parts) if(rows.has(p.source) && !p.drawing) laid.set(p.source,[...laid.get(p.source) ?? [],p]);
	for(const list of laid.values()){
		if(list.every(p=>p.role==='place') || list.some(p=>p.stroke)) continue;
		const cols=new Uint8Array(GRID);
		let held=0;
		for(let i=0;i<GRID*GRID;i++) if(list.some(p=>p.hold[i])){held++;cols[i%GRID]=1;}
		const wide=(cols[0] || cols[1]) && (cols[GRID-1] || cols[GRID-2]) && cols.reduce((a,b)=>a+b,0)>=.9*GRID;
		const share=held/GRID/GRID;
		if(share>=.5 || (wide && share>=.15)) for(const p of list){p.role='place';p.kind='laid';}
	}
	// One of several concentric shapes stays with the others.
	for(let again=true;again;){
		again=false;
		for(const p of parts){
			if(p.role!=='place' || p.kind==='air' || p.kind==='laid' || p.edge.reduce((a,b)=>a+b,0)>=2.2) continue;
			if(!parts.some(q=>q.role!=='place' && nested(p,q))) continue;
			p.role=p.filled?'mass':'sheet';
			p.kind=undefined;
			again=true;
		}
	}
	return parts;
}

export type Shown='solid'|'space';
/** Which way of showing suits a work: solids, unless they would break a picture
 * that has a place, a large body or a large faint face to keep. */
export function suitedView(parts:Part[],width:number):Shown {
	const large=(p:Part)=>!p.drawing && p.front>=.2;
	if(!parts.some(p=>p.role==='place' || p.role==='mass' ||
		(p.role==='sheet' && p.filled && !p.stroke && large(p)))) return 'solid';
	const broken=parts.some(p=>{
		if(p.kind==='laid') return true;
		if(!p.primitive || p.stroke || p.drawing) return false;
		return (
			// A broad face turns into a ball or a block.
			(large(p) && p.size[2]/width>=.1) ||
			(large(p) && p.filled && p.primitive==='square') ||
			// Only the frame is left of a painted face.
			(!p.filled && p.primitive!=='line' && p.cover>=.1 && p.front<.25*p.cover) ||
			// The gaps in a loose painting close up.
			(p.front>=.02 && p.opacity>=.2 && p.filling<.5*p.opacity)
		);
	});
	return broken?'space':'solid';
}
