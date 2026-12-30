// Geometry is in the paper's units, with y down as in the vertex shader.
// Keep the mesh and the paint pivot untouched, including at the loop seam.
import { phrase, type Cycle, type Movement } from './museumStage';
import type { Solid } from './relief';
import type { Stand } from './museumGroups';

type Shape=Pick<Solid,'positions'|'rim'|'primitive'|'filled'|'axis'>;
type Point={x:number;y:number};
type Segment=Point & {dx:number;dy:number;index:number;delay:number;lean:Lean};
/** The direction to tip into depth and the angle in radians. */
export type Lean={u:number;v:number;angle:number};
type Member=Point & {
	kind:'shell'|'line'|'flat'|'bead'|'surface'|'inside';
	stand:Stand; depth:number; perspective:number;
	line?:Segment; travel?:Point; band?:number;
};
export type Body={members:(Member|undefined)[];wire:boolean};

function bounds(mesh:Shape,index:number){
	let left=Infinity,right=-Infinity,top=Infinity,bottom=-Infinity;
	const p=mesh.positions;
	for(let i=0;i<p.length;i+=3){
		left=Math.min(left,p[i]); right=Math.max(right,p[i]);
		top=Math.min(top,-p[i+1]); bottom=Math.max(bottom,-p[i+1]);
	}
	const w=right-left,h=bottom-top;
	return {mesh,index,x:(left+right)/2,y:(top+bottom)/2,w,h,rho:Math.max(w,h)/2};
}

// The axis repeats a point for every vertex around the tube, including caps.
function segment(axis:Float32Array,index:number):Segment {
	const x=axis[0],y=-axis[1];
	let dx=0,dy=0;
	for(let i=4;i<axis.length;i+=4){
		const a=axis[i]-x,b=-axis[i+1]-y;
		if(a*a+b*b>dx*dx+dy*dy){dx=a;dy=b;}
	}
	const length=Math.hypot(dx,dy)||1;
	return {x,y,dx,dy,index,delay:0,lean:{u:dx/length,v:dy/length,angle:0}};
}

function distance(p:Point,l:Segment){
	const x=p.x-l.x,y=p.y-l.y,n=l.dx*l.dx+l.dy*l.dy;
	const t=(x*l.dx+y*l.dy)/n;
	return t>=0 && t<=1?Math.hypot(x-t*l.dx,y-t*l.dy):Infinity;
}

// Adjacent latitude bands run in opposite directions. Never put a boundary
// through the vertical extent of a ball, even if this means fewer bands.
function latitudes(balls:{member:Member;rho:number}[],radius:number){
	balls.sort((a,b)=>a.member.y-a.rho-(b.member.y-b.rho));
	let edge=-Infinity,band=0;
	for(const {member,rho} of balls){
		if(member.y-rho>edge && member.y-radius*(2*(band+1)/7-1)>0 && band<6) band++;
		member.band=band%2?-1:1;
		edge=Math.max(edge,member.y+rho);
	}
}

