import test from 'node:test';
import assert from 'node:assert/strict';
import { apart, blocks, carriedSvg, carry, count, coverage, shiftOf, tally, whenFar, withoutTone } from './museumPaint';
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

const even=(...colour:Colour)=>pixels(...Array(16).fill(colour) as Colour[]);
/** What is counted of a mark where all of it is seen. */
const counted=(mark:Uint8ClampedArray,under:Uint8ClampedArray,goal:Uint8ClampedArray)=>{
	const sum=tally(), now=laid(mark,under);
	for(let j=0;j<mark.length;j+=4) count(sum,j,mark,under,now,goal);
	return sum;
};

test('a mark too faint gets the strength and colour of the picture',()=>{
	const under=even(20,18,16,255), mark=even(0,100,50,50);
	for(const saved of [even(0,100,50,100),even(60,140,20,50)]){
		const goal=laid(saved,under), shift=shiftOf(counted(mark,under,goal),16)!, made=mark.slice();
		carry(made,shift);
		close(laid(made,under),goal,2);
	}
	assert.ok(Math.abs(shiftOf(counted(mark,under,laid(even(0,100,50,100),under)),16)!.gain-2)<.05,'more of the same paint');
	const clear=even(0,0,0,0);
	carry(clear,{gain:3,move:[9,9,9]});
	assert.deepEqual(clear,even(0,0,0,0));
});

test('a mark is left alone when it is as in the picture, or a few steps from it',()=>{
	const under=even(200,200,200,255), mark=even(30,60,90,120);
	assert.equal(shiftOf(counted(mark,under,laid(mark,under)),16),undefined);
	assert.equal(shiftOf(counted(mark,under,laid(even(36,66,84,120),under)),16),undefined);
});

test('a mark of which too little is seen is not judged',()=>{
	const under=even(200,200,200,255), sum=counted(even(0,0,0,255),under,under);
	assert.equal(shiftOf(sum,16*7),null);
	assert.ok(shiftOf(sum,16*6));
});

test('a mark is seen where it fills the paper, away from what lies on it',()=>{
	const at=coverage(40,20), lay=(i:number,from:number,to:number)=>{
		for(let y=0;y<20;y++) for(let x=from;x<to;x++) at.add(i,x,y);
	};
	lay(0,0,40);
	lay(1,20,23);
	const runs=(i:number)=>at.seen(i,[0,8,40,12]), seen=(i:number)=>Array.from({length:10},(_,c)=>runs(i).some(({x,end})=>x<=4*c && 4*c<end)?1:0).join('');
	assert.equal(seen(0),'0111000110');
	assert.equal(seen(1),'0000000000','a line does not fill a cell');
	lay(2,22,40);
	assert.equal(seen(2),'0000001110');
	assert.deepEqual(runs(0),[{y:8,x:4,end:16}],'cells side by side are one run');
	assert.deepEqual(at.seen(2,[25,5,31,13]),[4,8,12].map(y=>({y,x:24,end:32})),'within a box, row after row');
});

test('a line half a pixel aside keeps its paint',()=>{
	const width=24, all=width*12, line=(ink:(x:number)=>number)=>pixels(...Array.from({length:all},(_,i):Colour=>[240,240,240,ink(i%width)]));
	const under=pixels(...Array(all).fill([20,20,20,255]) as Colour[]);
	// Ten pixels wide, and the same moved to the right by half of one.
	const mark=line(x=>x>=4 && x<14?255:0), goal=laid(line(x=>x===4 || x===14?128:x>4 && x<14?255:0),under), now=laid(mark,under);
	const at=coverage(width,12), sum=tally();
	for(let i=0;i<all;i++) if(mark[4*i+3]) at.add(0,i%width,Math.floor(i/width));
	for(const {x,y,end} of at.seen(0,[0,0,width,12])) for(let row=y;row<y+4;row++) for(let i=row*width+x;i<row*width+end;i++) count(sum,4*i,mark,under,now,goal);
	assert.equal(sum.count,16);
	assert.equal(shiftOf(sum,100),undefined);
});

test('the tone over a print is no difference of its marks',()=>{
	const tone='<rect id="layer_15_plate_tone" x="0" y="0" width="9" height="9" fill="#111111" opacity="0.05"/>', open=tone.replace('/>',' filter="url(#touch)"> </rect>');
	const picture=(inner:string)=>`<svg><g id="inku_artboard"><g id="inku_fitted_frame"><g id="layer_10_content"><rect id="a"/>${inner}</g></g><g id="layer_20_presence"/></g></svg>`;
	assert.equal(withoutTone(picture(tone)),picture(''));
	assert.equal(withoutTone(picture(open)),picture(''));
	assert.equal(withoutTone(picture('')),picture(''));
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
