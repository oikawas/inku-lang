import assert from 'node:assert/strict';
import test from 'node:test';
import { exhibitionAudio, roomProcessor } from './museumSpace';

const length=192000;
const styles=['quiet','beat','festival'] as const;
function impulse(frames:number) {
	const data=new Float32Array(frames*2);
	data[0]=data[1]=.5;
	return data;
}
function energy(a:Float32Array) {
	return a.reduce((total,x)=>total+x*x,0);
}

test('a quiet attack is gentler and the rooms have different tail lengths',()=>{
	const [quiet,beat,festival]=styles.map(style=>{
		const a=impulse(length);
		roomProcessor(style,24000,length)(a,0);
		assert.ok(a.every(x=>Number.isFinite(x) && Math.abs(x)<1));
		const late=energy(a.subarray(96000));
		assert.ok(energy(a.subarray(-4800))<late*.001);
		return {peak:a[0],late};
	});
	assert.ok(quiet.peak<festival.peak && festival.peak<beat.peak && beat.peak<.5);
	assert.ok(beat.late<quiet.late && quiet.late<festival.late);
});

test('delay follows the retimed beat and Festival repeats cross the stereo field',()=>{
	// Subtract a longer-delay response to isolate reflections from the same room.
	for(const style of styles) {
		const a=impulse(20000),b=impulse(20000);
		roomProcessor(style,9600,length)(a,0);
		roomProcessor(style,48000,length)(b,0);
		const delay=style==='beat'?4800:7200;
		assert.deepEqual(a.subarray(0,2*delay),b.subarray(0,2*delay));
		assert.ok(a[2*delay]>b[2*delay]);
		if(style==='festival') {
			assert.equal(a[2*delay+1],b[2*delay+1]);
			assert.ok(a[4*delay+1]>b[4*delay+1]);
		}
	}
});

test('streaming over a loop seam matches a continuous buffer and seeking clears history',async()=>{
	const text=JSON.stringify({layers:[],cycle:{length_samples:length,beat_samples:24000}});
	for(const style of styles) {
		const stream=await exhibitionAudio(text,style);
		const whole=impulse(48000), split=whole.slice();
		roomProcessor(style,24000,length)(whole,0);
		stream(split.subarray(0,24000),length-12000);
		stream(split.subarray(24000),0);
		assert.deepEqual(split,whole);
		assert.ok(energy(split.subarray(24000))>0);
		const silence=new Float32Array(48000);
		stream(silence,100000);
		assert.equal(energy(silence),0);
	}
});

test('constant input does not build up a sustained room tone',()=>{
	for(const style of styles) {
		const room=roomProcessor(style,24000,length);
		const a=new Float32Array(length*2).fill(.25);
		room(a,0);
		assert.ok(a.subarray(-4800).every(x=>Math.abs(x-.25)<.0001));
	}
});
