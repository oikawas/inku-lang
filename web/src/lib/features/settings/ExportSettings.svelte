<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { downloadFolderSettings } from '$lib/features/export/download-folder.svelte';
	import { exportSettings } from '$lib/features/export/settings.svelte';
	import NumberStepper from '$lib/components/NumberStepper.svelte';
	import ClipboardExportSettings from './ClipboardExportSettings.svelte';
	import AnimationExportFields from '$lib/features/export/AnimationExportFields.svelte';
	import { isAutoPngDescription, type ExportTemplate } from '$lib/exportTemplates';
	import type { AnimationExportSettings } from '$lib/animationExport';
	import type { CardExportSettings } from '$lib/cardExport';
	import { untrack } from 'svelte';
	import type { ExportSection } from './settings-pages';
	import './export-settings.css';

	const PNG_HEIGHT_MIN = 64;
	const PNG_HEIGHT_MAX = 12000;
	type TemplateDraft = Pick<ExportTemplate, 'name' | 'description' | 'y_px'>;

	type Props = {
		initialSection?: ExportSection;
		pngAlphaWhite: boolean;
		exportTemplates: ExportTemplate[];
		exportTemplateStatus: string | null;
		animationExportSettings: AnimationExportSettings;
		cardExportSettings: CardExportSettings;
		onChooseDownloadFolder: () => void | Promise<void>;
		onClearDownloadFolder: () => void | Promise<void>;
		onAddExportTemplate: () => boolean | Promise<boolean>;
		onUpdateExportTemplate: (id: string, patch: Partial<ExportTemplate>) => boolean | Promise<boolean>;
		onRemoveExportTemplate: (id: string) => boolean | Promise<boolean>;
	};

	let {
		initialSection = 'destination',
		pngAlphaWhite = $bindable(), exportTemplates, exportTemplateStatus,
		animationExportSettings = $bindable(), cardExportSettings = $bindable(),
		onChooseDownloadFolder, onClearDownloadFolder, onAddExportTemplate,
		onUpdateExportTemplate, onRemoveExportTemplate
	}: Props = $props();

	let activeSection = $state<ExportSection>(untrack(() => initialSection));
	let animationMode = $state<'layer' | 'transition'>('layer');
	let templateDrafts = $state<Record<string, Partial<TemplateDraft>>>({});
	let templatesSaving = $state(false);

	function draftFor(template: ExportTemplate): TemplateDraft {
		return { ...template, ...templateDrafts[template.id] };
	}

	// An automatic description is not words to edit: the field stays empty and
	// shows it, in the reader's language and for the height being typed.
	function descriptionField(template: ExportTemplate): string {
		const drafted = templateDrafts[template.id]?.description;
		if (drafted !== undefined) return drafted;
		return isAutoPngDescription(template.description, template.y_px) ? '' : template.description;
	}

	function updateTemplateDraft(template: ExportTemplate, patch: Partial<TemplateDraft>): void {
		templateDrafts = {
			...templateDrafts,
			[template.id]: { ...templateDrafts[template.id], ...patch }
		};
	}

	function resetTemplateDraft(id: string): void {
		const { [id]: _discarded, ...remaining } = templateDrafts;
		templateDrafts = remaining;
	}

	function templateValidation(template: ExportTemplate): string | null {
		const draft = draftFor(template);
		if (!draft.name.trim()) return t().settingsExportTemplateNameRequired;
		if (!Number.isInteger(draft.y_px) || draft.y_px < PNG_HEIGHT_MIN || draft.y_px > PNG_HEIGHT_MAX) {
			return t().settingsExportTemplateHeightRange;
		}
		return null;
	}

	function templateIsDirty(template: ExportTemplate): boolean {
		const draft = draftFor(template);
		return draft.name !== template.name || draft.description !== template.description || draft.y_px !== template.y_px;
	}

	async function saveTemplate(template: ExportTemplate): Promise<void> {
		if (!templateIsDirty(template) || templateValidation(template)) return;
		await writeTemplates(async () => {
			const saved = await onUpdateExportTemplate(template.id, draftFor(template));
			if (saved) resetTemplateDraft(template.id);
			return saved;
		});
	}

	// Each operation writes the complete list, so only one may be in flight.
	async function writeTemplates(write: () => boolean | Promise<boolean>): Promise<void> {
		if (templatesSaving) return;
		templatesSaving = true;
		try {
			await write();
		} finally {
			templatesSaving = false;
		}
	}
