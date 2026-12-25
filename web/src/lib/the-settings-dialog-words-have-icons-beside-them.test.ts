// Run with: npm run test:unit  (node:test, no test dependency)
//
// The settings dialog's fourteen pages, its page heading and its five common
// buttons carry a decorative icon at the left of their word (the author,
// 2026-12-06, the icon design data settings-v1). There is no component renderer
// here, so this reads the sources, as the input panel's icon test does.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { INKU_HEADING_ICON_SHAPES, INKU_ICON_SHAPES } from './icons/inkuIconShapes';
import { en } from './i18n/en';
import { ja } from './i18n/ja';
import { SETTINGS_GROUPS } from './features/settings/settings-pages';

const read = (path: string) => fs.readFileSync(new URL(path, import.meta.url), 'utf8');
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const MODAL = read('./components/SettingsModal.svelte');
const CSS = read('./features/settings/settings-modal.css');
const ICON = read('./components/InkuIcon.svelte');

// [the page, its word, its icon]
const TABS: [string, string, string][] = [
	['misc', 'settingsNavDisplayOperation', 'set-display'],
	['museum', 'settingsTabMuseum', 'btn-exhibit'],
	['draw_defaults', 'settingsNavDrawDefaults', 'btn-change'],
	['examples', 'examplesTitle', 'btn-examples'],
	['demo', 'modeDemo', 'set-demo'],
	['export', 'settingsTabExport', 'set-file-save'],
	['chatgpt', 'settingsNavChatgpt', 'set-chatgpt'],
	['models', 'settingsTabModels', 'drawing-model'],
	['users', 'settingsNavUsers', 'set-users'],
	['db', 'settingsTabDb', 'set-db'],
	['server_misc', 'settingsTabServerMisc', 'set-server'],
	['logs', 'settingsTabLogs', 'set-logs'],
	['limits', 'settingsTabLimits', 'set-limits'],
	['plugins', 'settingsTabPlugins', 'set-plugins'],
	['unread', 'settingsNavUnreadWords', 'set-unread']
];
const PAGES = SETTINGS_GROUPS.flatMap((group) => group.pages);

test('the fourteen pages and their headings carry the tab\'s icon before the word', () => {
	assert.deepEqual(PAGES.map((page) => [page.tab, page.name, page.icon]), TABS);
	for (const page of PAGES) {
		assert.ok(page.icon in INKU_ICON_SHAPES, `${page.icon} is in the table`);
		// btn-exhibit has no 22 x 22 heading shape, so the page heading of the exhibit stays without one.
		assert.equal(page.headingIcon, page.tab === 'museum' ? undefined : page.icon, page.tab);
	}
	const nav = MODAL.slice(MODAL.indexOf('<nav class="settings-category-nav"'), MODAL.indexOf('</nav>'));
	assert.match(nav, /class="has-icon" onclick=\{\(\) => onSelectSettingsTab\(page\.tab\)\}><InkuIcon name=\{page\.icon\} \/>\{t\(\)\[page\.name\]\}<\/button>/);
	assert.equal((nav.match(/<button /g) ?? []).length, 1);
	assert.match(MODAL, /<h2 id="settings-page-title">\{#if settingsPage\.headingIcon\}<InkuIcon name=\{settingsPage\.headingIcon\} heading \/>\{\/if\}\{t\(\)\[settingsPage\.title \?\? settingsPage\.name\]\}<\/h2>/);
	// Tabs line up as the lineage tab's buttons do; the 16px icon is inside the 14px word's 1.4 line.
	assert.match(CSS, /\.settings-category button\.has-icon \{ display: inline-flex; align-items: center; gap: 5px; \}/);
	assert.match(CSS, /\.settings-category button \{[^}]*min-height: 38px;[^}]*font-size: var\(--ui-font-size-14\); line-height: 1\.4;/);
	// The heading draws the designer's 22 x 22 heading shape at 22px on every screen width (settings-v2).
	assert.match(CSS, /\.settings-page-heading h2 \{[^}]*font-size: var\(--ui-font-size-20\); line-height: 1\.35;[^}]*display: flex; align-items: center; gap: 8px;\s*\}/);
	assert.match(CSS, /@media \(max-width: 680px\) \{[\s\S]*\.settings-page-heading h2 \{ font-size: var\(--ui-font-size-18\); \}/);
	assert.doesNotMatch(CSS, /inku-heading-icon-size|20px \* var\(--ui-text-scale\)/);
	assert.match(ICON, /\.inku-icon\.heading \{ width: calc\(22px \* var\(--ui-text-scale\)\); height: calc\(22px \* var\(--ui-text-scale\)\); \}/);
	// Every other icon is still 16px.
	assert.match(ICON, /\.inku-icon \{[^}]*width: calc\(16px \* var\(--ui-text-scale\)\); height: calc\(16px \* var\(--ui-text-scale\)\);/);
});

