import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { body, percussion } from './museumPercussion';

function energy(samples:Float32Array) {
	return samples.reduce((sum,n)=>sum+n*n,0);
}

test('the drum and block keep their attack position and energy but shift weight down',()=>{
	for(const skin of ['drum','wood'] as const) {
		const bytes=readFileSync(new URL('./'+skin+'.pcm',import.meta.url));
		const dry=Float32Array.from(new Int16Array(bytes.buffer,bytes.byteOffset,bytes.length/2),n=>n/32768);
		const wet=body(skin,dry);
		assert.equal(wet.length,dry.length);
		assert.ok(Math.abs(energy(dry)/energy(wet)-1)<.00001);
		assert.ok(wet.every(n=>Number.isFinite(n)&&Math.abs(n)<1));
		assert.equal(wet.findIndex(n=>n!==0),dry.findIndex(n=>n!==0));
		const low=(a:Float32Array)=>{
			let state=0;
			return energy(a.map(x=>state+=(x-state)*(skin==='drum' ? .012 : .05)));
		};
		assert.ok(low(wet)>low(dry));
	}
});

test('metallophone body respects the original window and fades before the following beat',async()=>{
	const layer={voice_id:'fm.metallophone.tuned',role:'Pulse',pan_milli:100,gain_cdb:-900,
		window:[24000,72000],window_fade_samples:12000,
		events:[0,24000,48000,72000].map(at=>({at,dur:4800,velocity_milli:800}))};
	const edit=await percussion(JSON.stringify({cycle:{length_samples:96000},layers:[layer]}),
		async skin=>{assert.equal(skin,'drum');return new Float32Array(80000).fill(.3);});
	const pcm=new Float32Array(192000);
	for(let i=0;i<pcm.length;i+=24000) edit!(pcm.subarray(i,i+24000),i/2);
	assert.equal(energy(pcm.subarray(0,48000)),0);
	assert.ok(pcm[49000]>0 && pcm[49000]<pcm[97000]);
	assert.equal(energy(pcm.subarray(48000+19200,96000)),0);
	assert.equal(energy(pcm.subarray(96000+19200)),0);
});
