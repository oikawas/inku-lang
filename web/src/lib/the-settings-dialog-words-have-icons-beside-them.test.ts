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
import { en } from './i18n/en';
import { ja } from './i18n/ja';

const read = (path: string) => fs.readFileSync(new URL(path, import.meta.url), 'utf8');
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const MODAL = read('./components/SettingsModal.svelte');
const CSS = read('./features/settings/settings-modal.css');
const ICON = read('./components/InkuIcon.svelte');

// [the tab's click, its word in the nav, its icon, the page heading's case that names the same icon]
const TABS: [string, string, string, RegExp][] = [
	["selectAppearanceSection('display')", 'settingsNavDisplayOperation', 'set-display', /: \{ icon: 'set-display', title: strings\.settingsCategoryDisplayOperation,/],
	["onSelectSettingsTab('draw_defaults')", 'settingsNavDrawDefaults', 'btn-change', /case 'draw_defaults': return \{ icon: 'btn-change', title: strings\.drawDefaultsTitle,/],
	["selectAppearanceSection('making')", 'settingsBatchRetryLabel', 'set-batch-retry', /\? \{ icon: 'set-batch-retry', title: strings\.settingsCategoryMaking,/],
	["onSelectSettingsTab('demo')", 'modeDemo', 'set-demo', /case 'demo': return \{ icon: 'set-demo', title: strings\.modeDemo,/],
	["onSelectSettingsTab('image')", 'imageTab', 'tab-image', /case 'image': return \{ icon: 'tab-image', title: strings\.imageTab,/],
	["onSelectSettingsTab('chatgpt')", 'settingsNavChatgpt', 'set-chatgpt', /case 'chatgpt': return \{ icon: 'set-chatgpt', title: strings\.chatgptPlanLabel,/],
	["selectExportSection('files')", 'settingsTabFileSaving', 'set-file-save', /: \{ icon: 'set-file-save', title: strings\.settingsTabFileSaving,/],
	["selectExportSection('clipboard')", 'settingsTabClipboard', 'set-clipboard', /\? \{ icon: 'set-clipboard', title: strings\.settingsTabClipboard,/],
	["onSelectSettingsTab('models')", 'settingsTabModels', 'drawing-model', /case 'models': return \{ icon: 'drawing-model', title: strings\.settingsTabModels,/],
	["onSelectSettingsTab('users')", 'settingsNavUsers', 'set-users', /case 'users': return \{ icon: 'set-users', title: strings\.settingsTabUsers,/],
	["onSelectSettingsTab('db')", 'settingsTabDb', 'set-db', /case 'db': return \{ icon: 'set-db', title: strings\.settingsTabDb,/],
	["onSelectSettingsTab('server_misc')", 'settingsTabServerMisc', 'set-server', /case 'server_misc': return \{ icon: 'set-server', title: strings\.settingsTabServerMisc,/],
	["onSelectSettingsTab('logs')", 'settingsTabLogs', 'set-logs', /case 'logs': return \{ icon: 'set-logs', title: strings\.settingsTabLogs,/],
	["onSelectSettingsTab('limits')", 'settingsTabLimits', 'set-limits', /case 'limits': return \{ icon: 'set-limits', title: strings\.settingsTabLimits,/],
	["onSelectSettingsTab('plugins')", 'settingsTabPlugins', 'set-plugins', /case 'plugins': return \{ icon: 'set-plugins', title: strings\.settingsTabPlugins,/],
	["onSelectSettingsTab('unread')", 'settingsNavUnreadWords', 'set-unread', /case 'unread': return \{ icon: 'set-unread', title: strings\.settingsTabUnreadWords,/]
];

test('the sixteen original tabs and their headings carry the tab\'s icon before the word', () => {
	assert.equal(TABS.length, 16);
	const nav = MODAL.slice(MODAL.indexOf('<nav class="settings-category-nav"'), MODAL.indexOf('</nav>'));
	for (const [click, word, icon, heading] of TABS) {
		assert.ok(icon in INKU_ICON_SHAPES, `${icon} is in the table`);
		assert.match(nav, new RegExp(`class="has-icon" onclick=\\{\\(\\) => ${escape(click)}\\}><InkuIcon name="${icon}" />\\{t\\(\\)\\.${word}\\}</button>`), `${click} -> ${icon}`);
		assert.match(MODAL, heading, `the heading of ${click} -> ${icon}`);
	}
	assert.equal((nav.match(/<InkuIcon /g) ?? []).length, 17);
	assert.equal((nav.match(/<button /g) ?? []).length, 17);
	assert.ok(nav.includes(`onSelectSettingsTab('museum')}><InkuIcon name="btn-exhibit" />{t().settingsTabMuseum}</button>`));
	// btn-exhibit has no 22 x 22 heading shape, so the page heading of the exhibit stays without one.
	assert.ok(MODAL.includes("case 'museum': return { title: strings.settingsTabMuseum, hint: strings.settingsMuseumHint }"));
	assert.match(MODAL, /<h2 id="settings-page-title">\{#if settingsPage\.icon\}<InkuIcon name=\{settingsPage\.icon\} heading \/>\{\/if\}\{settingsPage\.title\}<\/h2>/);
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
	// The heading table holds the sixteen names of settings-v2 heading_icons (the sixteen tabs' icons)
	// and the app rail's inku logo (2026-12-07-rail-v1), which is drawn at 22px only.
	assert.deepEqual(Object.keys(INKU_HEADING_ICON_SHAPES).sort(), [...TABS.map(([, , icon]) => icon), 'rail-logo-inku'].sort());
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
	assert.match(MODAL, /\{ icon\?: InkuIconName & InkuHeadingIconName; title: string; hint: string \}/);
});

test('five tabs take a shorter nav word, and their page title keeps its own key', () => {
	// "描くときのデフォルト" and "ChatGPT でサインイン" wrapped to two lines beside the icon in the
	// 173px tab (5173, Build 1580), and so did four English words; the author shortened the nav
	// words only (2026-12-06). The page title and every other place keep the longer key.
	const nav = MODAL.slice(MODAL.indexOf('<nav class="settings-category-nav"'), MODAL.indexOf('</nav>'));
	// [the nav key, Japanese, English, the title key, its Japanese, its English, the heading's case]
	const SHORT: [keyof typeof ja, string, string, keyof typeof ja, string, string, RegExp][] = [
		['settingsNavDisplayOperation', '表示と操作', 'Display', 'settingsCategoryDisplayOperation', '表示と操作', 'Display and operation', /: \{ icon: 'set-display', title: strings\.settingsCategoryDisplayOperation,/],
		['settingsNavDrawDefaults', '描画デフォルト', 'Drawing defaults', 'drawDefaultsTitle', '描くときのデフォルト', 'Drawing defaults', /case 'draw_defaults': return \{ icon: 'btn-change', title: strings\.drawDefaultsTitle,/],
		['settingsNavChatgpt', 'ChatGPT', 'ChatGPT', 'chatgptPlanLabel', 'ChatGPT でサインイン', 'Sign in with ChatGPT', /case 'chatgpt': return \{ icon: 'set-chatgpt', title: strings\.chatgptPlanLabel,/],
		['settingsNavUsers', 'ユーザー管理', 'Users', 'settingsTabUsers', 'ユーザー管理', 'User management', /case 'users': return \{ icon: 'set-users', title: strings\.settingsTabUsers,/],
		['settingsNavUnreadWords', '未読語台帳', 'Unread words', 'settingsTabUnreadWords', '未読語台帳', 'Unread-word ledger', /case 'unread': return \{ icon: 'set-unread', title: strings\.settingsTabUnreadWords,/]
	];
	for (const [navKey, navJa, navEn, titleKey, titleJa, titleEn, heading] of SHORT) {
		assert.equal(ja[navKey], navJa, `ja ${navKey}`);
		assert.equal(en[navKey], navEn, `en ${navKey}`);
		assert.equal(ja[titleKey], titleJa, `ja ${titleKey}`);
		assert.equal(en[titleKey], titleEn, `en ${titleKey}`);
		assert.equal((nav.match(new RegExp(`t\\(\\)\\.${navKey}\\b`, 'g')) ?? []).length, 1, `the nav reads ${navKey}`);
		assert.doesNotMatch(nav, new RegExp(`\\.${titleKey}\\b`), `the nav no longer reads ${titleKey}`);
		assert.match(MODAL, heading, `the title reads ${titleKey}`);
		// The nav key is read by the nav alone.
		assert.equal((MODAL.match(new RegExp(`\\.${navKey}\\b`, 'g')) ?? []).length, 1, `${navKey} only in the nav`);
	}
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
