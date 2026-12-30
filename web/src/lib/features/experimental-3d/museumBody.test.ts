import test from 'node:test';
import assert from 'node:assert/strict';
import { bodyMotion, museumBody, perspective, sharedBodyMotion, tilted } from './museumBody';
import { exhibitionMix } from './museumStyle';
import { movementTracks } from './museumMovement';
import type { Movement } from './museumStage';

const canvas=[100,120];
const beat=24000;
const cycle={bars:24,beats_per_bar:4,beat_samples:beat,length_samples:96*beat};
const notes=(...times:number[])=>times.map(at=>({at:at*beat,weight:1}));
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

test('overlapping calls preserve bead order on diameters and one-sided segments throughout opening',t=>{
	let total=0,visible=0;
	for(const [i,axis] of [line(-20,-20,20,20),line(0,0,30,0)].entries()){
		const beads=[4,8,10,13,17].map(x=>shape(x,i?0:x));
		const body=arrange([axis,...beads,...dots])!,m=body.members;
		const move=bodyMotion(cycle,body,m.map((_,j)=>j),new Map([[1,notes(4,6,8,10,12)]]),beat);
		const l=m[1]!,{x,y,dx,dy}=l.line!;
		for(const open of [0,.2,.5,.8,1]) for(let frame=0;frame<cycle.length_samples;frame+=beat/8){
			const lean=move(l,frame,open,l.x,l.y).lean!;
			const a=tilted(x,y,0,lean),b=tilted(x+dx,y+dy,0,lean);
			close(norm(a),Math.hypot(x,y));close(norm(b),Math.hypot(x+dx,y+dy));
			assert.ok(norm(a)<=40 && norm(b)<=40);
			const dist=(u:typeof a,v:typeof a)=>Math.hypot(u.x-v.x,u.y-v.y,u.z-v.z);
			close(dist(a,b),Math.hypot(dx,dy));
			let previous=-1;
			for(const bead of m.slice(2,7)){
				assert.ok(bead);
				const p=move(bead,frame,open,bead.x,bead.y);
				close(dist(a,p)+dist(p,b),dist(a,b));
				assert.ok(dist(a,p)>previous);
				previous=dist(a,p);
				if(previous<=dist(a,b)*.914) visible++;
				total++;
			}
		}
	}
	t.diagnostic(`${visible}/${total} on the line at maximum pullback`);
});

test('six radial lines spread beyond the shallow tilt',()=>{
	const m=arrange([...Array.from({length:6},()=>line(-30,0,30,0)),...dots])!.members;
	const lines=m.slice(1,7).map(v=>v!.line!);
	assert.ok(lines.some(l=>Math.abs(l.lean.angle)>Math.PI*27/180));
	assert.ok(lines.every(l=>Math.abs(l.lean.angle)<=Math.PI*80/180));
});

test('the song keeps the sphere radius, returns before the seam and seeks identically in each mix',()=>{
	const body=arrange([line(-20,-20,20,20),shape(8,8),shape(10,0,10),...dots])!;
	const saved=structuredClone(body);
	for(const beat_samples of [24000,19200,16000]){
		const length_samples=96*beat_samples;
		const make=()=>bodyMotion({...cycle,beat_samples,length_samples},body,body.members.map((_,i)=>i),
			new Map([[1,notes(5,10,15)],[4,notes(8,14,26)]]),beat);
		const move=make(),again=make();
		for(const m of body.members){
			assert.ok(m);
			const at=(frame:number,open=1)=>move(m,frame,open,m.x,m.y);
			for(let f=0;f<length_samples;f+=17333){
				const original=at(f,0);
				close(original.x,m.x);close(original.y,m.y);close(original.z,0);
				close(original.lean?.angle??0,0);close(perspective(m,20,0),1);
				if(m.kind==='surface') close(norm(at(f)),40);
				assert.deepEqual(at(f),again(m,f,1,m.x,m.y));
			}
			assert.deepEqual(at(0),at(length_samples-beat));
			assert.deepEqual(at(0),at(length_samples));
		}
	}
	assert.deepEqual(body,saved);
});

