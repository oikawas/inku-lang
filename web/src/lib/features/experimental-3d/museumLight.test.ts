import test from 'node:test';
import assert from 'node:assert/strict';
import { composition } from './museumLight';
import { skyAir } from './museumSky';

function mark(source:number,x:number,w=1,alpha=1,kind=7){
	return {source,x,y:.5,w,h:1,alpha,finish:new Float32Array([kind])};
}

test('stable representatives ignore the ground and invisible repeats',()=>{
	const first=mark(0,.4);
	const layers=[mark(-1,.1,30),mark(0,.2,20,0),first,mark(0,.6),
		mark(3,.2,2,.4),mark(4,.1,5,1,1)];
	const {glass,cast}=composition(layers);
	layers.reverse();
	assert.equal(glass,first);
	assert.equal(cast.get(0),first);
	assert.equal(cast.size,3);
	assert.equal(composition([layers[0]]).glass,undefined);
});

test('a round answers for the voice of a disc that is not shown',()=>{
	const heir={...mark(1,.5),voices:[0,2]},own=mark(2,.2);
	const {cast}=composition([heir,own]);
	assert.equal(cast.get(0),heir);
	assert.equal(cast.get(2),own);
});

test('a place answers only for a voice without a mark, and paint shown flat does not refract',()=>{
	const own=mark(0,.4), card={...mark(1,.6,2),flat:true}, wide=mark(2,.5,3), high=mark(2,.5,2);
	const {cast,glass,tilt}=composition([own,card],[mark(0,.5,9),mark(-1,.5,9),high,wide]);
	assert.equal(glass,own);
	assert.equal(cast.get(0),own);
	assert.equal(cast.get(2),wide);
	assert.equal(cast.size,3);
	assert.equal(tilt(90,0),composition([own,card]).tilt(90,0),'places do not sway the eye');
});

test('asymmetric works alter elevation without disturbing the orbit seam',()=>{
	const left=composition([mark(0,0)]), right=composition([mark(0,1)]);
	for(const yaw of [0,180,360]) assert.equal(left.tilt(yaw,9),9);
	assert.equal(left.tilt(90,0),-right.tilt(90,0));
	assert.ok(left.tilt(90,0)<0);
	assert.equal(composition([]).tilt(90,23),23);
});

test('reflected light follows the effective sky, including plain ground',()=>{
	assert.deepEqual(skyAir('plain',[1,0,0]),[1,0,0]);
	assert.deepEqual(skyAir('auto',[0,0,0]),skyAir('stars',[0,0,0]));
	assert.deepEqual(skyAir('auto',[1,1,1]),skyAir('mist',[1,1,1]));
});
