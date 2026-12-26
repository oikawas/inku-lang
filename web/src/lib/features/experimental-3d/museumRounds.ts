import type { Solid } from './relief';

type V=[number,number,number];
type Mark=Solid & {
	sourceIndex:number; relatedSourceIndex?:number; role:string;
	outline?:Float32Array; appearance?:{svg:string};
};
/** A painted disc that is not shown, its voice and the round that takes it over. */
export type Folded={voice:number; onto:Solid};

/** The instruction a mark sounds with. A fill between a pair belongs to its related mark. */
export function voice(mark:Pick<Mark,'sourceIndex'|'relatedSourceIndex'|'role'>){
	return mark.role==='pair-fill'?mark.relatedSourceIndex??mark.sourceIndex:mark.sourceIndex;
}

// The outline ignores clipping, so a cut round keeps its solid. The exporter
// writes one numbered clip into the mark's own picture for every cut.
function cut(mark:Mark){return !!mark.appearance?.svg.includes('id="appearance-clip-0"');}
function hollow(mark:Mark){return !!mark.outline && !mark.filled && !cut(mark);}

/** A few firm circles describe globes. Faint guides and dense layers stay rings. */
export function roundForm(opacities:number[]):'ring'|'wire' {
	const firm=opacities.filter(o=>o>=.8).length;
	return firm>=1 && firm<=30?'wire':'ring';
}

function box(points:Float32Array,size:2|3){
	let left=Infinity,right=-Infinity,low=Infinity,high=-Infinity;
	for(let i=0;i<points.length;i+=size){
		left=Math.min(left,points[i]); right=Math.max(right,points[i]);
		low=Math.min(low,points[i+1]); high=Math.max(high,points[i+1]);
	}
	return [(left+right)/2,(low+high)/2,right-left,high-low];
}

/** Painted discs that repeat an unfilled round. Small ones (a moon, a sun)
 * stay solid. Once the largest is a main figure, none of them is shown. */
export function repeatedDiscs(meshes:Mark[],short:number){
	const rounds=meshes.filter(hollow).map(mark=>({mark,box:box(mark.outline!,2)}));
	const found:{disc:Mark;onto:Mark}[]=[];
	let largest=0;
	for(const disc of rounds.length?meshes:[]){
		if(!disc.filled || (disc.primitive!=='circle' && disc.primitive!=='ellipse')) continue;
		const own=box(disc.positions,3);
		if(own[2]<=.1*short) continue;
		let onto:Mark|undefined, nearest=.02*short;
		for(const round of rounds){
			const gap=Math.max(...round.box.map((v,i)=>Math.abs(v-own[i])));
			if(gap<nearest){nearest=gap;onto=round.mark;}
		}
		if(!onto) continue;
		found.push({disc,onto});
		largest=Math.max(largest,own[2]);
	}
	return largest>=.6*short?found:[];
}

type Loop={points:V[];radius:number;side:V};
const cross=(a:V,b:V):V=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
function unit(a:V):V {
	const n=Math.hypot(...a)||1;
	return [a[0]/n,a[1]/n,a[2]/n];
}

// Closed tubes. `side` is normal to the plane of each loop, so the section
// never twists on its way round.
function tubes(loops:Loop[]){
	const sides=8;
	const positions:number[]=[],normals:number[]=[],indices:number[]=[];
	for(const {points,radius,side} of loops){
		const n=points.length,first=positions.length/3,b=unit(side);
		for(let i=0;i<n;i++){
			const p=points[i],prev=points[(i+n-1)%n],next=points[(i+1)%n];
			const along=unit([next[0]-prev[0],next[1]-prev[1],next[2]-prev[2]]);
			const c=unit(cross(along,b));
			for(let j=0;j<sides;j++){
				const angle=2*Math.PI*j/sides,u=Math.cos(angle),v=Math.sin(angle);
				for(let k=0;k<3;k++){
					const d=c[k]*u+b[k]*v;
					positions.push(p[k]+d*radius);
					normals.push(d);
				}
			}
		}
		for(let i=0;i<n;i++) for(let j=0;j<sides;j++){
			const a=first+i*sides+j,b=first+i*sides+(j+1)%sides;
			const c=first+(i+1)%n*sides+j,d=first+(i+1)%n*sides+(j+1)%sides;
			indices.push(a,c,b,b,c,d);
		}
	}
	return {positions:new Float32Array(positions),normals:new Float32Array(normals),indices:new Uint32Array(indices)};
}

