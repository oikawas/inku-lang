import test from 'node:test';
import assert from 'node:assert/strict';
import { hollowRound, inherit, openRounds, repeatedDiscs, roundForm } from './museumRounds';

const canvas=[1,1];
type Options={at?:number;opacity?:number;clipped?:boolean;width?:number};
function round(sourceIndex:number,diameter:number,filled:boolean,{at=0,opacity=1,clipped=false,width=4}:Options={}){
	const r=diameter/2,outline=new Float32Array(128),positions=new Float32Array(192);
	for(let i=0;i<64;i++){
		const a=i/32*Math.PI;
		outline.set([at+r*Math.cos(a),r*Math.sin(a)],2*i);
		positions.set([at+r*Math.cos(a),r*Math.sin(a),0],3*i);
	}
	return {sourceIndex,role:'object',primitive:'circle',filled,color:'#102030',opacity,layerZ:.2,
		positions,normals:positions,indices:null,...(filled?{}:{outline}),
		appearance:{svg:(clipped?'<clipPath id="appearance-clip-0"/>':'')+`<ellipse stroke-width="${width}"/>`}};
}
function sheet(mesh:ReturnType<typeof round>){return {source:mesh.sourceIndex,mesh,voices:[] as number[]};}

test('one to thirty firm circles become wire globes, faint or crowded ones rings',()=>{
	assert.equal(roundForm([.8,.1]),'wire');
	assert.equal(roundForm(Array(30).fill(1)),'wire');
	assert.equal(roundForm(Array(31).fill(1)),'ring');
	assert.equal(roundForm([.79,.5]),'ring');
});

test('a tube follows the outline, faces outward and leaves the scene as given',()=>{
	const mesh=round(0,.5,false),before=mesh.positions;
	const ring=openRounds([{...mesh,opacity:.5}],canvas).meshes[0];
	const wire=openRounds([mesh],canvas).meshes[0];
	assert.ok(wire.positions.length>ring.positions.length && mesh.positions===before);
	assert.ok(!('axis' in ring) || !ring.axis);
	const p=ring.positions,n=ring.normals,index=ring.indices!;
	for(let i=0;i<p.length;i+=3) // a half width of 4/2000 around the painted line
		assert.ok(Math.abs(Math.hypot(Math.hypot(p[i],p[i+1])-.25,p[i+2])-.002)<1e-4);
	assert.ok(Math.max(...wire.positions.filter((_,i)=>i%3===2))>.24);
	for(const {positions:p,normals:n,indices} of [ring,wire]) for(let i=0;i<indices!.length;i+=3){
		const at=(k:number)=>[0,1,2].map(j=>p[3*indices![i+k]+j]);
		const [a,b,c]=[at(0),at(1),at(2)],u=b.map((v,j)=>v-a[j]),v=c.map((w,j)=>w-a[j]);
		const face=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
		assert.ok(face.reduce((sum,f,j)=>sum+f*n[3*indices![i]+j],0)>0);
	}
	assert.equal(n.length,p.length);
	assert.ok(index.every(i=>i<p.length/3));
});

test('a line too thin to see gets a minimum width, a tiny round never closes up',()=>{
	const top=(mesh:{positions:Float32Array})=>Math.max(...mesh.positions.filter((_,i)=>i%3===2));
	assert.ok(Math.abs(top(hollowRound(round(0,.5,false,{width:.5}),'ring',1))-.0015)<1e-6);
	assert.ok(Math.abs(top(hollowRound(round(0,.01,false,{width:9}),'ring',1))-.001)<1e-6);
});

test('a clipped round keeps its solid and has no part in the choice',()=>{
	const cut=round(0,.5,false,{clipped:true});
	const {meshes}=openRounds([cut,round(1,.5,false,{opacity:.5})],canvas);
	assert.equal(meshes[0],cut);
	assert.equal(meshes[1].primitive,'ring');
	assert.equal(meshes[1].indices!.length,64*8*6);
});

test('discs under a round go only when the largest is a main figure',()=>{
	const main=[round(0,.7,true),round(1,.7,false),round(2,.2,true,{at:.3}),round(3,.2,false,{at:.3})];
	assert.deepEqual(repeatedDiscs(main,1).map(f=>[f.disc.sourceIndex,f.onto.sourceIndex]),[[0,1],[2,3]]);
	// A moon with its halo.
	assert.deepEqual(repeatedDiscs(main.slice(2),1),[]);
	// Neither a disc elsewhere, one of another size nor a square.
	assert.deepEqual(repeatedDiscs([round(0,.7,true,{at:.03}),round(1,.7,false)],1),[]);
	assert.deepEqual(repeatedDiscs([round(0,.65,true),round(1,.7,false)],1),[]);
	assert.deepEqual(repeatedDiscs([{...round(0,.7,true),primitive:'square'},round(1,.7,false)],1),[]);
});

test('a missing disc hands over its voice only when nothing else carries it',()=>{
	const {meshes,folded}=openRounds([round(0,.7,true),round(1,.7,false)],canvas);
	const sheets=meshes.map(sheet);
	inherit(sheets,folded);
	assert.deepEqual(sheets.map(s=>[s.source,s.voices]),[[1,[0]]]);
	const pair=openRounds([round(0,.7,true),round(0,.05,true,{at:.4}),round(1,.7,false)],canvas);
	const kept=pair.meshes.map(sheet);
	inherit(kept,pair.folded);
	assert.ok(kept.length===2 && kept.every(s=>!s.voices.length));
});