export function museumBody(sheets:readonly {mesh:Shape|null}[],canvas:readonly number[],
	circles:ReadonlySet<Shape>,movement:Movement|null):Body|undefined {
	if(movement==='wave'||movement==='scatter'||!circles.size) return;
	const [w,h]=canvas,short=Math.min(w,h);
	const marks=sheets.flatMap(({mesh},i)=>mesh?[bounds(mesh,i)]:[]);
	const shell=marks.filter(m=>m.mesh.rim && circles.has(m.mesh)).sort((a,b)=>b.rho-a.rho)[0];
	if(!shell) return;
	const diameter=Math.min(shell.w,shell.h),aspect=shell.w/shell.h,R=diameter/2;
	if(diameter<.4*short || diameter>1.1*short || aspect<.9 || aspect>1.1) return;
	const radius=(m:Point)=>Math.hypot(m.x-shell.x,m.y-shell.y);
	const inside=marks.filter(m=>m!==shell && radius(m)<=1.05*R && m.rho<=1.1*R);
	if(inside.length+1<.8*marks.length ||
		inside.filter(m=>!m.mesh.rim || radius(m)>=.02*short).length<8) return;
	const wire=shell.mesh.positions.length>shell.mesh.rim!.length/2*8*3;
	const lines=inside.flatMap(m=>m.mesh.axis?[segment(m.mesh.axis,m.index)]:[]);
	const radial=lines.length>=6 && lines.filter(l=>distance(shell,l)<=.03*short).length>=.8*lines.length;
	for(const [i,l] of lines.entries()){
		const g=2*((.5+(i+1)*.618033988749895)%1)-1;
		l.lean.angle=radial?Math.asin(g*Math.sin(80*Math.PI/180)):27*Math.PI/180*2*l.lean.u*l.lean.v;
		l.delay=.18*i/Math.max(1,lines.length-1);
	}
	const members:Body['members']=Array(sheets.length).fill(undefined);
	const curved:Member[]=[],balls:{member:Member;rho:number}[]=[];
	const stand={x:.5+shell.x/w,y:.5+shell.y/h,z:0,card:false,rise:0,limit:0,thin:1,turns:false,spread:0};
	let lineIndex=0;
	for(const m of [shell,...inside]){
		const {mesh,rho}=m,small=rho<=.08*R,r=radius(m);
		const member:Member={kind:'flat',x:m.x-shell.x,y:m.y-shell.y,depth:0,
			perspective:small && mesh.filled?(lines.length?1.2:2)/short:0,
			stand:{...stand,calm:m===shell || mesh.axis ? .1 : .5}};
		members[m.index]=member;
		if(m===shell){member.kind='shell';continue;}
		if(mesh.axis){member.kind='line';member.line=lines[lineIndex++];continue;}
		if(r<.02*short) continue;
		if(small){
			let nearest=.006*short;
			for(const l of lines){
				const gap=distance(m,l);
				if(gap<nearest){nearest=gap;member.line=l;}
			}
			if(member.line){
				const l=member.line;
				member.kind='bead';
				member.travel={x:2*(l.x-m.x)+l.dx,y:2*(l.y-m.y)+l.dy};
				continue;
			}
		}
		if(!wire || rho>.6*R) continue;
		member.kind=small?'surface':'inside';
		member.depth=Math.sqrt(Math.max(0,(small?R:R-rho)**2-r*r));
		curved.push(member);
		if(small) balls.push({member,rho});
	}
	for(let i=0;i<Math.floor(curved.length/2);i++) curved[i].depth*=-1;
	latitudes(balls,R);
	return {members,wire};
}

/** Rotate about the in-plane perpendicular to (u,v). Also used by the light. */
export function tilted(x:number,y:number,z:number,{u,v,angle}:Lean){
	const along=x*u+y*v,c=Math.cos(angle),s=Math.sin(angle);
	const shift=along*(c-1)-z*s;
	return {x:x+u*shift,y:y+v*shift,z:along*s+z*c};
}

/** Evaluate the pivot, which may differ from the centre of the mesh's bounds. */
export function bodyMotion(cycle:Cycle){
	const {length}=phrase(cycle,[4,3,5,2]);
	return (m:Member,frame:number,open:number,x:number,y:number)=>{
		const t=frame%length/length;
		if(m.line){
			const {lean,delay}=m.line;
			if(m.travel){
				const u=Math.max(0,(t-delay)/(1-delay));
				const k=open*(1-Math.cos(2*Math.PI*u))/2;
				x+=k*m.travel.x; y+=k*m.travel.y;
			}
			const turn={...lean,angle:lean.angle*open};
			return {...tilted(x,y,0,turn),lean:m.kind==='line'?turn:undefined};
		}
		let z=m.depth;
		if(m.band){
			const a=m.band*Math.PI*2*t*t*(3-2*t),c=Math.cos(a),s=Math.sin(a);
			x+=open*(m.x*(c-1)+z*s);
			z=z*c-m.x*s;
		}
		return {x,y,z:z*open,lean:undefined};
	};
}

export function perspective(m:Member,depth:number,open:number){
	return Math.exp(m.perspective*depth*open);
}
