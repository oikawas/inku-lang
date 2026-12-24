// Run with: npm run test:unit  (node:test, no test dependency)
//
// The rail's UI mode button carried the same picture in all three modes -- a
// frame with one divider -- so it said neither what it did nor which mode was
// on. It also carried a 4x2px dot that is not visible at the 22px the rail
// draws its icons at. The rail is collapsed by default and only draws the mode
// name when expanded, so the icon was the whole of what a reader got.
//
// It is three bars of falling length now, and how many of them are solid is
// which mode is on (author's choice, 2026-08-13, from three candidates seen at
// their real size). Since 2026-12-07 the bars are the designer's 16 x 16 icons
// rail-ui-mode-simple / custom / full (2026-12-07-rail-v1): a held-back bar is
// drawn faint and dotted, so the count is in the shape and not in colour alone.
//
// T-53 (the icon is drawn from the mode, and the three modes are drawn
// differently), T-54 (the mark that said nothing is gone), T-55 (the menu is
// listed in the order the icon draws).
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import { normalizeUiMode } from '../uiMode.ts';
import { INKU_ICON_SHAPES } from '../icons/inkuIconShapes.ts';

const RAIL = readFileSync(new URL('./AppRail.svelte', import.meta.url), 'utf8');
const SETTINGS = readFileSync(new URL('../features/settings/AppearanceSettings.svelte', import.meta.url), 'utf8');
const MANUAL_JA_URL = new URL('../../../../manual/ja/image-creation.md', import.meta.url);
const MANUAL_EN_URL = new URL('../../../../manual/en/image-creation.md', import.meta.url);
const MANUAL_JA = existsSync(MANUAL_JA_URL) ? readFileSync(MANUAL_JA_URL, 'utf8') : null;
const MANUAL_EN = existsSync(MANUAL_EN_URL) ? readFileSync(MANUAL_EN_URL, 'utf8') : null;

/** The three modes uiMode.ts can hand the rail. */
const MODES = ['simple', 'full', 'custom'];

// ------------------------------------------------------------------- T-53

/** Each mode's icon, read from the rail's own table. */
function iconOf(mode: string): string {
	const table = RAIL.match(/const UI_MODE_ICON = \{([^}]*)\} as const satisfies Record<UiMode, InkuIconName>;/);
	assert.ok(table, 'the rail has no mode -> icon table');
	const found = table[1].match(new RegExp(`\\b${mode}: '([a-z-]+)'`));
	assert.ok(found, `no icon for ${mode}`);
	return found[1];
}

/** The bars of an icon: [length, solid] for each `M3 ..h..` stroke; a faint, dotted path is a held-back bar. */
function barsOf(mode: string): [number, boolean][] {
	const shape = (INKU_ICON_SHAPES as Record<string, string>)[iconOf(mode)];
	assert.ok(shape, `${iconOf(mode)} is not in the shape table`);
	const bars: [number, boolean][] = [];
	for (const path of shape.matchAll(/<path d="([^"]*)"([^>]*)\/>/g)) {
		const faint = /opacity="0\.\d+"/.test(path[2]) && /stroke-dasharray=/.test(path[2]);
		for (const bar of path[1].matchAll(/M3 ([\d.]+)h([\d.]+)/g)) bars.push([Number(bar[2]), !faint]);
	}
	return bars.sort((x, y) => y[0] - x[0]);
}

/** How many bars each mode leaves solid, read from the icon itself. */
function solidBars(mode: string): number {
	return barsOf(mode).filter(([, solid]) => solid).length;
}

test('T-53  the icon is drawn from the mode that is on', () => {
	// Not a static name: the mode picks the icon, so a rail that had gone back
	// to one picture for all three would fail here.
	assert.match(RAIL, /<span class="rail-icon"><InkuIcon name=\{UI_MODE_ICON\[uiMode\]\} rail \/><\/span>/);
	// And that lookup can only ever be one of the three, so every value it
	// produces has an icon.
	for (const mode of [...MODES, 'nonsense', null, undefined]) {
		assert.ok(MODES.includes(normalizeUiMode(mode)), String(mode));
	}
	assert.equal(new Set(MODES.map(iconOf)).size, 3);
});

