import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { paintOrder, vertex } from './relief';

test('the vertex source stays byte identical outside the shared body',()=>{
	const hash=(space:boolean)=>createHash('sha256').update(vertex(space)).digest('hex');
	assert.equal(hash(false),'4dd8e2e3d36c5818588d631c129f01a99266afee1ce14306772b88154be6c54a');
	assert.equal(hash(true),'1e1a44ee00a186ec6d5bc68baaba85034e3722ee25c98905facd21ffa37711ee');
	assert.match(vertex(false,true),/uniform vec3 lean/);
});

test('presence draws first, then opaque solids, then translucent marks from back to front',()=>{
	const solid={source:1,vao:{},alpha:1,opacity:1,near:0,forward:1,order:1};
	const presence={...solid,source:-1,vao:null,forward:2,order:0};
	const front={...solid,source:2,opacity:.85,forward:0,order:2};
	const back={...solid,source:3,alpha:.5,forward:-1,order:3};
	const layers=[front,solid,back,presence];
	assert.deepEqual(layers.sort(paintOrder(true,false)),[presence,solid,back,front]);
	assert.deepEqual(layers.sort(paintOrder(false,false)),[presence,back,front,solid]);
});
