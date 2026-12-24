// Run with: npm run test:unit  (node:test, no test dependency)
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';

const here = path.dirname(new URL(import.meta.url).pathname);
const MENU = fs.readFileSync(path.join(here, 'components/WorkActionMenu.svelte'), 'utf8');
const markup = MENU.slice(MENU.indexOf('role="menu"'));

// The juxtaposition and the AI refinement left the menu on 2026-11-13 (the
// author: ten items), and the AI group with them. Moving a thing by hand joined
// on 2026-12-25, just above the placement it is the other way to change.
test('the work edit menu runs lightest first, in three groups', () => {
	const actions = [...markup.matchAll(/select\('([a-z-]+)', event\)/g)].map((m) => m[1]);
	assert.deepEqual(actions, [
		'color-catalog', 'color-arrangement', 'ground', 'tool',
		'grab', 'layout', 'instructions',
		'description', 'composition-form', 'sketch-grain', 'models',
	]);
	const groups = [...markup.matchAll(/role="group" aria-label=\{t\(\)\.(workActionGroup\w+)\}/g)].map((m) => m[1]);
	assert.deepEqual(groups, ['workActionGroupLook', 'workActionGroupForm', 'workActionGroupDescription']);
});

test('the items that call the LLM carry its mark, and only those', () => {
	const items = [...markup.matchAll(/select\('([a-z-]+)', event\)\}><InkuIcon name=\{ACTION_ICON\['[a-z-]+'\]\} \/><span class="work-action-label">\{t\(\)\.\w+\}<\/span>(\{@render llmMark\(\)\})?<\/button>/g)];
	assert.equal(items.length, 11);
	assert.deepEqual(items.filter((m) => m[2]).map((m) => m[1]), ['description', 'composition-form', 'sketch-grain', 'models']);
});

test('a DDL work hides the description group with its heading', () => {
	assert.match(markup, /\{#if !ddlOrigin\}\s*<div class="work-action-group" role="group" aria-label=\{t\(\)\.workActionGroupDescription\}>/);
	// The arrow keys still walk the items only: the headings are not buttons.
	assert.match(MENU, /menuEl\?\.querySelectorAll<HTMLButtonElement>\('button'\)/);
	assert.doesNotMatch(markup, /<button[^>]*class="work-action-group-label"/);
});

test('each item keeps to one line, the menu widening instead', () => {
	assert.match(MENU, /\.work-action-dropdown > \.work-action-group > button \{ white-space: nowrap; \}/);
});
