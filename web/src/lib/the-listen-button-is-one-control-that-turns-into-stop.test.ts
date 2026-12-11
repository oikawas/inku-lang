// Run with: npm run test:unit  (node:test, no test dependency)
//
// Listen (music-core S5): a saved work's Onpu, played from the canvas.
//
// L-1: one button turns from Listen into Stop; the two never stand side by side.
// L-2: it stands first on the right corner row, before the 3D switch, with the
//      fullscreen button still last.
// L-3: it answers to work_tools, by its own class (T-102's rule).
// L-4: it shows on the development server 5173 and never in a release bundle;
//      nothing on the release path sets VITE_ONPU_LISTEN (Q3).
// L-5: a keyboard presses it, a screen reader hears what it does, and the
//      seam jump is offered in developer mode only.
// L-6: the page names a synthesizer directory that is there.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { onpuListenEnabled } from './features/onpu/listen-flag.ts';

const here = path.dirname(new URL(import.meta.url).pathname);
const web = path.resolve(here, '../..');
const product = path.resolve(web, '..');
const read = (relative: string) => fs.readFileSync(path.join(here, relative), 'utf8');

const BUTTON = read('./features/onpu/ListenButton.svelte');
const PANEL = read('./components/CanvasPanel.svelte');
const ARTWORK = read('./features/canvas/CanvasArtworkWorkspace.svelte');
const PAGE = read('../routes/+page.svelte');

const markup = BUTTON.slice(BUTTON.indexOf('</script>'), BUTTON.indexOf('<style>'));

test('L-1: one button turns from Listen into Stop', () => {
	assert.equal((markup.match(/<button\b/g) ?? []).length, 2, 'Listen and the developer seam jump, nothing else');
	assert.equal((markup.match(/class="canvas-listen-btn"/g) ?? []).length, 1);
	assert.match(markup, /aria-label=\{sounding \? t\(\)\.canvasListenStop : t\(\)\.canvasListen\}/);
	assert.match(markup, /aria-pressed=\{sounding\}/);
	assert.match(BUTTON, /if \(sounding\) player\.stop\(\);\s*else if \(workId && !blockedReason\) player\.play\(workId\);/);
	// Stop can always be pressed: a draw that starts while the sound plays
	// must not leave a sound with no way to end it.
	assert.match(markup, /disabled=\{!sounding && \(!workId \|\| !!blockedReason\)\}/);
	assert.doesNotMatch(BUTTON, /canvasListenStop[^}]*canvasListen[^}]*<button/s, 'no second button for Stop');
});

test('L-2: first on the right corner row, before the 3D switch', () => {
	const right = ARTWORK.slice(ARTWORK.indexOf('<div class="canvas-corner-controls canvas-corner-right"'));
	const listen = right.indexOf('{@render listenControl?.()}');
	const threeD = right.indexOf('{@render leadingCornerControls?.()}');
	const fullscreen = right.indexOf('canvas-presentation-btn');
	assert.ok(listen > 0 && listen < threeD && threeD < fullscreen);
	assert.match(PANEL, /listenControl=\{onpuListen \? listenControl : undefined\}/);
	assert.match(PANEL, /<ListenButton workId=\{listenWorkId\} blockedReason=\{listenBlockedReason\} \{developerMode\} \/>/);
	// An unsaved candidate over its parent plays nothing.
	assert.match(PANEL, /const listenWorkId = \$derived\(unsavedRefinementPreview \|\| !result \? null : currentHistoryId\);/);
});

test('L-3: Listen answers to work_tools by its own class', () => {
	const rules = PAGE.slice(PAGE.indexOf('/* UI modes change visibility only.'));
	const block = rules.slice(0, rules.indexOf('display: none;'));
	for (const cls of ['canvas-listen-btn', 'canvas-listen-seam-btn']) {
		const named = block.match(new RegExp(`\\.(ui-hide-[a-z-]+) :global\\(\\.${cls}\\)`, 'g')) ?? [];
		assert.equal(named.length, 1, `${cls} is named ${named.length} times`);
		assert.match(named[0], /^\.ui-hide-work-tools /);
	}
});

test('L-4: the development server shows Listen, a release bundle does not', () => {
	assert.equal(onpuListenEnabled({ DEV: true }), true, '5173 runs vite dev');
	assert.equal(onpuListenEnabled({ DEV: false }), false, 'a release is vite build');
	assert.equal(onpuListenEnabled({}), false);
	assert.equal(onpuListenEnabled({ DEV: false, VITE_ONPU_LISTEN: '1' }), true);
	assert.equal(onpuListenEnabled({ DEV: true, VITE_ONPU_LISTEN: 'off' }), false);
	assert.match(PANEL, /const onpuListen = onpuListenEnabled\(import\.meta\.env\);/);

	// The release path: the image builds with `npm run build` (vite build,
	// DEV false) and nothing on it sets the override.
	const dockerfile = fs.readFileSync(path.join(web, 'Dockerfile'), 'utf8');
	assert.match(dockerfile, /RUN npm run build/);
	const release = [
		path.join(web, 'Dockerfile'),
		path.join(product, 'compose.yaml'),
		...fs.readdirSync(path.join(product, 'deploy')).filter((name) => /\.ya?ml$/.test(name)).map((name) => path.join(product, 'deploy', name)),
		...fs.readdirSync(path.join(product, '.github/workflows')).map((name) => path.join(product, '.github/workflows', name))
	];
	for (const file of release) {
		assert.doesNotMatch(fs.readFileSync(file, 'utf8'), /VITE_ONPU_LISTEN/, `${path.relative(product, file)} sets the Listen flag`);
	}
});

test('L-5: the keyboard presses it and the screen reader hears it', () => {
	assert.match(markup, /<button\s+type="button"\s+class="canvas-listen-btn"/, 'a real button: Enter and Space press it');
	assert.match(markup, /<span class="listen-live" role="status" aria-live="polite">\{liveText\}<\/span>/);
	for (const key of ['onpuPreparing', 'onpuPlaying', 'onpuStopped', 'onpuInterrupted']) assert.match(BUTTON, new RegExp(`t\\(\\)\\.${key}`));
	assert.match(BUTTON, /\.canvas-listen-btn:focus-visible/);
	assert.match(markup, /\{#if developerMode && snapshot\.status === 'playing'\}\s*<Tooltip[^>]*>\s*<button\s+type="button"\s+class="canvas-listen-seam-btn"/);
});

test('L-6: the page names a synthesizer directory that is there', () => {
	const generated = read('./features/onpu/build.generated.ts');
	const directory = generated.match(/directory: '(onpu\/[0-9a-f]{8})'/)?.[1];
	assert.ok(directory, 'build.generated.ts names no directory');
	for (const name of ['inku_onpu.wasm', 'onpu-worker.js', 'THIRD_PARTY_NOTICES.txt', 'provenance.json']) {
		assert.ok(fs.existsSync(path.join(web, 'static', directory, name)), `${directory}/${name} is missing`);
	}
	const worker = fs.readFileSync(path.join(web, 'static', directory, 'onpu-worker.js'), 'utf8');
	assert.equal(worker, fs.readFileSync(path.join(web, 'scripts/onpu-worker.js'), 'utf8'), 'the served Worker is the source');
});
