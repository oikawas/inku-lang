import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { vertex } from './relief';

test('the vertex source stays byte identical outside the shared body',()=>{
	const hash=(space:boolean)=>createHash('sha256').update(vertex(space)).digest('hex');
	assert.equal(hash(false),'4dd8e2e3d36c5818588d631c129f01a99266afee1ce14306772b88154be6c54a');
	assert.equal(hash(true),'1e1a44ee00a186ec6d5bc68baaba85034e3722ee25c98905facd21ffa37711ee');
	assert.match(vertex(false,true),/uniform vec3 lean/);
});
