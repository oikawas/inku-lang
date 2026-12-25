// The settings dialog's fifteen pages in four groups (Web UI step 5, and the examples), executed:
// the list, the guard, and the rendered dialog itself.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { render } from 'svelte/server';
import '../../../../scripts/svelte-ssr-test-hooks.mjs';
import { en } from '../../i18n/en';
import { ja } from '../../i18n/ja';
import type { LangPack } from '../../i18n/types';
import type { PermissionGroup } from '../../permissionGroups';
import type { SettingsDetailLevel } from '../../settingsDetail';
import { resolveSettingsTab, SETTINGS_GROUPS, settingsPageOf, visibleSettingsGroups } from './settings-pages';

const { createSettingsController } = await import('./state.svelte.ts');
const { getLang, setLang } = await import('../../i18n/index.svelte.ts');
const { default: SettingsModal } = await import('../../components/SettingsModal.svelte' as string);

type Actor = { id: string; permission_groups: PermissionGroup[]; settings_tab?: string | null };
const ACTORS: Record<string, Actor> = {
	administrator: { id: 'a', permission_groups: ['admins'] },
	leader: { id: 'l', permission_groups: ['leaders', 'users'] },
	member: { id: 'm', permission_groups: ['users'] }
};
const CASES = Object.entries(ACTORS).flatMap(([name, actor]) => (['standard', 'detailed'] as const).flatMap((detail) =>
	[true, false].map((chatgpt) => ({ name, actor, detail, chatgpt }))));

/** What each member saw before the pages were put together, written out: seventeen pages and who reached them, and the examples (2026-12-26). */
function before(name: string, detail: SettingsDetailLevel, chatgpt: boolean): string[] {
	const admin = name === 'administrator', detailed = detail === 'detailed';
	return [
		'display', 'museum', 'draw_defaults', 'examples', 'batch_retry', 'demo', 'image_provenance', 'export_files', 'clipboard',
		...(chatgpt ? ['chatgpt'] : []),
		...(admin || chatgpt ? ['models'] : []),
		...(admin || name === 'leader' ? ['users'] : []),
		...(admin ? ['db', 'logs'] : []),
		...(admin && detailed ? ['server_misc', 'limits'] : []),
		...(detailed ? ['plugins', 'unread'] : [])
	].sort();
}
/** What each page holds now. */
const HOLDS: Record<string, string[]> = {
	misc: ['display'], draw_defaults: ['draw_defaults', 'image_provenance', 'batch_retry'], export: ['export_files', 'clipboard']
};

test('fifteen pages in four groups, and every member still reaches the same contents', () => {
	assert.deepEqual(SETTINGS_GROUPS.map((group) => [ja[group.label], group.pages.map((page) => ja[page.name])]), [
		['表示', ['表示と操作', '展示']],
		['制作', ['描画デフォルト', '例文', 'デモ', '書き出し']],
		['接続と管理', ['ChatGPT', 'モデル設定', 'ユーザー管理', 'DB設定', 'その他（サーバー）', 'ログ保存', '制限値']],
		['拡張と詳細', ['プラグイン', '未読語台帳']]
	]);
	assert.equal(CASES.length, 12);
	for (const { name, actor, detail, chatgpt } of CASES) {
		const groups = visibleSettingsGroups(actor, chatgpt, detail);
		const now = groups.flatMap((group) => group.pages.flatMap((page) => HOLDS[page.tab] ?? [page.tab])).sort();
		assert.deepEqual(now, before(name, detail, chatgpt), `${name} / ${detail} / ChatGPT ${chatgpt}`);
		assert.ok(groups.every((group) => group.pages.length > 0), 'no heading over nothing');
	}
	// A member without ChatGPT in the standard view reaches no page of the last two groups.
	assert.deepEqual(visibleSettingsGroups(ACTORS.member, false, 'standard').map((group) => group.label), ['settingsCategoryDisplay', 'settingsCategoryMaking']);
});

test('no group and page of one language share a name', () => {
	for (const pack of [ja, en] as LangPack[]) {
		const words = SETTINGS_GROUPS.flatMap((group) => [pack[group.label], ...group.pages.map((page) => pack[page.name])]);
		assert.equal(new Set(words).size, words.length, words.join(', '));
	}
});

