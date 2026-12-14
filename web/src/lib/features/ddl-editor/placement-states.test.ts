import test from 'node:test';
import assert from 'node:assert/strict';
import { ja } from '../../i18n/ja.ts';
import { en } from '../../i18n/en.ts';
import { placementStateBody, tagAction, placementLabels, type Placement } from './placement-states.ts';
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

test('an orientation with no overlay still has a tag and a binding action', () => {
	const angle = { kind: 'angle', quoted: true, flags: [], overlay: null, state: 'numbers_changed' } as unknown as Placement;
	for (const lang of [ja, en]) {
		assert.equal(tagAction(placementLabels(angle, lang)[0], lang), 'bind');
		assert.deepEqual(placementLabels({ ...angle, state: 'unplaced' }, lang), [lang.placementEmpty]);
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
