import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { askBeforeUnload, leaveUnasked } from './page-leave.ts';
import { leaveWritingMessage } from './unfinished-writing.ts';
import { ja } from '../../i18n/ja.ts';
import { en } from '../../i18n/en.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

test('picking and removing use the file-only check; signing out uses all unfinished fields', () => {
	const page = read('../../../routes/+page.svelte');
	for (const fn of ['chooseBatchTextFile', 'removeBatchTextFile']) {
		const code = page.slice(page.indexOf(`async function ${fn}`)).split('\n\t}')[0];
		assert.match(code, /confirmReplaceBatchSource\(batch\.writingLostByRemovingTextFile\(\)\)/);
	}
	const signOut = page.slice(page.indexOf('async function signOut')).split('\n\t}')[0];
	assert.match(signOut, /work\.unfinishedWriting/);
	assert.match(signOut, /askToLeave\(lost, 'sign-out'\)/);
	assert.equal(leaveWritingMessage(['batchFile'], en), 'Not drawn yet: the chosen text file.');
	assert.equal(leaveWritingMessage(['batch', 'batchFile'], ja),
		'バッチの記述の書きかけは、まだ保存していません。\n選んだテキストファイルは、まだ描いていません。');
});

function unload(holds: boolean): boolean {
	let asked = false;
	askBeforeUnload({ preventDefault() { asked = true; } }, holds);
	return asked;
}

test('the browser asks only while something unsaved would go', () => {
	assert.equal(unload(false), false);
	assert.equal(unload(true), true);
});

test('a step the page takes by itself is not asked about, and the next one is', (context) => {
	context.mock.timers.enable({ apis: ['Date'], now: 10_000_000 });
	let went = 0;
	leaveUnasked(() => { went++; assert.equal(unload(true), false); });
	assert.equal(went, 1);
	context.mock.timers.tick(500);
	assert.equal(unload(true), false, 'a helper address may be opened a moment later');
	context.mock.timers.tick(1000);
	assert.equal(unload(true), true, 'the page stayed, and is looked after again');
});

test('each holder of unsaved writing answers the same question as its own way out', () => {
	const page = read('../../../routes/+page.svelte');
	assert.match(page, /onbeforeunload=\{\(event\) => askBeforeUnload\(event, writingLostByUnload\(\) \|\| grab\.keeping \|\| examples\.dirty\)\}/);
	assert.match(page, /function writingLostByUnload\(\): boolean \{\s*return keptWriting\.waiting \|\| !!session\.currentUser && !demoRunning && work\.unfinishedWriting\.length > 0;/);
	const editor = read('../../components/DdlEditorDialog.svelte');
	assert.match(editor, /onbeforeunload=\{\(event\) => askBeforeUnload\(event, closeQuestion\(\) !== 'none'\)\}/);
	assert.match(editor, /function closeQuestion\(\)[^\n]*\{\s*if \(!open \|\| drawing\) return 'none';\s*return editorCloseQuestion\(/);
	assert.match(editor, /const question = closeQuestion\(\);/);
	const edit = read('../../components/WorkEditDialog.svelte');
	assert.match(edit, /onbeforeunload=\{\(event\) => askBeforeUnload\(event, holdsChange\(\)\)\}/);
	assert.match(edit, /return holdsUnsavedWriting\(\{ text: draft, settled: openedDraft, drawing \}\);/);
	assert.match(edit, /if \(!holdsChange\(\)\) \{ close\(\); return; \}/);
});

test('signing out asks in the app, and the page\'s own reload is not asked about twice', () => {
	const page = read('../../../routes/+page.svelte');
	assert.equal((page.match(/onLogout=\{\(\) => void signOut\(\)\}/g) ?? []).length, 2);
	assert.match(page, /const lost: WritingField\[\] = \[\.\.\.\(writingLostByUnload\(\) \? work\.unfinishedWriting : \[\]\), \.\.\.\(examples\.dirty \? \['examples' as const\] : \[\]\)\];\s*if \(!\(await askToLeave\(lost, 'sign-out'\)\)\) return;\s*await session\.logout\(\);/);
	const settings = read('../settings/state.svelte.ts');
	assert.match(settings, /reloadPage: \(\) => leaveUnasked\(\(\) => window\.location\.reload\(\)\)/);
	assert.match(settings, /openHelper: \(url\) => leaveUnasked\(\(\) => window\.location\.assign\(url\)\)/);
	assert.match(read('../settings/ChatGPTSettings.svelte'), /href=\{connection\.helperUrl\} onclick=\{\(\) => leaveUnasked\(/);
});
