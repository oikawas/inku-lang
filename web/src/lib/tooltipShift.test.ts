// Run with: node --import ./scripts/ts-extensionless-resolve.mjs --test src/lib/tooltipShift.test.ts
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { placeTooltip, tooltipShift, type TooltipPlacement } from './tooltipShift.ts';

const WINDOW = { width: 1440, height: 757 };
const BUBBLE = { width: 200, height: 30 };
const control = (left: number, top: number, size = 24) => ({ left, top, right: left + size, bottom: top + size });
const at = (left: number, top: number, placement: TooltipPlacement, bubble = BUBBLE) => placeTooltip(control(left, top), bubble, WINDOW, placement);

test('a tooltip bubble slides only as far as it runs past its bounds', () => {
	assert.equal(tooltipShift({ start: -21, end: 189 }, { start: 10, end: 800 }), 35);
	assert.equal(tooltipShift({ start: 700, end: 910 }, { start: 10, end: 800 }), -114);
	assert.equal(tooltipShift({ start: 100, end: 310 }, { start: 10, end: 800 }), 0);
	// Longer than the room: the start, where the text begins, stays in view.
	assert.equal(tooltipShift({ start: 0, end: 300 }, { start: 10, end: 200 }), 14);
});

test('a bubble with room stands on the side asked for, 8px off, its arrow on the control', () => {
	assert.deepEqual(at(700, 400, 'top'), { left: 612, top: 362, side: 'top', arrow: 100 });
	assert.deepEqual(at(700, 400, 'bottom'), { left: 612, top: 432, side: 'bottom', arrow: 100 });
	assert.deepEqual(at(700, 400, 'left'), { left: 492, top: 397, side: 'left', arrow: 15 });
	assert.deepEqual(at(700, 400, 'right'), { left: 732, top: 397, side: 'right', arrow: 15 });
	// After the dash: which way it runs from the control.
	assert.deepEqual(at(700, 400, 'top-left'), { left: 524, top: 362, side: 'top', arrow: 188 });
	assert.deepEqual(at(700, 400, 'bottom-right'), { left: 700, top: 432, side: 'bottom', arrow: 12 });
});

test('a bubble with no room on its side turns to the other one, or below', () => {
	assert.equal(at(700, 4, 'top').side, 'bottom');
	assert.equal(at(700, 725, 'bottom').side, 'top');
	assert.equal(at(20, 300, 'left').side, 'right');
	assert.equal(at(1400, 300, 'right').side, 'left');
	assert.equal(placeTooltip(control(120, 300), BUBBLE, { width: 260, height: 700 }, 'left').side, 'bottom');
});

test('wherever the control is, the whole bubble is inside the window and off the control', () => {
	const placements: TooltipPlacement[] = ['top', 'bottom', 'left', 'right', 'top-left', 'top-right', 'bottom-left', 'bottom-right'];
	for (const placement of placements) for (const left of [0, 3, 350, 700, 1100, 1416]) for (const top of [0, 3, 380, 700, 733]) {
		const box = control(left, top);
		const placed = placeTooltip(box, { width: 260, height: 80 }, WINDOW, placement);
		const label = `${placement} ${left},${top}`;
		assert.ok(placed.left >= 4 && placed.left + 260 <= 1436 && placed.top >= 4 && placed.top + 80 <= 753, label);
		assert.ok(placed.left >= box.right || placed.left + 260 <= box.left || placed.top >= box.bottom || placed.top + 80 <= box.top, `${label} covers its control`);
	}
});

test('the tooltip bubble is a popover in place, stripped of the browser\'s box, and hidden by an ancestor rule', () => {
	const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
	for (const [file, selector] of [['./components/Tooltip.svelte', 'tooltip-bubble'], ['./components/HistoryStrip.svelte', 'thumb-tooltip']]) {
		const source = read(file);
		assert.match(source, new RegExp(`class="${selector}"[^>]*popover="manual"`), file);
		assert.match(source, /tooltipLayer\(/, file);
		const rule = source.match(new RegExp(`\\t\\.${selector} \\{[^}]*\\}`))![0];
		for (const line of ['position: fixed;', 'inset: auto;', 'margin: 0;', 'overflow: visible;']) assert.ok(rule.includes(line), `${file} ${line}`);
		// A display here would keep the closed bubble on the page.
		assert.doesNotMatch(rule, /display:/, file);
	}
	// Off for the whole page, the windows drawn outside its box included; the
	// strip's description of a work is not a tooltip and stays.
	const page = read('../routes/+page.svelte');
	assert.match(page, /document\.documentElement\.dataset\.tooltips = session\.tooltipsEnabled \? 'on' : 'off';/);
	assert.match(page, /:global\(html\[data-tooltips='off'\] \.tooltip-bubble\) \{[^}]*\}/);
	assert.doesNotMatch(page, /data-tooltips='off'\] \.thumb-tooltip/);
});

test('the zoom buttons have names, since a tooltip shown on demand gives them none', () => {
	const workspace = readFileSync(new URL('./features/canvas/CanvasArtworkWorkspace.svelte', import.meta.url), 'utf8');
	for (const name of ['ZoomOut', 'ZoomIn', 'ZoomReset']) assert.match(workspace, new RegExp(`aria-label=\\{t\\(\\)\\.tooltipCanvas${name}\\}`));
});
