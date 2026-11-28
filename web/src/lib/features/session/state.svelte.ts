import { holdsPermissionGroup, type PermissionGroup } from '$lib/permissionGroups';
import { t } from '$lib/i18n/index.svelte';
import {
	normalizeUiCustom,
	normalizeUiMode,
	resolveUiVisibility,
	UI_VISIBILITY_KEYS,
	type UiCustomVisibility,
	type UiMode,
	type UiVisibilityKey
} from '$lib/uiMode';
import {
	normalizeHistoryStripFields,
	type HistoryStripField
} from '$lib/historyStripFields';
import type { Provider } from '$lib/models';
import type { SettingsTab } from '$lib/features/settings/state.svelte';
import { downloadFolderSettings } from '$lib/features/export/download-folder.svelte';
import { startupAnswer } from './startup';

export type UserModelSettings = {
	draw_defaults?: import('../draw-options').DrawDefaults;
	stage1_provider: Provider;
	stage1_model: string;
	stage2_provider: Provider;
	stage2_model: string;
	vision_provider: Provider;
	vision_model: string;
	okugaki_provider?: Provider;
	okugaki_model?: string;
	instruction_caption_visible?: boolean;
	ui_text_size?: number;
	color_catalog_id?: string;
	sketch_open?: boolean;
	composition_open?: boolean;
	generation_info_follows_selection?: boolean;
	generation_info_token_detail?: boolean;
};

export type UserItem = {
	id: string;
	username: string;
	email: string;
	permission_groups: PermissionGroup[];
	permission_group_labels: string[];
	group_id: string | null;
	group_name: string | null;
	ui_theme?: 'light' | 'dark';
	ui_mode?: UiMode;
	ui_custom?: UiCustomVisibility;
	history_strip_fields?: HistoryStripField[];
	tooltips_enabled?: boolean;
	download_folder_enabled?: boolean;
	download_folder_name?: string | null;
	settings_tab?: SettingsTab;
	model_settings?: UserModelSettings;
	image_generation_count: number;
	at: number;
};

type ApiFetch = (path: string, init?: RequestInit) => Promise<Response>;

type SessionStateDeps = {
	apiFetch: ApiFetch;
	describeApiError: (detail: unknown, status: number) => string;
	applyModelSettings: (actor: UserItem | null) => void;
	afterAuthenticated: (source: 'resume' | 'login') => Promise<void>;
	afterSignedOut: () => void;
	refreshUserAdministration: () => Promise<void>;
	/** The server answers again after start-up could not reach it. The page reloads by default. */
	onServerBack?: () => void;
	onVisibilityChanged: (visibility: ReturnType<typeof resolveUiVisibility>) => void;
};

const RECONNECT_MS = 3000;

export class SessionState {
	private currentUserSettingsRequestId = 0;
	private settingsWriteId = 0;
	private deps: SessionStateDeps;

	authToken = $state<string | null>(null);
	currentUser = $state<UserItem | null>(null);
	darkMode = $state(true);
	themeSaving = $state(false);
	tooltipsSaving = $state(false);
	uiModeSaving = $state(false);
	uiModeSaveError = $state(false);
	historyStripFieldsSaving = $state(false);
	historyStripFieldsSaveError = $state(false);
	loginUserName = $state('admin');
	loginPassword = $state('');
	loginPasswordVisible = $state(false);
	loginStatus = $state<string | null>(null);
	loggingIn = $state(false);
	/** Start-up could not reach the server; the page waits for it instead of asking to sign in. */
	connectionLost = $state(false);
	private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
	profileOpen = $state(false);
	profileEmail = $state('');
	profileCurrentPassword = $state('');
	profileNewPassword = $state('');
	profileStatus = $state<string | null>(null);
	profileSaving = $state(false);

	constructor(deps: SessionStateDeps) {
		this.deps = deps;
	}

	get isAdmin(): boolean {
		return holdsPermissionGroup(this.currentUser, 'admins');
	}

	get tooltipsEnabled(): boolean {
		return this.currentUser?.tooltips_enabled !== false;
	}

	get historyStripFields(): HistoryStripField[] {
		return normalizeHistoryStripFields(this.currentUser?.history_strip_fields);
	}

	get uiMode(): UiMode {
		return normalizeUiMode(this.currentUser?.ui_mode);
	}

	get uiCustom(): UiCustomVisibility {
		return normalizeUiCustom(this.currentUser?.ui_custom);
	}

	get uiVisibility(): ReturnType<typeof resolveUiVisibility> {
		return resolveUiVisibility(this.uiMode, this.uiCustom);
	}

