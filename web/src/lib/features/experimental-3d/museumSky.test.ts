import test from 'node:test';
import assert from 'node:assert/strict';
import { readSky, skies, skyChoice, skyPhase, skyTone } from './museumSky';

test('background preferences survive reopening and reject unknown values',()=>{
	for(const choice of skies) assert.equal(readSky(choice),choice);
	assert.equal(readSky(null),'auto');
	assert.equal(readSky('missing'),'auto');
});

test('automatic scenery follows the ground selected for pigment contrast',()=>{
	assert.equal(skyChoice('auto',skyTone([1,1,1])),'mist');
	assert.equal(skyChoice('auto',skyTone([0,0,0])),'stars');
	assert.equal(skyChoice('auto',skyTone([.5,.5,.5])),'water');
	for(const choice of skies.slice(1)) assert.equal(skyChoice(choice,1),choice);
});

test('the sky follows playback, wraps cleanly and handles an empty cycle',()=>{
	const length=48000*179;
	const at=(n:number)=>skyPhase(n,length,48000,length);
	assert.equal(at(0),at(length));
	assert.equal(at(12345),at(length+12345));
	assert.ok(at(length-1)>.9999);
	assert.notEqual(at(1),at(48000));
	assert.equal(skyPhase(48000,0,48000,length),0);
});

test('the sky keeps the Quiet repeat count at equal positions in all viewing styles',()=>{
	const rate=48000, quiet=162*rate;
	for(const seconds of [162,137.286,148.626]){
		const length=Math.round(seconds*rate);
		for(let i=0;i<=96;i++){
			const frame=i*length/96;
			assert.equal(skyPhase(frame,length,rate,quiet),(i*5/96)%1);
		}
		assert.equal(skyPhase(length,length,rate,quiet),skyPhase(0,length,rate,quiet));
	}
	assert.equal(skyPhase(rate,quiet,rate,0),0);
});

test('Quiet retains the original sky phase at every sampled frame',()=>{
	const rate=48000;
	for(const length of [12,80,162,179].map(seconds=>seconds*rate)){
		const periods=Math.max(1,Math.round(length/(rate*32)));
		for(let frame=0;frame<2*length;frame+=3571){
			assert.equal(skyPhase(frame,length,rate,length),((frame%length)*periods/length)%1);
		}
	}
});
