import test from 'node:test';
import assert from 'node:assert/strict';
import { mayTurn, movement, soften, turnBeats } from './museumMovement';
import { exhibitionMix } from './museumStyle';

const length=480000;
const cycle={length_samples:length,beats_per_bar:4,bars:5,beat_samples:24000};
const note=(at:number,dur=24000)=>({at,dur,velocity_milli:850,degree:3});
const layer=(voice_id:string,role:string)=>({voice_id,role,origin:{instruction_index:0},gain_cdb:-1200,
	pan_milli:0,window:[0,length],events:[note(0),note(48000),note(96000),note(144000)]});

test('four gestures follow the same shape, rest between notes and repeat after seeking',()=>{
	const text=JSON.stringify({cycle,layers:[layer('keys.soft','Melody')]});
	const move=movement(text,'festival');
	const paths=[0,1,2,3].map(i=>move(0,48000*i+8000,1));
	assert.equal(new Set(paths.map(x=>JSON.stringify(x))).size,4);
	assert.equal(move(0,176000,1),undefined);
	assert.equal(move(0,176000,0),undefined);
	assert.equal(move(1,8000,1),undefined);
	assert.deepEqual(move(0,length+8000,1),paths[0]);
	assert.ok(Math.abs(movement(text,'quiet')(0,8000,1)!.y)<Math.abs(paths[0]!.y));
});

test('contraction and fading peak separately and release at rest',()=>{
	const text=JSON.stringify({cycle,layers:[layer('keys.soft','Melody')]});
	const move=movement(text,'festival');
	const [,shrink,fade,plain]=[0,1,2,3].map(i=>move(0,48000*i+12000,1)!);
	assert.ok(Math.abs(shrink.scale-.22)<1e-8);
	assert.equal(shrink.opacity,1);
	assert.ok(Math.abs(fade.opacity-.08)<1e-8);
	assert.equal(plain.opacity,1);
	assert.equal(plain.scale,1.22);
	assert.deepEqual(move(0,length+60000,1),shrink);
	assert.ok(movement(text,'quiet')(0,60000,1)!.scale>shrink.scale);
});

test('a second note enters without snapping away from the first',()=>{
	const melody=layer('keys.soft','Melody');
	melody.events.splice(1,0,note(8000));
	const move=movement(JSON.stringify({cycle,layers:[melody]}),'beat');
	const a=move(0,7999,1)!, b=move(0,8001,1)!;
	assert.ok(Math.hypot(a.x-b.x,a.y-b.y,a.z-b.z)<.0001);
});

test('a brief bowed accent and a drum survive, sustained low strings get rests',()=>{
	const bass=layer('strings.low','Texture');
	bass.events=[note(0,300000)];
	const drum=layer('membrane.low','Pulse');
	const accent=layer('drone.bowed','Texture');
	const source=JSON.stringify({cycle,layers:[bass,drum,accent]});
	const result=JSON.parse(exhibitionMix(source,'quiet'));
	assert.ok(result.layers[0].events[0].dur<300000);
	assert.deepEqual(result.layers.slice(1),[drum,accent]);
	const only=JSON.stringify({cycle,layers:[{...bass,voice_id:'drone.air',role:'Drone'}]});
	assert.equal(exhibitionMix(only,'quiet'),only);
});

const tune=(at:number[],long=length)=>{
	const melody=layer('keys.soft','Melody');
	melody.events=at.map(t=>note(t));
	melody.window=[0,long];
	return JSON.stringify({cycle:{...cycle,length_samples:long},layers:[melody]});
};
const full=2*Math.PI;
test('a turn runs one way to a full circle, whatever the sound does meanwhile',()=>{
	for(const style of ['quiet','beat','festival'] as const){
		// Later notes, one of them due to turn, arrive while it is under way.
		const move=movement(tune([0,12000,24000,36000,60000,72000,84000]),style), span=24000*turnBeats(24000,style);
		let last=0;
		for(let t=600;t<span;t+=600){
			const angle=Math.abs(move(0,t,t<span/3?1:0)!.angle);
			assert.ok(angle>last,`${style} ${t}`);
			assert.equal(angle,Math.abs(move(0,t,.2)!.angle),'as far for a soft note as for a loud one');
			last=angle;
		}
		assert.ok(full-last<.01 && Math.abs(move(0,600,1)!.angle)<.01,'it starts and ends softly');
		for(let t=span;t<3*span;t+=600) assert.equal(move(0,t,1)?.angle??0,0);
	}
});
test('a turn lasts whole beats and is never hurried',()=>{
	for(const beat of [16000,24000,36000,48000]) for(const [style,least] of [['quiet',3],['beat',2],['festival',2]] as const)
		assert.ok(turnBeats(beat,style)*beat>=least*48000);
	assert.equal(turnBeats(36000,'quiet'),4);
	assert.equal(turnBeats(36000,'festival'),3);
});
test('a turn passes the loop seam, and seeking finds the same angle',()=>{
	const at=length-48000, move=movement(tune([at]),'quiet'), angle=(t:number)=>move(0,t,0)?.angle??0;
	assert.ok(Math.abs(angle(length-1)-angle(length))<.001);
	for(const t of [at+1000,length-1,length+30000]){
		const before=angle(t);
		angle(3);
		assert.equal(angle(t),before);
		assert.equal(angle(t%length),before);
		assert.equal(angle(t+length),before);
	}
	assert.equal(angle(at+144000),0);
});
test('nothing is turned while the original shows at the seam',()=>{
	const last=2400000, still=96000;
	const move=movement(tune(Array.from({length:100},(_,i)=>i*24000),last),'quiet',still);
	let turned=0;
	for(let t=0;t<last;t+=2400){
		const angle=move(0,t,1)?.angle??0;
		if(t<=still || t>=last-still) assert.equal(angle,0,`${t}`);
		else if(angle) turned++;
	}
	assert.ok(turned>0);
});

test('a large mark makes a smaller gesture and does not turn',()=>{
	assert.ok(mayTurn(.2,.4) && !mayTurn(.1,.5));
	const path={x:.1,y:-.2,z:.3,angle:2,scale:.5,opacity:.25};
	assert.deepEqual(soften(path,1,true),path);
	assert.deepEqual(soften(path,.5,false),{x:.05,y:-.1,z:.15,angle:0,scale:.75,opacity:.625});
	assert.equal(soften(undefined,.5,false),undefined);
});
