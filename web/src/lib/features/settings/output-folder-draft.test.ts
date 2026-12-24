import assert from 'node:assert/strict';
import { test } from 'node:test';
import '../../../../scripts/svelte-ssr-test-hooks.mjs';

const { createOutputFolderDraft } = await import('./output-folder-draft.svelte.ts');

function folder(accept: (sent: string) => string | null) {
	let status = { output_dir: '/data/outputs' };
	const sent: string[] = [];
	const draft = createOutputFolderDraft({
		status: () => status,
		save: async (dir) => { sent.push(dir); const taken = accept(dir); if (taken !== null) status = { output_dir: taken }; }
	});
	return { draft, sent, replace: (dir: string) => { status = { output_dir: dir }; } };
}

test('typing saves nothing; Save sends the folder once and rests when nothing is left to save', async () => {
	const { draft, sent } = folder((dir) => dir);
	assert.equal(draft.canSave, false);
	await draft.save();
	draft.type('/data/new');
	assert.deepEqual([draft.value, draft.saved, draft.canSave, sent.length], ['/data/new', '/data/outputs', true, 0]);
	const first = draft.save();
	assert.equal(draft.canSave, false, 'not twice while it is on its way');
	await Promise.all([first, draft.save()]);
	assert.deepEqual(sent, ['/data/new']);
	assert.deepEqual([draft.value, draft.canSave], ['/data/new', false]);
});

test('the field shows the folder as the Server wrote it down', async () => {
	const { draft } = folder((dir) => dir.replace(/\/$/, ''));
	draft.type('/data/new/');
	await draft.save();
	assert.deepEqual([draft.value, draft.canSave], ['/data/new', false]);
});

test('a refused folder stays to be corrected, and a setting saved beside it leaves the typing alone', async () => {
	const { draft, sent, replace } = folder(() => null);
	draft.type('/nowhere');
	await draft.save();
	assert.deepEqual([draft.value, draft.canSave, sent], ['/nowhere', true, ['/nowhere']]);
	replace('/data/outputs');
	assert.deepEqual([draft.value, draft.saved], ['/nowhere', '/data/outputs']);
});
