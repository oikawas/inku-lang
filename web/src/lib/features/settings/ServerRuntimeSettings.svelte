<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import InfoMark from '$lib/components/InfoMark.svelte';
	import NumberStepper from '$lib/components/NumberStepper.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { createOutputFolderDraft } from './output-folder-draft.svelte';
	import type { SettingsStatus } from './state.svelte';
	import type { MeterSwitches } from '$lib/verseForm';

	type ServerRuntimeStatus = Pick<SettingsStatus, 'output_save' | 'render_concurrency' | 'description_meter' | 'image_upload_notice' | 'db_write_lock'>;

	type Props = {
		status: ServerRuntimeStatus | null;
		statusError: string | null;
		loading: boolean;
		outputSaveStatus: string | null;
		renderConcurrencyStatus: string | null;
		isAdmin: boolean;
		onReload: () => void;
		onUpdateOutputSave: (enabled: boolean, outputDir: string, pngSize: number) => void | Promise<void>;
		onUpdateRenderConcurrency: (serverLimit: number, clientLimit: number) => void | Promise<void>;
		descriptionMeterStatus: string | null;
		onUpdateDescriptionMeter: (switches: MeterSwitches) => void | Promise<void>;
		imageUploadNoticeStatus: string | null;
		onUpdateImageUploadNotice: (enabled: boolean) => void | Promise<void>;
		dbWriteLockStatus: string | null;
		onUpdateDbWriteLock: (locked: boolean) => void | Promise<void>;
	};

	let {
		status,
		statusError,
		loading,
		outputSaveStatus,
		renderConcurrencyStatus,
		isAdmin,
		onReload,
		onUpdateOutputSave,
		onUpdateRenderConcurrency,
		descriptionMeterStatus,
		onUpdateDescriptionMeter,
		imageUploadNoticeStatus,
		onUpdateImageUploadNotice,
		dbWriteLockStatus,
		onUpdateDbWriteLock
	}: Props = $props();

	const folder = createOutputFolderDraft({
		status: () => status?.output_save ?? null,
		save: (dir) => onUpdateOutputSave(status?.output_save.enabled ?? true, dir, status?.output_save.png_size ?? 2160)
	});
</script>