function controller(actor: Actor, chatgpt: boolean, detail: SettingsDetailLevel) {
	const patched: unknown[] = [];
	(globalThis as unknown as { localStorage: unknown }).localStorage ??= { getItem: () => null, setItem() {} };
	const settings = createSettingsController({
		chatgptAvailable: () => chatgpt,
		apiFetch: async (path: string, init?: RequestInit) => {
			if (path === '/api/auth/me/settings') patched.push(JSON.parse(String(init?.body)));
			return Response.json(path === '/api/auth/me/settings' ? actor : { detail: 'not here' }, { status: path === '/api/auth/me/settings' ? 200 : 404 });
		},
		currentUser: () => actor, setCurrentUser() {}, beginSettingsUpdate: () => ({ id: 1, owner: actor.id }), acceptSettingsUpdate: () => true,
		loadAvailableModels() {}, refreshCurrentUserSettings: () => true, loadExportTemplates() {}, loadExampleTexts() {}, cancelModelSelection() {},
		requestConfirmation() {}, setRenderFanoutLimit() {}, describeApiError: () => 'error'
	} as never);
	settings.setDetail(detail);
	return { settings, patched };
}

test('a page remembered or asked for by an old name opens the page, and the tab, that holds it now', () => {
	const opened = (saved: string | null, asked: string | null = null) => {
		const { settings } = controller({ ...ACTORS.member, settings_tab: saved }, false, 'standard');
		settings.openSettings(asked as never);
		return [settings.tab, settings.exportSection];
	};
	for (const old of ['image', 'making']) {
		assert.deepEqual(opened(old), ['draw_defaults', 'destination'], old);
		assert.deepEqual(opened(null, old), ['draw_defaults', 'destination'], old);
	}
	assert.deepEqual(opened('clipboard'), ['export', 'clipboard']);
	assert.deepEqual(opened('misc', 'clipboard'), ['export', 'clipboard']);
	// The names an account can hold today open as they did.
	for (const name of ['misc', 'demo', 'export']) assert.deepEqual(opened(name), [name, 'destination']);
	// Out of reach, or never a name: the page both gates always allow.
	for (const name of ['db', 'plugins', 'nonsense', 'toString', null]) assert.deepEqual(opened(name), ['export', 'destination'], String(name));
	assert.equal(resolveSettingsTab('connection'), null);
	for (const group of SETTINGS_GROUPS) for (const page of group.pages) assert.deepEqual(resolveSettingsTab(page.tab), { tab: page.tab });
});

test('choosing a page is remembered only under a name the Server keeps', async () => {
	const { settings, patched } = controller(ACTORS.administrator, true, 'detailed');
	settings.openSettings('clipboard' as never);
	for (const group of SETTINGS_GROUPS) for (const page of group.pages) settings.selectTab(page.tab);
	await new Promise((done) => setTimeout(done));
	// persistence/settings.py SETTINGS_TABS has no name for these three and answers 400.
	assert.deepEqual(patched.map((body) => (body as { settings_tab: string }).settings_tab),
		['misc', 'examples', 'demo', 'export', 'chatgpt', 'models', 'users', 'db', 'server_misc', 'logs', 'limits', 'plugins']);
	settings.selectTab('export');
	assert.equal(settings.exportSection, 'destination', 'the navigation opens the first tab, not the one asked for earlier');
});

const { createExampleTexts } = await import('../examples/examples.svelte.ts');
const examples = createExampleTexts({ apiFetch: async () => new Response(null, { status: 500 }), describeApiError: () => '' });
const options = { route: 'read_and_draw', sketch: 'on', composition: 'off', placement: 'words', kotei: 'off', wild: 'on',
	catalog: { mode: 'auto', id: 'default' }, canvas_aspect: 'square', models: { stage1: null, stage2: null, vision: null } };
function html(actor: Actor, chatgpt: boolean, detail: SettingsDetailLevel, tab: string): string {
	const { settings } = controller(actor, chatgpt, detail);
	settings.openSettings(tab as never);
	const nothing = () => {};
	return render(SettingsModal, { props: {
		settings, singleUserMode: false, chatgptAvailable: chatgpt, currentUser: actor,
		drawDefaults: { describe: options, image: options, batch_text: options, batch_image: options }, drawCatalogs: [], drawCanvases: [],
		onSaveDrawDefaults: async () => {}, onDrawDefaultsDraftChange: nothing,
		providerGroups: [], drawingProviderGroups: [], visionProviderGroups: [], allowVisionSelection: false,
		uiMode: 'full', uiCustom: {}, historyStripFields: [], loginStatus: null, loginUserName: '', loginPassword: '', pngAlphaWhite: false,
		examples, exportTemplates: [], exportTemplateStatus: null, animationExportSettings: {}, cardExportSettings: {}
	} as never }).body.replace(/<!--.*?-->/g, '');
}
const text = (part: string) => part.replace(/<svg[\s\S]*?<\/svg>/g, '').replace(/<[^>]+>/g, '').trim();

