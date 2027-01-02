// What the exhibition's page (build:exhibit) was made from, so that a shell's
// build can tell an old page from a current one.
//
//   node scripts/exhibit-source.mjs <build-exhibit>
//
// fails when a source the page was made from has changed, and otherwise prints
// the manifest. The folder names of the viewer and the synthesizer carry no
// promise: compare `viewer.engineVersion` with the app core's drawing version,
// and run build-onpu-wasm.mjs --check-current for the synthesizer.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const web = resolve(fileURLToPath(new URL('..', import.meta.url)));

/** `sources` are paths from web/. */
export function sourceHash(sources) {
	const hash = createHash('sha256');
	for (const name of [...sources].sort()) {
		const bytes = readFileSync(join(web, name));
		hash.update(`${name}\0${bytes.length}\0`).update(bytes);
	}
	return hash.digest('hex');
}

/** The drawing version the registered viewer makes its shapes with. */
export async function viewerEngineVersion(viewerUrl) {
	const wasm = new URL('static' + viewerUrl.replace('index.html', 'wasm/'), pathToFileURL(web + '/'));
	const adapter = await import(new URL('score_adapter.js', wasm).href);
	adapter.initSync({ module: readFileSync(new URL('score_adapter_bg.wasm', wasm)) });
	const work = JSON.parse(readFileSync(new URL('../core/crates/inku-onpu-compose/tests/fixtures/works/w02_one_red_circle.json', pathToFileURL(web + '/')), 'utf8'));
	const answer = JSON.parse(adapter.prepare_scene(JSON.stringify({
		score: work.request.score, render_seed: '42', render_canvas_aspect_ratio: 1,
		render_color_map: work.request.options.resolved_color_map
	})));
	const version = answer.scene?.engineVersion ?? answer.engineVersion;
	if (!answer.ok || version === undefined) throw Error(answer.error ?? 'no engine version');
	return String(version);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
	const manifest = JSON.parse(readFileSync(join(process.argv[2] ?? join(web, 'build-exhibit'), 'exhibit.json'), 'utf8'));
	if (sourceHash(manifest.sources) !== manifest.sourceHash) {
		console.error('exhibit page: its sources have changed since it was built');
		process.exit(1);
	}
	console.log(JSON.stringify({ ...manifest, sources: manifest.sources.length }));
}
