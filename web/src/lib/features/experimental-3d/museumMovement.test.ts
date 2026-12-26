import test from 'node:test';
import assert from 'node:assert/strict';
import { movement, soften } from './museumMovement';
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
	assert.equal(move(0,32000,1),undefined);
	assert.equal(move(0,8000,0),undefined);
	assert.equal(move(1,8000,1),undefined);
	assert.deepEqual(move(0,length+8000,1),paths[0]);
	assert.ok(Math.abs(movement(text,'quiet')(0,8000,1)!.y)<Math.abs(paths[0]!.y));
});

test('rotation, contraction and fading peak separately and release at rest',()=>{
	const text=JSON.stringify({cycle,layers:[layer('keys.soft','Melody')]});
	const move=movement(text,'festival');
	const [turn,shrink,fade,plain]=[0,1,2,3].map(i=>move(0,48000*i+12000,1)!);
	assert.ok(Math.abs(turn.angle)>Math.PI*.9);
	assert.ok(Math.abs(shrink.scale-.22)<1e-8);
	assert.equal(shrink.opacity,1);
	assert.ok(Math.abs(fade.opacity-.08)<1e-8);
	assert.equal(plain.opacity,1);
	assert.equal(plain.scale,1.22);
	assert.equal(move(0,60000,0),undefined);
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

test('a large mark makes a smaller gesture and hardly turns',()=>{
	const path={x:.1,y:-.2,z:.3,angle:2,scale:.5,opacity:.25};
	assert.deepEqual(soften(path,1,1),path);
	assert.deepEqual(soften(path,.5,0),{x:.05,y:-.1,z:.15,angle:0,scale:.75,opacity:.625});
	assert.equal(soften(undefined,.5,0),undefined);
});