test('the dialog draws those groups, and titles a page with the word its button carries', () => {
	const language = getLang();
	try {
		for (const [lang, pack] of [['ja', ja], ['en', en]] as const) {
			setLang(lang);
			for (const { actor, detail, chatgpt } of CASES) {
				const nav = html(actor, chatgpt, detail, 'misc').match(/<nav class="settings-category-nav[\s\S]*?<\/nav>/)![0];
				assert.deepEqual([...nav.matchAll(/<section[\s\S]*?<\/section>/g)].map((section) => [
					text(section[0].match(/<div class="settings-category-label"[\s\S]*?<\/div>/)![0]),
					...[...section[0].matchAll(/<button[\s\S]*?<\/button>/g)].map((button) => text(button[0]))
				]), visibleSettingsGroups(actor, chatgpt, detail).map((group) => [pack[group.label], ...group.pages.map((page) => pack[page.name])]));
			}
			for (const group of SETTINGS_GROUPS) for (const page of group.pages) {
				const body = html(ACTORS.administrator, true, 'detailed', page.tab);
				const title = text(body.match(/<h2 id="settings-page-title">[\s\S]*?<\/h2>/)![0]);
				assert.equal(title, page.tab === 'chatgpt' ? pack.chatgptPlanLabel : pack[page.name], page.tab);
				assert.equal(text(body.match(/<button aria-current="page"[\s\S]*?<\/button>/)![0]), pack[page.name]);
			}
		}
	} finally { setLang(language); }
});

test('what the merged pages held is on the page that took it in, beside where it is saved', () => {
	const language = getLang();
	try {
		setLang('ja');
		const defaults = html(ACTORS.member, false, 'standard', 'image');
		const box = (tab: string) => defaults.slice(defaults.indexOf(`data-draw-tab="${tab}"`)).split('data-draw-tab=')[1];
		for (const [tab, setting, label] of [['image', 'image_provenance', ja.settingsImageProvenanceFileName], ['batch_text', 'batch_retry', ja.settingsBatchRetryCount]]) {
			assert.ok(box(tab).includes(`data-setting="${setting}"`), setting);
			assert.ok(box(tab).includes(label) && box(tab).includes(ja.settingsExportBrowserScope), setting);
			assert.equal(defaults.split(`data-setting="${setting}"`).length, 2, `${setting} once`);
		}
		// On and off are ticks, one of two is a pair of choices, and the account's own values carry no browser note.
		assert.match(box('describe'), /data-draw-option="sketch"><input type="checkbox" checked/);
		assert.match(box('describe'), /data-draw-option="kotei"><input type="checkbox"\/?>/);
		assert.equal((box('describe').match(/type="radio"/g) ?? []).length, 4);
		assert.ok(!box('describe').includes(ja.settingsExportBrowserScope));

		const clipboard = html(ACTORS.member, false, 'standard', 'clipboard');
		assert.match(clipboard, new RegExp(`aria-pressed="true"[^>]*>${ja.settingsTabClipboard}<`));
		assert.ok(clipboard.includes(ja.clipboardHeightLabel) && clipboard.includes(ja.settingsExportBrowserScope));
		assert.equal((clipboard.match(/<nav class="export-section-tabs[\s\S]*?<\/nav>/)![0].match(/<button/g) ?? []).length, 6);
		for (const tab of ['museum', 'misc']) assert.ok(html(ACTORS.member, false, 'standard', tab).includes(ja.settingsExportBrowserScope), tab);
		// The plan's terms are said once, under the title.
		assert.equal(html(ACTORS.member, true, 'standard', 'chatgpt').split(ja.chatgptPlanNotice).length, 2);
		assert.equal(settingsPageOf('chatgpt')?.hint, 'chatgptPlanNotice');
	} finally { setLang(language); }
});
