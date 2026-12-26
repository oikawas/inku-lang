import test from 'node:test';
import assert from 'node:assert/strict';
import { assignRoles } from './museumRoles';
import { groupMarks, layoutOf, standMarks } from './museumGroups';
import { mark } from './museumTestMarks';

type Marks=ReturnType<typeof mark>[];
function group(marks:Marks,{rows=[],scattered=[]}:{rows?:number[];scattered?:number[]}={}){
	const layout={rows:new Set(rows),scattered:new Set(scattered)};
	const parts=assignRoles(marks,marks.map(m=>m.look),layout.rows), groups=groupMarks(parts,layout);
	return {parts,groups,stands:standMarks(parts,groups,1)};
}
const dot=(x:number,y:number,source=0,size=.05,color='#204080')=>mark([x,y,x+size,y+size],{source,color});

test('the record of a score tells rows from strewn marks',()=>{
	const way=(kind:string|null,count=5)=>({arrangement:{count,resolved:kind?{recipe:{kind}}:null}});
	const {rows,scattered}=layoutOf([way('grid'),way('scatter_uniform'),way(null),way('place',1),{}],[0,1,2,3,4,4,-1,-1]);
	assert.deepEqual([...rows],[0,4]);
	assert.deepEqual([...scattered],[1,2]);
});

test('marks of one row, overlapping marks and near likes are one body',()=>{
	assert.deepEqual(group([dot(.1,.1),dot(.8,.8)]).groups,[0,1]);
	assert.deepEqual(group([dot(.1,.1),dot(.8,.8)],{rows:[0]}).groups,[0,0]);
	assert.deepEqual(group([mark([.3,.3,.6,.6]),dot(.4,.4,1,.05,'#fff')]).groups,[0,0],'it lies on the other');
	assert.deepEqual(group([dot(.1,.1),dot(.2,.1,1)]).groups,[0,0],'a pattern');
	assert.deepEqual(group([dot(.1,.1),dot(.2,.1,1,.05,'#ff0000')]).groups,[0,1]);
	assert.deepEqual(group([mark([.1,.1,.5,.12],{line:true}),mark([.5,.1,.9,.12],{line:true,source:1})]).groups,[0,0],'lines that meet');
});

test('strewn marks drift alone unless they lie on something',()=>{
	const strewn=[mark([.4,.4,.8,.8],{source:1}),dot(.1,.1),dot(.17,.1),dot(.5,.5)];
	assert.deepEqual(group(strewn,{scattered:[0]}).groups,[0,1,2,0]);
	const {stands}=group(strewn,{scattered:[0]});
	assert.equal(stands[1].spread,1,'free to use the whole room');
	assert.equal(stands[1].limit,0,'and turned all the way round');
	assert.ok(stands[1].turns && !stands[0].turns);
	assert.ok(stands[0].spread<.3);
	assert.equal(stands[0].limit,38);
});

test('large marks that only graze each other do not chain a picture into one',()=>{
	const row=[0,1,2].map(k=>mark([.02+k*.32,.05+k*.3,.36+k*.32,.38+k*.3],{source:k,color:`#${k}00000`,thick:.02}));
	assert.ok(new Set(group(row).groups).size>1);
});

test('a place belongs to no group',()=>{
	assert.deepEqual(group([mark([0,.8,1,1]),dot(.1,.1)]).groups,[-1,0]);
});

test('paint order becomes depth within a group and the pile stays shallow',()=>{
	const nest=[.3,.25,.2,.15,.1].map((r,k)=>mark([.5-r,.5-r,.5+r,.5+r],{source:k,color:`#${k}${k}0000`,primitive:'ellipse',thick:2*r}));
	const {stands,parts,groups}=group(nest);
	assert.deepEqual(groups,[0,0,0,0,0]);
	for(let i=1;i<stands.length;i++) assert.ok(stands[i].rise>stands[i-1].rise);
	const front=Math.max(...stands.map((s,i)=>s.rise+parts[i].reach*s.thin));
	assert.ok(front<=.16,`${front}`);
	assert.ok(stands.every(s=>s.thin<1 && !s.turns));
	assert.ok(stands[0].calm<.11 && group([dot(.1,.1)]).stands[0].calm===1,'large marks answer less');
});

test('marks that touch nothing keep one plane, and groups stand in paint order',()=>{
	const {stands}=group([dot(.1,.1),dot(.18,.1),dot(.7,.7,1),dot(.3,.8,2)],{rows:[0]});
	assert.equal(stands[0].rise,stands[1].rise);
	assert.ok(stands[0].z<stands[2].z && stands[2].z<stands[3].z);
});