/** The painted outline as a tube. A wire globe adds three meridians and three
 * parallels, thinner, around the upright axis of the picture. */
export function hollowRound(mark:Mark,form:'ring'|'wire',short:number):Mark {
	const rim=mark.outline!,count=rim.length/2;
	const points=Array.from({length:count},(_,i):V=>[rim[2*i],rim[2*i+1],0]);
	const cx=points.reduce((sum,p)=>sum+p[0],0)/count,cy=points.reduce((sum,p)=>sum+p[1],0)/count;
	const half=(p:V)=>[p[0]-cx,p[1]-cy];
	const across=half(points[0]),up=half(points[count/4]);
	const depth=Math.min(Math.hypot(...across),Math.hypot(...up));
	// The width of the painted line, in thousandths of the canvas.
	const line=Number(/stroke-width="?([\d.]+)/.exec(mark.appearance?.svg??'')?.[1]??2);
	const radius=Math.min(Math.max(line,3)/2000*short,depth*.2);
	const loops:Loop[]=[{points,radius,side:[0,0,1]}];
	if(form==='wire'){
		const turn=(at:(angle:number)=>V)=>Array.from({length:48},(_,i):V=>{
			const [u,v,z]=at(i/48*2*Math.PI);
			return [cx+across[0]*u+up[0]*v,cy+across[1]*u+up[1]*v,z*depth];
		});
		for(const i of [1,2,3]){
			const c=Math.cos(i*Math.PI/4),s=Math.sin(i*Math.PI/4);
			loops.push({points:turn(a=>[Math.sin(a)*c,Math.cos(a),Math.sin(a)*s]),radius:radius*.6,side:[s,0,-c]});
		}
		for(const latitude of [-Math.PI/5,0,Math.PI/5]){
			const c=Math.cos(latitude),s=Math.sin(latitude);
			loops.push({points:turn(a=>[c*Math.cos(a),s,c*Math.sin(a)]),radius:radius*.6,side:[0,1,0]});
		}
	}
	return {...mark,...tubes(loops),axis:undefined,primitive:'ring',rim};
}

/** Show unfilled rounds as they are painted, not as glass balls. Returns new
 * meshes: the composer reads the scene it was given. */
export function openRounds<T extends Mark>(meshes:T[],canvas:readonly number[]){
	const short=Math.min(...canvas);
	const form=roundForm(meshes.filter(hollow).map(m=>m.opacity));
	const discs=new Map<Mark,Mark>(repeatedDiscs(meshes,short).map(({disc,onto})=>[disc,onto]));
	const shown=new Map<Mark,T>();
	for(const mesh of meshes) if(!discs.has(mesh))
		shown.set(mesh,hollow(mesh)?hollowRound(mesh,form,short) as T:mesh);
	const folded=[...discs].map(([disc,onto]):Folded=>({voice:voice(disc),onto:shown.get(onto)!}));
	return {meshes:[...shown.values()],opened:shown as ReadonlyMap<object,T>,folded};
}

/** Hand the voice of a missing disc to the round over it, but only when no
 * other mark of the same instruction is left to answer. */
export function inherit(sheets:{source:number;mesh:Solid|null;voices?:number[]}[],folded:Folded[]){
	const heard=new Set(sheets.map(s=>s.source));
	for(const {voice,onto} of folded){
		if(heard.has(voice)) continue;
		const heir=sheets.find(s=>s.mesh===onto);
		if(!heir) continue;
		heard.add(voice);
		(heir.voices??=[]).push(voice);
	}
}
