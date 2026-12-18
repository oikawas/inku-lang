import test from 'node:test';
import assert from 'node:assert/strict';
import { exhibitionGround, type Pigment } from './museumColor';
import { existsSync,readFileSync } from 'node:fs';

const black:Pigment={rgb:[0,0,0],opacity:1};
const white:Pigment={rgb:[1,1,1],opacity:1};

test('exhibition separates the majority, ignoring invisible marks',()=>{
	assert.ok(exhibitionGround(black.rgb,[black,black,white])[0]>.4);
	assert.ok(exhibitionGround(white.rgb,[white,white,black])[0]<.5);
	assert.deepEqual(exhibitionGround(white.rgb,[black,{...white,opacity:0}]),white.rgb);
	assert.ok(exhibitionGround(white.rgb,[{rgb:[1,.9,0],opacity:.6}])[0]<.2);
	assert.deepEqual(exhibitionGround(black.rgb,[]),black.rgb);
});

test('the registered 3D preparation worker ships with its adapter',()=>{
	const config=JSON.parse(readFileSync(new URL('./installation.json',import.meta.url),'utf8'));
	const viewer=new URL('../../../../static'+config.viewerUrl,import.meta.url);
	assert.ok(existsSync(new URL(config.prepareWorker,viewer)));
	assert.ok(existsSync(new URL('wasm/score_adapter.js',viewer)));
});
