import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { SETTINGS_KEYS, readInput, settingsStorage } from './host';
import { pageStyles } from './pageStyles';
import { holdContext, onpuAnswer, pauseNowOrOnceStarted, soundOverSilentSwitch, takeSound, tellPlaying } from './player';

const result = { score: { instructions: [] }, svg: '<svg/>', render_seed: '18446744073709551615' };
const given = { work: { id: 'w', title: 't', description: 'd', result }, language: 'en', textScale: 1.2, tooltips: false,
	settings: { 'inku.ddl3d.museum.style': 'beat', 'inku-lang': 'ja', 'inku.ddl3d.museum.other': 'x' } };

// Failure: a seed loses digits, a foreign key becomes a choice, or half a work is mounted.
test('the shell input is read from text or object and refused when the work is not whole', () => {
	const read = readInput(JSON.stringify(given));
	assert.equal(read.work.result.render_seed, '18446744073709551615');
	assert.deepEqual(read.settings, { 'inku.ddl3d.museum.style': 'beat' });
	assert.deepEqual([read.language, read.textScale, read.tooltips], ['en', 1.2, false]);
	assert.throws(() => readInput({ ...given, work: { ...given.work, result: { score: {} } } }));
});

// Failure: a choice is not handed back to the shell, or the language is handed back with it.
test('the stand-in storage gives back what it was given and tells of the five choices only', () => {
	const told: Record<string, string>[] = [];
	const storage = settingsStorage({ 'inku.ddl3d.museum.style': 'beat' }, values => told.push(values));
	assert.equal(storage.getItem('inku.ddl3d.museum.style'), 'beat');
	storage.setItem('inku-lang', 'en');
	storage.setItem('inku.ddl3d.museum.style', 'beat');
	storage.setItem('inku.ddl3d.museum.background', 'stars');
	assert.deepEqual(told, [{ 'inku.ddl3d.museum.style': 'beat', 'inku.ddl3d.museum.background': 'stars' }]);
	// The Web's modules own these names; a renamed one would not be kept.
	const web = ['museumIntro', 'museumStyle', 'museumSky', 'museumView']
		.map(name => readFileSync(new URL(`../lib/features/experimental-3d/${name}.ts`, import.meta.url), 'utf8')).join('');
	for (const key of SETTINGS_KEYS) assert.ok(web.includes(`'${key}'`), key);
});

// Failure: a work without an Onpu is played as an empty one, or a failed shell looks like one.
test('the shell answers the Onpu as the Server would', async () => {
	const signal = new AbortController().signal;
	const text = await onpuAnswer(async () => '{}')('w', signal);
	assert.deepEqual([text.status, await text.text()], [200, '{}']);
	assert.equal((await onpuAnswer(async () => null)('w', signal)).status, 422);
	assert.equal((await onpuAnswer(async () => { throw Error(); })('w', signal)).status, 500);
});

// Failure: an interruption stops the performance, or the player's own pause is taken for one.
test('the player hears only a running context; a taken sound goes aside', async () => {
	let state = 'running', taken = 0, heard = 0;
	const real = {
		get state() { return state; },
		onstatechange: null as (() => void) | null,
		resume: async () => { throw Error(); },
		suspend: async () => undefined
	};
	const held = holdContext(real as never, () => taken++);
	held.onstatechange = () => heard++;
	const become = (next: string) => { state = next; real.onstatechange!(); };
	await held.suspend();
	become('suspended');
	assert.deepEqual([taken, heard], [0, 0]);
	await held.resume();
	assert.equal(taken, 1);
	become('running');
	become('suspended');
	become('interrupted');
	assert.deepEqual([taken, heard], [3, 1]);
	const calls: string[] = [];
	for (const status of ['playing', 'loading', 'paused'] as const)
		takeSound({ snapshot: { status } as never, pause: () => calls.push('pause') }, () => calls.push('end'));
	assert.deepEqual(calls, ['pause', 'end']);
});

// Failure: the shell keeps the screen lit over a paused performance or is told twice,
// headphones taken out while it is made ready leave it to sound, or a browser without
// `audioSession` fails.
test('the shell hears when the performance sounds; a pause asked early is kept', () => {
	const listeners = new Set<(snapshot: never) => void>();
	let status = 'idle';
	const become = (next: string) => {
		status = next;
		for (const listener of listeners) listener({ status } as never);
	};
	const player = {
		get snapshot() { return { status } as never; },
		subscribe: (listener: (snapshot: never) => void) => {
			listeners.add(listener);
			return () => void listeners.delete(listener);
		},
		pause: () => { if (status === 'playing') become('paused'); }
	};
	const told: boolean[] = [];
	tellPlaying(player, on => told.push(on));
	become('loading');
	pauseNowOrOnceStarted(player);
	assert.equal(status, 'loading');
	become('playing');
	assert.deepEqual([status, told], ['paused', [true, false]]);
	become('playing');
	become('paused');
	assert.deepEqual(told, [true, false, true, false]);
	const navigator = { audioSession: { type: 'auto' } };
	soundOverSilentSwitch(navigator);
	assert.equal(navigator.audioSession.type, 'playback');
	soundOverSilentSwitch({});
});

// Failure: a rule is renamed in the app's page and the exhibition's page loses it silently.
test('the room takes its rules from the app page, and stops when one is gone', () => {
	const page = readFileSync(new URL('../routes/+page.svelte', import.meta.url), 'utf8');
	const styles = pageStyles(page);
	assert.match(styles, /\.exhibit-dark, html\[data-theme='dark'\] \{[^}]*--floating-control-bg/);
	assert.match(styles, /\.ghost-btn:hover:not\(:disabled\) \{/);
	assert.match(styles, /html\[data-tooltips='off'\] \.tooltip-bubble \{/);
	assert.doesNotMatch(styles, /:global/);
	assert.throws(() => pageStyles(page.replace(':global(.ghost-btn) {', ':global(.spare) {')), /ghost-btn/);
});
