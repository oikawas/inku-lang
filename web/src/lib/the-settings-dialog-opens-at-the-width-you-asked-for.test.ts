// Run with: npm run test:unit  (node:test, no test dependency)
//
// Acceptance for the settings dialog's standard / detailed mode.
//
// The dialog had grown ten tabs and handed all of them to everyone who could
// reach them, so a member who came to change one thing read a bar of ten
// choices to find it. Four of those tabs -- plugins, other (server), limits and
// the unread-word ledger -- answer questions you only have when you are tending
// the server, and the switch in the dialog's head is what asks for them.
//
// The load-bearing claim is that the bar and the guard cannot drift apart: the
// bar hiding a tab the guard still allowed would leave a body nothing reaches,
// and a button the guard refuses does nothing when pressed. Both read the same
// list, and T-46/T-49 execute that from the two ends.
//
// T-46 (which four tabs are detail-only), T-47 (the modes differ, and only in
// those four), T-48 (the page passes both gates), T-49 (the bar hides what the
// guard refuses), T-50 (the tab it falls back to can never be hidden),
// T-51 (narrowing the dialog moves off a tab that has just gone), T-52 (the
// switch is in the head, and the stored preference is read through the
// normaliser).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { settingsTabShown, visibleSettingsGroups } from './features/settings/settings-pages.ts';
import { ADMIN_ONLY_SETTINGS_TABS, canAccessSettingsTab } from './permissionGroups.ts';
import {
	DETAILED_ONLY_SETTINGS_TABS,
	isDetailedOnlySettingsTab,
	normalizeSettingsDetail,
	settingsTabShownAtDetail
} from './settingsDetail.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const MODAL = read('./components/SettingsModal.svelte');
const PAGE = read('../routes/+page.svelte');
const SETTINGS = read('./features/settings/navigation-state.svelte.ts');

/**
 * The four, written out here rather than read from the module under test.
 * An expectation taken from the thing it is testing moves with it: the first
 * draft of the check below asked the module which tabs were detail-only and
 * then asserted that those were the hidden ones, and stayed green when a fifth
 * tab was added to the list.
 */
const STANDARD_HIDES = ['plugins', 'server_misc', 'limits', 'unread'];

/** Every tab the settings bar can carry. */
const ALL_TABS = [
	'models',
	'plugins',
	'users',
	'db',
	'server_misc',
	'logs',
	'limits',
	'unread',
	'export',
	'misc',
	'museum',
	'draw_defaults',
	'examples',
	'demo',
	'chatgpt'
];

/**
 * The settings tab bar, without the model picker's own bar above it. Since
 * 2026-09-22 it is a category navigation rather than a row of tabs.
 */
const BAR_START = MODAL.indexOf('<nav class="settings-category-nav"');
const BAR = MODAL.slice(BAR_START, MODAL.indexOf('</nav>', BAR_START));

/** The dialog's head, up to the tab bar. */
const HEAD = MODAL.slice(MODAL.indexOf('<div class="modal-head">'), BAR_START);

// ------------------------------------------------------------------- T-46

test('T-46  the detailed mode is what adds exactly those four tabs', () => {
	assert.deepEqual([...DETAILED_ONLY_SETTINGS_TABS], STANDARD_HIDES);
	// Both directions, so neither a fifth entry nor a missing one passes.
	for (const tab of ALL_TABS) {
		assert.equal(isDetailedOnlySettingsTab(tab), STANDARD_HIDES.includes(tab), tab);
	}
});

test('T-46  the four are named for what they are, not for who may see them', () => {
	// Two of the four are already behind the administrators group; `plugins`
	// and `unread` are not. The two questions are separate, and an
	// implementation that had quietly folded this one into the permission list
	// would answer differently here.
	const admin = ADMIN_ONLY_SETTINGS_TABS as readonly string[];
	assert.equal(admin.includes('plugins'), false);
	assert.equal(admin.includes('unread'), false);
	assert.equal(admin.includes('limits'), true);
	assert.equal(admin.includes('server_misc'), true);
});

// ------------------------------------------------------------------- T-47

test('T-47  the standard mode hides those four and nothing else', () => {
	for (const tab of ALL_TABS) {
		assert.equal(settingsTabShownAtDetail(tab, 'standard'), !STANDARD_HIDES.includes(tab), tab);
	}
});

test('T-47  the detailed mode hides none of them', () => {
	// The control for the check above: an implementation that answered `false`
	// for the four whatever the mode would pass that one and fail this.
	for (const tab of ALL_TABS) {
		assert.equal(settingsTabShownAtDetail(tab, 'detailed'), true, tab);
	}
});

// ------------------------------------------------------------------- T-48

