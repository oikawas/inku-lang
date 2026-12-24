import { defaultSettingsTab as defaultSettingsTabFor } from '$lib/permissionGroups';
import { normalizeSettingsDetail, type SettingsDetailLevel } from '$lib/settingsDetail';
import {
	resolveSettingsTab,
	settingsPageOf,
	settingsTabShown,
	type ExportSection,
	type MovedSettingsTab,
	type SettingsTab
} from './settings-pages';
import type { ApiFetch } from '$lib/transport/api-fetch';

// The detail level is a preference for this browser screen, not member data;
// persisting it on the Server would require a field the member schema lacks.
const SETTINGS_DETAIL_KEY = 'inku-settings-detail';

export type SettingsMode = 'model' | 'settings';
export type { SettingsTab };

// Tabs the Server keeps no name for: they are browser-only pages, so opening
// one is not written back as the account's remembered tab (the Server would
// refuse the name with 400).
const BROWSER_ONLY_SETTINGS_TABS: readonly SettingsTab[] = ['draw_defaults', 'museum', 'unread'];

export type SettingsActor = {
	id?: string;
	permission_groups?: import('$lib/permissionGroups').PermissionGroup[];
	settings_tab?: string | null;
	group_id?: string | null;
};

type NavigationDeps<TActor extends SettingsActor> = {
	chatgptAvailable?: () => boolean;
	apiFetch: ApiFetch;
	currentUser: () => TActor | null;
	setCurrentUser: (actor: TActor) => void;
	beginSettingsUpdate: () => { id: number; owner: string | undefined };
	acceptSettingsUpdate: (token: { id: number; owner: string | undefined }, actor: TActor) => boolean;
	loadTab: (tab: SettingsTab) => void;
	loadAvailableModels: () => void | Promise<void>;
	cancelModelSelection: () => void;
	describeApiError: (detail: unknown, status: number) => string;
};

export type SettingsNavigation = {
	readonly opened: boolean;
	readonly mode: SettingsMode;
	readonly tab: SettingsTab;
	readonly detail: SettingsDetailLevel;
	/** The tab the Export page opens on. */
	readonly exportSection: ExportSection;
	restoreDetail: () => void;
	setDetail: (detail: SettingsDetailLevel) => void;
	openSettings: (tab?: SettingsTab | MovedSettingsTab | null) => void;
	openModelSelection: () => void;
	finishModelSelection: () => void;
	close: () => void;
	selectTab: (tab: SettingsTab) => void;
};

export function createSettingsNavigation<TActor extends SettingsActor>(
	deps: NavigationDeps<TActor>
): SettingsNavigation {
	let settingsOpen = $state(false);
	let settingsMode = $state<SettingsMode>('settings');
	let settingsTab = $state<SettingsTab>('connection');
	let settingsDetail = $state<SettingsDetailLevel>('standard');
	let exportSection = $state<ExportSection>('destination');
	function canAccessSettingsTab(tab: SettingsTab): boolean {
		return settingsTabShown(tab, deps.currentUser(), deps.chatgptAvailable?.() === true, settingsDetail);
	}

	function defaultSettingsTab(): SettingsTab {
		const preferred = defaultSettingsTabFor(deps.currentUser());
		// Export is neither administrator-only nor detail-only, so it is a safe fallback.
		return canAccessSettingsTab(preferred) ? preferred : 'export';
	}


	async function updateUserSettingsTab(tab: SettingsTab): Promise<void> {
		const currentUser = deps.currentUser();
		if (!currentUser || !settingsPageOf(tab) || BROWSER_ONLY_SETTINGS_TABS.includes(tab)) return;
		const token = deps.beginSettingsUpdate();
		try {
			const response = await deps.apiFetch('/api/auth/me/settings', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ settings_tab: tab })
			});
			if (!response.ok) {
				const body = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(deps.describeApiError(body.detail, response.status));
			}
			deps.acceptSettingsUpdate(token, await response.json() as TActor);
		} catch (error) {
			console.warn('failed to update settings tab', error);
		}
	}

	function selectSettingsTab(tab: SettingsTab): void {
		if (!canAccessSettingsTab(tab)) return;
		settingsTab = tab;
		exportSection = 'destination';
		void updateUserSettingsTab(tab);
		deps.loadTab(tab);
	}

	function setSettingsDetail(detail: SettingsDetailLevel): void {
		settingsDetail = detail;
		try { localStorage.setItem(SETTINGS_DETAIL_KEY, detail); } catch { /* Private browsing may deny storage. */ }
		// If narrowing hides the active tab, route through normal selection so its data loads.
		if (settingsOpen && !canAccessSettingsTab(settingsTab)) selectSettingsTab(defaultSettingsTab());
	}

	function restoreDetail(): void {
		settingsDetail = normalizeSettingsDetail(localStorage.getItem(SETTINGS_DETAIL_KEY));
	}

	function openSettings(tab: SettingsTab | MovedSettingsTab | null = null): void {
		settingsMode = 'settings';
		// A page that is now a part of another opens the page that holds it.
		const asked = resolveSettingsTab(tab ?? deps.currentUser()?.settings_tab);
		const reached = asked && canAccessSettingsTab(asked.tab) ? asked : null;
		const nextTab = reached?.tab ?? defaultSettingsTab();
		settingsTab = nextTab;
		exportSection = reached?.exportSection ?? 'destination';
		settingsOpen = true;
		deps.loadTab(nextTab);
	}

	function openModelSelection(): void {
		settingsMode = 'model';
		settingsTab = 'connection';
		settingsOpen = true;
		void deps.loadAvailableModels();
	}

	function finishModelSelection(): void {
		settingsOpen = false;
	}

	function close(): void {
		if (settingsMode === 'model') deps.cancelModelSelection();
		settingsOpen = false;
	}

	return {
		get opened() { return settingsOpen; },
		get mode() { return settingsMode; },
		get tab() { return settingsTab; },
		get detail() { return settingsDetail; },
		get exportSection() { return exportSection; },
		restoreDetail,
		setDetail: setSettingsDetail,
		openSettings,
		openModelSelection,
		finishModelSelection,
		close,
		selectTab: selectSettingsTab
	};
}
