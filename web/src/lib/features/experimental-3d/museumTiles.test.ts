import assert from 'node:assert/strict';
import test from 'node:test';
import { layTiles } from './museumTiles';

// Failure: one large arc that leaves the paper blurs the paint of every mark.
test('paint outside the paper does not coarsen the marks inside it', () => {
	const small=[.4,.4,.2,.2];
	const [alone]=layTiles([small,[0,0,1,1]],[1,1]);
	const [beside,arc]=layTiles([small,[-5,-5,10,10]],[1,1]);
	assert.equal(beside!.width,alone!.width);
	assert.ok(arc!.width<=2048 && arc!.height<=2048);
	const many=layTiles(Array.from({length:300},()=>[-3,.2,7,.6]),[1,1]);
	assert.ok(many.reduce((sum,t)=>sum+t!.width*t!.height,0)<13_000_000);
});

// Failure: cropping moves the paint on the solid, or a whole mark changes.
test('a cropped tile keeps every point of the mark in place', () => {
	const canvas=[1.4,1], marks=[[-.5,.2,1,.4],[.2,.1,.3,.3],[-1,-1,4,4],[1.3,.9,.5,.6]];
	const tiles=layTiles(marks,canvas);
	assert.deepEqual(tiles[1]!.part,[0,0,1,1]);
	assert.deepEqual(tiles[1]!.at,[0,0,tiles[1]!.width,tiles[1]!.height]);
	for(const [i,[x,y,bw,bh]] of marks.entries()){
		const t=tiles[i]!, [px,py,sx,sy]=t.part;
		for(const p of [[0,0],[.3,.8],[1,1]]) for(const [k,size,scale,start] of [[0,t.width,sx,px],[1,t.height,sy,py]])
			assert.ok(Math.abs((p[k]-start)*scale*size-(t.at[k]+p[k]*t.at[k+2]))<1e-6);
		// The paper's own part lands inside the tile.
		const u=(Math.max(0,x)-x)/bw, v=(Math.min(canvas[1],y+bh)-y)/bh;
		assert.ok((u-px)*sx>=0 && (v-py)*sy<=1+1e-9);
	}
});

test('a mark that is not on the paper has no tile', () => {
	assert.deepEqual(layTiles([[1.2,0,.2,.2],[0,0,.2,.2]],[1,1]).map(t=>!!t),[false,true]);
});
