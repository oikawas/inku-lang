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
	assert.ok(wakes.every(v=>!v),'nothing spreads before the light arrives');
	data[8]=1.3;
	const lit=interact(data,cast,view,main,1,wakes).get(cast.get(1)!)!;
	assert.deepEqual(lit.wake,wakes.slice(0,4),'the same rings cross the mark and the ground');
	const original=wakes.slice(0,12);
	data.set([2,3]);data[10]=.25;
	interact(data,cast,view,other,1,wakes,true);
	assert.ok(main.bend*other.bend<0 && main.power>0 && other.power>0);
	assert.deepEqual(wakes.slice(0,12),original);
	assert.ok(wakes[3]>0 && wakes[15]>0 && wakes[0]<0 && wakes[12]>0);
});

function hollow(sx:number,color?:RGB){
	const rim=new Float32Array(128);
	for(let i=0;i<64;i++) rim.set([20*Math.cos(i/32*Math.PI),20*Math.sin(i/32*Math.PI)],2*i);
	return {...actor(sx,color),rim};
}
test('a hollow round lights up on its outline, on the side of its peer',()=>{
	const lit=pair.slice();lit.set([1.3,0,.7,.9,1],8);
	for(const turn of [view,{...view,ca:Math.cos(1),sa:Math.sin(1)}]){
		const a=hollow(-.25),b=actor(.25,[1,0,0]);
		const light=interact(lit,new Map([[0,a],[1,b]]),turn,thread(),1).get(a)!;
		const radius=.2*turn.ca;
		assert.ok(Math.abs(light.x-a.sx-radius)<.03 && Math.abs(light.y+a.sy)<.02);
	}
});
test('light passes on through a round that answers for two voices in one chain',()=>{
	// The disc (1) and its round (3) are one mark in the middle of 0, 1, 3, 2.
	const ends=[actor(-.3),actor(.3,[1,0,0])],middle=hollow(0,[0,1,0]);
	const cast=new Map([[0,ends[0]],[1,middle],[3,middle],[2,ends[1]]]);
	const data=new Float32Array(24);
	data.set([0,1,3,2]);data[7]=4;
	data.set([1.5,0,.6,.5,0],8);data.set([1.2,0,.6,.5,0],13);data.set([.5,1,.6,.5,0],18);
	const link=thread(),lights=interact(data,cast,view,link,1);
	assert.equal(lights.size,3);
	assert.ok(link.power>0 && Math.abs(link.path[0]-middle.sx)<1e-6);
	const light=lights.get(middle)!;
	assert.ok(light.color[0]>0 && light.color[2]>0); // from both neighbours
	assert.ok(Math.abs(Math.hypot(light.x-middle.sx,light.y+middle.sy)-.2)<.002);
	assert.ok(Math.abs(middle.sx)<=.037+1e-9);
});

test('a mark that only turns part of the way is lit on its own face',()=>{
	const tip=new Float32Array(21);tip.set([10,0,10],18);
	const line={...actor(0),end:{tip,continuous:true},turn:{ca:0,sa:1,ce:1,se:0}};
	const {px,d}=project(line,view);
	assert.ok(Math.abs(px*d-.1)<1e-8,'its depth is seen from the side');
	const {px:flat,d:near}=project({...line,thin:.1},view);
	assert.ok(Math.abs(flat*near-.01)<1e-8);
});

test('a tilted tip and its partner exchange light without moving the body',()=>{
	const tip=new Float32Array(21);tip.set([22,-5,0],18);
	const a={...actor(-.22),x:.52,y:.55,member:{},lean:{u:1,v:0,angle:Math.PI/3},end:{continuous:true,tip}};
	const b={...actor(.22),member:{}};
	const p=project(a,view);
	assert.ok(Math.abs(p.px-(-.22+.1)/(1-.27*.2*Math.sin(Math.PI/3)))<1e-6);
	assert.ok(Math.abs(p.py)<1e-6);
	const data=pair.slice();data.set([1.2,1,.7,.9,1],8);
	const wakes=new Float32Array(16);
	const lights=interact(data,new Map([[0,a],[1,b]]),view,thread(),1,wakes);
	assert.deepEqual([a.sx,a.sy,b.sx,b.sy],[-.22,0,.22,0]);
	assert.ok(lights.has(a) && lights.has(b) && wakes[3]>0);
});
