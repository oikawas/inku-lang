import test from 'node:test';
import assert from 'node:assert/strict';
import { ja } from '../../i18n/ja.ts';
import { en } from '../../i18n/en.ts';
import { placementCount, placementLabels, type Placement } from './placement-states.ts';
test('only edited words and empty quoted placements count towards the hint', () => {
	const rows = ['placed', 'unrecorded', 'words_changed', 'numbers_changed', 'unplaced'].map(
		(state) => ({ state, quoted: true, flags: [] }) as unknown as Placement
	);
	assert.equal(placementCount([...rows, { ...rows[2], quoted: false }]), 2);
	assert.deepEqual(
		rows.map((p) => placementLabels(p, ja)),
		[[], [], ['言葉を直した'], ['言葉から離れた'], ['まだ置いていない']]
	);
	assert.deepEqual(placementLabels({ ...rows[0], flags: ['law_fitted', 'reference_moved'] }, ja), [
		'法則が合わせた',
		'参照先が動いた'
	]);
	assert.deepEqual(placementLabels({ ...rows[3], flags: ['off_law'] }, en), [
		'Moved from the words',
		'Off the law'
	]);
	assert(!JSON.stringify(rows.map((p) => placementLabels(p, en))).includes('left_composition'));
});
