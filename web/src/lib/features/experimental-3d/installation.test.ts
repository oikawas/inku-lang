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
