/**
 * The settings pages, in their four groups: the one list the navigation, the
 * guard that decides which page may open, and the page heading all read.
 *
 * `name` is the word in the navigation and the title of the page. ChatGPT alone
 * has a title of its own (`title`), its official name.
 */
import { canAccessSettingsTab } from '../../permissionGroups';
import { settingsTabShownAtDetail, type SettingsDetailLevel } from '../../settingsDetail';
import type { LangPack } from '../../i18n/types';
import type { InkuHeadingIconName, InkuIconName } from '../../icons/inkuIconShapes';

type TextKey = { [K in keyof LangPack]: LangPack[K] extends string ? K : never }[keyof LangPack];

export type SettingsPageTab =
	| 'misc' | 'museum'
	| 'draw_defaults' | 'examples' | 'demo' | 'export'
	| 'chatgpt' | 'models' | 'users' | 'db' | 'server_misc' | 'logs' | 'limits'
	| 'plugins' | 'unread';
export type SettingsTab = 'connection' | SettingsPageTab;

/** The tabs inside the Export page. */
export type ExportSection = 'destination' | 'png' | 'animation' | 'card' | 'watermark' | 'clipboard';

/** Names of pages that are now a part of another page. */
export type MovedSettingsTab = 'image' | 'making' | 'clipboard';

export type SettingsPage = {
	tab: SettingsPageTab;
	icon: InkuIconName;
	/** The heading's own 22 x 22 shape; the exhibit has none, so its heading has no icon. */
	headingIcon?: InkuIconName & InkuHeadingIconName;
	name: TextKey;
	title?: TextKey;
	hint: TextKey;
};
export type SettingsGroup = { label: TextKey; pages: readonly SettingsPage[] };

const page = (tab: SettingsPageTab, icon: InkuIconName & InkuHeadingIconName, name: TextKey, hint: TextKey, title?: TextKey): SettingsPage =>
	({ tab, icon, headingIcon: icon, name, hint, ...(title ? { title } : {}) });

export const SETTINGS_GROUPS: readonly SettingsGroup[] = [
	{ label: 'settingsCategoryDisplay', pages: [
		page('misc', 'set-display', 'settingsNavDisplayOperation', 'settingsDisplayHint'),
		{ tab: 'museum', icon: 'btn-exhibit', name: 'settingsTabMuseum', hint: 'settingsMuseumHint' }
	] },
	{ label: 'settingsCategoryMaking', pages: [
		page('draw_defaults', 'btn-change', 'settingsNavDrawDefaults', 'drawDefaultsHint'),
		page('examples', 'btn-examples', 'examplesTitle', 'examplesSettingsHint'),
		page('demo', 'set-demo', 'modeDemo', 'tooltipInputTabDemo'),
		page('export', 'set-file-save', 'settingsTabExport', 'settingsExportHint')
	] },
	{ label: 'settingsCategoryAdministration', pages: [
		page('chatgpt', 'set-chatgpt', 'settingsNavChatgpt', 'chatgptPlanNotice', 'chatgptPlanLabel'),
		page('models', 'drawing-model', 'settingsTabModels', 'settingsModelsHint'),
		page('users', 'set-users', 'settingsNavUsers', 'settingsUsersHint'),
		page('db', 'set-db', 'settingsTabDb', 'settingsDatabaseHint'),
		page('server_misc', 'set-server', 'settingsTabServerMisc', 'settingsServerHint'),
		page('logs', 'set-logs', 'settingsTabLogs', 'settingsLogsHint'),
		page('limits', 'set-limits', 'settingsTabLimits', 'settingsLimitsHint')
	] },
	{ label: 'settingsCategoryExtensions', pages: [
		page('plugins', 'set-plugins', 'settingsTabPlugins', 'settingsPluginsHint'),
		page('unread', 'set-unread', 'settingsNavUnreadWords', 'settingsUnreadHint')
	] }
];

const PAGES: readonly SettingsPage[] = SETTINGS_GROUPS.flatMap((group) => group.pages);

export function settingsPageOf(tab: string): SettingsPage | undefined {
	return PAGES.find((entry) => entry.tab === tab);
}

const MOVED: Record<MovedSettingsTab, { tab: SettingsPageTab; exportSection?: ExportSection }> = {
	image: { tab: 'draw_defaults' },
	making: { tab: 'draw_defaults' },
	clipboard: { tab: 'export', exportSection: 'clipboard' }
};

/** Where a remembered or asked-for name leads: its own page, or the page that took it in. Null for a name never used. */
export function resolveSettingsTab(name: string | null | undefined): { tab: SettingsPageTab; exportSection?: ExportSection } | null {
	if (!name) return null;
	if (Object.hasOwn(MOVED, name)) return MOVED[name as MovedSettingsTab];
	const found = settingsPageOf(name);
	return found ? { tab: found.tab } : null;
}

type Actor = Parameters<typeof canAccessSettingsTab>[1];

/** Both gates must pass: membership controls authority, the detail level which
 * of the authorized pages the reader asked the dialog to show. */
export function settingsTabShown(tab: string, actor: Actor, chatgptAvailable: boolean, detail: SettingsDetailLevel): boolean {
	return canAccessSettingsTab(tab, actor, chatgptAvailable) && settingsTabShownAtDetail(tab, detail);
}

/** The groups with a page to show, each with those pages. A group with none is left out, heading and all. */
export function visibleSettingsGroups(actor: Actor, chatgptAvailable: boolean, detail: SettingsDetailLevel): SettingsGroup[] {
	return SETTINGS_GROUPS
		.map((group) => ({ ...group, pages: group.pages.filter((entry) => settingsTabShown(entry.tab, actor, chatgptAvailable, detail)) }))
		.filter((group) => group.pages.length > 0);
}