<div class="popover-group">
	<div class="popover-group-label">{t().settingsOutputSaveTitle}</div>
	{#if loading}
		<div class="inline-message">{t().settingsLoading}</div>
	{:else if status}
		<label class="setting-toggle">
			<input
				type="checkbox"
				checked={status.output_save.enabled}
				onchange={(e) => onUpdateOutputSave((e.currentTarget as HTMLInputElement).checked, folder.saved, status.output_save.png_size ?? 2160)}
			/>
			<span>{t().settingsOutputSaveEnabled}</span>
		</label>
		<form class="server-path-row" onsubmit={(event) => { event.preventDefault(); void folder.save(); }}>
			<label for="output-save-dir">{t().settingsOutputSaveDir}</label>
			<div class="server-path-input-row">
				<input
					id="output-save-dir"
					value={folder.value}
					placeholder={t().settingsOutputSaveDirPlaceholder}
					oninput={(e) => folder.type(e.currentTarget.value)}
				/>
				<button type="submit" class="ghost-btn primary-inline has-icon" disabled={!folder.canSave}><InkuIcon name="btn-save" />{t().profileSaveButton}</button>
			</div>
		</form>
		<div class="settings-field">
			<span id="output-png-label">{t().settingsOutputSavePngSize}</span>
			<div class="settings-radio-set" role="radiogroup" aria-labelledby="output-png-label">
				{#each [1080, 2160] as size (size)}
					<label class="setting-toggle">
						<input type="radio" name="output-png-size" value={size} checked={status.output_save.png_size === size}
							onchange={() => onUpdateOutputSave(status.output_save.enabled ?? true, folder.saved, size)} />
						<span>{size}px</span>
					</label>
				{/each}
			</div>
		</div>
		<div class="settings-readonly-grid compact">
			<span class="nowrap-label">
				{t().settingsOutputSaveWorkers}
				<InfoMark text={t().settingsOutputSaveWorkersHelp} />
			</span><strong>{status.output_save.workers} / {status.output_save.queue_limit}</strong>
			<span>{t().settingsOutputSaveStats}</span><strong>{status.output_save.submitted} / {status.output_save.completed} / {status.output_save.failed} / {status.output_save.skipped}</strong>
		</div>
		<div class="db-test-result">{t().settingsOutputSaveNoteLabel}: {t().settingsOutputSaveNote}</div>
		{#if outputSaveStatus}
			<div class="inline-message">{outputSaveStatus}</div>
		{/if}
	{:else}
		<div class="inline-message">{statusError ?? t().settingsLoadFailed}</div>
	{/if}
</div>
<div class="popover-group">
	<div class="popover-group-label">{t().settingsRenderConcurrencyTitle}</div>
	{#if loading}
		<div class="inline-message">{t().settingsLoading}</div>
	{:else if status}
		<div class="db-backup-grid">
			<div class="settings-field">
				<span class="info-row">{t().settingsRenderConcurrencyServer}<InfoMark text={t().settingsRenderConcurrencyServerHelp} /></span>
				<NumberStepper
					label={t().settingsRenderConcurrencyServer}
					min={status.render_concurrency.min_limit}
					max={status.render_concurrency.max_limit}
					value={status.render_concurrency.server_limit}
					onChange={(value) => onUpdateRenderConcurrency(value, status.render_concurrency.client_limit ?? 4)}
				/>
			</div>
			<div class="settings-field">
				<span class="info-row">{t().settingsRenderConcurrencyClient}<InfoMark text={t().settingsRenderConcurrencyClientHelp} /></span>
				<NumberStepper
					label={t().settingsRenderConcurrencyClient}
					min={status.render_concurrency.min_limit}
					max={status.render_concurrency.max_limit}
					value={status.render_concurrency.client_limit}
					onChange={(value) => onUpdateRenderConcurrency(status.render_concurrency.server_limit ?? 2, value)}
				/>
			</div>
		</div>
		<div class="db-test-result">{t().settingsRenderConcurrencyRange(status.render_concurrency.min_limit, status.render_concurrency.max_limit)}</div>
		{#if renderConcurrencyStatus}
			<div class="inline-message">{renderConcurrencyStatus}</div>
		{/if}
	{:else}
		<div class="inline-message">{statusError ?? t().settingsLoadFailed}</div>
	{/if}
</div>
<div class="popover-group">
	<div class="popover-group-label">{t().settingsDbWriteLockTitle}</div>
	{#if loading}
		<div class="inline-message">{t().settingsLoading}</div>
	{:else if status}
		<div class="info-row">
			<label class="setting-toggle">
				<input
					type="checkbox"
					checked={status.db_write_lock.locked}
					disabled={!isAdmin}
					onchange={(e) => onUpdateDbWriteLock((e.currentTarget as HTMLInputElement).checked)}
				/>
				<span>{t().settingsDbWriteLock}</span>
			</label>
			<InfoMark text={t().settingsDbWriteLockHelp} />
		</div>
		{#if status.db_write_lock.locked}
			<div class="inline-message">{t().settingsDbWriteLockOn}</div>
		{/if}
		{#if dbWriteLockStatus}
			<div class="inline-message">{dbWriteLockStatus}</div>
		{/if}
	{:else}
		<div class="inline-message">{statusError ?? t().settingsLoadFailed}</div>
	{/if}
</div>
<div class="popover-group">
	<div class="popover-group-label">{t().settingsDescriptionMeterTitle}</div>
	{#if loading}
		<div class="inline-message">{t().settingsLoading}</div>
	{:else if status}
		<div class="info-row">
			<label class="setting-toggle">
				<input
					type="checkbox"
					checked={status.description_meter.japanese}
					onchange={(e) => onUpdateDescriptionMeter({ japanese: (e.currentTarget as HTMLInputElement).checked, english: status.description_meter.english })}
				/>
				<span>{t().settingsDescriptionMeterJapanese}</span>
			</label>
			<InfoMark text={t().settingsDescriptionMeterJapaneseHelp} />
		</div>
		<div class="info-row">
			<label class="setting-toggle">
				<input
					type="checkbox"
					checked={status.description_meter.english}
					onchange={(e) => onUpdateDescriptionMeter({ japanese: status.description_meter.japanese, english: (e.currentTarget as HTMLInputElement).checked })}
				/>
				<span>{t().settingsDescriptionMeterEnglish}</span>
			</label>
			<InfoMark text={t().settingsDescriptionMeterEnglishHelp} />
		</div>
		{#if descriptionMeterStatus}
			<div class="inline-message">{descriptionMeterStatus}</div>
		{/if}
	{:else}
		<div class="inline-message">{statusError ?? t().settingsLoadFailed}</div>
	{/if}
</div>
<div class="popover-group">
	<div class="popover-group-label">{t().settingsImageUploadNoticeLabel}</div>
	{#if loading}
		<div class="inline-message">{t().settingsLoading}</div>
	{:else if status}
		<div class="info-row">
			<label class="setting-toggle">
				<input
					type="checkbox"
					checked={status.image_upload_notice.enabled}
					onchange={(e) => onUpdateImageUploadNotice((e.currentTarget as HTMLInputElement).checked)}
				/>
				<span>{t().settingsImageUploadNoticeLabel}</span>
			</label>
			<InfoMark text={t().settingsImageUploadNoticeHint} />
		</div>
		{#if imageUploadNoticeStatus}
			<div class="inline-message">{imageUploadNoticeStatus}</div>
		{/if}
	{:else}
		<div class="inline-message">{statusError ?? t().settingsLoadFailed}</div>
	{/if}
</div>
<div class="settings-inline-actions">
	<button class="ghost-btn has-icon" onclick={onReload} disabled={loading || !isAdmin}><InkuIcon name="btn-refresh" />{t().settingsReloadSettings}</button>
</div>

<style>
	.info-row { display: flex; align-items: center; gap: 8px; }
	.server-path-row {
		display: flex;
		flex-direction: column;
		gap: 6px;
		margin: 6px 0 12px;
		font-size: var(--ui-font-size-13);
	}
	.server-path-input-row { display: flex; gap: 8px; align-items: stretch; }
	.server-path-input-row input {
		flex: 1;
		min-width: 0;
		padding: 5px 7px;
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg);
		font-size: var(--ui-font-size-12);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
	}
	.settings-readonly-grid .nowrap-label { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
	@media (max-width: 560px) {
		.server-path-input-row { flex-direction: column; }
		.server-path-input-row .ghost-btn { width: 100%; justify-content: center; }
	}
</style>