test('a line or its single bead starts the slide on the attack and passes it to a silent sphere',()=>{
	const body=arrange([line(0,0,30,0),shape(7,0),...dots])!;
	const bead=body.members[2]!;
	for(const id of [1,2]){
		const move=bodyMotion(cycle,body,body.members.map((_,i)=>i),new Map([[id,notes(.5,4)]]),beat);
		const x=(t:number)=>move(bead,t*beat,1,7,0).x;
		close(x(4),7);
		assert.notEqual(x(4.01),7);
		const moved=(t:number)=>body.members.slice(3).filter(m=>m && Math.abs(move(m,t*beat,1,m.x,m.y).x-m.x)>1e-6);
		assert.equal(moved(4.5).length,0);
		assert.equal(moved(5).length,1);
	}
});

test('a ripple leaves an upcoming solo alone and reaches a free neighbour',()=>{
	const body=arrange(dots)!;
	const move=bodyMotion(cycle,body,body.members.map((_,i)=>i),new Map([[1,notes(4)],[2,notes(8)]]),beat);
	const at=(i:number,t:number)=>{
		const m=body.members[i]!;
		return move(m,t*beat,1,m.x,m.y);
	};
	assert.deepEqual(at(1,0),at(1,4));
	assert.notDeepEqual(at(1,0),at(1,4.01));
	assert.deepEqual(at(2,0),at(2,8));
	assert.notDeepEqual(at(2,0),at(2,8.01));
	assert.notDeepEqual(at(3,0),at(3,6));
});

test('silence and lines without balls leave the original positions alone',()=>{
	for(const body of [arrange(dots)!,arrange(Array.from({length:8},()=>line(-20,0,20,0)))!]){
		const move=bodyMotion(cycle,body,body.members.map((_,i)=>i),new Map(),beat);
		for(const m of body.members){
			assert.ok(m);
			assert.deepEqual(move(m,0,1,m.x,m.y),move(m,13*beat,1,m.x,m.y));
		}
	}
});

test('Quiet, Beat and Festival share the quiet bead and sphere paths at equal loop fractions',()=>{
	const body=arrange([line(0,0,30,0),shape(7,0),...dots])!;
	const sources=body.members.map((_,i)=>i);
	const original=JSON.stringify({cycle,layers:[1,4].map(id=>({
		origin:{instruction_index:id},role:'Pulse',voice_id:'membrane.low',gain_cdb:-1200,pan_milli:0,
		window:[0,cycle.length_samples],events:[4,12,20].map(t=>({at:t*beat,dur:beat,velocity_milli:700,degree:1}))
	}))});
	const quiet=JSON.parse(exhibitionMix(original,'quiet'));
	const still=57600;
	const before=bodyMotion(cycle,body,sources,movementTracks(quiet),still);
	const paths=sharedBodyMotion(quiet,body,sources,still);
	const lengths=new Set<number>();
	const moved=new Set<string>();
	for(const style of ['beat','quiet','festival'] as const){
		const length=JSON.parse(exhibitionMix(original,style)).cycle.length_samples;
		lengths.add(length);
		const at=paths(length);
		for(const m of body.members){
			assert.ok(m);
			assert.deepEqual(at(m,still,1,m.x,m.y),at(m,0,1,m.x,m.y));
			for(let f=0;f<cycle.length_samples;f+=17771){
				const p=at(m,f*length/cycle.length_samples,1,m.x,m.y);
				const q=before(m,f,1,m.x,m.y);
				if(style==='quiet') assert.deepEqual(p,q);
				close(p.x,q.x);close(p.y,q.y);close(p.z,q.z);
				if(Math.abs(p.x-m.x)>1e-6) moved.add(m.kind);
			}
		}
	}
	assert.equal(lengths.size,3);
	assert.ok(moved.has('bead') && moved.has('surface'));
});
