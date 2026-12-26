import test from 'node:test';
import assert from 'node:assert/strict';
import { COURSE, paintBounds, strokeCourse, strokeTip } from './museumBrush';

test('a moving cap follows arc length across bends and skips dash gaps',()=>{
	const p:number[]=[],a:number[]=[],indices:number[]=[];
	for(const path of [[[0,0],[1,0],[1,2]],[[8,2],[9,2]]]){
		const start=p.length/3;
		for(const [x,y] of path){
			for(let j=0;j<6;j++){
				p.push(x,y,Math.cos(j*Math.PI/3));
				a.push(x,y,1,0);
			}
		}
		const cap=p.length/3;
		for(let i=start;i<cap-6;i+=6) indices.push(i,i+6,i+1,...Array(33).fill(0));
		indices.push(cap,...Array(35).fill(0));
		for(const [x,y] of [path[0],path[path.length-1]]){
			p.push(x,y,0); a.push(x,y,1,0);
		}
	}
	const points=new Float32Array(p),axis=new Float32Array(a);
	const at=strokeTip(points,axis,new Uint32Array(indices))!;
	assert.deepEqual([...at(.5).tip.slice(18)],[1,1,0]);
	assert.equal(at(.5).cap,18);
	assert.deepEqual([...at(.875).tip.slice(18)],[8.5,2,0]);
	assert.equal(at(.875).cap,32);
	assert.deepEqual([...at(.75).tip.slice(18)],[1,2,0]);
	// Seen from (1,2), downwards: the first bend, and the end of the last dash.
	const {placed,length}=strokeCourse([1,2],points,axis,new Uint32Array(indices))!;
	assert.equal(length,4);
	assert.deepEqual([...placed.slice(0,3)],[-1,2,0]);
	assert.deepEqual([...placed.slice(-3)],[8,0,4]);
	for(let i=1;i<COURSE;i++) assert.ok(placed[3*i+2]>placed[3*i-1]);
	assert.equal(strokeCourse([0,0],points,undefined,new Uint32Array(indices)),null);
	assert.equal(strokeTip(points,undefined,new Uint32Array(indices)),null);
	assert.equal(strokeTip(points,axis,new Uint32Array(indices.slice(1))),null);
});

test('fill coordinates ignore filter padding and depth',()=>{
	assert.deepEqual([...paintBounds(new Float32Array([-2,1,99,2,3,-99]))],[-2,1,.25,.5]);
});
