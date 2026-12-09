// Run with: node --import ./scripts/ts-extensionless-resolve.mjs --test src/lib/tooltipShift.test.ts
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { tooltipShiftX } from './tooltipShift.ts';

test('a tooltip bubble slides only as far as it runs past the clipping box', () => {
	// The measured case: a 210px bubble centred on a card's `#` button at x -21..189,
	// in a library grid whose visible span is 10..800.
	assert.equal(tooltipShiftX({ left: -21, right: 189 }, { left: 10, right: 800 }), 35);
	// The last card of a row, past the right edge.
	assert.equal(tooltipShiftX({ left: 700, right: 910 }, { left: 10, right: 800 }), -114);
	// A bubble that fits stays where it is, so other tooltips look unchanged.
	assert.equal(tooltipShiftX({ left: 100, right: 310 }, { left: 10, right: 800 }), 0);
	// Wider than the room: the left edge, where the text starts, stays in view.
	assert.equal(tooltipShiftX({ left: 0, right: 300 }, { left: 10, right: 200 }), 14);
});
