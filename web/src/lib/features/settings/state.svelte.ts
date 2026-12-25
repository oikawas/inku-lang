import type { ApiFetch } from '$lib/transport/api-fetch';
import type { Confirmation } from '$lib/confirmation';
import type { SettingsDetailLevel } from '$lib/settingsDetail';
import type { Provider, ProviderGroup } from '$lib/models';
import { leaveUnasked } from '$lib/features/work/page-leave';
import { getLang } from '$lib/i18n/index.svelte';
import { createChatGPTSettings, type ChatGPTSettingsController } from './chatgpt.svelte';
import {
	createSettingsNavigation,
	type SettingsActor,
	type SettingsMode,
	type SettingsNavigation,
	type SettingsTab
} from './navigation-state.svelte';
import {
	createServerAdministration,
	type ServerAdministration
} from './server-administration.svelte';
import {
	createModelAdministration,
	type ModelAdministration,
	type ModelProviderSetting
} from './model-administration.svelte';
import {
	createUserAdministration,
	type SettingsUserAdministration
} from './user-administration.svelte';

export type { SettingsMode, SettingsTab } from './navigation-state.svelte';
export type {
	DbBackupEntry,
	PluginItem,
	SettingsStatus
} from './server-administration.svelte';
export type {
	ModelFetchResult,
	ModelProviderSetting,
	ModelSettings
} from './model-administration.svelte';
export type {
	CreateSettingsUserInput,
	SettingsUserAdministration,
	SettingsUserGroup,
	SettingsUserItem,
	UpdateSettingsUserInput
} from './user-administration.svelte';

type SettingsControllerDeps<TActor extends SettingsActor> = {
	chatgptAvailable?: () => boolean;
	invalidateChatGPTModels?: () => void;
	apiFetch: ApiFetch;
	currentUser: () => TActor | null;
	setCurrentUser: (actor: TActor) => void;
	beginSettingsUpdate: () => { id: number; owner: string | undefined };
	acceptSettingsUpdate: (token: { id: number; owner: string | undefined }, actor: TActor) => boolean;
	loadAvailableModels: () => void | Promise<void>;
	refreshCurrentUserSettings: () => boolean | Promise<boolean>;
	loadExportTemplates: () => void | Promise<void>;
	loadExampleTexts: () => void | Promise<void>;
	cancelModelSelection: () => void;
	requestConfirmation: (confirmation: Confirmation) => void;
	setRenderFanoutLimit: (limit: number) => void;
	describeApiError: (detail: unknown, status: number) => string;
	/** A plugin was added, replaced, switched, deleted or given a picture, so
	    the Saijiki and the DDL editor's words are read again. */
	pluginsChanged?: () => void;
};

export type SettingsController = SettingsNavigation & ServerAdministration & ModelAdministration & {
	readonly loadDatabaseRetention: () => Promise<number | null>;
	readonly saveDatabaseRetention: (days: number | null) => Promise<void>;
	readonly vacuumDatabase: () => Promise<{ before_bytes: number; after_bytes: number }>;
	readonly requestConfirmation: (confirmation: Confirmation) => void;
	readonly chatgpt: ChatGPTSettingsController;
	readonly modelAdministration: ModelAdministration;
	readonly userAdministration: SettingsUserAdministration;
};