test('the page heading draws the 22 x 22 heading shape, one to one at 22px, and the 16px icons stay as they were', () => {
	// The heading table holds the sixteen names of settings-v2 heading_icons and the app rail's inku
	// logo (2026-12-07-rail-v1), which is drawn at 22px only. Three of the sixteen belonged to the
	// pages that are now parts of others; macOS still draws them.
	assert.deepEqual(Object.keys(INKU_HEADING_ICON_SHAPES).sort(),
		[...PAGES.flatMap((page) => page.headingIcon ?? []), 'set-batch-retry', 'tab-image', 'set-clipboard', 'rail-logo-inku'].sort());
	for (const [name, inner] of Object.entries(INKU_HEADING_ICON_SHAPES)) {
		assert.match(inner, /^<(?:path|rect|circle|line|polyline|ellipse|polygon) /, `${name} has no shape`);
		if (name !== 'rail-logo-inku') assert.ok(name in INKU_ICON_SHAPES, `${name} also has a 16 shape`);
	}
	assert.ok(!('rail-logo-inku' in INKU_ICON_SHAPES));
	// One svg serves both, so the 16px icons render exactly as before: viewBox 0 0 16 16, stroke-width 1.4,
	// the 16 table. A heading takes viewBox 0 0 22 22, stroke-width 2 and the heading table.
	assert.match(ICON, /<svg class="inku-icon" class:dim class:heading class:rail use:snapToDevicePixel viewBox=\{heading \? '0 0 22 22' : '0 0 16 16'\} fill="none" stroke="currentColor" stroke-width=\{heading \? '2' : '1\.4'\} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">\{@html heading \? INKU_HEADING_ICON_SHAPES\[name as InkuHeadingIconName\] : INKU_ICON_SHAPES\[name as InkuIconName\]\}<\/svg>/);
	assert.equal((ICON.match(/<svg /g) ?? []).length, 1);
	// A heading takes any name of the heading table; the settings page still takes only a name in both tables.
	assert.match(ICON, /\| \{ name: InkuHeadingIconName; dim\?: boolean; rail\?: false; heading: true \}/);
	assert.match(read('./features/settings/settings-pages.ts'), /headingIcon\?: InkuIconName & InkuHeadingIconName;/);
});

test('a page is titled with its nav word, short enough for one line, and only ChatGPT keeps its official name', () => {
	// The author shortened five nav words so that they stay on one line beside the icon (2026-12-06),
	// and then gave the pages the same words (2026-12-24).
	const words: Record<string, [string, string]> = {
		misc: ['表示と操作', 'Display'], draw_defaults: ['描画デフォルト', 'Drawing defaults'], export: ['書き出し', 'Export'],
		chatgpt: ['ChatGPT', 'ChatGPT'], users: ['ユーザー管理', 'Users'], unread: ['未読語台帳', 'Unread words']
	};
	for (const page of PAGES) {
		if (words[page.tab]) assert.deepEqual([ja[page.name], en[page.name]], words[page.tab], page.tab);
		assert.equal(page.title, page.tab === 'chatgpt' ? 'chatgptPlanLabel' : undefined, page.tab);
	}
	assert.deepEqual([ja.chatgptPlanLabel, en.chatgptPlanLabel], ['ChatGPT でサインイン', 'Sign in with ChatGPT']);
	// The help names the page by this key.
	assert.deepEqual([ja.drawDefaultsTitle, en.drawDefaultsTitle], words.draw_defaults);
});

test('the nav tabs lift their icon by 0.09em of the word, and nothing else in the dialog is lifted', () => {
	// `top`, because snapToDevicePixel owns the svg's translate (as PaintButton does).
	assert.match(CSS, /\.settings-feature-root \.settings-category button\.has-icon \.inku-icon \{ position: relative; top: -0\.09em; \}/);
	assert.equal((CSS.match(/\.inku-icon/g) ?? []).length, 1);
	assert.doesNotMatch(ICON, /\btop:|translate:/);
});

// The five common buttons by the i18n key of their word (the author's answer, 2026-12-06):
// Refresh and Reload; Restore defaults on the limits tab only; Save and the words that hold
// it; Sign out of ChatGPT only for Unlink; Open model settings.
// [file, word key, icon, how many buttons]
const BUTTONS: [string, string, string, number][] = [
	['./components/SettingsModal.svelte', 'settingsReloadSettings', 'btn-refresh', 1],
	['./features/settings/DatabaseAdministrationSettings.svelte', 'settingsReload', 'btn-refresh', 1],
	['./features/settings/DatabaseAdministrationSettings.svelte', 'settingsDbRetentionSave', 'btn-save', 1],
	['./features/settings/PluginAdministrationSettings.svelte', 'settingsReload', 'btn-refresh', 1],
	['./features/settings/RenderLimitsSettings.svelte', 'settingsReloadSettings', 'btn-refresh', 1],
	['./features/settings/RenderLimitsSettings.svelte', 'settingsRenderLimitsReset', 'btn-discard', 1],
	['./features/settings/RenderLimitsSettings.svelte', 'settingsRenderLimitsSave', 'btn-save', 1],
	['./features/settings/ServerRuntimeSettings.svelte', 'settingsReloadSettings', 'btn-refresh', 1],
	['./features/settings/ServerRuntimeSettings.svelte', 'profileSaveButton', 'btn-save', 1],
	['./features/settings/UserAdministrationSettings.svelte', 'settingsReload', 'btn-refresh', 1],
	['./features/settings/UserAdministrationSettings.svelte', 'userSaveChanges', 'btn-save', 2],
	['./features/settings/ExportSettings.svelte', 'settingsExportTemplateSave', 'btn-save', 1],
	['./features/settings/ModelAdministrationSettings.svelte', 'profileSaveButton', 'btn-save', 6],
	['./features/settings/ChatGPTSettings.svelte', 'chatgptOpenModelSettings', 'drawing-model', 1],
	['./features/settings/ChatGPTSettings.svelte', 'chatgptSignOut', 'btn-unlink', 1],
	['./features/settings/DrawDefaultsSettings.svelte', 'drawDefaultsSaveRetry', 'btn-save', 1],
	['./components/UnreadWordsPanel.svelte', 'settingsUnreadWordsReload', 'btn-refresh', 1]
];

test('the five common buttons carry their icon before the word, wherever the dialog shows them', () => {
	let total = 0;
	for (const [file, word, icon, count] of BUTTONS) {
		assert.ok(icon in INKU_ICON_SHAPES, `${icon} is in the table`);
		const source = read(file);
		// every button whose word (or whose last word, as in "saving ? Saving… : Save changes") is this key
		const plain = source.match(new RegExp(`\\{[^{}\\n]*t\\(\\)\\.${word}\\}\\s*</button>`, 'g')) ?? [];
		const marked = [...source.matchAll(new RegExp(`<InkuIcon name="${icon}" />\\{[^{}\\n]*t\\(\\)\\.${word}\\}\\s*</button>`, 'g'))];
		assert.equal(plain.length, count, `${file}: ${word} buttons`);
		assert.equal(marked.length, count, `${file}: every ${word} button has ${icon}`);
		for (const match of marked) {
			const open = source.slice(source.lastIndexOf('<button', match.index), match.index);
			assert.match(open, /^<button\b[\s\S]*? class="[^"]*\bhas-icon\b[^"]*"/, `${file}: ${word} lines up with has-icon`);
		}
		total += count;
	}
	assert.equal(total, 23);
	// The save button of the limits tab is not a ghost button; it lines its icon up the same way.
	assert.match(read('./features/settings/RenderLimitsSettings.svelte'), /\.limits-save\.has-icon \{ display: inline-flex; align-items: center; justify-content: center; gap: 5px; \}/);
	// Buttons the author kept plain, and the same words outside the dialog.
	const plainWords: [string, string][] = [
		['./features/settings/ExportSettings.svelte', 'settingsDownloadFolderClear'],
		['./features/settings/UserAdministrationSettings.svelte', 'userClearSelection'],
		['./features/settings/AppearanceSettings.svelte', 'settingsTextSizeReset'],
		['./features/settings/AppearanceSettings.svelte', 'uiModeResetSimple'],
		['./features/settings/PluginAdministrationSettings.svelte', 'settingsPluginPictureReset'],
		['./features/settings/ExportSettings.svelte', 'settingsExportTemplateReset']
	];
	for (const [file, word] of plainWords) {
		const source = read(file);
		assert.ok(source.includes(`>{t().${word}}</button>`), `${file}: ${word} is a button`);
		assert.ok(!source.includes(`/>{t().${word}}`), `${file}: ${word} stays plain`);
	}
	assert.equal((read('./features/settings/ExportSettings.svelte').match(/btn-unlink/g) ?? []).length, 0);
	assert.match(read('./components/ProfileModal.svelte'), /<button class="primary-btn" type="button" onclick=\{onSave\} disabled=\{saving\}>\{t\(\)\.profileSaveButton\}<\/button>/);
});

test('the page heading\'s icon is not read aloud: the title is named by its words alone', () => {
	assert.match(MODAL, /<section class="settings-content" aria-labelledby="settings-page-title">/);
	const heading = MODAL.match(/<h2 id="settings-page-title">[\s\S]*?<\/h2>/)![0];
	assert.doesNotMatch(heading, /aria-|title=|role=/);
	// The icon is hidden from assistive technology and has no title of its own.
	assert.match(ICON, /<svg class="inku-icon"[^>]* aria-hidden="true" focusable="false">/);
	assert.doesNotMatch(ICON.slice(ICON.indexOf('</script>')), /<title|aria-label|role=/);
	assert.equal((MODAL.match(/id="settings-page-title"/g) ?? []).length, 1);
});
