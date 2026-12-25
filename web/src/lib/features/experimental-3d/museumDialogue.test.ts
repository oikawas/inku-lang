import test from 'node:test';
import assert from 'node:assert/strict';
import { interact, project } from './museumDialogue';
import type { RGB } from './museumColor';
import type { Link } from './museumLight';

const view={w:100,h:100,scale:.01,ca:1,sa:0,ce:1,se:0,vw:1,vh:1};
function actor(sx:number,color:RGB=[0,0,1]){
	return {sx,sy:0,forward:0,angle:0,scale:1,opacity:1,x:.5,y:.5,w:.1,h:.1,color,alpha:1,end:null};
}
function thread():Link{
	return {path:new Float32Array(4),color:[0,0,0],progress:0,power:0,bend:0,reunion:false};
}
const pair=new Float32Array([0,1,0,0,0,0,1,2,.5,1,0,0,1]);
test('the moving tip is projected through depth and the reverse view, dashes use the centre',()=>{
	const tip=new Float32Array(21);tip.set([10,20,10],18);
	const line={...actor(0),end:{tip,continuous:true}};
	const a=project(line,view),b=project(line,{...view,ca:-1});
	assert.ok(a.px>.1 && a.py>.2 && b.px<0 && b.px>-.1);
	line.end.continuous=false;
	assert.equal(project(line,view).px,0);
});
test('light follows a turned and contracted tip and fades with the object',()=>{
	const tip=new Float32Array(21);tip[18]=20;
	const point=project({...actor(0),angle:Math.PI/2,scale:.25,opacity:.1,end:{continuous:true,tip}},view);
	assert.ok(Math.abs(point.px)<1e-8);
	assert.ok(Math.abs(point.py+.05)<1e-8);
	assert.equal(point.visible,.1);
	assert.equal(point.radius,.055*.25);
});

test('an arriving colour persists while the call is answered',()=>{
	const a=actor(-.2),b=actor(.2,[1,0,0]),cast=new Map([[0,a],[1,b]]);
	const link=thread();
	interact(pair,cast,view,link,1);
	assert.ok(link.reunion && link.power===1 && a.sx>-.2 && b.sx<.2);
	assert.ok(Math.abs(a.sx+.2)<=.037);
	const reply=pair.slice();reply.set([1.3,0,.7,.9,1],8);
	const lights=interact(reply,cast,view,thread(),1);
	assert.deepEqual(lights.get(a)?.color,b.color);
	assert.deepEqual(lights.get(b)?.color,a.color);
	assert.ok(lights.get(a)!.x>a.sx && lights.get(b)!.x<b.sx);
	assert.equal(interact(new Float32Array(24),cast,view,thread(),1).size,0);
});
test('invisible or overlapping partners leave neither motion nor residual colour',()=>{
	for(const b of [actor(.8),actor(0),{...actor(.3),alpha:0}]){
		const a=actor(0),link=thread(),data=pair.slice();data[5]=1;
		const lights=interact(data,new Map([[0,a],[1,b]]),view,link,1);
		assert.equal(lights.size,0);assert.equal(a.sx,0);assert.equal(a.sy,0);assert.equal(link.power,0);
	}
	const broken=pair.slice();broken[7]=3;broken[2]=2;broken[4]=1;
	const a=actor(-.2),c=actor(.2),link=thread();
	interact(broken,new Map([[0,a],[2,c]]),view,link,1);
	assert.equal(link.power,0);assert.equal(a.sx,-.2);assert.equal(c.sx,.2);
});

test('a separate pair bends the other way and leaves an independent wake',()=>{
	const cast=new Map([[0,actor(-.3)],[1,actor(-.1)],[2,actor(.1)],[3,actor(.3)]]);
	const wakes=new Float32Array(16), main=thread(), other=thread();
	const data=pair.slice();
	data[10]=.45;
	interact(data,cast,view,main,1,wakes);
	const original=wakes.slice(0,12);
	data.set([2,3]);data[10]=.25;
	interact(data,cast,view,other,1,wakes,true);
	assert.ok(main.bend*other.bend<0 && main.power>0 && other.power>0);
	assert.deepEqual(wakes.slice(0,12),original);
	assert.ok(wakes[3]>0 && wakes[15]>0 && wakes[0]<0 && wakes[12]>0);
});
