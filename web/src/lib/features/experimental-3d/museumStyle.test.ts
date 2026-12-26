import assert from 'node:assert/strict';
import test from 'node:test';
import { accentMotion, exhibitionMix, keepPerformance, readStyle, setStyle, songPart } from './museumStyle';
import { percussion } from './museumPercussion';
import { readFileSync } from 'node:fs';

test('regional performances retain the original tuning and form; tempo changes keep each bar aligned',()=>{
	const root = new URL('../../../../../core/crates/inku-onpu/tests/fixtures/onpu/',import.meta.url);
	const traditions = new Set();
	for (let n=1;n<=12;n++) {
		const text=readFileSync(new URL('layers_w'+String(n).padStart(2,'0')+'.json',root),'utf8');
		const original=JSON.parse(text);
		if (keepPerformance(text)) traditions.add(original.tuning.tradition);
		for(const [mode,speed] of [['quiet',1],['beat',1.18],['festival',1.09]] as const) {
			const edited=JSON.parse(exhibitionMix(text,mode));
			assert.deepEqual(edited.tuning,original.tuning);
			assert.equal(edited.form.kind,original.form.kind);
			assert.equal(edited.seed,original.seed);
			const c=edited.cycle;
			assert.equal(c.length_samples,c.beat_samples*c.beats_per_bar*c.bars);
			assert.ok(Math.abs(edited.form.bpm_x100/288000000*original.cycle.beat_samples-speed)<.001);
			for(const [i,l] of edited.layers.entries()) {
				assert.ok(l.window.every((v:number)=>v<=c.length_samples));
				const old=original.layers[i];
				if (old.role==='Drone') assert.deepEqual(l.events,[]);
				else assert.equal(l.events.length,old.events.length);
				if (old.voice_id.startsWith('pluck.') && ['Melody','Ostinato'].includes(old.role) && old.events.length>=12)
					assert.ok(['keys.soft','modal.soft_keys','strings.soft'].includes(l.voice_id));
				for(const [j,e] of l.events.entries()) {
					const prior=original.layers[i].events[j];
					assert.equal(e.degree,prior.degree);
					assert.ok(Math.abs(e.at-prior.at*c.length_samples/original.cycle.length_samples)<=.51);
					assert.ok(e.at<c.length_samples && e.dur>0);
				}
			}
		}
	}
	assert.deepEqual(traditions,new Set(['carnatic','japanese','hindustani']));
});

// A bar of a written song, with voices the older mix would take for something
// else, and one wave: its rise, break and wash are notes of three layers.
function song(over:object={}) {
	const layer=(rule:string,role:string,voice_id:string,gain_cdb:number,pan_milli:number,send_milli:number|undefined,events:number[][])=>({
		origin:{instruction_index:null,chunk:null,rule},role,voice_id,window:[0,960000],window_fade_samples:0,gain_cdb,pan_milli,
		...(send_milli===undefined ? {} : {send_milli}),
		events:events.map(([at,dur,velocity_milli])=>({at,dur,degree:0,detune_cents_x100:0,velocity_milli}))
	});
	const own='song.melody.v1', nature='ground.nature';
	return {seed:'18446744073709551615',cycle:{sample_rate:48000,beat_samples:60000,beats_per_bar:4,bars:4,length_samples:960000},
		tuning:{tradition:'western'},form:{bpm_x100:4800},swell:[{at_milli:0},{at_milli:250}],
		layers:[
			layer(own,'Melody','pluck.soft',-450,-60,540,Array.from({length:14},(_,i)=>[i*60000,24000,700])),
			layer(own,'Vocal','formant.solo.a',-600,4,540,[[840000,90000,800]]),
			layer(own,'Texture','formant.lead.u',-1400,-104,900,[[0,480000,500],[480000,480000,500]]),
			layer(own,'Texture','strings.low',-1000,0,300,[[0,600000,600]]),
			layer(own,'Texture','bell.glass',-1600,320,undefined,[[120000,20000,400]]),
			layer(own,'Pulse','drum.great',-600,0,500,[[0,60000,1000]]),
			layer(own,'Pulse','modal.wood',-900,300,400,[[180000,12000,500]]),
			layer(nature,'Noise','noise.wave.rise',-900,0,undefined,[[300000,150000,900]]),
			layer(nature,'Noise','noise.wave.break',-700,-880,undefined,[[450000,60000,900],[455000,60000,700]]),
			layer(nature,'Noise','noise.wave.wash',-1200,0,undefined,[[520000,200000,800]]),
		],...over};
}

test('a written song plays exactly as written in Quiet',()=>{
	const text=JSON.stringify(song(),null,1);
	assert.equal(exhibitionMix(text,'quiet'),text);
});

test('a faster style keeps the notes of a written song, and its waves in one piece',()=>{
	const original=song(), text=JSON.stringify(original), end=(e:any)=>e.at+e.dur;
	for(const [mode,speed] of [['beat',1.18],['festival',1.09]] as const) {
		const mix=JSON.parse(exhibitionMix(text,mode)), k=mix.cycle.beat_samples/original.cycle.beat_samples;
		assert.ok(Math.abs(k*speed-1)<.001);
		assert.equal(mix.cycle.length_samples,16*mix.cycle.beat_samples);
		assert.equal(mix.layers.length,original.layers.length);
		for(const [i,l] of mix.layers.entries()) {
			const before=original.layers[i];
			for(const key of ['voice_id','role','origin'] as const) assert.deepEqual(l[key],before[key]);
			assert.equal(l.events.length,before.events.length);
			for(const [j,e] of l.events.entries()) {
				const prior=before.events[j], written=prior.velocity_milli;
				assert.ok(Math.abs(e.at-prior.at*k)<=.5 && Math.abs(end(e)-end(prior)*k)<=.5);
				if(mode==='beat' && l.role==='Pulse' && written<1000) assert.ok(e.velocity_milli>written && e.velocity_milli<1000);
				else assert.equal(e.velocity_milli,written);
			}
			if(before.origin.rule==='ground.nature') for(const key of ['gain_cdb','pan_milli','send_milli'] as const) assert.equal(l[key],(before as any)[key]);
		}
		// The rise still ends where the wave breaks, and the wash follows it.
		const [rise,surf,wash]=mix.layers.slice(7).map((l:any)=>l.events);
		assert.equal(end(rise[0]),surf[0].at);
		assert.ok(surf[0].at<surf[1].at && end(surf[1])<=wash[0].at);
	}
});

