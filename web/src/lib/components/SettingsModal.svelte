<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import { readMuseumIntro, setMuseumIntro, readMusic, setMusic } from '$lib/features/experimental-3d/museumIntro';
	import { readStyle, setStyle } from '$lib/features/experimental-3d/museumStyle';
	import type { MeterSwitches } from '$lib/verseForm';
	import { onMount, tick } from 'svelte';
	import type { Snippet } from 'svelte';
	import UnreadWordsPanel from '$lib/components/UnreadWordsPanel.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import DatabaseAdministrationSettings from '$lib/features/settings/DatabaseAdministrationSettings.svelte';
	import RenderLimitsSettings from '$lib/features/settings/RenderLimitsSettings.svelte';
	import ServerRuntimeSettings from '$lib/features/settings/ServerRuntimeSettings.svelte';
	import UserAdministrationSettings from '$lib/features/settings/UserAdministrationSettings.svelte';
	import ModelSelectionSettings from '$lib/features/settings/ModelSelectionSettings.svelte';
	import ChatGPTSettings from '$lib/features/settings/ChatGPTSettings.svelte';
	import ModelAdministrationSettings from '$lib/features/settings/ModelAdministrationSettings.svelte';
	import PluginAdministrationSettings from '$lib/features/settings/PluginAdministrationSettings.svelte';
	import ExportSettings from '$lib/features/settings/ExportSettings.svelte';
	import ClipboardExportSettings from '$lib/features/settings/ClipboardExportSettings.svelte';
	import ImageSettings from '$lib/features/settings/ImageSettings.svelte';
	import AppearanceSettings from '$lib/features/settings/AppearanceSettings.svelte';
	import DrawDefaultsSettings from '$lib/features/settings/DrawDefaultsSettings.svelte';
	import type { DrawDefaults } from '$lib/features/draw-options';
	import '$lib/features/settings/settings-modal.css';
	import type { ExportTemplate } from '$lib/exportTemplates';
	import type { AnimationExportSettings } from '$lib/animationExport';
	import type { CardExportSettings } from '$lib/cardExport';
	import type { Provider, ProviderGroup } from '$lib/models';
	import type { UiCustomVisibility, UiMode, UiVisibilityKey } from '$lib/uiMode';
	import type { HistoryStripField } from '$lib/historyStripFields';
	import { settingsTabShownAtDetail, type SettingsDetailLevel } from '$lib/settingsDetail';
	import { canAccessSettingsTab } from '$lib/permissionGroups';
	import type { SettingsController, SettingsTab, SettingsUserItem } from '$lib/features/settings/state.svelte';
	import type { InkuHeadingIconName, InkuIconName } from '$lib/icons/inkuIconShapes';

	type Props = {
		topLayer?: boolean;
		drawDefaults: DrawDefaults;
		drawCatalogs: { id: string; name: string }[];
		drawCanvases: { id: string; label: string }[];
		onSaveDrawDefaults: (value: DrawDefaults) => Promise<void>;
		onDrawDefaultsDraftChange: (value: DrawDefaults) => void;
		settings: SettingsController;
		demoContent?: Snippet;
		singleUserMode: boolean;
		chatgptAvailable: boolean;
		stage1Provider: Provider;
		stage1Model: string;
		visionProvider: Provider;
		visionModel: string;
		providerGroups: ProviderGroup[];
		drawingProviderGroups: ProviderGroup[];
		visionProviderGroups: ProviderGroup[];
		allowVisionSelection: boolean;
		visionOnlySelection?: boolean;
		currentUser: SettingsUserItem | null;
		uiMode: UiMode;
		uiCustom: UiCustomVisibility;
		uiModeSaving: boolean;
		uiModeSaveError: boolean;
		historyStripFields: HistoryStripField[];
		historyStripFieldsSaving: boolean;
		historyStripFieldsSaveError: boolean;
		onToggleHistoryStripField: (field: HistoryStripField) => void;
		onSetUiMode: (mode: UiMode) => void | Promise<void>;
		onSetUiCustomItem: (key: UiVisibilityKey, visible: boolean) => void;
		loginStatus: string | null;
		loginUserName: string;
		loginPassword: string;
		pngAlphaWhite: boolean;
		exportTemplates: ExportTemplate[];
		exportTemplateStatus: string | null;
		animationExportSettings: AnimationExportSettings;
		cardExportSettings: CardExportSettings;
		onChooseDownloadFolder: () => void | Promise<void>;
		onClearDownloadFolder: () => void | Promise<void>;
		onSetStage1Provider: (provider: Provider) => void;
		onSetStage1Model: (model: string) => void;
		onSetStage2Provider: (provider: Provider) => void;
		onSetStage2Model: (model: string) => void;
		onSetVisionProvider: (provider: Provider) => void;
		onSetVisionModel: (model: string) => void;
		onLogin: () => void | Promise<void>;
		onLogout: () => void | Promise<void>;
		onAddExportTemplate: () => boolean | Promise<boolean>;
		onUpdateExportTemplate: (id: string, patch: Partial<ExportTemplate>) => boolean | Promise<boolean>;
		onRemoveExportTemplate: (id: string) => boolean | Promise<boolean>;
		onConfirmModelSelection: () => void;
	};

	let {
		drawDefaults, drawCatalogs, drawCanvases, onSaveDrawDefaults, onDrawDefaultsDraftChange,
		settings,
		topLayer = false,
		demoContent,
		singleUserMode,
		chatgptAvailable,
		stage1Provider,
		stage1Model,
		visionProvider,
		visionModel,
		providerGroups,
		drawingProviderGroups,
		visionProviderGroups,
		allowVisionSelection,
		visionOnlySelection = false,
		currentUser,
		uiMode,
		uiCustom,
		uiModeSaving,
		uiModeSaveError,
		historyStripFields,
		historyStripFieldsSaving,
		historyStripFieldsSaveError,
		onToggleHistoryStripField,
		onSetUiMode,
		onSetUiCustomItem,
		loginStatus,
		loginUserName = $bindable(),
		loginPassword = $bindable(),
		pngAlphaWhite = $bindable(),
		exportTemplates,
		exportTemplateStatus,
		animationExportSettings = $bindable(),
		cardExportSettings = $bindable(),
		onChooseDownloadFolder,
		onClearDownloadFolder,
		onSetStage1Provider,
		onSetStage1Model,
		onSetStage2Provider,
		onSetStage2Model,
		onSetVisionProvider,
		onSetVisionModel,
		onLogin,
		onLogout,
		onAddExportTemplate,
		onUpdateExportTemplate,
		onRemoveExportTemplate,
		onConfirmModelSelection,
	}: Props = $props();

	const settingsMode = $derived(settings.mode);
	const settingsTab = $derived(settings.tab);
	const settingsDetail = $derived(settings.detail);
	const settingsStatus = $derived(settings.status);
	const settingsStatusError = $derived(settings.statusError);
	const settingsStatusLoading = $derived(settings.statusLoading);
	const dbBackupStatus = $derived(settings.dbBackupStatus);
	const outputSaveStatus = $derived(settings.outputSaveStatus);
	const logRetentionStatus = $derived(settings.logRetentionStatus);
	const renderLimitsStatus = $derived(settings.renderLimitsStatus);
	const renderConcurrencyStatus = $derived(settings.renderConcurrencyStatus);
	const descriptionMeterStatus = $derived(settings.descriptionMeterStatus);
	const imageUploadNoticeStatus = $derived(settings.imageUploadNoticeStatus);
	const dbWriteLockStatus = $derived(settings.dbWriteLockStatus);
	const onClose = () => settings.close();
	const onSelectSettingsTab = (tab: SettingsTab) => settings.selectTab(tab);
	const onSetSettingsDetail = (detail: SettingsDetailLevel) => settings.setDetail(detail);
	const onLoadSettingsStatus = () => void settings.loadStatus();
	const onUpdateDbBackupSettings = (intervalDays: number, maxGenerations: number, backupHour: number, backupMinute: number, cleanup: boolean, graceDays: number) => settings.updateDbBackupSettings(intervalDays, maxGenerations, backupHour, backupMinute, cleanup, graceDays);
	const onRunDbBackupNow = () => settings.runDbBackupNow();
	const onUpdateOutputSaveSettings = (enabled: boolean, outputDir: string, pngSize: number) => settings.updateOutputSaveSettings(enabled, outputDir, pngSize);
	const onUpdateRenderConcurrencySettings = (serverLimit: number, clientLimit: number) => settings.updateRenderConcurrencySettings(serverLimit, clientLimit);
	const onUpdateDescriptionMeterSettings = (switches: MeterSwitches) => settings.updateDescriptionMeterSettings(switches);
	const onUpdateImageUploadNotice = (enabled: boolean) => settings.updateImageUploadNotice(enabled);
	const onUpdateDbWriteLock = (locked: boolean) => settings.updateDbWriteLock(locked);
	const onUpdateLogRetentionSettings = (enabled: boolean, retentionDays: number, rotate: string, compress: boolean) => settings.updateLogRetentionSettings(enabled, retentionDays, rotate, compress);
	const onUpdateRenderLimits = (patch: Record<string, number> | null) => settings.updateRenderLimits(patch);
	// The category navigation asks the same question as the navigation guard from the same module.
	const showsTab = (tab: string) => settingsTabShownAtDetail(tab, settingsDetail);
	// And the permission question, from the module the navigation guard asks. The
	// category used to open for administrators as a whole, which left a leader --
	// whom the guard lets into the users tab -- without a button that led there.
	const reaches = (tab: string) => canAccessSettingsTab(tab, currentUser, chatgptAvailable);
	const detailed = $derived(settingsDetail === 'detailed');
	const isAdmin = $derived(currentUser?.permission_groups?.includes('admins') === true);
	let appearanceSection = $state<'display' | 'making'>('display');
	// The Export category holds two pages under one remembered tab, as the
	// display and making pages share `misc`: the settings tab the server keeps
	// per account names no clipboard page.
	let exportSection = $state<'files' | 'clipboard'>('files');
	// The page heading carries the same icon as its tab in the navigation
	// (the settings icon design data, settings-v1 tab_mapping), drawn with its
	// 22 x 22 heading shape (settings-v2 heading_icons).
	const settingsPage = $derived.by((): { icon?: InkuIconName & InkuHeadingIconName; title: string; hint: string } => {
		const strings = t();
		switch (settingsTab) {
			case 'museum': return { title: strings.settingsTabMuseum, hint: strings.settingsMuseumHint };
			case 'chatgpt': return { icon: 'set-chatgpt', title: strings.chatgptPlanLabel, hint: strings.chatgptPlanNotice };
			case 'models': return { icon: 'drawing-model', title: strings.settingsTabModels, hint: strings.settingsModelsHint };
			case 'users': return { icon: 'set-users', title: strings.settingsTabUsers, hint: strings.settingsUsersHint };
			case 'db': return { icon: 'set-db', title: strings.settingsTabDb, hint: strings.settingsDatabaseHint };
			case 'server_misc': return { icon: 'set-server', title: strings.settingsTabServerMisc, hint: strings.settingsServerHint };
			case 'logs': return { icon: 'set-logs', title: strings.settingsTabLogs, hint: strings.settingsLogsHint };
			case 'limits': return { icon: 'set-limits', title: strings.settingsTabLimits, hint: strings.settingsLimitsHint };
			case 'plugins': return { icon: 'set-plugins', title: strings.settingsTabPlugins, hint: strings.settingsPluginsHint };
			case 'unread': return { icon: 'set-unread', title: strings.settingsTabUnreadWords, hint: strings.settingsUnreadHint };
			case 'export': return exportSection === 'clipboard'
				? { icon: 'set-clipboard', title: strings.settingsTabClipboard, hint: strings.settingsClipboardHint }
				: { icon: 'set-file-save', title: strings.settingsTabFileSaving, hint: strings.settingsExportHint };
			case 'image': return { icon: 'tab-image', title: strings.imageTab, hint: strings.settingsImageHint };
			case 'draw_defaults': return { icon: 'btn-change', title: strings.drawDefaultsTitle, hint: strings.drawDefaultsHint };
			case 'demo': return { icon: 'set-demo', title: strings.modeDemo, hint: strings.tooltipInputTabDemo };
			default: return appearanceSection === 'making'
				? { icon: 'set-batch-retry', title: strings.settingsCategoryMaking, hint: strings.settingsMakingHint }
				: { icon: 'set-display', title: strings.settingsCategoryDisplayOperation, hint: strings.settingsDisplayHint };
		}
	});
	let modalElement = $state<HTMLDivElement | null>(null);
	let topLayerDialog = $state<HTMLDialogElement | null>(null);
	let restoreFocusTo: HTMLElement | null = null;

	function visibleEnabledControls(): HTMLElement[] {
		if (!modalElement) return [];
		return [...modalElement.querySelectorAll<HTMLElement>('button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), summary, textarea:not([disabled]), [tabindex]:not([tabindex="-1"])')]
			.filter((element) => !element.closest('[inert]') && element.getClientRects().length > 0);
	}

	function trapTab(event: KeyboardEvent): void {
		if (event.key !== 'Tab') return;
		if (event.target instanceof Element && event.target.closest('[data-settings-nested-dialog], [role="dialog"][aria-modal="true"]:not(.settings-modal)')) return;
		const controls = visibleEnabledControls();
		if (controls.length === 0) {
			event.preventDefault();
			modalElement?.focus();
			return;
		}
		const first = controls[0];
		const last = controls[controls.length - 1];
		if (!controls.includes(document.activeElement as HTMLElement)) {
			event.preventDefault();
			(event.shiftKey ? last : first).focus();
		} else if (event.shiftKey && document.activeElement === first) {
			event.preventDefault();
			last.focus();
		} else if (!event.shiftKey && document.activeElement === last) {
			event.preventDefault();
			first.focus();
		}
	}

	onMount(() => {
		const activeElement = document.activeElement;
		restoreFocusTo = activeElement instanceof HTMLElement && activeElement !== document.body ? activeElement : null;
		if (topLayer) topLayerDialog?.showModal();
		void tick().then(() => (visibleEnabledControls()[0] ?? modalElement)?.focus());
		return () => {
			topLayerDialog?.close();
			if (restoreFocusTo?.isConnected) restoreFocusTo.focus();
		};
	});

	function selectAppearanceSection(section: 'display' | 'making') {
		appearanceSection = section;
		onSelectSettingsTab('misc');
	}

	function selectExportSection(section: 'files' | 'clipboard') {
		exportSection = section;
		onSelectSettingsTab('export');
	}
