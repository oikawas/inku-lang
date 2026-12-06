// Run with: npm run test:unit  (node:test, no test dependency)
//
// The settings dialog's sixteen tabs, its page heading and its five common
// buttons carry a decorative icon at the left of their word (the author,
// 2026-12-06, the icon design data settings-v1). There is no component renderer
// here, so this reads the sources, as the input panel's icon test does.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { INKU_HEADING_ICON_SHAPES, INKU_ICON_SHAPES } from './icons/inkuIconShapes';

const read = (path: string) => fs.readFileSync(new URL(path, import.meta.url), 'utf8');
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const MODAL = read('./components/SettingsModal.svelte');
const CSS = read('./features/settings/settings-modal.css');
const ICON = read('./components/InkuIcon.svelte');

// [the tab's click, its word, its icon, the page heading's case that names the same icon]
const TABS: [string, string, string, RegExp][] = [
	["selectAppearanceSection('display')", 'settingsCategoryDisplayOperation', 'set-display', /: \{ icon: 'set-display', title: strings\.settingsCategoryDisplayOperation,/],
	["onSelectSettingsTab('draw_defaults')", 'drawDefaultsTitle', 'btn-change', /case 'draw_defaults': return \{ icon: 'btn-change', title: strings\.drawDefaultsTitle,/],
	["selectAppearanceSection('making')", 'settingsBatchRetryLabel', 'set-batch-retry', /\? \{ icon: 'set-batch-retry', title: strings\.settingsCategoryMaking,/],
	["onSelectSettingsTab('demo')", 'modeDemo', 'set-demo', /case 'demo': return \{ icon: 'set-demo', title: strings\.modeDemo,/],
	["onSelectSettingsTab('image')", 'imageTab', 'tab-image', /case 'image': return \{ icon: 'tab-image', title: strings\.imageTab,/],
	["onSelectSettingsTab('chatgpt')", 'chatgptPlanLabel', 'set-chatgpt', /case 'chatgpt': return \{ icon: 'set-chatgpt', title: strings\.chatgptPlanLabel,/],
	["selectExportSection('files')", 'settingsTabFileSaving', 'set-file-save', /: \{ icon: 'set-file-save', title: strings\.settingsTabFileSaving,/],
	["selectExportSection('clipboard')", 'settingsTabClipboard', 'set-clipboard', /\? \{ icon: 'set-clipboard', title: strings\.settingsTabClipboard,/],
	["onSelectSettingsTab('models')", 'settingsTabModels', 'drawing-model', /case 'models': return \{ icon: 'drawing-model', title: strings\.settingsTabModels,/],
	["onSelectSettingsTab('users')", 'settingsTabUsers', 'set-users', /case 'users': return \{ icon: 'set-users', title: strings\.settingsTabUsers,/],
	["onSelectSettingsTab('db')", 'settingsTabDb', 'set-db', /case 'db': return \{ icon: 'set-db', title: strings\.settingsTabDb,/],
	["onSelectSettingsTab('server_misc')", 'settingsTabServerMisc', 'set-server', /case 'server_misc': return \{ icon: 'set-server', title: strings\.settingsTabServerMisc,/],
	["onSelectSettingsTab('logs')", 'settingsTabLogs', 'set-logs', /case 'logs': return \{ icon: 'set-logs', title: strings\.settingsTabLogs,/],
	["onSelectSettingsTab('limits')", 'settingsTabLimits', 'set-limits', /case 'limits': return \{ icon: 'set-limits', title: strings\.settingsTabLimits,/],
	["onSelectSettingsTab('plugins')", 'settingsTabPlugins', 'set-plugins', /case 'plugins': return \{ icon: 'set-plugins', title: strings\.settingsTabPlugins,/],
	["onSelectSettingsTab('unread')", 'settingsTabUnreadWords', 'set-unread', /case 'unread': return \{ icon: 'set-unread', title: strings\.settingsTabUnreadWords,/]
];

test('all sixteen tabs and the page heading carry the tab\'s icon before the word', () => {
	assert.equal(TABS.length, 16);
	const nav = MODAL.slice(MODAL.indexOf('<nav class="settings-category-nav"'), MODAL.indexOf('</nav>'));
	for (const [click, word, icon, heading] of TABS) {
		assert.ok(icon in INKU_ICON_SHAPES, `${icon} is in the table`);
		assert.match(nav, new RegExp(`class="has-icon" onclick=\\{\\(\\) => ${escape(click)}\\}><InkuIcon name="${icon}" />\\{t\\(\\)\\.${word}\\}</button>`), `${click} -> ${icon}`);
		assert.match(MODAL, heading, `the heading of ${click} -> ${icon}`);
	}
	assert.equal((nav.match(/<InkuIcon /g) ?? []).length, 16);
	assert.equal((nav.match(/<button /g) ?? []).length, 16);
	assert.match(MODAL, /<h2 id="settings-page-title"><InkuIcon name=\{settingsPage\.icon\} heading \/>\{settingsPage\.title\}<\/h2>/);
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
	// The heading table holds the sixteen names of settings-v2 heading_icons: the sixteen tabs' icons.
	assert.deepEqual(Object.keys(INKU_HEADING_ICON_SHAPES).sort(), TABS.map(([, , icon]) => icon).sort());
	for (const [name, inner] of Object.entries(INKU_HEADING_ICON_SHAPES)) {
		assert.match(inner, /^<(?:path|rect|circle|line|polyline|ellipse|polygon) /, `${name} has no shape`);
		assert.ok(name in INKU_ICON_SHAPES, `${name} also has a 16 shape`);
	}
	// One svg serves both, so the 16px icons render exactly as before: viewBox 0 0 16 16, stroke-width 1.4,
	// the 16 table. A heading takes viewBox 0 0 22 22, stroke-width 2 and the heading table.
	assert.match(ICON, /<svg class="inku-icon" class:dim class:heading use:snapToDevicePixel viewBox=\{heading \? '0 0 22 22' : '0 0 16 16'\} fill="none" stroke="currentColor" stroke-width=\{heading \? '2' : '1\.4'\} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">\{@html heading \? INKU_HEADING_ICON_SHAPES\[name as InkuHeadingIconName\] : INKU_ICON_SHAPES\[name\]\}<\/svg>/);
	assert.equal((ICON.match(/<svg /g) ?? []).length, 1);
	// Only a name in both tables can be a heading.
	assert.match(ICON, /\| \{ name: InkuIconName & InkuHeadingIconName; dim\?: boolean; heading: true \}/);
	assert.match(MODAL, /\{ icon: InkuIconName & InkuHeadingIconName; title: string; hint: string \}/);
});

// The words of the five common buttons, by their i18n key, and their icons.
const BUTTON_ICON: Record<string, string> = {
	settingsReload: 'btn-refresh', settingsReloadSettings: 'btn-refresh', // 表示更新
	settingsRenderLimitsReset: 'btn-discard', // 既定値へ戻す
	profileSaveButton: 'btn-save', settingsExportTemplateSave: 'btn-save', // 保存
	chatgptOpenModelSettings: 'drawing-model' // モデル設定を開く
};
// [file, how many such buttons it has]
const BUTTON_FILES: [string, number][] = [
	['./components/SettingsModal.svelte', 1],
	['./features/settings/DatabaseAdministrationSettings.svelte', 1],
	['./features/settings/PluginAdministrationSettings.svelte', 1],
	['./features/settings/RenderLimitsSettings.svelte', 2],
	['./features/settings/ServerRuntimeSettings.svelte', 2],
	['./features/settings/UserAdministrationSettings.svelte', 1],
	['./features/settings/ExportSettings.svelte', 1],
	['./features/settings/ModelAdministrationSettings.svelte', 6],
	['./features/settings/ChatGPTSettings.svelte', 1]
];

test('the five common buttons carry their icon before the word, wherever the dialog shows them', () => {
	for (const icon of new Set(Object.values(BUTTON_ICON))) assert.ok(icon in INKU_ICON_SHAPES, `${icon} is in the table`);
	let total = 0;
	for (const [file, count] of BUTTON_FILES) {
		const source = read(file);
		let found = 0;
		for (const [word, icon] of Object.entries(BUTTON_ICON)) {
			const plain = source.match(new RegExp(`>\\{t\\(\\)\\.${word}\\}</button>`, 'g')) ?? [];
			const marked = source.match(new RegExp(`<button class="ghost-btn(?: primary-inline)? has-icon"[^\\n]*?><InkuIcon name="${icon}" />\\{t\\(\\)\\.${word}\\}</button>`, 'g')) ?? [];
			assert.equal(marked.length, plain.length, `${file}: every ${word} button has ${icon}`);
			found += marked.length;
		}
		assert.equal(found, count, file);
		total += found;
	}
	assert.equal(total, 16);
	// Outside the dialog the same words stay plain.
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