test('the tune of a written song stays in front, told by role and not by voice',()=>{
	const original=song(), text=JSON.stringify(original);
	assert.deepEqual(original.layers.map(songPart),['tune','tune','backing','backing','backing','strike','strike',undefined,undefined,undefined]);
	for(const mode of ['beat','festival'] as const) {
		const mix=JSON.parse(exhibitionMix(text,mode)).layers;
		const lift=(i:number)=>mix[i].gain_cdb-original.layers[i].gain_cdb;
		for(const tune of [0,1]) for(const backing of [2,3,4]) assert.ok(lift(tune)>lift(backing));
		assert.ok(mix.every((l:any)=>l.gain_cdb<=0));
		assert.equal(mix[0].pan_milli,-60);
		assert.equal(mix[3].pan_milli,0);
		const other=structuredClone(original);
		for(const l of other.layers) l.voice_id='keys.tine';
		assert.deepEqual(JSON.parse(exhibitionMix(JSON.stringify(other),mode)).layers.map((l:any)=>l.gain_cdb),mix.map((l:any)=>l.gain_cdb));
	}
	const beat=JSON.parse(exhibitionMix(text,'beat')).layers, festival=JSON.parse(exhibitionMix(text,'festival')).layers;
	// The heaviest strike gains on the backing without coming nearer the ceiling.
	assert.ok(beat[5].gain_cdb<=original.layers[5].gain_cdb);
	assert.ok(beat[5].gain_cdb-beat[2].gain_cdb>800);
	for(const i of [0,2,4,5]) {
		const send=original.layers[i].send_milli ?? 1000;
		assert.ok(beat[i].send_milli<send);
		assert.ok(festival[i].send_milli>=send);
	}
	assert.ok(festival[2].pan_milli<-200);
	assert.ok(festival[4].pan_milli>400 && festival[4].pan_milli<1000);
});

test('a song at the ceiling is lowered as a whole, nature with it',()=>{
	const hot=song();
	hot.layers[0].gain_cdb=0;
	const mix=JSON.parse(exhibitionMix(JSON.stringify(hot),'festival')).layers;
	assert.equal(mix[0].gain_cdb,0);
	assert.ok(mix[7].gain_cdb<hot.layers[7].gain_cdb);
	assert.equal(mix[7].gain_cdb-mix[2].gain_cdb,hot.layers[7].gain_cdb-hot.layers[2].gain_cdb);
});

test('recorded strikes join the wood of a written song and leave its own drums alone',async()=>{
	const read=async()=>new Float32Array(64).fill(.5);
	const of=(voice:string)=>JSON.stringify(song({layers:song().layers.filter(l=>l.voice_id===voice)}));
	assert.equal(await percussion(of('drum.great'),read),undefined);
	assert.ok(await percussion(of('modal.wood'),read));
});

test('the opening release overlaps the entry without ducking its first attack twice',()=>{
	const layer=(voice_id:string,at:number,dur:number)=>({voice_id,role:'Melody',origin:{rule:'exhibition.painting.v1'},
		gain_cdb:-800,pan_milli:0,events:[{at,dur,velocity_milli:1000}]});
	const text=JSON.stringify({cycle:{beat_samples:20000,beats_per_bar:4,bars:60,length_samples:4800000},
		swell:[{at_milli:0},{at_milli:66}],layers:[layer('formant.solo.e',240000,80000),
		layer('pluck.soft',320000,40000),layer('pluck.soft',400000,40000)]});
	for(const mode of ['quiet','beat','festival'] as const) {
		const [end,entry,later]=JSON.parse(exhibitionMix(text,mode)).layers.map((l:any)=>l.events[0]);
		assert.ok(end.at+end.dur>entry.at);
		assert.equal(entry.velocity_milli,730);
		assert.equal(later.velocity_milli,1000);
	}
});

test('percussion uses existing attacks, including tails across the seam, with a clean offline fallback',async()=>{
	const layer={voice_id:'modal.wood',gain_cdb:-500,pan_milli:0,window:[0,96000],
		events:[{at:95998,velocity_milli:800},{at:2,velocity_milli:0}]};
	const text=JSON.stringify({cycle:{length_samples:96000},layers:[layer]});
	const edit=await percussion(text,async()=>new Float32Array([.1,.2,.3,.2]));
	const whole=new Float32Array(14),split=new Float32Array(14);
	edit!(whole,95997);
	edit!(split.subarray(0,6),95997);
	edit!(split.subarray(6),0);
	assert.deepEqual(split,whole);
	assert.equal(whole[0],0);
	assert.ok(whole[6]>0);
	assert.equal(whole[10],0);
	assert.equal(await percussion(text,async()=>{throw Error('offline');}),undefined);
});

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
