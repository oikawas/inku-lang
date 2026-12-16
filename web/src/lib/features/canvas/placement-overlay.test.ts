import test from 'node:test';
import assert from 'node:assert/strict';
import { grab, visibleMarks, labelOffset } from './placement-overlay.ts';
import type { Mark, Placement } from '../ddl-editor/placement-states.ts';
test('show the core marks and a recorded mark without parsing number strings', () => {
	const rows = ['cross', 'frame', 'line', 'turn'].map(
		(shape, index) =>
			({
				index,
				quoted: shape !== 'turn',
				overlay: { shape, x: 0.125, y: 0.75 },
				previous: index === 1 ? { shape, x: 0.5, y: 0.5 } : null
			}) as Placement
	);
	const shown = visibleMarks([...rows, { ...rows[0], overlay: null }]);
	assert.deepEqual(
		shown.map((p) => p.overlay?.shape),
		['cross', 'frame', 'line', 'turn']
	);
	assert.equal(shown[1].previous?.x, 0.5);
	assert.equal(shown[1].overlay?.x, 0.125);
});
test('an unquoted named range has a draggable frame, a bare numeric range only a preview', () => {
	const named = { kind: 'range', words: 'bottom right', quoted: false, overlay: { shape: 'frame' } } as Placement;
	assert.deepEqual(visibleMarks([named, { ...named, words: '' }]), [named]);
});

test('the mark owns its pointer and forwards screen coordinates to move', () => {
	let pan = true,
		prevented = false;
	const calls: unknown[] = [];
	const finish = grab(
		{
			pointerId: 3,
			clientX: 111,
			clientY: 222,
			preventDefault() {
				prevented = true;
			},
			stopPropagation() {
				pan = false;
			}
		},
		{ width: 320, height: 240 },
		1,
		(i, d) => calls.push([i, d])
	);
	assert(!pan && prevented);
	finish({ pointerId: 2, clientX: 1, clientY: 2 });
	finish({ pointerId: 3, clientX: 151, clientY: 221 });
	assert.deepEqual(calls, [[1, [111, 222, 151, 221, 320, 240]]]);
});

test('turn labels extend beyond the handle and leave the cross label clear', () => {
	const turn = { shape: 'turn', x: 0.5, y: 0.5, width: 0.09, height: 0 } as Mark;
	const cross = { shape: 'cross', cx: 0.5, cy: 0.5 } as Mark;
	assert.deepEqual(labelOffset(turn, [turn]), { edge: '14px', side: '-50%' });
	assert.equal(labelOffset(cross, [turn]).side, '23px');
	const down = { ...turn, width: 0, height: 0.09 };
	assert.equal(labelOffset(down, [down]).side, '14px');
	assert.equal(labelOffset(cross, [down]).side, 'calc(-100% - 23px)');
	assert.equal(labelOffset(cross, [{ ...down, x: 0.7 }]).side, '23px');
});
