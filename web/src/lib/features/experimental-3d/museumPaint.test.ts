import test from 'node:test';
import assert from 'node:assert/strict';
import { apart, blocks, carriedSvg, carry, reveal, shiftOf, tally, whenFar } from './museumPaint';
import { pacer } from './museumPause';
import { tileOnPaper } from './museumTiles';

type Colour=[number,number,number,number];
const pixels=(...list:Colour[])=>Uint8ClampedArray.from(list.flat());
/** `mark` laid on an even ground. */
const laid=(mark:Uint8ClampedArray,under:Uint8ClampedArray)=>mark.map((_,i)=>{
	const alpha=mark[i|3]/255;
	return i%4===3?255:mark[i]*alpha+under[i]*(1-alpha);
});
const close=(a:Uint8ClampedArray,b:Uint8ClampedArray,by=1)=>a.forEach((v,i)=>assert.ok(Math.abs(v-b[i])<=by,`${i}: ${v} ${b[i]}`));

test('a mark too faint gets the colour of the picture, and as much more where it is hidden',()=>{
	const under=pixels(...Array(4).fill([20,18,16,255]) as Colour[]);
	const goal=laid(pixels(...Array(4).fill([10,110,60,100]) as Colour[]),under);
	const mark=pixels(...Array(4).fill([0,100,50,50]) as Colour[]), seen=[1,1,0,0], sum=tally();
	reveal(mark,goal,under,seen,sum);
	assert.equal(sum.seen,2);
	close(laid(mark,under).slice(0,8),goal.slice(0,8));
	assert.deepEqual([...mark.slice(8,12)],[0,100,50,50],'hidden paint waits');
	carry(mark,seen,shiftOf(sum)!);
	close(mark.slice(8,12),mark.slice(0,4),2);
});

test('paint is never thinned, clear paint is left clear, and an unseen mark teaches nothing',()=>{
	const under=pixels([200,200,200,255],[200,200,200,255]);
	const mark=pixels([0,0,0,255],[0,0,0,0]), sum=tally();
	reveal(mark,under,under,[1,1],sum);
	assert.deepEqual([...mark],[200,200,200,255,0,0,0,0]);
	assert.equal(shiftOf(tally()),undefined);
	carry(mark,[0,0],{gain:3,move:[9,9,9]});
	assert.equal(mark[7],0);
});

test('lines a little aside are no difference, a paler fill is',()=>{
	const picture=(ink:(x:number)=>number)=>pixels(...Array.from({length:32*32},(_,i):Colour=>{
		const v=255-ink(i%32);
		return [v,v,v,255];
	}));
	const line=(at:number)=>picture(x=>x%16===at?255:0), fill=(v:number)=>picture(()=>v);
	assert.ok(apart(line(4),line(6))>2);
	assert.ok(apart(blocks(line(4),32,16),blocks(line(6),32,16))<.01);
	assert.ok(apart(blocks(fill(100),32,16),blocks(fill(60),32,16))>2);
	assert.equal(blocks(fill(100),32,10).length,4*4*4);
});

test('paint past the paper takes the same shift inside its own frame',()=>{
	const svg=carriedSvg('<svg width="4" viewBox="0 0 4 4"><svg x="1"><path/></svg></svg>',{gain:1.5,move:[51,0,-51]});
	assert.match(svg,/^<svg width="4" viewBox="0 0 4 4"><filter [^>]*sRGB[^>]*><feColorMatrix values="1 0 0 0 0\.20000 0 1 0 0 0\.00000 0 0 1 0 -0\.20000 0 0 0 1\.50000 0"\/>/);
	assert.ok(svg.endsWith('<g filter="url(#saved-paint)"><svg x="1"><path/></svg></g></svg>'));
});

test('a tile gives only its pixels on the paper',()=>{
	assert.deepEqual([...tileOnPaper(104,54,{left:-.02,top:.5,width:1.04,height:.54})],[2,0,100,50]);
	assert.deepEqual([...tileOnPaper(10,10,{left:.2,top:.2,width:.1,height:.1})],[0,0,10,10]);
});

test('works close to their picture, and those that cannot be matched, keep their paint',async()=>{
	const leave=new AbortController(), pause=pacer(leave.signal);
	let made=0;
	const repaint=async()=>++made, fail=async():Promise<number>=>{throw Error('canvas');};
	assert.equal(await whenFar(async()=>2,repaint,pause),null);
	assert.equal(made,0);
	assert.equal(await whenFar(async()=>2.1,repaint,pause),1);
	assert.equal(await whenFar(fail,repaint,pause),null);
	assert.equal(await whenFar(async()=>9,fail,pause),null);
	leave.abort(Error('left'));
	await assert.rejects(whenFar(async()=>9,fail,pause),/left/);
});
