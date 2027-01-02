// Run with: npm run test:unit  (node:test, no test dependency)
//
// Listen (music-core S5): a saved work's Onpu, played from the canvas.
//
// L-1: one button offers Listen, Pause and Resume.
// L-2: it stands first on the right corner row, before Exhibit, with the
//      fullscreen button still last.
// L-3: it answers to work_tools, by its own class (T-102's rule).
// L-4: Listen and WAV export are available in release builds.
// L-5: a keyboard presses it, a screen reader hears what it does, and the
//      seam jump is offered in developer mode only.
// L-6: the page names a synthesizer directory that is there.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { en } from './i18n/en';
import { ja } from './i18n/ja';

const here = path.dirname(new URL(import.meta.url).pathname);
const web = path.resolve(here, '../..');
const read = (relative: string) => fs.readFileSync(path.join(here, relative), 'utf8');

const BUTTON = read('./features/onpu/ListenButton.svelte');
const PANEL = read('./components/CanvasPanel.svelte');
const ARTWORK = read('./features/canvas/CanvasArtworkWorkspace.svelte');
const PAGE = read('../routes/+page.svelte');
const MUSEUM = read('./features/experimental-3d/Museum.svelte');

const markup = BUTTON.slice(BUTTON.indexOf('</script>'), BUTTON.indexOf('<style>'));

test('L-1: one button offers Listen, Pause and Resume', () => {
	assert.equal((markup.match(/<button\b/g) ?? []).length, 3, 'one playback button and two developer seeks');
	assert.equal((markup.match(/class="canvas-listen-btn"/g) ?? []).length, 1);
	assert.match(markup, /aria-label=\{buttonLabel\}/);
	assert.match(BUTTON, /playing \? t\(\)\.canvasListenPause : paused \? t\(\)\.canvasListenResume/);
	assert.match(BUTTON, /if \(playing\) player\.pause\(\)/);
	assert.match(BUTTON, /if \(paused\) player\.resume\(\)/);
	assert.match(markup, /disabled=\{!loading && !playing && \(!workId \|\| !!blockedReason\)\}/);
	assert.match(markup, /<InkuIcon name=\{loading \|\| playing \? 'btn-onpu-pause' : 'btn-onpu-play'\} \/>/);
});

test('L-2: first on the right corner row, before Exhibit', () => {
	const right = ARTWORK.slice(ARTWORK.indexOf('<div class="canvas-corner-controls canvas-corner-right"'));
	const listen = right.indexOf('{@render listenControl?.()}');
	assert.ok(PANEL.includes('<Museum player={sound.player}'));
	assert.doesNotMatch(PANEL, /Ddl3DModeSwitch|Ddl3DHost/);
	const exhibit = right.indexOf('{@render leadingCornerControls?.()}');
	const fullscreen = right.indexOf('canvas-presentation-btn');
	assert.ok(listen > 0 && listen < exhibit && exhibit < fullscreen);
	assert.match(MUSEUM, /<Tooltip placement="top-left" text=\{t\(\)\.museumLaunch\}>/);
	assert.match(MUSEUM, /aria-label=\{t\(\)\.museumLaunch\}/);
	assert.deepEqual([ja.museumLaunch, en.museumLaunch], ['展示を始める・音が鳴ります', 'Enter exhibition with sound']);
	assert.match(MUSEUM, /disabled=\{status==='loading'\|\|status==='stopping'\}/);
	assert.match(MUSEUM, /<InkuIcon name="btn-exhibit" \/>/);
	assert.match(MUSEUM, /\.museum-launch\{width:34px;height:34px/);
	assert.match(MUSEUM, /\.museum-launch :global\(\.inku-icon\)\{width:18px;height:18px\}/);
	assert.match(PANEL, /\{listenControl\}/);
	assert.match(PANEL, /<ListenButton workId=\{listenWorkId\} blockedReason=\{listenBlockedReason\} \{developerMode\} \/>/);
	// Exhibit can be made anew while the music plays, and hears only of changes.
	assert.match(MUSEUM, /status=current\.snapshot\.status;\s*return current\.subscribe\(/);
	// An unsaved candidate over its parent plays nothing.
	assert.match(PANEL, /const listenWorkId = \$derived\(unsavedRefinementPreview \|\| !result \? null : currentHistoryId\);/);
});

test('L-3: Listen answers to work_tools by its own class', () => {
	const rules = PAGE.slice(PAGE.indexOf('/* UI modes change visibility only.'));
	const block = rules.slice(0, rules.indexOf('display: none;'));
	for (const cls of ['canvas-listen-btn', 'canvas-listen-seam-btn', 'canvas-listen-position']) {
		const named = block.match(new RegExp(`\\.(ui-hide-[a-z-]+) :global\\(\\.${cls}\\)`, 'g')) ?? [];
		assert.equal(named.length, 1, `${cls} is named ${named.length} times`);
		assert.match(named[0], /^\.ui-hide-work-tools /);
	}
});

test('L-4: Listen and saved-work WAV export are available in release builds', () => {
	const exportMenu = read('./components/SavedWorkExportMenu.svelte');
	assert.doesNotMatch(PANEL + exportMenu, /onpuListenEnabled|VITE_ONPU_LISTEN|import\.meta\.env\.DEV/);
	assert.match(PANEL, /\{listenControl\}/);
	assert.match(exportMenu, /onclick=\{\(\) => exportAs\(\{ form: 'wav' \}\)\}/);
	assert.match(exportMenu, /case 'wav': return exportWav\(target\)/);
});

test('the info panel shows the runtime Onpu version with a missing-value fallback', () => {
	assert.match(PAGE, /typeof data\.onpu_engine_version === 'string' \? data\.onpu_engine_version : null/);
	assert.match(PAGE, /provenanceLabelRenderEngine[\s\S]*?provenanceLabelOnpuEngine[\s\S]*?currentOnpuEngineVersion \?\? t\(\)\.historyVersionNotRecorded/);
});

test('L-5: the keyboard presses it and the screen reader hears it', () => {
	assert.match(markup, /<button\s+type="button"\s+class="canvas-listen-btn"/, 'a real button: Enter and Space press it');
	assert.match(markup, /<span class="listen-live" role="status" aria-live="polite">\{liveText\}<\/span>/);
	for (const key of ['onpuPreparing', 'onpuPlaying', 'onpuPaused', 'onpuResumed', 'onpuStopped', 'onpuInterrupted']) assert.match(BUTTON, new RegExp(`t\\(\\)\\.${key}`));
	assert.match(BUTTON, /\.canvas-listen-btn:focus-visible/);
	assert.match(BUTTON, /canSeek = \$derived\(developerMode && \(playing \|\| paused\)\)/);
	const developer = markup.slice(markup.indexOf('{#if canSeek}'), markup.indexOf('<span class="listen-live"'));
	assert.match(developer, /<Tooltip[^>]+text=\{t\(\)\.onpuSeekBeforeSeam\}>\s*<button[^]*?aria-label=\{t\(\)\.onpuSeekBeforeSeam\}[^]*?player\.skipToSeam\(\)[^]*?<InkuIcon name="btn-onpu-last-10"/);
	assert.match(developer, /<Tooltip[^>]+text=\{t\(\)\.onpuSeekForward\}>\s*<button[^]*?aria-label=\{t\(\)\.onpuSeekForward\}[^]*?player\.skipForward\(\)[^]*?<InkuIcon name="btn-onpu-forward-10"/);
	assert.match(developer, /class="canvas-listen-position"[^>]*>\{formatOnpuPosition/);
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
