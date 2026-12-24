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
	assert.deepEqual(beat.layers.map((l:typeof layers[number])=>l.gain_cdb),[-850,-850,-1350,-1150,-1500,-1500]);
	assert.deepEqual(festival.layers.map((l:typeof layers[number])=>l.gain_cdb),[-600,-600,-900,-1050,-1500,-1200]);
	assert.equal(beat.layers[0].send_milli,450);
	assert.equal(festival.layers[0].pan_milli,-1000);
	assert.equal(festival.seed,source.seed);
	assert.deepEqual(beat.layers[4],layers[4]);
	assert.deepEqual(festival.layers.map((l:typeof layers[number])=>l.events),layers.map(l=>l.events));
	const hot = JSON.stringify({layers:[{...layers[0],gain_cdb:-50,send_milli:200}]});
	const layer = JSON.parse(exhibitionMix(hot,'festival')).layers[0];
	assert.equal(layer.gain_cdb,0);
	assert.equal(layer.send_milli,150);
});

test('a score without a rhythm section brings its existing attacks forward', () => {
	const layers = ['keys.soft','pluck.bright','drone.open'].map(voice_id=>({
		voice_id,role:'Melody',gain_cdb:-1100,pan_milli:0
	}));
	const mix = JSON.parse(exhibitionMix(JSON.stringify({layers}),'beat'));
	assert.equal(mix.layers.length,3);
	assert.equal(mix.layers[0].gain_cdb,-900);
	assert.equal(mix.layers[1].send_milli,450);
	assert.deepEqual(mix.layers[2],layers[2]);
});

test('movement accents spare the camera, brush and silent shapes', () => {
	for (const [mode,expected] of [['quiet',.5],['beat',.3125],['festival',.75]] as const) {
		const data = new Float32Array(13).fill(.5);
		data[10]=0;
		accentMotion(data,2,mode);
		assert.deepEqual([...data],[...Array(9).fill(.5),expected,0,.5,.5]);
	}
});
