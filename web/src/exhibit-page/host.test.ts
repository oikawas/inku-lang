import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { readInput, settingsStorage } from './host';
import { pageStyles } from './pageStyles';
import { onpuAnswer } from './player';

const result = { score: { instructions: [] }, svg: '<svg/>', render_seed: '18446744073709551615' };
const given = { work: { id: 'w', title: 't', description: 'd', result }, onpu: '{}', language: 'en', textScale: 1.2,
	settings: { 'inku.ddl3d.museum.style': 'beat', 'inku-lang': 'ja' } };

// Failure: a seed loses digits, a foreign key becomes a choice, or half a work is mounted.
test('the shell input is read from text or object and refused when the work is not whole', () => {
	const read = readInput(JSON.stringify(given));
	assert.equal(read.work.result.render_seed, '18446744073709551615');
	assert.deepEqual(read.settings, { 'inku.ddl3d.museum.style': 'beat' });
	assert.deepEqual([read.language, read.textScale], ['en', 1.2]);
	assert.throws(() => readInput({ ...given, work: { ...given.work, result: { score: {} } } }));
	assert.throws(() => readInput({ ...given, onpu: undefined }));
});

// Failure: a choice is not handed back to the shell, or the language is handed back with it.
test('the stand-in storage gives back what it was given and tells of the exhibition choices only', () => {
	const told: Record<string, string>[] = [];
	const storage = settingsStorage({ 'inku.ddl3d.museum.style': 'beat' }, values => told.push(values));
	assert.equal(storage.getItem('inku.ddl3d.museum.style'), 'beat');
	storage.setItem('inku-lang', 'en');
	storage.setItem('inku.ddl3d.museum.style', 'beat');
	storage.setItem('inku.ddl3d.museum.background', 'stars');
	assert.deepEqual(told, [{ 'inku.ddl3d.museum.style': 'beat', 'inku.ddl3d.museum.background': 'stars' }]);
});

// Failure: a work without an Onpu is played as an empty one.
test('a work without an Onpu is answered as the Server answers it', async () => {
	const answer = await onpuAnswer(null)('w', new AbortController().signal);
	assert.deepEqual([answer.ok, answer.status], [false, 422]);
});

// Failure: a rule is renamed in the app's page and the exhibition's page loses it silently.
test('the room takes its rules from the app page, and stops when one is gone', () => {
	const page = readFileSync(new URL('../routes/+page.svelte', import.meta.url), 'utf8');
	const styles = pageStyles(page);
	assert.match(styles, /\.exhibit-dark, html\[data-theme='dark'\] \{[^}]*--floating-control-bg/);
	assert.match(styles, /\.ghost-btn:hover:not\(:disabled\) \{/);
	assert.doesNotMatch(styles, /:global/);
	assert.throws(() => pageStyles(page.replace(':global(.ghost-btn) {', ':global(.spare) {')), /ghost-btn/);
});
