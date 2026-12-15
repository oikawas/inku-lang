import test from 'node:test';
import { completionWordsHint } from './completion-range-states.ts';
import assert from 'node:assert/strict';
import { ja } from '../../i18n/ja.ts';
import { en } from '../../i18n/en.ts';
import { placementCheck, placementStateBody, tagAction, placementLabels, placementHintCount, type Placement } from './placement-states.ts';
test('consumed and manual empty phrases can look alike while A3 keeps its own hint', () => {
	const empty = { quoted:true, state:'unplaced' } as Placement;
	const old = { quoted:false, state:'words_changed' } as Placement;
	const placements = [empty, empty, old];
	assert.equal(placementHintCount({pending:1, placements}), 1);
	assert.equal(placementHintCount({pending:0, placements:[empty,old]}), 0);
	assert.throws(() => placementHintCount({pending:1, placements:[old]}));
	assert.equal(completionWordsHint([{state:'words_changed',utf16_start:0,utf16_end:12}],ja),ja.ddlCompletionWordsHint(1));
});
test('each active tag offers one operation and information tags offer none', () => {
	const rows = ['placed', 'unrecorded', 'words_changed', 'numbers_changed', 'unplaced'].map(
		(state) => ({ state, quoted: true, flags: [] }) as unknown as Placement
	);
	assert.deepEqual([ja.placementMoved,ja.placementOff,ja.placementReference,ja.placementEmpty,ja.placementFitted,ja.ddlCompletionWordsTag].map(label=>tagAction(label,ja)),['bind','refit','again',undefined,undefined,undefined]);
	assert.deepEqual(
		rows.map((p) => placementLabels(p, ja)),
		[[], [], ['言葉を直した'], ['言葉から離れた'], ['まだ置いていない']]
	);
	assert.deepEqual(placementLabels({ ...rows[0], flags: ['law_fitted', 'reference_moved'] }, ja), [
		'法則が合わせた',
		'参照先が動いた'
	]);
	assert.deepEqual(placementLabels({ ...rows[3], flags: ['off_law'] }, en), [
		'moved from the words',
		'off the law'
	]);
	assert(!JSON.stringify(rows.map((p) => placementLabels(p, en))).includes('left_composition'));
});

test('bare turns have no placement badge, and the editor announces the LLM', () => {
 const turn = {quoted:false,flags:[],state:'unrecorded'} as unknown as Placement;
 for(const lang of [ja,en]){
 assert.deepEqual(placementLabels(turn,lang),[]);
 assert.match(lang.placementLlm,/LLM/);
 assert.match(lang.placementHint(2),/2/);
 }
});

test('new instructions request core spans with source alone, even after editing a saved work', () => {
	const source = '「円の左」（横0.2、縦0.5）に、赤い円を1個置く。';
	assert.deepEqual(placementStateBody(source, null, 'old draft'), { source });
	assert.equal(placementStateBody('', null), null);
	for (const work of [{ history_id: 'saved' }, { execution_id: 'current' }]) {
		assert.deepEqual(placementStateBody(source, work, 'signed'), { ...work, source, placement_draft: 'signed' });
	}
});

test('a failed placement check can be retried without editing the instructions', async () => {
	let calls = 0;
	const ensure = placementCheck(async () => ++calls > 1);
	const first = ensure();
	assert.equal(ensure(), first);
	assert.equal(await first, false);
	assert.equal(await ensure(), true);
	assert.equal(await ensure(), true);
	assert.equal(calls, 2);
});
