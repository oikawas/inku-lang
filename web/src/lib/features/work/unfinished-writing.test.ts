import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { en } from '../../i18n/en.ts';
import { ja } from '../../i18n/ja.ts';
import { editorCloseQuestion, holdsUnsavedWriting, leaveQuestion, leaveWritingMessage, lossByGoingOn, unfinishedWriting, writingLostByNew, writingLostByOpening, writingLostByRun } from './unfinished-writing.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const PAGE = read('../../../routes/+page.svelte');

for (const [name, box, expected] of [
	['the text the page put there', { text: '月', settled: '月' }, false],
	['a rewritten text', { text: '月と舟', settled: '月' }, true],
	['a first text in an empty box', { text: '月', settled: '' }, true],
	['only the spaces around it changed', { text: '\n 月 \n', settled: '月' }, false],
	['an emptied box', { text: '  ', settled: '月' }, false],
	['no box at all', { text: null, settled: null }, false],
	['a text being drawn', { text: '月と舟', settled: '月', drawing: true }, false],
	['a sent text no work was saved from', { text: '月と舟', settled: '月と舟', unsaved: true }, true],
] as const) test(`unsaved writing: ${name}`, () => assert.equal(holdsUnsavedWriting(box), expected));

test('opening a work loses the description and the instructions, and the source note only to a picture work', () => {
	const kept = { text: 'a', settled: 'a' }, written = { text: 'b', settled: 'a' };
	assert.deepEqual(unfinishedWriting({ description: kept, instructions: written, sourceNote: kept }), ['instructions']);
	const all = ['description', 'instructions', 'sourceNote'] as const;
	assert.deepEqual(writingLostByOpening(all, { imageWork: false, batch: false }), ['description', 'instructions']);
	assert.deepEqual(writingLostByOpening(all, { imageWork: true, batch: false }), [...all]);
	assert.deepEqual(writingLostByOpening(all, { imageWork: null, batch: false }), [...all], 'the work is not known yet');
	assert.deepEqual(writingLostByOpening(all, { imageWork: true, batch: true }), ['description', 'instructions'], 'the batch tab stays');
	assert.deepEqual(writingLostByNew(all, 'single'), ['description', 'instructions']);
	assert.deepEqual(writingLostByNew(all, 'image'), ['instructions', 'sourceNote']);
	assert.deepEqual(writingLostByNew(all, 'batch'), ['instructions']);
	assert.equal(leaveWritingMessage(['description', 'instructions'], ja), '記述・指示書の書きかけは、まだ保存していません。');
});

test('closing the instruction editor offers the draft where one can be kept', () => {
	const editor = { value: 'edited', opened: 'saved', draft: null, canKeepDraft: true };
	assert.equal(editorCloseQuestion(editor), 'discard-or-draft');
	assert.equal(editorCloseQuestion({ ...editor, canKeepDraft: false }), 'discard');
	assert.equal(editorCloseQuestion({ ...editor, value: ' saved\n' }), 'none');
	assert.equal(editorCloseQuestion({ ...editor, draft: 'edited' }), 'none', 'the draft already holds it');
	assert.equal(editorCloseQuestion({ ...editor, draft: 'older' }), 'discard-or-draft');
	assert.equal(editorCloseQuestion({ ...editor, value: '', opened: '' }), 'none');
	const dialog = read('../../components/DdlEditorDialog.svelte');
	// ×, Cancel, the backdrop and Escape are one way out.
	assert.equal((dialog.match(/onclick=\{requestClose\}/g) ?? []).length, 3);
	assert.equal((dialog.match(/onClose\(\)/g) ?? []).length, 2, 'closed only by requestClose: unasked, or with the draft saved');
	const edit = read('../../components/WorkEditDialog.svelte');
	assert.doesNotMatch(edit, /onclick=\{close\}/);
	assert.match(edit, /oncancel=\{\(event\) => \{ if \(event\.cancelable\) \{ event\.preventDefault\(\); requestClose\(\); \} \}\}\s*onclose=\{closedByBrowser\}/);
});

