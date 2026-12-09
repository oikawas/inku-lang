// Run with: npm run test:unit  (node:test, no test dependency)
//
// While a batch runs, the tab that says 「バッチ」 also carries a counter, and the
// counter reserves its widest form so the word beside it does not shuffle as the
// digits cross a boundary. That reserve is taken out of a tab which is a third
// of the row, and what was left was not enough for the word: it broke between
// its characters and the tab grew a line, which moved everything below it.
//
// Measured in the running page at a 1235px window, before the fix:
//   (3/12)        tab 38px, word on one line
//   (12/12 ↻2)    tab 46px, word on two lines
//   (120/120 ↻2)  tab 58px, word on three lines
//
// Both strings are one line each by rule now. This is a CSS fact, so it is
// asserted against the stylesheet: neither `npm run check` nor a render test
// would catch the word coming back onto two lines.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const PANEL = readFileSync(new URL('./components/InputPanel.svelte', import.meta.url), 'utf-8');

/** The body of one CSS rule, so a `nowrap` belonging to a neighbour cannot
 *  satisfy an assertion about this one. */
function ruleBody(selector: string): string {
	const start = PANEL.indexOf(`\n\t${selector} {`);
	const oneLine = PANEL.indexOf(`\n\t${selector} { `);
	if (oneLine !== -1 && (start === -1 || oneLine <= start)) {
		return PANEL.slice(oneLine, PANEL.indexOf('}', oneLine) + 1);
	}
	assert.notEqual(start, -1, `no rule for ${selector}`);
	return PANEL.slice(start, PANEL.indexOf('}', start) + 1);
}

test('T-159  the word on the batch tab cannot break across lines', () => {
	assert.match(ruleBody('.tab-label'), /white-space:\s*nowrap/);
});

test('T-160  the counter beside it cannot break either', () => {
	// "(12/12 ↻2)" carries a space, which is a break opportunity of its own.
	assert.match(ruleBody('.tab-progress'), /white-space:\s*nowrap/);
});

test('T-161  the counter is still reserved at its widest, which is why the room is tight', () => {
	// The reserve is the reason the word had too little room. If it were dropped
	// the wrap would go away for the wrong reason -- and the word would start
	// shuffling sideways on every digit boundary instead.
	assert.match(PANEL, /min-width:\s*\{batchProgressWidth\}ch/);
	// The picture batch counts on the same tab, so the reserve follows whichever runs.
	assert.match(PANEL, /2 \* String\(progressTotal\)\.length \+ 3/);
	assert.match(PANEL, /progressTotal = \$derived\(folderRunning \? imageFolder\.total : batchTotal\)/);
});

test('T-1003  a running tab shows its run by the moving line alone, still under reduced motion', () => {
	// The blinking dot beside the word is gone for everyone (2026-12-09); the
	// line under the tab travels back and forth, and stands lit when the OS
	// asks for reduced motion.
	assert.doesNotMatch(PANEL, /tab-running-dot/);
	// It rests a moment at each end (2026-12-09; later that day 1.5x faster and
	// the hold halved again): 0.8375s = 0.01875s hold + 0.8s ease-in-out travel
	// + 0.01875s hold, and alternate joins the two holds into 0.0375s.
	assert.match(PANEL, /animation: tabrun 0\.8375s linear infinite alternate/);
	assert.match(PANEL, /0%, 2\.239% \{ background-position: -33\.3333% 0; animation-timing-function: ease-in-out; \}/);
	assert.match(PANEL, /97\.761%, 100% \{ background-position: 133\.3333% 0; animation-timing-function: linear; \}/);
	assert.match(PANEL, /@media \(prefers-reduced-motion: reduce\) \{\s*\.panel-tab\.running::before \{ background: var\(--accent\); animation: none; \}/);
});