	setCurrentUser(actor: UserItem | null): void {
		this.currentUser = actor;
	}
	beginSettingsUpdate(): { id: number; owner: string | undefined } {
		return { id: ++this.settingsWriteId, owner: this.currentUser?.id };
	}
	acceptSettingsUpdate(token: { id: number; owner: string | undefined }, actor: UserItem): boolean {
		if (token.id !== this.settingsWriteId || !token.owner || this.currentUser?.id !== token.owner || actor.id !== token.owner) return false;
		this.currentUser = actor;
		return true;
	}

	updateGenerationCount(count: number): void {
		if (this.currentUser) this.currentUser = { ...this.currentUser, image_generation_count: count };
	}

	private applyDownloadFolderSettings(actor: UserItem | null): void {
		downloadFolderSettings.applyUser(actor);
		void downloadFolderSettings.refresh();
	}

	private applyUserTheme(actor: UserItem | null): void {
		// No stored preference follows the release default instead of light mode.
		this.darkMode = (actor?.ui_theme ?? 'dark') === 'dark';
	}

	private applyActorPreferences(actor: UserItem | null): void {
		this.applyUserTheme(actor);
		this.applyDownloadFolderSettings(actor);
		this.deps.applyModelSettings(actor);
	}

	private clearActor(): void {
		this.settingsWriteId += 1;
		this.authToken = null;
		this.currentUser = null;
		this.uiModeSaveError = false;
		this.applyActorPreferences(null);
		this.loginStatus = null;
		this.deps.afterSignedOut();
	}

	async refreshCurrentUserSettings(): Promise<boolean> {
		const requestId = ++this.currentUserSettingsRequestId;
		try {
			const response = await this.deps.apiFetch('/api/auth/me', { cache: 'no-store' });
			if (!response.ok) throw new Error(t().loginRequiredMessage);
			const actor = await response.json() as UserItem;
			if (requestId !== this.currentUserSettingsRequestId) return false;
			this.currentUser = actor;
			this.applyActorPreferences(actor);
			this.authToken = 'cookie';
			return true;
		} catch {
			return false;
		}
	}

	/**
	 * Read the drawing count a save just raised, and take only that.
	 *
	 * Applying the whole answer after every save put back settings the author
	 * changed while the save was on its way (11-28 review B6).
	 */
	async refreshGenerationCount(): Promise<void> {
		const owner = this.currentUser?.id;
		if (!owner) return;
		try {
			const response = await this.deps.apiFetch('/api/auth/me', { cache: 'no-store' });
			if (!response.ok) return;
			const actor = await response.json() as UserItem;
			if (actor.id !== owner || this.currentUser?.id !== owner) return;
			if (typeof actor.image_generation_count === 'number') this.updateGenerationCount(actor.image_generation_count);
		} catch {
			// The count is shown again on the next save or sign-in.
		}
	}

	async loadCurrentUser(): Promise<void> {
		let response: Response | null = null;
		try {
			response = await this.deps.apiFetch('/api/auth/me');
		} catch {
			// The request itself failed: the server is away, not the session.
		}
		const answer = startupAnswer(response?.status ?? null);
		if (answer === 'unreachable') {
			this.waitForServer();
			return;
		}
		try {
			if (answer === 'signed-out' || !response) throw new Error('session expired');
			this.currentUser = await response.json() as UserItem;
			this.applyActorPreferences(this.currentUser);
			this.authToken = 'cookie';
			this.loginStatus = null;
			await this.deps.afterAuthenticated('resume');
		} catch {
			this.clearActor();
		}
	}

	/** Ask again every few seconds; once the server answers, start the page over. */
	private waitForServer(): void {
		this.connectionLost = true;
		if (this.reconnectTimer !== null) return;
		this.reconnectTimer = setTimeout(async () => {
			this.reconnectTimer = null;
			let status: number | null = null;
			try {
				status = (await this.deps.apiFetch('/api/auth/me', { cache: 'no-store' })).status;
			} catch {
				// Still away.
			}
			if (startupAnswer(status) === 'unreachable') {
				this.waitForServer();
				return;
			}
			// A full start: whatever else start-up failed to read is read again.
			(this.deps.onServerBack ?? (() => globalThis.location?.reload()))();
		}, RECONNECT_MS);
	}

