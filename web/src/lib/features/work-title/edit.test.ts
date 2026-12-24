import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const runeHost = globalThis as unknown as Record<string, unknown>;
runeHost.$state = <T>(value: T): T => value;
const { WorkTitleEdit } = await import('./edit.svelte.ts');
const { HistoryMutationError } = await import('../history/mutations.ts');

test('a title being typed stays with its work when another picture comes', async () => {
	const edit = new WorkTitleEdit();
	edit.open('old', '灯台', '海の灯台');
	edit.draft = '夜の灯台';
	edit.follow('new');
	assert.equal(edit.workId, 'old');
	assert.equal(edit.of, '海の灯台');
	assert.equal(edit.draft, '夜の灯台');
	assert.equal(edit.open('new', null, ''), false, 'one title at a time: nothing typed is replaced');
	const saves: [string, string][] = [];
	await edit.save(async (id, title) => { saves.push([id, title]); return title; });
	assert.deepEqual(saves, [['old', '夜の灯台']], 'saved to the work it was typed for');
	assert.equal(edit.workId, null);
	assert.deepEqual(edit.saved, { id: 'old', title: '夜の灯台' });
});

test('an editor with nothing typed closes with its work', () => {
	const edit = new WorkTitleEdit();
	edit.open('old', '灯台', '');
	edit.follow('old');
	assert.equal(edit.workId, 'old');
	edit.follow('new');
	assert.equal(edit.workId, null);
});

test('a refused title keeps the text and says why, also after the picture was replaced', async () => {
	const edit = new WorkTitleEdit();
	edit.open('old', null, '');
	edit.draft = '夜';
	await edit.save(async () => { edit.follow('new'); throw new HistoryMutationError(422, 'title_too_long'); });
	assert.equal(edit.error, 'too_long');
	assert.equal(edit.draft, '夜');
	await edit.save(async () => { throw new Error('offline'); });
	assert.equal(edit.error, 'failed');
	assert.equal(edit.saving, false);
	edit.draft = 'a\nb';
	await edit.save(async () => { throw new Error('not sent'); });
	assert.equal(edit.error, 'control_character');
});

test('the title being typed is asked about before the page or the account goes', () => {
	const page = readFileSync(new URL('../../../routes/+page.svelte', import.meta.url), 'utf8');
	assert.match(page, /titleWriting: \(\) => titleEdit\.writing/);
	assert.match(page, /function resetAfterSignedOut\(\): void \{[\s\S]*?titleEdit\.close\(\);/);
});