test('T-48  the Settings owner asks both permission and detail gates with personal plan availability', () => {
	// Personal plan availability reaches the permission gate. The detail gate
	// still composes with it, so showing more tabs cannot grant administration.
	assert.match(SETTINGS, /settingsTabShown\(tab, deps\.currentUser\(\), deps\.chatgptAvailable\?\.\(\) === true, settingsDetail\)/);
	const member = { id: 'member-1', permission_groups: ['users' as const] };
	assert.equal(settingsTabShown('models', member, true, 'standard'), true);
	assert.equal(settingsTabShown('models', member, false, 'detailed'), false);
	assert.equal(settingsTabShown('server_misc', member, true, 'detailed'), false);
	assert.equal(canAccessSettingsTab('server_misc', { permission_groups: ['users'] }), false);
	assert.equal(canAccessSettingsTab('server_misc', { id: 'member-1', permission_groups: ['users'] }, true), false);
});

// ------------------------------------------------------------------- T-49

test('T-49  the bar hides exactly the tabs the guard refuses', () => {
	const admin = { id: 'admin-1', permission_groups: ['admins' as const] };
	const bar = (detail: 'standard' | 'detailed') => visibleSettingsGroups(admin, true, detail).flatMap((group) => group.pages.map((page) => page.tab as string));
	// Both directions again, this time between the bar and the list.
	assert.deepEqual(bar('detailed').sort(), [...ALL_TABS].sort());
	assert.deepEqual(bar('detailed').filter((tab) => !bar('standard').includes(tab)).sort(), [...STANDARD_HIDES].sort());
	for (const detail of ['standard', 'detailed'] as const) for (const tab of ALL_TABS) {
		assert.equal(bar(detail).includes(tab), settingsTabShown(tab, admin, true, detail), `${tab} / ${detail}`);
	}
});

test('T-49  and it asks that question from the same module the page does', () => {
	// Not a copy of the four names: a bar with its own list would drift the
	// first time the list changed, and both ends would still be green.
	assert.match(MODAL, /const groups = \$derived\(visibleSettingsGroups\(currentUser, chatgptAvailable, settingsDetail\)\);/);
	assert.match(BAR, /\{#each groups as group[\s\S]*\{#each group\.pages as page/);
	assert.doesNotMatch(BAR, /'(?:server_misc|limits|plugins|unread)'/);
});

// ------------------------------------------------------------------- T-50

test('T-50  the tab the dialog falls back to is one no gate can hide', () => {
	// A member outside the administrators group would otherwise land on
	// `plugins`, which the standard mode has just taken away, and read an empty
	// dialog. The fallback has to be a tab that both gates always allow.
	assert.equal(isDetailedOnlySettingsTab('export'), false);
	assert.equal((ADMIN_ONLY_SETTINGS_TABS as readonly string[]).includes('export'), false);
	assert.equal(canAccessSettingsTab('export', { permission_groups: ['users'] }), true);
	assert.equal(settingsTabShownAtDetail('export', 'standard'), true);
	assert.match(SETTINGS, /return canAccessSettingsTab\(preferred\) \? preferred : 'export';/);
});

// ------------------------------------------------------------------- T-51

test('T-51  narrowing the dialog moves off a tab that has just gone', () => {
	const setter = SETTINGS.slice(SETTINGS.indexOf('function setSettingsDetail'));
	const body = setter.slice(0, setter.indexOf('\n\t}'));
	assert.match(body, /settingsDetail = detail;/);
	// Through selectSettingsTab, so the tab it lands on loads what it needs --
	// assigning settingsTab here would show `export` with no templates fetched.
	assert.match(body, /if \(settingsOpen && !canAccessSettingsTab\(settingsTab\)\) selectSettingsTab\(defaultSettingsTab\(\)\)/);
});

// ------------------------------------------------------------------- T-52

test('T-52  the switch is in the dialog head and says which mode it is in', () => {
	assert.match(HEAD, /role="switch"/);
	assert.match(HEAD, /aria-checked=\{detailed\}/);
	assert.match(HEAD, /onSetSettingsDetail\(detailed \? 'standard' : 'detailed'\)/);
	assert.match(HEAD, /settingsDetailDetailed : t\(\)\.settingsDetailStandard/);
	// In the head next to the close button, not somewhere in a tab body.
	assert.match(HEAD, /class="modal-head-tools"/);
	// Model mode has four tabs of its own and none is detail-gated, so the
	// switch would govern nothing there.
	assert.match(HEAD, /\{#if settingsMode !== 'model'\}/);
});

test('T-52  the remembered mode is read through the normaliser', () => {
	assert.equal(normalizeSettingsDetail('detailed'), 'detailed');
	// Anything else opens the dialog narrow rather than throwing: a cleared
	// entry reads as null, and a corrupted one as a word nobody wrote.
	assert.equal(normalizeSettingsDetail('standard'), 'standard');
	assert.equal(normalizeSettingsDetail(null), 'standard');
	assert.equal(normalizeSettingsDetail('full'), 'standard');
	assert.equal(normalizeSettingsDetail(undefined), 'standard');
	assert.match(SETTINGS, /normalizeSettingsDetail\(localStorage\.getItem\(SETTINGS_DETAIL_KEY\)\)/);
	assert.match(SETTINGS, /localStorage\.setItem\(SETTINGS_DETAIL_KEY, detail\)/);
	assert.match(PAGE, /createSettingsController\(\{/);
});