	async login(): Promise<void> {
		if (this.loggingIn) return;
		this.loggingIn = true;
		this.loginStatus = null;
		try {
			const response = await fetch('/api/auth/login', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				credentials: 'same-origin',
				body: JSON.stringify({ username: this.loginUserName, password: this.loginPassword })
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			const data = await response.json() as { user: UserItem };
			this.authToken = 'cookie';
			this.currentUser = data.user;
			this.applyActorPreferences(data.user);
			this.loginPassword = '';
			await this.deps.afterAuthenticated('login');
		} catch (cause) {
			this.loginStatus = cause instanceof Error ? cause.message : String(cause);
		} finally {
			this.loggingIn = false;
		}
	}

	/**
	 * The server stopped recognising this page's session -- it expired, was
	 * ended in another tab, or its account was deleted. Return to the sign-in
	 * screen and say why, instead of leaving every later action to fail with
	 * "invalid session". Nothing to do when already signed out.
	 */
	expireAfterUnauthorized(): void {
		if (!this.currentUser) return;
		this.profileOpen = false;
		this.clearActor();
		this.loginStatus = t().sessionExpiredMessage;
	}

	async logout(): Promise<void> {
		if (this.currentUser || this.authToken) {
			try { await this.deps.apiFetch('/api/auth/logout', { method: 'POST' }); } catch {}
		}
		this.profileOpen = false;
		this.clearActor();
	}

	openProfile(): void {
		if (!this.currentUser) return;
		this.profileEmail = this.currentUser.email;
		this.profileCurrentPassword = '';
		this.profileNewPassword = '';
		this.profileStatus = null;
		this.profileOpen = true;
	}

	closeProfile(): void {
		if (this.profileSaving) return;
		this.profileOpen = false;
		this.profileCurrentPassword = '';
		this.profileNewPassword = '';
	}

	async saveProfile(): Promise<void> {
		if (!this.currentUser) return;
		const email = this.profileEmail.trim();
		if (!email) {
			this.profileStatus = t().userValidationUpdate;
			return;
		}
		if (this.profileNewPassword && this.profileNewPassword.length < 8) {
			this.profileStatus = t().userPasswordTooShort;
			return;
		}
		if (this.profileNewPassword && !this.profileCurrentPassword) {
			this.profileStatus = t().profileCurrentPasswordRequired;
			return;
		}
		this.profileSaving = true;
		this.profileStatus = null;
		try {
			const body: { email: string; password?: string; current_password?: string } = { email };
			if (this.profileNewPassword) {
				body.password = this.profileNewPassword;
				body.current_password = this.profileCurrentPassword;
			}
			const response = await this.deps.apiFetch('/api/auth/me/profile', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify(body)
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			this.currentUser = await response.json() as UserItem;
			this.applyActorPreferences(this.currentUser);
			this.profileEmail = this.currentUser.email;
			this.profileCurrentPassword = '';
			this.profileNewPassword = '';
			this.profileStatus = t().profileSavedMessage;
			await this.deps.refreshUserAdministration();
		} catch (cause) {
			this.profileStatus = cause instanceof Error ? cause.message : String(cause);
		} finally {
			this.profileSaving = false;
		}
	}

	async updateDownloadFolder(update: { enabled?: boolean; name?: string | null }): Promise<void> {
		if (!this.currentUser) return;
		const previous = this.currentUser;
		const token = this.beginSettingsUpdate();
		const body: Record<string, unknown> = {};
		if (update.enabled !== undefined) body.download_folder_enabled = update.enabled;
		if (update.name !== undefined) body.download_folder_name = update.name ?? '';
		this.currentUser = {
			...this.currentUser,
			...(update.enabled !== undefined ? { download_folder_enabled: update.enabled } : {}),
			...(update.name !== undefined ? { download_folder_name: update.name } : {})
		};
		downloadFolderSettings.applyUser(this.currentUser);
		try {
			const response = await this.deps.apiFetch('/api/auth/me/settings', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify(body)
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			const actor = await response.json() as UserItem;
			if (this.acceptSettingsUpdate(token, actor)) downloadFolderSettings.applyUser(actor);
		} catch (cause) {
			if (this.currentUser?.id === previous.id) {
				this.currentUser = { ...this.currentUser, ...(update.enabled !== undefined ? { download_folder_enabled: previous.download_folder_enabled } : {}), ...(update.name !== undefined ? { download_folder_name: previous.download_folder_name } : {}) };
				downloadFolderSettings.applyUser(this.currentUser);
			}
			console.warn('failed to update the download folder setting', cause);
		}
	}

	async chooseDownloadFolder(): Promise<void> {
		const name = await downloadFolderSettings.choose();
		if (name !== null) await this.updateDownloadFolder({ enabled: true, name });
	}

	async clearDownloadFolder(): Promise<void> {
		await downloadFolderSettings.clear();
		await this.updateDownloadFolder({ enabled: false, name: null });
	}

	async updateUiTheme(nextDarkMode: boolean): Promise<void> {
		if (!this.currentUser || this.themeSaving) return;
		const previousDarkMode = this.darkMode;
		const previous = this.currentUser;
		const token = this.beginSettingsUpdate();
		this.themeSaving = true;
		this.darkMode = nextDarkMode;
		this.currentUser = { ...this.currentUser, ui_theme: nextDarkMode ? 'dark' : 'light' };
		try {
			const response = await this.deps.apiFetch('/api/auth/me/settings', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ ui_theme: nextDarkMode ? 'dark' : 'light' })
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			const actor = await response.json() as UserItem;
			if (this.acceptSettingsUpdate(token, actor)) {
				this.applyUserTheme(actor);
				this.applyDownloadFolderSettings(actor);
			}
		} catch (cause) {
			if (this.currentUser?.id === previous.id) {
				this.currentUser = { ...this.currentUser, ui_theme: previous.ui_theme };
				this.darkMode = previousDarkMode;
			}
			console.warn('failed to update UI theme', cause);
		} finally {
			this.themeSaving = false;
		}
	}

	async updateUiMode(nextMode: UiMode, nextCustom: UiCustomVisibility = this.uiCustom): Promise<void> {
		if (!this.currentUser || this.uiModeSaving) return;
		const previous = this.currentUser;
		const token = this.beginSettingsUpdate();
		const normalizedCustom = nextMode === 'simple' ? {} : normalizeUiCustom(nextCustom);
		this.uiModeSaving = true;
		this.uiModeSaveError = false;
		this.currentUser = { ...this.currentUser, ui_mode: nextMode, ui_custom: normalizedCustom };
		this.deps.onVisibilityChanged(resolveUiVisibility(nextMode, normalizedCustom));
		try {
			const response = await this.deps.apiFetch('/api/auth/me/settings', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ ui_mode: nextMode, ui_custom: normalizedCustom })
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			const actor = await response.json() as UserItem;
			const savedCustom = normalizeUiCustom(actor.ui_custom);
			const customMatches = UI_VISIBILITY_KEYS.every((key) => savedCustom[key] === normalizedCustom[key]);
			if (actor.ui_mode !== nextMode || !customMatches) throw new Error('UI mode settings were not persisted by the server');
			this.acceptSettingsUpdate(token, actor);
		} catch (cause) {
			if (this.currentUser?.id === previous.id) this.currentUser = { ...this.currentUser, ui_mode: previous.ui_mode, ui_custom: previous.ui_custom };
			this.deps.onVisibilityChanged(this.uiVisibility);
			this.uiModeSaveError = true;
			console.warn('failed to update UI mode', cause);
		} finally {
			this.uiModeSaving = false;
		}
	}

	updateUiCustomItem(key: UiVisibilityKey, visible: boolean): void {
		void this.updateUiMode('custom', { ...this.uiCustom, [key]: visible });
	}

	async updateHistoryStripFields(next: HistoryStripField[]): Promise<void> {
		if (!this.currentUser || this.historyStripFieldsSaving) return;
		const previous = this.currentUser;
		const token = this.beginSettingsUpdate();
		this.historyStripFieldsSaving = true;
		this.historyStripFieldsSaveError = false;
		this.currentUser = { ...this.currentUser, history_strip_fields: next };
		try {
			const response = await this.deps.apiFetch('/api/auth/me/settings', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ history_strip_fields: next })
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			const actor = await response.json() as UserItem;
			const saved = normalizeHistoryStripFields(actor.history_strip_fields);
			if (saved.length !== next.length || saved.some((field, index) => field !== next[index])) {
				throw new Error('history strip fields were not persisted by the server');
			}
			this.acceptSettingsUpdate(token, actor);
		} catch (cause) {
			if (this.currentUser?.id === previous.id) this.currentUser = { ...this.currentUser, history_strip_fields: previous.history_strip_fields };
			this.historyStripFieldsSaveError = true;
			console.warn('failed to update history strip fields', cause);
		} finally {
			this.historyStripFieldsSaving = false;
		}
	}

	async updateTooltipsEnabled(enabled: boolean): Promise<void> {
		if (!this.currentUser || this.tooltipsSaving) return;
		const previous = this.currentUser;
		const token = this.beginSettingsUpdate();
		this.tooltipsSaving = true;
		this.currentUser = { ...this.currentUser, tooltips_enabled: enabled };
		try {
			const response = await this.deps.apiFetch('/api/auth/me/settings', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ tooltips_enabled: enabled })
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			const actor = await response.json() as UserItem;
			if (actor.tooltips_enabled !== enabled) throw new Error('Tooltip settings were not persisted by the server');
			this.acceptSettingsUpdate(token, actor);
		} catch (cause) {
			if (this.currentUser?.id === previous.id) this.currentUser = { ...this.currentUser, tooltips_enabled: previous.tooltips_enabled };
			console.warn('failed to update tooltip settings', cause);
		} finally {
			this.tooltipsSaving = false;
		}
	}
}

export function createSessionState(deps: SessionStateDeps): SessionState {
	return new SessionState(deps);
}
