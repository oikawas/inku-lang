// Run with: npm run test:unit  (node:test, no test dependency)
//
// The user help (docs/help) is built into static/help and served under /help/. The left rail
// carries a Help link (icon rail-help, 2026-12-10-rail-v4) and the About window a link to it;
// both open the page of the display language in a new tab. There is no component renderer
// here, so this reads the sources.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { helpUrl } from '../help.ts';
import { ja } from '../i18n/ja.ts';
import { en } from '../i18n/en.ts';
import { INKU_ICON_SHAPES } from '../icons/inkuIconShapes.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const RAIL = read('./AppRail.svelte');
const PAGE = read('../../routes/+page.svelte');
const PACKAGE = JSON.parse(read('../../../package.json'));
const GITIGNORE = read('../../../../.gitignore');
const DOCKERFILE = read('../../../Dockerfile');

test('the help opens in the display language, and in English for any other', () => {
	assert.equal(helpUrl('ja'), '/help/ja/web.html');
	assert.equal(helpUrl('en'), '/help/en/web.html');
	assert.equal(helpUrl('fr'), '/help/en/web.html');
	assert.equal(helpUrl(''), '/help/en/web.html');
});

test('the rail has a Help link with its icon, aria-label and Tooltip, opening a new tab', () => {
	assert.ok(INKU_ICON_SHAPES['rail-help']);
	const block = RAIL.match(/<Tooltip placement="right" text=\{t\(\)\.tooltipAppRailHelp\}>([\s\S]*?)<\/Tooltip>/);
	assert.ok(block, 'the Help link has no Tooltip');
	assert.match(
		block[1],
		/<a class="rail-action" href=\{helpUrl\(getLang\(\)\)\} target="_blank" rel="noopener" aria-label=\{t\(\)\.tooltipAppRailHelp\}>/
	);
	assert.match(block[1], /<span class="rail-icon"><InkuIcon name="rail-help" rail \/><\/span>/);
	assert.match(block[1], /\{#if expanded\}<span class="rail-label">\{t\(\)\.railHelpLabel\}<\/span>\{\/if\}/);
	assert.match(RAIL, /a\.rail-action \{\s*text-decoration: none;\s*\}/);
});

test('the Help link sits between the tooltips switch and the settings, shown in every UI mode', () => {
	const tooltips = RAIL.indexOf('text={tooltipsEnabled ? t().tooltipsHide : t().tooltipsShow}');
	const help = RAIL.indexOf('text={t().tooltipAppRailHelp}');
	const settings = RAIL.indexOf('text={t().tooltipAppRailSettings}');
	const auxiliary = RAIL.indexOf('{#if showAuxiliary}');
	assert.ok(tooltips > 0 && tooltips < help && help < settings, 'order: tooltips, help, settings');
	assert.ok(settings < auxiliary, 'the Help link is not hidden with the auxiliary controls');
});

test('the About window links to the help the same way', () => {
	assert.match(
		PAGE,
		/<dt>\{t\(\)\.appInfoHelpLabel\}<\/dt>\s*<dd><a href=\{helpUrl\(getLang\(\)\)\} target="_blank" rel="noopener">\{t\(\)\.appInfoHelpLink\}<\/a><\/dd>/
	);
});

test('the words exist in both languages', () => {
	assert.equal(ja.railHelpLabel, '使い方');
	assert.equal(en.railHelpLabel, 'Help');
	assert.equal(ja.appInfoHelpLabel, '使い方');
	assert.equal(en.appInfoHelpLabel, 'Help');
	for (const pack of [ja, en]) {
		assert.ok(pack.tooltipAppRailHelp);
		assert.ok(pack.appInfoHelpLink);
	}
});

test('the Web build and dev server build the help into static/help first, and git ignores it', () => {
	assert.equal(PACKAGE.scripts.help, 'node ../docs/help/tools/build.mjs --out static/help');
	assert.match(PACKAGE.scripts.build, /^npm run help && vite build$/);
	assert.match(PACKAGE.scripts.dev, /^npm run help && vite dev$/);
	assert.match(GITIGNORE, /^web\/static\/help\/$/m);
	// The image build runs in web/ with docs/help beside it, as in the repository.
	assert.match(DOCKERFILE, /^COPY docs\/help \/repo\/docs\/help$/m);
	assert.match(DOCKERFILE, /^WORKDIR \/repo\/web$/m);
});
