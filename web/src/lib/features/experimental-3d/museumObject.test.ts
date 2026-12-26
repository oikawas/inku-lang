import assert from 'node:assert/strict';
import test from 'node:test';
import { paintIn, reachOf } from './museumObject';
import { assignRoles, suitedView } from './museumRoles';
import { mark } from './museumTestMarks';

test('a drawing is as large as its paint and takes its mean colour', () => {
	const data=new Uint8ClampedArray(4*4*3);
	data.set([200,0,0,255],4*(4+1)); data.set([0,0,100,255],4*(4+2)); data.set([255,255,255,4],0);
	assert.deepEqual(paintIn(data,4,3),{left:1,top:1,right:3,bottom:2,color:'#640032'});
	assert.equal(paintIn(new Uint8ClampedArray(16),2,2),null);
});

test('paint cut by the paper goes on to the end of its frame, and only there', () => {
	const seen={left:0,top:.2,right:.3,bottom:.8};
	assert.deepEqual(reachOf(seen,{left:-.2,top:-.1,right:.4,bottom:1.2}),{left:-.2,top:.2,right:.3,bottom:.8});
	assert.deepEqual(reachOf(seen,{left:.1,top:.1,right:.4,bottom:.9}),seen);
});

test('a drawing is a sheet at any size, alone or in a row, and decides no view', () => {
	const drawing=(box:[number,number,number,number],source=0)=>{
		const m=mark(box,{source,paint:.1});
		return {...m,mesh:{...m.mesh!,drawing:true}};
	};
	const of=(marks:ReturnType<typeof drawing>[],rows=new Set<number>())=>assignRoles(marks,marks.map(m=>m.look),rows);
	for(const box of [[.4,.4,.42,.5],[0,.1,1,.9],[.3,.02,.7,1]] as const)
		assert.deepEqual(of([drawing([...box])]).map(p=>[p.role,p.kind]),[['sheet',undefined]]);
	const row=of([0,1,2,3].map(i=>drawing([i/4,.1,(i+1)/4,.9])),new Set([0]));
	assert.ok(row.every(p=>p.role==='sheet'));
	assert.equal(suitedView(row,1),'solid');
	// The same marks without a drawing of their own are one place.
	const plain=[0,1,2,3].map(i=>mark([i/4,.1,(i+1)/4,.9]));
	assert.equal(suitedView(assignRoles(plain,plain.map(m=>m.look),new Set([0])),1),'space');
});