export function createSettingsController<TActor extends SettingsActor>(
	deps: SettingsControllerDeps<TActor>
): SettingsController {
	const chatgpt = createChatGPTSettings({ apiFetch: deps.apiFetch, owner: () => deps.currentUser()?.id,
		available: () => deps.chatgptAvailable?.() === true, invalidate: () => deps.invalidateChatGPTModels?.(), changed: deps.loadAvailableModels, language: getLang,
		openHelper: (url) => leaveUnasked(() => window.location.assign(url)) });
	const serverAdministration = createServerAdministration({
		apiFetch: deps.apiFetch,
		currentUser: deps.currentUser,
		setRenderFanoutLimit: deps.setRenderFanoutLimit,
		describeApiError: deps.describeApiError,
		requestConfirmation: deps.requestConfirmation,
		pluginsChanged: deps.pluginsChanged,
		// Agreed to before the restore, and the only way on.
		reloadPage: () => leaveUnasked(() => window.location.reload())
	});
	const modelAdministration = createModelAdministration({
		apiFetch: deps.apiFetch,
		currentUser: deps.currentUser,
		chatgptAvailable: deps.chatgptAvailable,
		loadAvailableModels: deps.loadAvailableModels,
		requestConfirmation: deps.requestConfirmation,
		describeApiError: deps.describeApiError
	});
	const userAdministration = createUserAdministration({
		apiFetch: deps.apiFetch,
		currentUser: deps.currentUser,
		refreshCurrentUserSettings: deps.refreshCurrentUserSettings,
		requestConfirmation: deps.requestConfirmation,
		describeApiError: deps.describeApiError
	});
	const navigation = createSettingsNavigation({
		chatgptAvailable: deps.chatgptAvailable,
		apiFetch: deps.apiFetch,
		currentUser: deps.currentUser,
		setCurrentUser: deps.setCurrentUser,
		beginSettingsUpdate: deps.beginSettingsUpdate,
		acceptSettingsUpdate: deps.acceptSettingsUpdate,
		loadAvailableModels: deps.loadAvailableModels,
		cancelModelSelection: deps.cancelModelSelection,
		describeApiError: deps.describeApiError,
		loadTab(tab) {
			if (tab === 'models') void modelAdministration.loadModelSettings();
			if (tab === 'db' || tab === 'server_misc' || tab === 'logs') void serverAdministration.loadStatus();
			if (tab === 'users') void userAdministration.load();
			if (tab === 'export') void deps.loadExportTemplates();
			if (tab === 'examples') void deps.loadExampleTexts();
		}
	});

	return {
		async loadDatabaseRetention() {
			const response = await deps.apiFetch('/api/settings/execution-retention');
			if (!response.ok) throw new Error('retention unavailable');
			return ((await response.json()) as { retention_days: number | null }).retention_days;
		},
		async saveDatabaseRetention(days: number | null) {
			const response = await deps.apiFetch('/api/settings/execution-retention', { method: 'PUT',
				headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ retention_days: days }) });
			if (!response.ok) throw new Error('retention failed');
		},
		async vacuumDatabase() {
			const response = await deps.apiFetch('/api/settings/database/vacuum', { method: 'POST' });
			if (!response.ok) throw new Error('vacuum failed');
			return await response.json() as { before_bytes: number; after_bytes: number };
		},
		requestConfirmation: deps.requestConfirmation,
		chatgpt,
		get opened() { return navigation.opened; },
		get mode() { return navigation.mode; },
		get tab() { return navigation.tab; },
		get detail() { return navigation.detail; },
		get exportSection() { return navigation.exportSection; },
		get status() { return serverAdministration.status; },
		get statusError() { return serverAdministration.statusError; },
		get statusLoading() { return serverAdministration.statusLoading; },
		get dbBackupStatus() { return serverAdministration.dbBackupStatus; },
		get outputSaveStatus() { return serverAdministration.outputSaveStatus; },
		get logRetentionStatus() { return serverAdministration.logRetentionStatus; },
		get renderLimitsStatus() { return serverAdministration.renderLimitsStatus; },
		get pluginActionStatus() { return serverAdministration.pluginActionStatus; },
		get renderConcurrencyStatus() { return serverAdministration.renderConcurrencyStatus; },
		get descriptionMeterStatus() { return serverAdministration.descriptionMeterStatus; },
		get imageUploadNoticeStatus() { return serverAdministration.imageUploadNoticeStatus; },
		get dbWriteLockStatus() { return serverAdministration.dbWriteLockStatus; },
		get modelSettings() { return modelAdministration.modelSettings; },
		get modelSettingsStatus() { return modelAdministration.modelSettingsStatus; },
		get modelFetchResults() { return modelAdministration.modelFetchResults; },
		get modelSettingsLoading() { return modelAdministration.modelSettingsLoading; },
		get chatgptState() { return modelAdministration.chatgptState; },
		get modelCatalog(): ProviderGroup[] { return modelAdministration.modelCatalog; },
		modelAdministration,
		userAdministration,
		restoreDetail: navigation.restoreDetail,
		setDetail: (detail: SettingsDetailLevel) => navigation.setDetail(detail),
		openSettings: navigation.openSettings,
		openModelSelection: navigation.openModelSelection,
		finishModelSelection: navigation.finishModelSelection,
		close: navigation.close,
		selectTab: navigation.selectTab,
		loadStatus: serverAdministration.loadStatus,
		resetForLoggedOut() {
			chatgpt.reset();
			modelAdministration.resetForLoggedOut();
			userAdministration.resetForLoggedOut();
			serverAdministration.resetForLoggedOut();
		},
		deletePlugin: serverAdministration.deletePlugin,
		setPluginEnabled: serverAdministration.setPluginEnabled,
		checkPluginPackage: serverAdministration.checkPluginPackage,
		installPluginPackage: serverAdministration.installPluginPackage,
		setPluginWordPicture: serverAdministration.setPluginWordPicture,
		exportPluginPackage: serverAdministration.exportPluginPackage,
		updateDbBackupSettings: serverAdministration.updateDbBackupSettings,
		runDbBackupNow: serverAdministration.runDbBackupNow,
		deleteDbBackup: serverAdministration.deleteDbBackup,
		restoreDbBackup: serverAdministration.restoreDbBackup,
		updateOutputSaveSettings: serverAdministration.updateOutputSaveSettings,
		updateRenderConcurrencySettings: serverAdministration.updateRenderConcurrencySettings,
		updateDescriptionMeterSettings: serverAdministration.updateDescriptionMeterSettings,
		updateImageUploadNotice: serverAdministration.updateImageUploadNotice,
		updateDbWriteLock: serverAdministration.updateDbWriteLock,
		updateLogRetentionSettings: serverAdministration.updateLogRetentionSettings,
		updateRenderLimits: serverAdministration.updateRenderLimits,
		updateModelProvider: (provider: Provider, patch: Partial<ModelProviderSetting>) => modelAdministration.updateModelProvider(provider, patch),
		addModelProvider: modelAdministration.addModelProvider,
		chatgptDraft: modelAdministration.chatgptDraft,
		askDeleteModelProvider: modelAdministration.askDeleteModelProvider,
		fetchProviderModels: modelAdministration.fetchProviderModels,
		askClearModelApiKey: modelAdministration.askClearModelApiKey,
		saveModelProviderName: modelAdministration.saveModelProviderName,
		saveModelProviderMemo: modelAdministration.saveModelProviderMemo,
		saveModelProvider: modelAdministration.saveModelProvider,
		saveModelSettings: modelAdministration.saveModelSettings,
		loadModelSettings: modelAdministration.loadModelSettings
	};
}