</script>

			<nav class="export-section-tabs" aria-label={t().settingsTabExport}>
				<button type="button" aria-pressed={activeSection === 'destination'} class:active={activeSection === 'destination'} onclick={() => (activeSection = 'destination')}>{t().settingsExportNavDestination}</button>
				<button type="button" aria-pressed={activeSection === 'png'} class:active={activeSection === 'png'} onclick={() => (activeSection = 'png')}>{t().settingsExportNavPng}</button>
				<button type="button" aria-pressed={activeSection === 'animation'} class:active={activeSection === 'animation'} onclick={() => (activeSection = 'animation')}>{t().settingsExportNavAnimation}</button>
				<button type="button" aria-pressed={activeSection === 'card'} class:active={activeSection === 'card'} onclick={() => (activeSection = 'card')}>{t().settingsExportNavCard}</button>
				<button type="button" aria-pressed={activeSection === 'watermark'} class:active={activeSection === 'watermark'} onclick={() => (activeSection = 'watermark')}>{t().settingsExportNavWatermark}</button>
				<button type="button" aria-pressed={activeSection === 'clipboard'} class:active={activeSection === 'clipboard'} onclick={() => (activeSection = 'clipboard')}>{t().settingsTabClipboard}</button>
			</nav>

			{#if activeSection === 'destination'}
				<div class="popover-group">
					<div class="popover-group-label">{t().settingsDownloadFolderLabel}</div>
					<div class="db-test-result">{t().settingsDownloadFolderDescription}</div>
					<div class="export-scope-note">{t().settingsExportBrowserScope}</div>
					{#if downloadFolderSettings.supported}
						<div class="download-folder-row">
							<span class="download-folder-name">
								{#if downloadFolderSettings.enabled && downloadFolderSettings.name}
									{t().settingsDownloadFolderCurrent(downloadFolderSettings.name)}
								{:else}
									{t().settingsDownloadFolderNone}
								{/if}
							</span>
							<button class="ghost-btn" onclick={onChooseDownloadFolder}>{t().settingsDownloadFolderChoose}</button>
							{#if downloadFolderSettings.enabled}
								<button class="ghost-btn" onclick={onClearDownloadFolder}>{t().settingsDownloadFolderClear}</button>
							{/if}
						</div>
						{#if downloadFolderSettings.needsPicking}
							<div class="inline-message">{t().settingsDownloadFolderNeedsPicking}</div>
						{/if}
					{:else}
						<div class="inline-message">{t().settingsDownloadFolderUnavailable}</div>
					{/if}
				</div>
			{/if}
			{#if activeSection === 'png'}
			<div class="popover-group export-pane">
				<div class="popover-group-label">{t().settingsExportTemplatesTitle}</div>
				<div class="db-test-result">{t().settingsExportTemplatesDescription}</div>
				<div class="export-scope-note">{t().settingsExportAccountScope}</div>
				{#if exportTemplateStatus}
					<div class="inline-message">{exportTemplateStatus}</div>
				{/if}
				<div class="export-template-table">
					<div class="export-template-list">
						<!-- The visible column heads; each field keeps its own aria-label, and
						     its caption shows again when a narrow page stacks the row. -->
						<div class="export-template-head" aria-hidden="true">
							<span>{t().settingsExportTemplateName}</span>
							<span>{t().settingsExportTemplateDescription}</span>
							<span>{t().settingsExportTemplateHeight}</span>
							<span></span>
						</div>
						{#each exportTemplates as template (template.id)}
							{@const draft = draftFor(template)}
							{@const validation = templateValidation(template)}
							<div class="export-template-row">
								<label><span class="export-template-caption">{t().settingsExportTemplateName}</span>
								<input
									disabled={templatesSaving}
									value={draft.name}
									aria-label={t().settingsExportTemplateName}
									oninput={(e) => updateTemplateDraft(template, { name: (e.currentTarget as HTMLInputElement).value })}
								/>
								</label>
								<label><span class="export-template-caption">{t().settingsExportTemplateDescription}</span>
								<input
									disabled={templatesSaving}
									value={descriptionField(template)}
									placeholder={t().pngYAxisDescription(draft.y_px)}
									aria-label={t().settingsExportTemplateDescription}
									oninput={(e) => updateTemplateDraft(template, { description: (e.currentTarget as HTMLInputElement).value })}
								/>
								</label>
								<div class="export-template-cell"><span class="export-template-caption">{t().settingsExportTemplateHeight}</span>
								<NumberStepper
									disabled={templatesSaving}
									value={draft.y_px}
									min={PNG_HEIGHT_MIN}
									max={PNG_HEIGHT_MAX}
									label={t().settingsExportTemplateHeight}
									onChange={(value) => updateTemplateDraft(template, { y_px: value })}
								/>
								</div>
								<div class="export-template-actions">
									{#if templateIsDirty(template)}
										<button class="ghost-btn primary-inline has-icon" disabled={Boolean(validation) || templatesSaving} onclick={() => void saveTemplate(template)}><InkuIcon name="btn-save" />{t().settingsExportTemplateSave}</button>
										<button class="ghost-btn" disabled={templatesSaving} onclick={() => resetTemplateDraft(template.id)}>{t().settingsExportTemplateReset}</button>
									{:else}
										<button class="ghost-btn" disabled={templatesSaving} onclick={() => writeTemplates(() => onRemoveExportTemplate(template.id))}>{t().settingsExportTemplateDelete}</button>
									{/if}
								</div>
								{#if templateIsDirty(template)}
									<div class="export-template-state" class:invalid={Boolean(validation)}>{validation ?? t().settingsExportTemplateUnsaved}</div>
								{/if}
							</div>
						{/each}
					</div>
				</div>
				<div class="settings-inline-actions">
					<button class="ghost-btn primary-inline" disabled={templatesSaving} onclick={() => writeTemplates(onAddExportTemplate)}>{t().settingsExportTemplateAdd}</button>
				</div>
				<div class="export-subgroup">
					<div class="popover-group-label">{t().settingsExportLabel}</div>
					<div class="export-scope-note">{t().settingsExportDefaultScope}</div>
					<label class="setting-toggle">
						<input type="checkbox" bind:checked={pngAlphaWhite} />
						<span>{t().settingsPngAlpha}</span>
					</label>
				</div>
			</div>
			{/if}
			{#if activeSection === 'animation'}
			<div class="popover-group export-pane">
				<div class="popover-group-label">{t().settingsAnimationExportTitle}</div>
				<div class="db-test-result">{t().settingsAnimationExportDescription}</div>
				<div class="export-scope-note">{t().settingsExportDefaultScope}</div>
				<div class="export-mode-segments" role="group" aria-label={t().settingsAnimationExportTitle}>
					<button type="button" aria-pressed={animationMode === 'layer'} class:selected={animationMode === 'layer'} onclick={() => (animationMode = 'layer')}>{t().settingsExportAnimationLayer}</button>
					<button type="button" aria-pressed={animationMode === 'transition'} class:selected={animationMode === 'transition'} onclick={() => (animationMode = 'transition')}>{t().settingsExportAnimationTransition}</button>
				</div>
				<AnimationExportFields bind:settings={animationExportSettings} mode={animationMode} />
			</div>
			{/if}
			{#if activeSection === 'card'}
			<div class="popover-group export-pane">
				<div class="popover-group-label">{t().settingsCardExportTitle}</div>
				<div class="db-test-result">{t().settingsCardExportDescription}</div>
				<div class="export-scope-note">{t().settingsExportDefaultScope}</div>
				<label class="setting-toggle">
					<input type="checkbox" checked={cardExportSettings.seal} onchange={(event) => (cardExportSettings = { ...cardExportSettings, seal: event.currentTarget.checked })} />
					<span>{t().settingsCardSeal}</span>
				</label>
				<label class="setting-toggle">
					<input type="checkbox" checked={cardExportSettings.includeTitle} onchange={(event) => (cardExportSettings = { ...cardExportSettings, includeTitle: event.currentTarget.checked })} />
					<span>{t().settingsCardIncludeTitle}</span>
				</label>
				<label class="setting-toggle">
					<input type="checkbox" checked={cardExportSettings.includeDate} onchange={(event) => (cardExportSettings = { ...cardExportSettings, includeDate: event.currentTarget.checked })} />
					<span>{t().settingsCardIncludeDate}</span>
				</label>
				<label class="setting-toggle">
					<input type="checkbox" checked={cardExportSettings.includeModel} onchange={(event) => (cardExportSettings = { ...cardExportSettings, includeModel: event.currentTarget.checked })} />
					<span>{t().settingsCardIncludeModel}</span>
				</label>
			</div>
			{/if}
			{#if activeSection === 'watermark'}
			<div class="popover-group export-pane">
				<div class="popover-group-label">{t().settingsWatermarkTitle}</div>
				<div class="db-test-result">{t().settingsWatermarkDescription}</div>
				<div class="export-scope-note">{t().settingsExportDefaultScope}</div>
				<label class="setting-toggle">
					<input
						type="checkbox"
						checked={exportSettings.watermark.enabled}
						onchange={(e) => (exportSettings.watermark = { ...exportSettings.watermark, enabled: e.currentTarget.checked })}
					/>
					<span>{t().settingsWatermarkEnabled}</span>
				</label>
				<label class="setting-toggle">
					<input
						type="checkbox"
						disabled={!exportSettings.watermark.enabled}
						checked={exportSettings.watermark.include_render_hash}
						onchange={(e) => (exportSettings.watermark = { ...exportSettings.watermark, include_render_hash: e.currentTarget.checked })}
					/>
					<span>{t().settingsWatermarkIncludeRenderHash}</span>
				</label>
				<label class="setting-toggle">
					<input
						type="checkbox"
						disabled={!exportSettings.watermark.enabled}
						checked={exportSettings.watermark.include_work_id}
						onchange={(e) => (exportSettings.watermark = { ...exportSettings.watermark, include_work_id: e.currentTarget.checked })}
					/>
					<span>{t().settingsWatermarkIncludeWorkId}</span>
				</label>
				<label class="setting-toggle">
					<input
						type="checkbox"
						disabled={!exportSettings.watermark.enabled}
						checked={exportSettings.watermark.include_created_at}
						onchange={(e) => (exportSettings.watermark = { ...exportSettings.watermark, include_created_at: e.currentTarget.checked })}
					/>
					<span>{t().settingsWatermarkIncludeCreatedAt}</span>
				</label>
				<label class="setting-toggle">
					<input
						type="checkbox"
						disabled={!exportSettings.watermark.enabled}
						checked={exportSettings.watermark.include_export_kind}
						onchange={(e) => (exportSettings.watermark = { ...exportSettings.watermark, include_export_kind: e.currentTarget.checked })}
					/>
					<span>{t().settingsWatermarkIncludeExportKind}</span>
				</label>
				<label class="setting-toggle">
					<input
						type="checkbox"
						disabled={!exportSettings.watermark.enabled}
						checked={exportSettings.watermark.visible}
						onchange={(e) => (exportSettings.watermark = { ...exportSettings.watermark, visible: e.currentTarget.checked })}
					/>
					<span>{t().settingsWatermarkVisible}</span>
				</label>
				<label class="export-text-field">
					<span>{t().settingsWatermarkAuthorLabel}</span>
					<input
						type="text"
						maxlength="120"
						disabled={!exportSettings.watermark.enabled}
						value={exportSettings.watermark.author}
						placeholder={t().settingsWatermarkAuthorPlaceholder}
						oninput={(e) => (exportSettings.watermark = { ...exportSettings.watermark, author: e.currentTarget.value })}
					/>
				</label>
			</div>
			{/if}
			{#if activeSection === 'clipboard'}
				<ClipboardExportSettings />
			{/if}