test('every way the author opens another work asks first, and only the automatic ones do not', () => {
	// Each function that shows a work, and whether it asks before it does.
	const functions = [...PAGE.matchAll(/^\t?(?:async )?function (\w+)\([^\n]*\{\n([\s\S]*?)^\t?\}$/gm)];
	const opening = functions.filter(([, , body]) => /loadIterationItem\(/.test(body));
	const asked = opening.filter(([, , body]) => {
		const ask = body.search(/await leave(?:Writing|ForPlace)\(/);
		return ask >= 0 && ask < body.search(/loadIterationItem\(|history\.(?:move|movePage|jumpToPage)\(/);
	}).map(([, name]) => name).sort();
	assert.deepEqual(asked, ['gotoHistoryLatestPage', 'gotoHistoryNewerPage', 'gotoHistoryOldestPage', 'gotoHistoryOlderPage', 'gotoLatest', 'gotoNext', 'gotoOldest', 'gotoPrev', 'jumpToHistoryPage', 'openLibraryWork', 'openLineageNode', 'openLineageNodeInCanvas', 'openStripWork'].sort());
	const unasked = opening.map(([, name]) => name).filter((name) => !asked.includes(name)).sort();
	// Sign-in, the child a run saved, the child a refinement saved, a sign-in after an expiry, and the work kept from moved things.
	assert.deepEqual(unasked, ['focusLatestRefinementChild', 'loadIteration', 'putPageWritingBack', 'showGrabbedWork', 'showNewLineageChild']);
	// No component is handed the bare opener.
	assert.doesNotMatch(PAGE, /=\{(?:\([^)]*\) => (?:void )?)?loadIteration(?:Item)?\b/);
	assert.match(PAGE, /destination !== 'refine' && !\(await leaveWriting\(item\)\)/, 'refining keeps the boxes');
});

test('staying keeps the lineage map and starts no refinement', () => {
	assert.match(read('../../components/CanvasPanel.svelte'), /if \(!\(await onOpenLineageNode\(node\)\)\) return;\n\t\tonSetRefineWild/);
	assert.match(read('../../components/LineagePanel.svelte'), /if \(await onOpenNodeInCanvas\(node\)\) browsingState\.overviewOpen = false;/);
});

test('batch text and undrawn pictures are asked about where they would go, and named for what they are', () => {
	const all = ['description', 'instructions', 'sourceNote', 'batch', 'picture', 'folder'] as const;
	const written = { text: 'b', settled: null };
	assert.deepEqual(unfinishedWriting({ batch: written, picture: written, folder: { ...written, drawing: true } }), ['batch', 'picture']);
	assert.deepEqual(writingLostByOpening(all, { imageWork: true, batch: false }), ['description', 'instructions', 'sourceNote', 'picture']);
	assert.deepEqual(writingLostByOpening(all, { imageWork: false, batch: false }), ['description', 'instructions']);
	assert.deepEqual(writingLostByNew(all, 'image'), ['instructions', 'sourceNote', 'picture']);
	assert.deepEqual(writingLostByNew(all, 'batch'), ['instructions', 'batch']);
	assert.deepEqual(writingLostByNew(all, 'folder'), ['instructions', 'folder']);
	assert.equal(leaveWritingMessage(['picture'], ja), '選んだ画像は、まだ描いていません。');
	assert.equal(leaveWritingMessage(['sourceNote', 'picture'], ja), `${ja.imageProvenanceLabel}の書きかけは、まだ保存していません。\n選んだ画像は、まだ描いていません。`);
	// What a run the author starts puts its results over.
	for (const run of ['demo', 'batch', 'folder', 'fork'] as const) assert.deepEqual(writingLostByRun(all, run), ['instructions'], run);
	assert.deepEqual(writingLostByRun(all, 'batch-again'), ['instructions', 'batch']);
	assert.deepEqual(writingLostByRun(all, 'new-instructions'), ['description', 'instructions']);
});

test('the runs the author starts ask first, and what shows by itself does not replace the boxes', () => {
	assert.match(PAGE, /onStart=\{\(\) => work\.startRun\('demo', /);
	assert.match(PAGE, /onResumeBatch=\{\(\) => continueBatch\(resumeInterruptedBatch\)\}/);
	assert.match(PAGE, /onRetryBatchFailures=\{\(\) => continueBatch\(retryFailedBatch\)\}/);
	// New instructions: the question about the paper names the writing, so only one is asked.
	assert.match(PAGE, /describeApiError, signal\), paperId, lost\);\s*if \(fit === null\) return false;\s*if \(fit === 'inherit' && !\(await askToLeave\(lost, /);
	// A trashed work's neighbour is shown only where nothing would be replaced.
	assert.match(PAGE, /if \(writingLostByShowing\(item\)\.length > 0\) work\.dropDisplayedWork\(\);\s*else loadIterationItem\(item\);/);
	assert.match(PAGE, /function resumeBatchLatestFollow\(\): void \{\s*\/\/[^\n]*\s*if \(work\.unfinishedWriting\.includes\('instructions'\)\) return;/);
	for (const call of ['authorDescription(sourceText', 'authorDdl(nextDdl, {\n\t\tsourceText', 'paintOne(sourceText']) assert.ok(PAGE.includes(`work.keepWriting(() => work.${call}`), call);
});

test('what was moved in the picture goes with the picture, and every way to lose it asks', () => {
	const all = ['description', 'batch', 'title', 'moved'] as const;
	assert.deepEqual(unfinishedWriting({ moved: { text: '2', settled: null } }), ['moved']);
	assert.deepEqual(unfinishedWriting({ moved: { text: null, settled: null } }), []);
	assert.deepEqual(writingLostByOpening(['moved'], { imageWork: false, batch: true }), ['moved']);
	for (const tab of ['single', 'batch', 'folder', 'image'] as const) assert.ok(writingLostByNew(all, tab).includes('moved'), tab);
	for (const run of ['draw', 'demo', 'batch', 'batch-again', 'folder', 'fork', 'new-instructions'] as const) assert.ok(writingLostByRun(all, run).includes('moved'), run);
	assert.deepEqual(writingLostByRun(['description', 'instructions', 'moved'], 'draw'), ['moved'], 'drawing one work asks about the rest in its own way');
	assert.equal(leaveWritingMessage(['moved'], ja), ja.grabLeaveMessage);
	assert.equal(leaveWritingMessage(['description', 'moved'], ja).split('\n').length, 2);
	// The windows that draw without touching the boxes, and refining from the library.
	assert.equal((PAGE.match(/confirmFallbackRefine\(parent\)\) \|\| !\(await leaveMoved\(\)\)\) return false;/g) ?? []).length, 3);
	assert.match(PAGE, /destination === 'refine' && !\(await leaveMoved\(\)\)/);
	assert.match(PAGE, /movedWriting: \(\) => grab\.writing/);
});

test('the question is about what goes: the moves alone, the writing alone, or both', () => {
	for (const labels of [ja, en]) {
		const asked = (lost: Parameters<typeof leaveQuestion>[0], step: Parameters<typeof leaveQuestion>[1]) => { const { heading, cancelLabel } = leaveQuestion(lost, step, labels); return [heading, cancelLabel]; };
		assert.deepEqual(asked(['moved'], 'open'), [labels.grabLeaveOpenHeading, labels.grabLeaveStay]);
		assert.deepEqual(asked(['moved'], 'new'), [labels.grabLeaveNewHeading, labels.grabLeaveStay]);
		assert.deepEqual(asked(['moved'], 'sign-out'), [labels.grabLeaveSignOutHeading, labels.grabLeaveStay]);
		assert.deepEqual(asked(['description'], 'open'), [labels.leaveWritingOpenHeading, labels.leaveWritingStay]);
		assert.deepEqual(asked(['description', 'moved'], 'open'), [labels.leaveWritingOpenHeading, labels.leaveWritingStayHere]);
		assert.equal(leaveQuestion(['description', 'moved'], 'open', labels).message.split('\n').length, 2);
		const signOut = leaveQuestion(['examples'], 'sign-out', labels);
		assert.deepEqual([signOut.heading, signOut.message], [labels.leaveWritingSignOutHeading, labels.leaveWritingMessage([labels.examplesTitle])]);
	}
	assert.equal(ja.grabLeaveOpenHeading, '動かした物を捨てて移りますか？');
	assert.deepEqual(lossByGoingOn([], ja), []);
	assert.equal(lossByGoingOn(['moved'], ja).at(-1), ja.grabLeaveGoes);
	assert.equal(lossByGoingOn(['moved', 'description'], ja).at(-1), ja.leaveWritingGoes);
});
