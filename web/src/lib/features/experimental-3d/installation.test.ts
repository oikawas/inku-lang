import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { samePerformanceEngine } from './protocol';

test('the installed exhibition worker and WASM can perform the current Onpu reference', async () => {
	const web = new URL('../../../../', import.meta.url);
	const read = (url: URL) => JSON.parse(readFileSync(url, 'utf8'));
	const registration = read(new URL('installation.json', import.meta.url));
	const viewer = new URL('static' + registration.viewerUrl, web);
	assert.ok(readFileSync(new URL(registration.prepareWorker, viewer)).length);
	const adapter = await import(new URL('wasm/score_adapter.js', viewer).href);
	adapter.initSync({ module: readFileSync(new URL('wasm/score_adapter_bg.wasm', viewer)) });
	const crates = new URL('../core/crates/', web);
	const { request } = read(new URL('inku-onpu-compose/tests/fixtures/works/w02_one_red_circle.json', crates));
	const music = read(new URL('inku-onpu/tests/fixtures/onpu/w02.json', crates));
	const scene = JSON.parse(adapter.prepare_scene(JSON.stringify({
		score: request.score, render_seed: '42', render_canvas_aspect_ratio: 1,
		render_color_map: request.options.resolved_color_map
	})));
	assert.equal(scene.ok, true, scene.error);
	const version = music.provenance.render_engine_version;
	assert.ok(samePerformanceEngine(scene.engineVersion, version),
		`Exhibit renderer ${scene.engineVersion}, Onpu renderer ${version}. Rebuild and register the 3D viewer.`);
});

test('the registered Onpu WASM keeps both exhibition arrangements playable', async () => {
	const { ONPU_WEB_BUILD }=await import('../onpu/build.generated');
	const { scoreMarks }=await import('./painting');
	const web=new URL('../../../../',import.meta.url);
	const bytes=readFileSync(new URL('static/'+ONPU_WEB_BUILD.directory+'/inku_onpu.wasm',web));
	const {instance}=await WebAssembly.instantiate(bytes,{});
	const api=instance.exports as unknown as {
		memory:WebAssembly.Memory;onpu_alloc(n:number):number;
		museum_arrange(a:number,b:number,c:number,d:number,e:number,f:number):number;
		onpu_synth_new(p:number,n:number):number;
	};
	const write=(bytes:Uint8Array)=>{
		const ptr=api.onpu_alloc(bytes.length);
		new Uint8Array(api.memory.buffer,ptr,bytes.length).set(bytes);
		return [ptr,bytes.length] as const;
	};
	const original=readFileSync(new URL('../core/crates/inku-onpu/tests/fixtures/onpu/w02.json',web));
	const cap=2097152,out=api.onpu_alloc(cap);
	const red={sourceIndex:0,role:'object',appearance:{bounds:[1,1,4,4]},color:'#a2342a',filled:true,primitive:'circle',opacity:1};
	for(const painting of [false,true]){
		const marks=scoreMarks({canvas:[6,6],meshes:[red,{...red,role:'pair-fill'}]},painting);
		assert.equal(marks.length,1);
		const n=api.museum_arrange(...write(original),...write(Buffer.from(JSON.stringify(marks))),out,cap);
		assert.ok(n>0);
		const song=JSON.parse(new TextDecoder().decode(new Uint8Array(api.memory.buffer,out,n)));
		assert.equal(song.layers[0].origin.rule,painting?'exhibition.painting.v1':'exhibition.chamber.v1');
		assert.equal(song.cycle.beats_per_bar,painting?3:4);
		assert.deepEqual(song.provenance,JSON.parse(original.toString()).provenance);
		assert.ok(api.onpu_synth_new(out,n)>0);
	}
	assert.equal(scoreMarks({canvas:[6,6],meshes:[{...red,opacity:0}]},true).length,0);
});
