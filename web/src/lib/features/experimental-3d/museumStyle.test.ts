import assert from 'node:assert/strict';
import test from 'node:test';
import { accentMotion, exhibitionMix, readStyle, setStyle } from './museumStyle';

test('viewing style is independent from the music selection and defaults to quiet', () => {
	const old = Object.getOwnPropertyDescriptor(globalThis,'localStorage');
	const store = new Map([['inku.ddl3d.museum.chamber.v1','painting']]);
	try {
		Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{
			getItem:(key:string)=>store.get(key)??null,setItem:(key:string,value:string)=>store.set(key,value)
		}});
		assert.equal(readStyle(),'quiet');
		for (const mode of ['beat','festival']) {
			setStyle(mode);
			assert.equal(readStyle(),mode);
		}
		setStyle('unknown');
		assert.equal(readStyle(),'quiet');
		assert.equal(store.get('inku.ddl3d.museum.chamber.v1'),'painting');
	} finally {
		if(old) Object.defineProperty(globalThis,'localStorage',old);
		else Reflect.deleteProperty(globalThis,'localStorage');
	}
});

test('only the exhibition mix changes, including for percussion without a Pulse tag', () => {
	const layers = ['membrane.low','modal.wood','fm.metallophone.tuned','seq.square','strings.low','pluck.soft']
		.map((voice_id,i)=>({voice_id,role:i===3?'Pulse':'Texture',gain_cdb:-1500,pan_milli:-800,events:[]}));
	const source = {seed:'18446744073709551615',layers};
	const text = JSON.stringify(source,null,2);
	assert.equal(exhibitionMix(text,'quiet'),text);
	const beat = JSON.parse(exhibitionMix(text,'beat'));
	const festival = JSON.parse(exhibitionMix(text,'festival'));
	const relative = (mix:typeof source, index:number) => mix.layers[index].gain_cdb - mix.layers[5].gain_cdb;
	assert.equal(relative(beat,0),1470);
	assert.equal(relative(beat,1),1990);
	assert.equal(relative(festival,0),2500);
	assert.equal(relative(festival,4),890);
	assert.equal(beat.layers[0].send_milli,180);
	assert.equal(festival.layers[1].pan_milli,-1000);
	assert.equal(festival.seed,source.seed);
	assert.deepEqual(festival.layers.map((l:typeof layers[number])=>l.events),layers.map(l=>l.events));
	const hot = JSON.stringify({layers:[{...layers[0],gain_cdb:-50,send_milli:200},{...layers[5],gain_cdb:-12000}]});
	const capped = JSON.parse(exhibitionMix(hot,'festival')).layers;
	assert.equal(capped[0].gain_cdb,0);
	assert.equal(capped[0].send_milli,110);
	assert.equal(capped[1].gain_cdb,-12000);
});

test('without drums, Beat emphasizes existing key, pluck and bowed pulses', () => {
	const layers = ['keys.soft','pluck.bright','drone.open','strings.ensemble'].map(voice_id=>({
		voice_id,role:voice_id === 'strings.ensemble' ? 'Ostinato':'Melody',gain_cdb:-1100,pan_milli:0,events:[]
	}));
	const mix = JSON.parse(exhibitionMix(JSON.stringify({layers}),'beat'));
	assert.equal(mix.layers.length,4);
	assert.equal(mix.layers[0].gain_cdb,-400);
	assert.equal(mix.layers[1].send_milli,200);
	assert.deepEqual(mix.layers[2],layers[2]);
	assert.equal(mix.layers[3].gain_cdb,-450);
});

test('the solo stays central and only overlapping accompaniment attacks recede, including across the seam', () => {
	const layer = (voice_id:string, times:number[])=>({
		voice_id,role:'Melody',gain_cdb:-1200,pan_milli:200,send_milli:500,
		events:times.map(at=>({at,dur:10,velocity_milli:800}))
	});
	const layers = [layer('formant.solo.e',[95,30]),layer('formant.solo.u',[25]),
		layer('strings.ensemble',[0,5,24,25,35,40,99]),layer('formant.choir.a',[30,42]),layer('modal.wood',[30])];
	const text = JSON.stringify({cycle:{length_samples:100},layers});
	for (const mode of ['beat','festival'] as const) {
		const mix=JSON.parse(exhibitionMix(text,mode)).layers;
		const reduced=mode==='beat'?600:496;
		assert.deepEqual(mix[2].events.map((e:{velocity_milli:number})=>e.velocity_milli),[reduced,800,800,reduced,reduced,800,reduced]);
		assert.equal(mix[3].events[0].velocity_milli,reduced);
		assert.equal(mix[3].events[1].velocity_milli,800);
		assert.deepEqual(mix[4].events,layers[4].events);
		assert.deepEqual(mix[0].events,layers[0].events);
		assert.ok(mix[0].pan_milli < 50);
		assert.ok(mix[2].pan_milli > 200);
		if(mode==='festival') assert.ok(mix[3].send_milli > 500);
	}
});

test('movement accents spare the camera, brush and silent shapes', () => {
	for (const [mode,expected] of [['quiet',.5],['beat',.3125],['festival',.75]] as const) {
		const data = new Float32Array(13).fill(.5);
		data[10]=0;
		accentMotion(data,2,mode);
		assert.deepEqual([...data],[...Array(9).fill(.5),expected,0,.5,.5]);
	}
});