</script>

{#snippet settingsContents()}
<div class="settings-feature-root">
<div class="modal-backdrop" onclick={onClose} aria-hidden="true"></div>
<div bind:this={modalElement} class="settings-modal" class:model-modal={settingsMode === 'model'} role="dialog" aria-modal="true" aria-labelledby="settings-dialog-title" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={trapTab}>
	<div class="modal-head">
		<h1 id="settings-dialog-title" class="catalog-modal-title">{settingsMode === 'model' ? t().modelSelectButton : t().settingsTitle}</h1>
		<div class="modal-head-tools">
			<!-- Model mode has its own four tabs and none of them is detail-gated,
			     so the switch would govern nothing there. -->
			{#if settingsMode !== 'model'}
				<button
					type="button"
					class="detail-switch"
					class:detail-on={detailed}
					role="switch"
					aria-checked={detailed}
					aria-label={t().settingsDetailLabel}
					title={t().settingsDetailHint}
					onclick={() => onSetSettingsDetail(detailed ? 'standard' : 'detailed')}
				>
					<span class="switch-label">{detailed ? t().settingsDetailDetailed : t().settingsDetailStandard}</span>
					<span class="switch-track"><span class="switch-knob"></span></span>
				</button>
			{/if}
			<!-- onClose, not a bare `settingsOpen = false`: in model mode the close has to
			     roll back the pending picker selection, the way the backdrop and Esc do. -->
			<button class="close-btn" onclick={onClose} aria-label={t().closeLabel}><InkuIcon name="btn-close" /></button>
		</div>
	</div>

	{#if settingsMode === 'model'}
		<ModelSelectionSettings
			{stage1Provider} {stage1Model}
			{visionProvider} {visionModel} {providerGroups} {visionProviderGroups} {allowVisionSelection} {visionOnlySelection}
			{onSetStage1Provider} {onSetStage1Model} {onSetStage2Provider} {onSetStage2Model}
			{onSetVisionProvider} {onSetVisionModel} onCancel={settings.close} onConfirm={onConfirmModelSelection}
		/>
	{:else}
		<div class="settings-workspace">
			<nav class="settings-category-nav" aria-label={t().settingsTitle}>
				<section class="settings-category untitled">
					<button aria-current={settingsTab === 'misc' && appearanceSection === 'display' ? 'page' : undefined} class:active={settingsTab === 'misc' && appearanceSection === 'display'} class="has-icon" onclick={() => selectAppearanceSection('display')}><InkuIcon name="set-display" />{t().settingsNavDisplayOperation}</button>
					<button aria-current={settingsTab === 'museum' ? 'page' : undefined} class:active={settingsTab === 'museum'} class="has-icon" onclick={() => onSelectSettingsTab('museum')}><InkuIcon name="btn-exhibit" />{t().settingsTabMuseum}</button>
				</section>
				<section class="settings-category">
					<div class="settings-category-label">{t().settingsCategoryMaking}</div>
					<button aria-current={settingsTab === 'draw_defaults' ? 'page' : undefined} class:active={settingsTab === 'draw_defaults'} class="has-icon" onclick={() => onSelectSettingsTab('draw_defaults')}><InkuIcon name="btn-change" />{t().settingsNavDrawDefaults}</button>
					<button aria-current={settingsTab === 'misc' && appearanceSection === 'making' ? 'page' : undefined} class:active={settingsTab === 'misc' && appearanceSection === 'making'} class="has-icon" onclick={() => selectAppearanceSection('making')}><InkuIcon name="set-batch-retry" />{t().settingsBatchRetryLabel}</button>
					<button aria-current={settingsTab === 'demo' ? 'page' : undefined} class:active={settingsTab === 'demo'} class="has-icon" onclick={() => onSelectSettingsTab('demo')}><InkuIcon name="set-demo" />{t().modeDemo}</button>
				</section>
				<section class="settings-category untitled">
					<button aria-current={settingsTab === 'image' ? 'page' : undefined} class:active={settingsTab === 'image'} class="has-icon" onclick={() => onSelectSettingsTab('image')}><InkuIcon name="tab-image" />{t().imageTab}</button>
				</section>
				{#if reaches('chatgpt')}
					<section class="settings-category untitled">
						<button aria-current={settingsTab === 'chatgpt' ? 'page' : undefined} class:active={settingsTab === 'chatgpt'} class="has-icon" onclick={() => onSelectSettingsTab('chatgpt')}><InkuIcon name="set-chatgpt" />{t().settingsNavChatgpt}</button>
					</section>
				{/if}
				<section class="settings-category">
					<div class="settings-category-label">{t().settingsTabExport}</div>
					<button aria-current={settingsTab === 'export' && exportSection === 'files' ? 'page' : undefined} class:active={settingsTab === 'export' && exportSection === 'files'} class="has-icon" onclick={() => selectExportSection('files')}><InkuIcon name="set-file-save" />{t().settingsTabFileSaving}</button>
					<button aria-current={settingsTab === 'export' && exportSection === 'clipboard' ? 'page' : undefined} class:active={settingsTab === 'export' && exportSection === 'clipboard'} class="has-icon" onclick={() => selectExportSection('clipboard')}><InkuIcon name="set-clipboard" />{t().settingsTabClipboard}</button>
				</section>
				{#if reaches('models') || reaches('users')}
					<section class="settings-category">
						<div class="settings-category-label">{t().settingsCategoryAdministration}</div>
						{#if reaches('models')}
							<button aria-current={settingsTab === 'models' ? 'page' : undefined} class:active={settingsTab === 'models'} class="has-icon" onclick={() => onSelectSettingsTab('models')}><InkuIcon name="drawing-model" />{t().settingsTabModels}</button>
						{/if}
						{#if reaches('users')}
							<button aria-current={settingsTab === 'users' ? 'page' : undefined} class:active={settingsTab === 'users'} class="has-icon" onclick={() => onSelectSettingsTab('users')}><InkuIcon name="set-users" />{t().settingsNavUsers}</button>
						{/if}
						{#if reaches('db')}
							<button aria-current={settingsTab === 'db' ? 'page' : undefined} class:active={settingsTab === 'db'} class="has-icon" onclick={() => onSelectSettingsTab('db')}><InkuIcon name="set-db" />{t().settingsTabDb}</button>
						{/if}
						{#if reaches('server_misc') && showsTab('server_misc')}
							<button aria-current={settingsTab === 'server_misc' ? 'page' : undefined} class:active={settingsTab === 'server_misc'} class="has-icon" onclick={() => onSelectSettingsTab('server_misc')}><InkuIcon name="set-server" />{t().settingsTabServerMisc}</button>
						{/if}
						{#if reaches('logs')}
							<button aria-current={settingsTab === 'logs' ? 'page' : undefined} class:active={settingsTab === 'logs'} class="has-icon" onclick={() => onSelectSettingsTab('logs')}><InkuIcon name="set-logs" />{t().settingsTabLogs}</button>
						{/if}
						{#if reaches('limits') && showsTab('limits')}
							<button aria-current={settingsTab === 'limits' ? 'page' : undefined} class:active={settingsTab === 'limits'} class="has-icon" onclick={() => onSelectSettingsTab('limits')}><InkuIcon name="set-limits" />{t().settingsTabLimits}</button>
						{/if}
					</section>
				{/if}
				{#if showsTab('plugins') || showsTab('unread')}
					<section class="settings-category">
						<div class="settings-category-label">{t().settingsCategoryExtensions}</div>
						{#if showsTab('plugins')}
							<button aria-current={settingsTab === 'plugins' ? 'page' : undefined} class:active={settingsTab === 'plugins'} class="has-icon" onclick={() => onSelectSettingsTab('plugins')}><InkuIcon name="set-plugins" />{t().settingsTabPlugins}</button>
						{/if}
						{#if showsTab('unread')}
							<button aria-current={settingsTab === 'unread' ? 'page' : undefined} class:active={settingsTab === 'unread'} class="has-icon" onclick={() => onSelectSettingsTab('unread')}><InkuIcon name="set-unread" />{t().settingsNavUnreadWords}</button>
						{/if}
					</section>
				{/if}
			</nav>

			<section class="settings-content" aria-labelledby="settings-page-title">
				<header class="settings-page-heading">
					<h2 id="settings-page-title">{#if settingsPage.icon}<InkuIcon name={settingsPage.icon} heading />{/if}{settingsPage.title}</h2>
					<p>{settingsPage.hint}</p>
				</header>
			<div class:limits-body={settingsTab === 'limits'} class="settings-body">
			{#if settingsTab === 'chatgpt'}
				{#if reaches('chatgpt')}<ChatGPTSettings connection={settings.chatgpt} onOpenModelSettings={() => onSelectSettingsTab('models')} />{/if}
			{:else if settingsTab === 'models'}
				<ModelAdministrationSettings administration={settings.modelAdministration} {providerGroups} personalOnly={!isAdmin} />
		{:else if settingsTab === 'db'}
			<DatabaseAdministrationSettings
				onLoadRetention={settings.loadDatabaseRetention}
				onSaveRetention={settings.saveDatabaseRetention}
				onVacuum={settings.vacuumDatabase}
				onRequestConfirmation={settings.requestConfirmation}
				status={settingsStatus ? { database: settingsStatus.database, db_backup: settingsStatus.db_backup } : null}
				statusError={settingsStatusError}
				loading={settingsStatusLoading}
				backupStatus={dbBackupStatus}
				{isAdmin}
				onReload={onLoadSettingsStatus}
				onUpdateBackupSettings={onUpdateDbBackupSettings}
				onRunBackupNow={onRunDbBackupNow}
				onDeleteBackup={settings.deleteDbBackup}
				onRestoreBackup={settings.restoreDbBackup}
			/>
		{:else if settingsTab === 'server_misc'}
			<ServerRuntimeSettings
				status={settingsStatus ? { output_save: settingsStatus.output_save, render_concurrency: settingsStatus.render_concurrency, description_meter: settingsStatus.description_meter, image_upload_notice: settingsStatus.image_upload_notice, db_write_lock: settingsStatus.db_write_lock } : null}
				statusError={settingsStatusError}
				loading={settingsStatusLoading}
				{outputSaveStatus}
				{renderConcurrencyStatus}
				{isAdmin}
				onReload={onLoadSettingsStatus}
				onUpdateOutputSave={onUpdateOutputSaveSettings}
				onUpdateRenderConcurrency={onUpdateRenderConcurrencySettings}
				{descriptionMeterStatus}
				onUpdateDescriptionMeter={onUpdateDescriptionMeterSettings}
				{imageUploadNoticeStatus}
				onUpdateImageUploadNotice={onUpdateImageUploadNotice}
				{dbWriteLockStatus}
				{onUpdateDbWriteLock}
			/>
		{:else if settingsTab === 'logs'}
			<div class="popover-group">
				<div class="popover-group-label">{t().settingsLogRetentionTitle}</div>
				{#if settingsStatusLoading}
					<div class="inline-message">{t().settingsLoading}</div>
				{:else if settingsStatus}
					<label class="setting-toggle">
						<input
							type="checkbox"
							checked={settingsStatus.log_retention.enabled}
							onchange={(e) => onUpdateLogRetentionSettings((e.currentTarget as HTMLInputElement).checked, settingsStatus?.log_retention.retention_days ?? 90, settingsStatus?.log_retention.rotate ?? 'daily', settingsStatus?.log_retention.compress ?? true)}
						/>
						<span>{t().settingsLogRetentionEnabled}</span>
					</label>
					<div class="db-backup-grid">
						<label>
							<span>{t().settingsLogRetentionDays}</span>
							<input
								type="number"
								min="1"
								max="3650"
								value={settingsStatus.log_retention.retention_days}
								onchange={(e) => onUpdateLogRetentionSettings(settingsStatus?.log_retention.enabled ?? true, Number((e.currentTarget as HTMLInputElement).value), settingsStatus?.log_retention.rotate ?? 'daily', settingsStatus?.log_retention.compress ?? true)}
							/>
						</label>
						<label>
							<span>{t().settingsLogRetentionRotate}</span>
							<select
								value={settingsStatus.log_retention.rotate}
								onchange={(e) => onUpdateLogRetentionSettings(settingsStatus?.log_retention.enabled ?? true, settingsStatus?.log_retention.retention_days ?? 90, (e.currentTarget as HTMLSelectElement).value, settingsStatus?.log_retention.compress ?? true)}
							>
								<option value="daily">{t().settingsLogRetentionDaily}</option>
								<option value="weekly">{t().settingsLogRetentionWeekly}</option>
								<option value="monthly">{t().settingsLogRetentionMonthly}</option>
							</select>
						</label>
					</div>
					<label class="setting-toggle">
						<input
							type="checkbox"
							checked={settingsStatus.log_retention.compress}
							onchange={(e) => onUpdateLogRetentionSettings(settingsStatus?.log_retention.enabled ?? true, settingsStatus?.log_retention.retention_days ?? 90, settingsStatus?.log_retention.rotate ?? 'daily', (e.currentTarget as HTMLInputElement).checked)}
						/>
						<span>{t().settingsLogRetentionCompress}</span>
					</label>
					<div class="settings-readonly-grid compact">
						<span>{t().settingsLogRetentionLogDir}</span><code>{settingsStatus.log_retention.log_dir}</code>
						<span>{t().settingsLogRetentionFiles}</span
						><strong>{settingsStatus.log_retention.files.length > 0
							? settingsStatus.log_retention.files.join(', ')
							: t().settingsLogRetentionNoFiles}</strong>
					</div>
					<div class="db-test-result">{t().settingsOutputSaveNoteLabel}: {t().settingsLogRetentionNote}</div>
					{#if logRetentionStatus}
						<div class="inline-message">{logRetentionStatus}</div>
					{/if}
				{:else}
					<div class="inline-message">{settingsStatusError ?? t().settingsLoadFailed}</div>
				{/if}
			</div>
			<div class="settings-inline-actions">
				<button class="ghost-btn has-icon" onclick={onLoadSettingsStatus} disabled={settingsStatusLoading || !isAdmin}><InkuIcon name="btn-refresh" />{t().settingsReloadSettings}</button>
			</div>
		{:else if settingsTab === 'limits'}
			<RenderLimitsSettings
				status={settingsStatus?.render_limits ?? null}
				statusError={settingsStatusError}
				loading={settingsStatusLoading}
				saveStatus={renderLimitsStatus}
				{isAdmin}
				onReload={onLoadSettingsStatus}
				onUpdate={onUpdateRenderLimits}
			/>

			{:else if settingsTab === 'plugins'}
				<PluginAdministrationSettings
					pluginsStatus={settingsStatus?.plugins ?? null}
					{settingsStatusError} {settingsStatusLoading} pluginActionStatus={settings.pluginActionStatus}
					{isAdmin} onLoadSettingsStatus={settings.loadStatus}
					onDeletePlugin={settings.deletePlugin}
					onSetPluginEnabled={settings.setPluginEnabled}
					onCheckPluginPackage={settings.checkPluginPackage}
					onInstallPluginPackage={settings.installPluginPackage}
					onSetPluginWordPicture={settings.setPluginWordPicture}
					onExportPluginPackage={settings.exportPluginPackage}
				/>
		{:else if settingsTab === 'users'}
			<UserAdministrationSettings
				administration={settings.userAdministration}
				{singleUserMode}
				{currentUser}
				{loginStatus}
				bind:loginUserName
				bind:loginPassword
				{onLogin}
				{onLogout}
			/>
		{:else if settingsTab === 'unread'}
			<UnreadWordsPanel {isAdmin} />

			{:else if settingsTab === 'export' && exportSection === 'clipboard'}
				<ClipboardExportSettings />
			{:else if settingsTab === 'export'}
				<ExportSettings
					bind:pngAlphaWhite bind:animationExportSettings bind:cardExportSettings
					{exportTemplates} {exportTemplateStatus} {onChooseDownloadFolder} {onClearDownloadFolder}
					{onAddExportTemplate} {onUpdateExportTemplate} {onRemoveExportTemplate}
				/>
			{:else if settingsTab === 'museum'}
				<div class="popover-group">
					<label class="setting-toggle">
						<input type="checkbox" checked={readMuseumIntro()} onchange={e=>setMuseumIntro(e.currentTarget.checked)} />
						<span>{t().settingsMuseumIntro}</span>
					</label>
					<label class="setting-toggle">
						<span>{t().settingsMuseumMusic}</span>
						<select value={readMusic()} onchange={e=>setMusic(e.currentTarget.value)}>
							<option value="off">{t().settingsMuseumStandard}</option>
							<option value="on">{t().settingsMuseumChamber}</option>
							<option value="painting">{t().settingsMuseumPainting}</option>
						</select>
					</label>
					<label class="setting-toggle">
						<span>{t().settingsMuseumStyle}</span>
						<select value={readStyle()} onchange={e=>setStyle(e.currentTarget.value)}>
							<option value="quiet">{t().settingsMuseumQuiet}</option>
							<option value="beat">{t().settingsMuseumBeat}</option>
							<option value="festival">{t().settingsMuseumFestival}</option>
						</select>
					</label>
				</div>
			{:else if settingsTab === 'image'}
				<ImageSettings />
			{:else if settingsTab === 'draw_defaults'}
				<DrawDefaultsSettings defaults={drawDefaults} catalogs={drawCatalogs} canvases={drawCanvases} providerGroups={drawingProviderGroups} {visionProviderGroups} onSave={onSaveDrawDefaults} onDraftChange={onDrawDefaultsDraftChange} />
			{:else if settingsTab === 'demo'}
				{@render demoContent?.()}
			{:else}
				<AppearanceSettings
					section={appearanceSection}
					{uiMode} {uiCustom} {uiModeSaving} {uiModeSaveError}
					{historyStripFields} {historyStripFieldsSaving} {historyStripFieldsSaveError}
					{onToggleHistoryStripField} {onSetUiMode} {onSetUiCustomItem}
				/>
			{/if}
			</div>
			</section>
		</div>
	{/if}
</div>
</div>
{/snippet}

{#if topLayer}
	<dialog bind:this={topLayerDialog} class="settings-top-layer" aria-label={t().modelSelectButton}
		oncancel={(event) => { event.preventDefault(); onClose(); }}>
		{@render settingsContents()}
	</dialog>
{:else}
	{@render settingsContents()}
{/if}

<style>
	.settings-top-layer { position: fixed; inset: 0; width: 100vw; height: 100vh; max-width: none; max-height: none; margin: 0; padding: 0; border: 0; background: transparent; }
	.settings-top-layer::backdrop { background: transparent; }
</style>
