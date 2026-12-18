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

test('the sky follows playback, wraps cleanly and freezes for reduced motion',()=>{
	const length=48000*179;
	const at=(n:number)=>skyPhase(n,length,48000,false);
	assert.equal(at(0),at(length));
	assert.equal(at(12345),at(length+12345));
	assert.ok(at(length-1)>.9999);
	assert.notEqual(at(1),at(48000));
	assert.equal(skyPhase(48000,length,48000,true),0);
});