test('T-53  it is three bars, and each has a length of its own', () => {
	for (const mode of MODES) {
		const lengths = barsOf(mode).map(([length]) => length);
		assert.equal(lengths.length, 3, mode);
		// Falling, so the mark reads as an amount rather than as three of a thing.
		assert.equal(new Set(lengths).size, 3, mode);
	}
});

test('T-53  the three modes are not drawn the same', () => {
	// simple holds two bars back, custom one, full none; the solid ones are the longest.
	assert.deepEqual([solidBars('simple'), solidBars('custom'), solidBars('full')], [1, 2, 3]);
	for (const mode of MODES) {
		const solid = barsOf(mode).map(([, isSolid]) => isSolid);
		assert.deepEqual(solid, [...solid].sort((x, y) => Number(y) - Number(x)), `${mode}: a faint bar is never longer than a solid one`);
	}
});

/** Check an ordering against the icon instead of copying the expected names. */
function assertFollowsIcon(listed: string[]): void {
	assert.deepEqual([...listed].sort(), [...MODES].sort(), 'the surface lists all three exactly once');
	assert.deepEqual(listed.map(solidBars), [1, 2, 3]);
}

// ------------------------------------------------------------------- T-55

test('T-55  the menu is listed in the order the icon draws', () => {
	const menu = RAIL.slice(RAIL.indexOf('class="rail-user-menu ui-mode-menu"'));
	const listed = [...menu.slice(0, menu.indexOf('</div>')).matchAll(/selectUiMode\('(\w+)'\)/g)].map(
		(match) => match[1]
	);
	// The claim, executed against the icon rather than restated: the list rises
	// by how much interface each mode shows, so the middle amount is in the
	// middle. It read simple / full / custom before, which put it last.
	assertFollowsIcon(listed);
});

test('T-56  the settings dialog is listed in the order the icon draws', () => {
	const options = SETTINGS.slice(SETTINGS.indexOf('class="settings-radio-set ui-mode-options"'));
	const listed = [...options.slice(0, options.indexOf('</div>')).matchAll(/name="ui-mode" value="(\w+)"/g)].map(
		(match) => match[1]
	);
	assertFollowsIcon(listed);
});

test('T-57  both manuals list the modes in the order the icon draws', {
	skip: MANUAL_JA === null || MANUAL_EN === null
		? 'manual is intentionally absent from the deployed server tree'
		: false
}, () => {
	assert.ok(MANUAL_JA !== null && MANUAL_EN !== null);
	const names: Record<string, string> = {
		シンプル: 'simple',
		カスタム: 'custom',
		フル: 'full',
		Simple: 'simple',
		Custom: 'custom',
		Full: 'full'
	};
	const japanese = [...MANUAL_JA.matchAll(/^\| (シンプル|カスタム|フル)UI \|/gm)].map((match) => names[match[1]]);
	const english = [...MANUAL_EN.matchAll(/^\| (Simple|Custom|Full) UI \|/gm)].map((match) => names[match[1]]);
	assertFollowsIcon(japanese);
	assertFollowsIcon(english);
});

// ------------------------------------------------------------------- T-54

test('T-54  the frame that meant nothing, and the dot nobody could see, are gone', () => {
	// The old glyph drew its divider with a gradient stop and hung a 4x2 dot in
	// the corner. Neither survives, and since the rail draws its marks with the
	// shared icons, no mark is drawn with CSS pseudo-elements or span bars.
	assert.doesNotMatch(RAIL, /\.ui-mode-icon::before/);
	assert.doesNotMatch(RAIL, /\.ui-mode-icon::after/);
	assert.doesNotMatch(RAIL, /linear-gradient\(90deg, transparent 35%/);
	assert.doesNotMatch(RAIL, /ui-mode-bar|user-icon|gear-icon|theme-icon|tooltip-icon/);
});
