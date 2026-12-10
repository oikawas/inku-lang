// Run with: npm run test:unit  (node:test, no test dependency)
//
// The saijiki's category headings carry a decorative icon at the left of their
// name (the author, 2026-12-10; the icon design data 2026-12-10-saijiki-v2), in
// both lists: the DDL editor's SaijikiInline and the drawer's SaijikiDrawer.
// There is no component renderer here, so this reads the sources: every
// category has an icon in the one table, every icon is in the shape table, and
// both lists draw it the same way beside the category's name only.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { INKU_ICON_SHAPES } from './icons/inkuIconShapes';
import { SAIJIKI_CATEGORY_ICON, saijikiCategoryIcon } from './icons/saijikiCategoryIcons';
import { GENERATED_SAIJIKI, GENERATED_SAIJIKI_EN } from './saijiki.generated.ts';

const read = (path: string) => fs.readFileSync(new URL(path, import.meta.url), 'utf8');

test('every saijiki category has one icon, and every icon is in the shape table', () => {
	const keys = GENERATED_SAIJIKI.map((category) => category.key);
	assert.equal(keys.length, 18);
	assert.deepEqual(GENERATED_SAIJIKI_EN.map((category) => category.key), keys);
	assert.deepEqual(Object.keys(SAIJIKI_CATEGORY_ICON), keys);
	for (const key of keys) {
		const icon = saijikiCategoryIcon(key);
		assert.ok(icon && icon in INKU_ICON_SHAPES, `${key} -> ${icon} is in the table`);
	}
	// tezawari and ji reuse the refine menu's tool and ground; the other sixteen are the saijiki's own
	assert.equal(SAIJIKI_CATEGORY_ICON.tezawari, 'menu-tool');
	assert.equal(SAIJIKI_CATEGORY_ICON.ji, 'menu-ground');
	for (const key of keys.filter((key) => key !== 'tezawari' && key !== 'ji')) assert.equal(SAIJIKI_CATEGORY_ICON[key], `saijiki-${key}`);
	// a category the table does not name keeps its heading without an icon
	assert.equal(saijikiCategoryIcon('toString'), undefined);
	assert.equal(saijikiCategoryIcon('plugin'), undefined);
});

// [file, the category heading with its icon before the name]
const LISTS: [string, RegExp][] = [
	['./components/SaijikiInline.svelte', /\{@const categoryIcon = saijikiCategoryIcon\(cat\.key\)\}\s*<div class="saijiki-cat">\s*<div class="saijiki-cat-head">\{#if categoryIcon\}<InkuIcon name=\{categoryIcon\} \/>\{\/if\}<span>\{uiIsJapanese \? cat\.label : cat\.en\}<\/span><\/div>/],
	['./components/SaijikiDrawer.svelte', /\{@const categoryIcon = saijikiCategoryIcon\(cat\.key\)\}\s*<div class="saijiki-cat">\s*<div class="saijiki-cat-head">\s*\{#if categoryIcon\}<InkuIcon name=\{categoryIcon\} \/>\{\/if\}<span class="saijiki-cat-ja">\{cat\.label\}<\/span>\s*<span class="saijiki-cat-en">\{cat\.en\}<\/span>/]
];

test('both lists draw the icon beside the category name, and only there', () => {
	for (const [file, heading] of LISTS) {
		const source = read(file);
		assert.match(source, heading, `${file} draws the category's icon before its name`);
		assert.match(source, /import \{ saijikiCategoryIcon \} from '\$lib\/icons\/saijikiCategoryIcons';/);
		// one icon per category heading: not on the bundle headings nor on the plugin heading
		assert.equal((source.match(/<InkuIcon name=\{categoryIcon\} \/>/g) ?? []).length, 1, file);
		assert.doesNotMatch(source, /<InkuIcon[^>]*>\{bundleLabel|<InkuIcon[^>]*>\s*(?:<span[^>]*>)?\{t\(\)\.saijikiPlugins\}/, file);
		// the table is not written into the list
		assert.doesNotMatch(source, /'saijiki-[a-z]+'|'menu-tool'|'menu-ground'/, file);
	}
});

test('the icon is 5px from the name, as the other labels\' icons are', () => {
	assert.match(read('./components/SaijikiInline.svelte'), /\.saijiki-cat-head \{\s*display: flex;\s*align-items: center;\s*gap: 5px;/);
	const drawer = read('./components/SaijikiDrawer.svelte');
	assert.match(drawer, /\.saijiki-cat-head \{ display: flex; align-items: baseline; gap: 5px;/);
	assert.match(drawer, /\.saijiki-cat-head > :global\(\.inku-icon\) \{ align-self: center; \}/);
	// the Japanese and English names stay 7px apart
	assert.match(drawer, /\.saijiki-cat-en \{ margin-left: 2px;/);
});
