import test from 'node:test';
import assert from 'node:assert/strict';
import { bodyMotion, museumBody, perspective, tilted } from './museumBody';
import type { Movement } from './museumStage';

const canvas=[100,120];
const cycle={bars:12,beats_per_bar:4,beat_samples:100,length_samples:4800};
const close=(a:number,b:number)=>assert.ok(Math.abs(a-b)<1e-6,`${a} != ${b}`);
const norm=({x,y,z}:{x:number;y:number;z:number})=>Math.hypot(x,y,z);
function shape(x:number,y:number,r=1,h=r){
	return {primitive:'circle',filled:true,positions:new Float32Array([x-r,-y-h,0,x+r,-y+h,0])};
}
function ring(r=40,wire=true,h=r){
	const positions=new Float32Array(wire?120:96);
	positions.set(shape(0,0,r,h).positions);
	return {primitive:'ring',filled:false,rim:new Float32Array(8),positions};
}
function line(a:number,b:number,c:number,d:number){
	return {...shape((a+c)/2,(b+d)/2,Math.abs(c-a)/2,Math.abs(d-b)/2),filled:false,
		primitive:'line',axis:new Float32Array([a,-b,0,0,c,-d,0,0])};
}
const dots=Array.from({length:8},(_,i)=>shape(5,i*6-21));
type Shape=Parameters<typeof museumBody>[0][number]['mesh'];
function arrange(items:Shape[],shell=ring(),movement:Movement|null=null){
	return museumBody([shell,...items].map(mesh=>({mesh})),canvas,new Set([shell]),movement);
}

test('only a large open circle containing enough marks takes over a solid view',()=>{
	assert.ok(arrange(dots));
	for(const shell of [ring(19),ring(56),ring(40,true,35),ring(35,true,40)]) assert.equal(arrange(dots,shell),undefined);
	assert.equal(museumBody([ring(),...dots].map(mesh=>({mesh})),canvas,new Set(),null),undefined);
	for(const movement of ['wave','scatter'] as const) assert.equal(arrange(dots,ring(),movement),undefined);
	for(const last of [ring(3),shape(43,0),shape(0,0,45)]) assert.equal(arrange([...dots.slice(1),last]),undefined);
	const outside=Array(3).fill(shape(90,0));
	assert.equal(arrange([...dots,...outside]),undefined);
	assert.equal(arrange([...dots,...outside.slice(1)],ring(),'block')!.members.at(-1),undefined);
});

test('the shell, axes, centre and beads take precedence over the two depth rules',()=>{
	const items=[line(-25,0,25,0),shape(0,0),ring(4),shape(8,0),shape(28,0),
		shape(10,8,8),shape(3,9,25),shape(0,32,8),...dots];
	const saved=structuredClone(items);
	const {members:m}=arrange(items)!;
	assert.deepEqual(m.slice(0,9).map(v=>v!.kind),['shell','line','flat','flat','bead','surface','inside','flat','inside']);
	close(m[5]!.depth,-Math.sqrt(40**2-28**2));
	close(m[6]!.depth,-Math.sqrt(32**2-10**2-8**2));
	close(m[8]!.depth,0);
	assert.ok(m.at(-1)!.depth>0);
	const flat=arrange(items,ring(40,false))!;
	assert.equal(flat.members[4]!.kind,'bead');
	assert.ok(flat.members.slice(5).every(m=>m!.kind==='flat'));
	assert.deepEqual(items,saved);
	close(perspective(m[5]!,10,1),Math.exp(.12));
	close(perspective(m[6]!,10,1),1);
	close(perspective(arrange(dots)!.members[1]!,10,1),Math.exp(.2));
});

test('a bead chooses the nearest finite segment and breaks ties in paint order',()=>{
	const m=arrange([line(-20,0,20,0),line(-20,.5,20,.5),shape(6,.25),shape(6,.45),shape(20.1,0),...dots])!.members;
	assert.equal(m[3]!.line?.index,1);
	assert.equal(m[4]!.line?.index,2);
	assert.equal(m[5]!.line,undefined);
});

test('line lengths and distances survive tilt and beads reflect about each segment midpoint',t=>{
	const lines=[line(-20,-20,20,20),line(0,0,30,0)];
	const move=bodyMotion(cycle);
	let total=0,visible=0;
	for(const [i,axis] of lines.entries()){
		const m=arrange([axis,i?shape(6,0):shape(8,8),...dots])!.members;
		const l=m[1]!,bead=m[2]!,{x,y,dx,dy}=l.line!;
		for(const open of [0,.2,.5,.8,1]) for(let frame=0;frame<=1600;frame+=20){
			const lean=move(l,frame,open,l.x,l.y).lean!;
			const a=tilted(x,y,0,lean),b=tilted(x+dx,y+dy,0,lean);
			const p=move(bead,frame,open,bead.x,bead.y);
			close(norm(a),Math.hypot(x,y));close(norm(b),Math.hypot(x+dx,y+dy));
			assert.ok(norm(a)<=40 && norm(b)<=40);
			const dist=(u:typeof a,v:typeof a)=>Math.hypot(u.x-v.x,u.y-v.y,u.z-v.z);
			close(dist(a,b),Math.hypot(dx,dy));
			close(dist(a,p)+dist(p,b),dist(a,b));
			if(frame===800 && open===1) close(dist(a,p),Math.hypot(x+dx-bead.x,y+dy-bead.y));
			if(dist(a,p)<=dist(a,b)*.914) visible++;
			total++;
		}
	}
	assert.equal(visible,total);
	t.diagnostic(`${visible}/${total} on the line even at maximum pullback`);
});

test('six radial lines spread beyond the shallow tilt and share the delay with their beads',()=>{
	const m=arrange([...Array.from({length:6},()=>line(-30,0,30,0)),...dots])!.members;
	const lines=m.slice(1,7).map(v=>v!.line!);
	assert.ok(lines.some(l=>Math.abs(l.lean.angle)>Math.PI*27/180));
	assert.ok(lines.every(l=>Math.abs(l.lean.angle)<=Math.PI*80/180));
	close(lines[5].delay,.18);
});

test('latitude motion stays on the sphere and rejoins at phrase and cycle boundaries in either mix',()=>{
	const {members}=arrange([line(-20,-20,20,20),shape(8,8),shape(10,0,10),...dots])!;
	for(const length_samples of [4800,7200]){
		const move=bodyMotion({...cycle,length_samples});
		for(const m of members){
			assert.ok(m);
			const at=(frame:number,open=1)=>move(m,frame,open,m.x,m.y);
			for(let f=0;f<length_samples;f+=37){
				const original=at(f,0);
				close(original.x,m.x);close(original.y,m.y);close(original.z,0);
				close(original.lean?.angle??0,0);close(perspective(m,20,0),1);
				if(m.kind==='surface') close(norm(at(f)),40);
			}
			assert.deepEqual(at(0),at(length_samples/3));
			assert.deepEqual(at(0),at(length_samples));
		}
	}
});
