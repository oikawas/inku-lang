import test from 'node:test';
import assert from 'node:assert/strict';
import { covered } from './museumMeasure';
import { GRID as N } from './museumRoles';

test('a solid that leaves the paper is counted the same in its own frame as on the whole grid',()=>{
	// A disc over the left edge of the paper, which begins at N of three papers.
	const shape=(x:number,y:number)=>Math.hypot(x-N-3.5,y-N-20.5)<12;
	const counted=(frame:readonly [number,number,number,number])=>{
		const [left,top,width,height]=frame, pixels=new Uint8ClampedArray(4*width*height), cells:number[]=[];
		for(let y=0;y<height;y++) for(let x=0;x<width;x++) pixels[4*(y*width+x)+3]=shape(left+x,top+y)?200:127;
		return {...covered(pixels,frame,cell=>cells.push(cell)),cells};
	};
	const all=counted([0,0,3*N,3*N]);
	assert.deepEqual(counted([N-12,N+5,40,40]),all);
	assert.ok(all.within>all.outside && all.outside>0 && all.cells.length===all.within);
	assert.equal(all.cells[0],9*N+1,'the first row it covers on the paper');
	assert.equal(all.rim,4*24,'each row and column of it has two ends');
});
