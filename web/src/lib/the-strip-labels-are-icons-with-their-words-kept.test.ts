// Run with: npm run test:unit  (node:test, no test dependency)
//
// The canvas strip's nine labels are icons (the author, 2026-12-06). There is
// no component renderer here, so this reads the sources: each item gets its own
// glyph, the glyph is hidden from assistive technology, and the written label
// stays as the icon's title and aria-label -- the model's one being the
// option's own label (it reads "Image model" on the picture tab).
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';

const read = (path: string) => fs.readFileSync(new URL(path, import.meta.url), 'utf8');
const PANEL = read('./components/CanvasPanel.svelte');
const ICON = read('./components/StatusLineIcon.svelte');

const KEYS = ['canvas_aspect', 'models', 'catalog', 'route', 'sketch', 'composition', 'wild', 'svg_size', 'created'];

// The first shape of each glyph, so a swapped or dropped glyph is caught.
const SHAPE: Record<string, RegExp> = {
	canvas_aspect: /<rect x="1\.5" y="2\.5" width="13" height="11" rx="1\.5" \/>/,
	models: /<path d="M8 2\.5v11" opacity="0\.65" \/>/,
	catalog: /<path d="M8 2a6 6 0 1 0 0 12h1a1\.4/,
	route: /<path /,
	sketch: /<(?:path|circle|rect) /,
	composition: /<(?:path|circle|rect) /,
	wild: /stroke-width="1\.6"/,
	svg_size: /<path /,
	created: /<circle /
};

function branch(key: string): string {
	const at = ICON.indexOf(`if name === '${key}'`);
	assert.ok(at >= 0, `${key} has no glyph`);
	const next = ICON.slice(at).search(/\{:else if|\{\/if\}/);
	return ICON.slice(at, at + next);
}

test('each of the nine items has its own glyph', () => {
	for (const key of KEYS) {
		assert.match(branch(key), SHAPE[key], `${key} glyph differs`);
		assert.equal((ICON.match(new RegExp(`if name === '${key}'`, 'g')) ?? []).length, 1, `${key} is drawn twice`);
	}
	assert.equal((ICON.match(/if name === '/g) ?? []).length, KEYS.length);
	// Only the in-strip draw-route glyph: the two route values stay words.
	assert.doesNotMatch(ICON, /route:read_and_draw|route:stages/);
});

test('the glyph follows the repository\'s inline svg form and the theme tokens', () => {
	assert.match(ICON, /viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1\.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"/);
	assert.match(ICON, /color: color-mix\(in srgb, var\(--fg2\) 50%, var\(--fg3\)\)/);
	// Lifted by 0.09em of the value's own font size, sized by the text scale.
	assert.match(ICON, /font-size: var\(--ui-font-size-11\);\s*translate: 0 -0\.09em;/);
	// Only the created clock is lifted further (-0.15em in all, replacing the shared value).
	assert.match(ICON, /class:render-meta-icon-created=\{name === 'created'\}/);
	assert.match(ICON, /\.render-meta-icon\.render-meta-icon-created \{ translate: 0 -0\.15em; \}/);
	assert.equal((ICON.match(/translate: 0 -/g) ?? []).length, 2, 'only the shared value and the created one');
	assert.equal((ICON.match(/render-meta-icon-created/g) ?? []).length, 2);
	assert.match(ICON, /\.render-meta-icon \{[^}]*translate: 0 -0\.09em;/);
	assert.match(ICON, /\.render-meta-icon svg \{[^}]*width: calc\(16px \* var\(--ui-text-scale\)\); height: calc\(16px \* var\(--ui-text-scale\)\);/);
	assert.doesNotMatch(ICON, /width="16"|height="16"/);
	assert.doesNotMatch(ICON.slice(ICON.indexOf('<style>')), /#[0-9a-fA-F]{3,8}\b|rgb\(/);
});

test('the written label stays as title and aria-label, the glyph being hidden', () => {
	assert.match(ICON, /<span class="render-meta-label render-meta-icon" class:render-meta-icon-created=\{name === 'created'\} role="img" aria-label=\{label\} title=\{label\}>/);
	// The generic rows pass the option's own label (the picture tab's "Image model" included).
	assert.match(PANEL, /<StatusLineIcon name=\{option\.key\} label=\{option\.label\} \/>/);
	assert.match(PANEL, /<StatusLineIcon name="svg_size" label=\{isJapanese \? '\\u30b5\\u30a4\\u30ba' : 'Size'\} \/>/);
	assert.match(PANEL, /<StatusLineIcon name="created" label=\{isJapanese \? '\\u4f5c\\u6210' : 'Created'\} \/>/);
	assert.doesNotMatch(PANEL, /<span class="render-meta-label">/);
});

test('the values stay words, so the state is not carried by colour', () => {
	assert.match(PANEL, /sketchStateShort\(statusSketchState, isJapanese\)\} \(\{option\.text\}\)/);
	assert.match(PANEL, /<strong title=\{option\.text\}>\{option\.text\}<\/strong>/);
});

test('the glyph is snapped to the device pixels by an action on the svg itself', () => {
	assert.match(ICON, /import \{ snapToDevicePixel \} from '\$lib\/actions\/snapToDevicePixel';/);
	assert.match(ICON, /<svg use:snapToDevicePixel viewBox="0 0 16 16"/);
	// The em lift stays on the span; the snap is on the svg, so the two never stack.
	assert.doesNotMatch(ICON, /<span[^>]*use:snapToDevicePixel/);
});
