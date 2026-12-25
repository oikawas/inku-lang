<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import type { MeterSwitches } from '$lib/verseForm';
	import { onMount, tick } from 'svelte';
	import type { Snippet } from 'svelte';
	import UnreadWordsPanel from '$lib/components/UnreadWordsPanel.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import NumberStepper from '$lib/components/NumberStepper.svelte';
	import DatabaseAdministrationSettings from '$lib/features/settings/DatabaseAdministrationSettings.svelte';
	import RenderLimitsSettings from '$lib/features/settings/RenderLimitsSettings.svelte';
	import ServerRuntimeSettings from '$lib/features/settings/ServerRuntimeSettings.svelte';
	import UserAdministrationSettings from '$lib/features/settings/UserAdministrationSettings.svelte';
	import ModelSelectionSettings from '$lib/features/settings/ModelSelectionSettings.svelte';
	import ChatGPTSettings from '$lib/features/settings/ChatGPTSettings.svelte';
	import ModelAdministrationSettings from '$lib/features/settings/ModelAdministrationSettings.svelte';
	import PluginAdministrationSettings from '$lib/features/settings/PluginAdministrationSettings.svelte';
	import ExportSettings from '$lib/features/settings/ExportSettings.svelte';
	import MuseumSettings from '$lib/features/settings/MuseumSettings.svelte';
	import AppearanceSettings from '$lib/features/settings/AppearanceSettings.svelte';
	import ExampleTextsSettings from '$lib/features/settings/ExampleTextsSettings.svelte';
	import type { ExampleTextsController } from '$lib/features/examples/examples.svelte';
	import DrawDefaultsSettings from '$lib/features/settings/DrawDefaultsSettings.svelte';
	import type { DrawDefaults } from '$lib/features/draw-options';
	import '$lib/features/settings/settings-modal.css';
	import type { ExportTemplate } from '$lib/exportTemplates';
	import type { AnimationExportSettings } from '$lib/animationExport';
	import type { CardExportSettings } from '$lib/cardExport';
	import type { Provider, ProviderGroup } from '$lib/models';
	import type { UiCustomVisibility, UiMode, UiVisibilityKey } from '$lib/uiMode';
	import type { HistoryStripField } from '$lib/historyStripFields';
	import type { SettingsDetailLevel } from '$lib/settingsDetail';
	import { settingsPageOf, settingsTabShown, visibleSettingsGroups } from '$lib/features/settings/settings-pages';
	import type { SettingsController, SettingsTab, SettingsUserItem } from '$lib/features/settings/state.svelte';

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
		examples: ExampleTextsController;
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
		examples,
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
	let categoryNavEl = $state<HTMLElement | null>(null);
	// On a narrow screen the pages are one sideways row, and the open one may be past its edge.
	$effect(() => {
		void settingsTab;
		categoryNavEl?.querySelector('[aria-current="page"]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
	});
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
	// The navigation reads the same list, and asks the same two questions, as the guard that opens a page.
	const groups = $derived(visibleSettingsGroups(currentUser, chatgptAvailable, settingsDetail));
	const reaches = (tab: string) => settingsTabShown(tab, currentUser, chatgptAvailable, settingsDetail);
	const detailed = $derived(settingsDetail === 'detailed');
	const isAdmin = $derived(currentUser?.permission_groups?.includes('admins') === true);
	// The page heading carries the same words and icon as its tab in the navigation,
	// drawn with its 22 x 22 heading shape (settings-v2 heading_icons).
	const settingsPage = $derived(settingsPageOf(settingsTab));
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
			<nav class="settings-category-nav" bind:this={categoryNavEl} aria-label={t().settingsTitle}>
				{#each groups as group (group.label)}
					<section class="settings-category" aria-labelledby={`settings-group-${group.label}`}>
						<div class="settings-category-label" id={`settings-group-${group.label}`}>{t()[group.label]}</div>
						{#each group.pages as page (page.tab)}
							<button aria-current={settingsTab === page.tab ? 'page' : undefined} class:active={settingsTab === page.tab} class="has-icon" onclick={() => onSelectSettingsTab(page.tab)}><InkuIcon name={page.icon} />{t()[page.name]}</button>
						{/each}
					</section>
				{/each}
			</nav>

			<section class="settings-content" aria-labelledby="settings-page-title">
				<header class="settings-page-heading">
					{#if settingsPage}
						<h2 id="settings-page-title">{#if settingsPage.headingIcon}<InkuIcon name={settingsPage.headingIcon} heading />{/if}{t()[settingsPage.title ?? settingsPage.name]}</h2>
						<p>{t()[settingsPage.hint]}</p>
					{/if}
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
						<div class="settings-field">
							<span>{t().settingsLogRetentionDays}</span>
							<NumberStepper
								label={t().settingsLogRetentionDays}
								min={1}
								max={3650}
								value={settingsStatus.log_retention.retention_days}
								onChange={(value) => onUpdateLogRetentionSettings(settingsStatus?.log_retention.enabled ?? true, value, settingsStatus?.log_retention.rotate ?? 'daily', settingsStatus?.log_retention.compress ?? true)}
							/>
						</div>
						<div class="settings-field">
							<span id="log-rotate-label">{t().settingsLogRetentionRotate}</span>
							<div class="settings-radio-set" role="radiogroup" aria-labelledby="log-rotate-label">
								{#each [['daily', t().settingsLogRetentionDaily], ['weekly', t().settingsLogRetentionWeekly], ['monthly', t().settingsLogRetentionMonthly]] as [rotate, word] (rotate)}
									<label class="setting-toggle">
										<input type="radio" name="log-rotate" value={rotate} checked={settingsStatus.log_retention.rotate === rotate}
											onchange={() => onUpdateLogRetentionSettings(settingsStatus?.log_retention.enabled ?? true, settingsStatus?.log_retention.retention_days ?? 90, rotate, settingsStatus?.log_retention.compress ?? true)} />
										<span>{word}</span>
									</label>
								{/each}
							</div>
						</div>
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

			{:else if settingsTab === 'export'}
				<ExportSettings
					initialSection={settings.exportSection}
					bind:pngAlphaWhite bind:animationExportSettings bind:cardExportSettings
					{exportTemplates} {exportTemplateStatus} {onChooseDownloadFolder} {onClearDownloadFolder}
					{onAddExportTemplate} {onUpdateExportTemplate} {onRemoveExportTemplate}
				/>
			{:else if settingsTab === 'museum'}
				<MuseumSettings />
			{:else if settingsTab === 'draw_defaults'}
				<DrawDefaultsSettings defaults={drawDefaults} catalogs={drawCatalogs} canvases={drawCanvases} providerGroups={drawingProviderGroups} {visionProviderGroups} onSave={onSaveDrawDefaults} onDraftChange={onDrawDefaultsDraftChange} />
			{:else if settingsTab === 'examples'}
				<ExampleTextsSettings {examples} />
			{:else if settingsTab === 'demo'}
				{@render demoContent?.()}
			{:else}
				<AppearanceSettings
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
