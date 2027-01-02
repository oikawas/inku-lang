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

// Failure: numbers of 32 bits in the WASM give the marks of an object, or the
// Score's own, other courses, outlines and streaks than the flat picture has.
test('the installed WASM draws an object word as the flat picture does', async () => {
	const web = new URL('../../../../', import.meta.url);
	const { viewerUrl } = JSON.parse(readFileSync(new URL('installation.json', import.meta.url), 'utf8'));
	const wasm = new URL('static' + viewerUrl.replace('index.html', 'wasm/'), web);
	const adapter = await import(new URL('score_adapter.js', wasm).href);
	adapter.initSync({ module: readFileSync(new URL('score_adapter_bg.wasm', wasm)) });
	const fixture = (name: string) => readFileSync(new URL('../experiments/ddl-3d/fixtures/object-marks.' + name, web), 'utf8');
	const flat = fixture('svg'), { ok, error, scene } = JSON.parse(adapter.prepare_scene(fixture('json')));
	assert.equal(ok, true, error);
	assert.deepEqual(scene.marks.map((mark: { appearance: { objectBox?: number[] } }) => !!mark.appearance.objectBox), [true, false, false, false]);
	for (const { sourceIndex, appearance } of scene.marks) {
		const drawn = appearance.svg.match(/ (d|seed)="[^"]+"/g);
		assert.ok(drawn.length > (appearance.objectBox ? 10 : 1));
		for (const part of drawn) assert.ok(flat.includes(part), `mark ${sourceIndex}: ${part.slice(0, 80)}`);
	}
});

test('the shapes are the same without the DDL, which the exhibition leaves out', async () => {
	const web = new URL('../../../../', import.meta.url);
	const registration = JSON.parse(readFileSync(new URL('installation.json', import.meta.url), 'utf8'));
	const viewer = new URL('static' + registration.viewerUrl, web), wasm = new URL('wasm/', viewer);
	const adapter = await import(new URL('score_adapter.js', wasm).href);
	adapter.initSync({ module: readFileSync(new URL('score_adapter_bg.wasm', wasm)) });
	// The installed worker itself, with the test in the place of its page.
	type Packet = Record<string, unknown> & { meshes: unknown[]; inputDigest: string };
	let answer = (_: { ok: boolean; error?: string; packet: Packet }) => {};
	const page = { location: { origin: 'null' }, postMessage: (data: Parameters<typeof answer>[0]) => answer(data), onmessage: (_: unknown) => {} };
	Object.defineProperty(globalThis, 'self', { configurable: true, value: page });
	try {
		await import(new URL(registration.prepareWorker, viewer).href);
		const { request, ddl } = JSON.parse(readFileSync(new URL('../core/crates/inku-onpu-compose/tests/fixtures/works/w02_one_red_circle.json', web), 'utf8'));
		const work = { score: request.score, render_seed: '42', render_canvas_aspect_ratio: 1, render_color_map: request.options.resolved_color_map };
		const made = (ddl?: string) => new Promise<Packet>((resolve, reject) => {
			answer = ({ ok, error, packet }) => ok ? resolve(packet) : reject(Error(error));
			page.onmessage({ data: { inputJson: JSON.stringify({ ...work, ddl }), wasmUrl: new URL('score_adapter.js', wasm).href } });
		});
		const [whole, bare] = [await made(ddl), await made()];
		assert.deepEqual([whole.chunkSource, bare.chunkSource], ['ddl', 'no_ddl']);
		assert.ok(whole.meshes.length);
		for (const key of new Set([...Object.keys(whole), ...Object.keys(bare)])) if (!['chunks', 'chunkSource', 'inputDigest'].includes(key)) assert.deepEqual(bare[key], whole[key], key);
	} finally {
		Reflect.deleteProperty(globalThis, 'self');
	}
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
