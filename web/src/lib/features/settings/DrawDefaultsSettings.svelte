<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { untrack } from 'svelte';
	import { copyDrawDefaults, isImageTab, type DrawDefaults, type DrawTab } from '$lib/features/draw-options';
	import { loadModelReferences } from '$lib/modelReferences';
	import { modelDisplayName, qualifiedModelRef, splitModelReference, type Provider, type ProviderGroup } from '$lib/models';
	import ModelSelectionSettings from './ModelSelectionSettings.svelte';
	import BatchRetrySettings from './BatchRetrySettings.svelte';
	import ImageProvenanceSettings from './ImageProvenanceSettings.svelte';
	import './export-settings.css';
	import './appearance-settings.css';
	import { autoTitleSettings } from '$lib/features/work-title/auto-title-settings.svelte';

	type Props = {
		defaults: DrawDefaults;
		catalogs: { id: string; name: string }[];
		canvases: { id: string; label: string }[];
		providerGroups: ProviderGroup[];
		visionProviderGroups: ProviderGroup[];
		onSave: (value: DrawDefaults) => Promise<void>;
		onDraftChange: (value: DrawDefaults) => void;
	};
	let { defaults, catalogs, canvases, providerGroups, visionProviderGroups, onSave, onDraftChange }: Props = $props();
	let draft = $state<DrawDefaults>(untrack(() => copyDrawDefaults(defaults)));
	let saving = $state(false);
	let pendingTab: DrawTab | null = null;
	let message = $state<{ tab: DrawTab; kind: 'save' | 'model' } | null>(null);
	let pickerTab = $state<DrawTab | null>(null);
	let pickerProvider = $state<Provider>('');
	let pickerModel = $state('');
	const tabs: DrawTab[] = ['describe', 'image', 'batch_text', 'batch_image'];
	const switches = $derived([
		['sketch', t().sketchLabel], ['composition', t().drawDefaultsComposition], ['kotei', t().drawDefaultsKotei], ['wild', t().wildButton]
	] as const);
	const tabName = (tab: DrawTab) => tab === 'describe' ? t().drawDefaultsDescribe : tab === 'image' ? t().drawDefaultsImage
		: tab === 'batch_text' ? t().drawDefaultsBatchText : t().drawDefaultsBatchImage;
	async function save(tab: DrawTab) {
		onDraftChange(copyDrawDefaults(draft));
		pendingTab = tab;
		message = null;
		if (saving) return;
		saving = true;
		try {
			while (pendingTab !== null) {
				const savingTab = pendingTab;
				pendingTab = null;
				try { await onSave(copyDrawDefaults(draft)); }
				catch {
					if (pendingTab === null) message = { tab: savingTab, kind: 'save' };
				}
			}
		} finally { saving = false; }
	}
	async function chooseModel(tab: DrawTab) {
		const ref = (isImageTab(tab) ? draft[tab].models.vision : draft[tab].models.stage1) ?? '';
		if (message?.kind === 'model') message = null;
		try { await loadModelReferences([{ action: 'split_ref', ref }]); }
		catch { message = { tab, kind: 'model' }; return; }
		const parsed = splitModelReference(ref);
		pickerProvider = parsed.provider ?? '';
		pickerModel = parsed.model;
		pickerTab = tab;
	}
	async function confirmModel() {
		const tab = pickerTab;
		if (!tab) return;
		try { await loadModelReferences([{ action: 'qualify_ref', provider: pickerProvider, ref: pickerModel }]); }
		catch {
			if (pickerTab === tab) message = { tab, kind: 'model' };
			return;
		}
		if (pickerTab !== tab) return;
		const ref = qualifiedModelRef(pickerProvider, pickerModel);
		if (!ref) return;
		if (isImageTab(tab)) draft[tab].models.vision = ref;
		else draft[tab].models.stage1 = draft[tab].models.stage2 = ref;
		pickerTab = null;
		void save(tab);
	}
	function chooseCatalog(tab: DrawTab, selected: string) {
		draft[tab].catalog.mode = selected === 'auto' ? 'auto' : 'fixed';
		if (selected !== 'auto') draft[tab].catalog.id = selected;
	}
</script>

{#each tabs as tab (tab)}
	{@const image = isImageTab(tab)}
	<div class="popover-group draw-defaults-tab" data-draw-tab={tab}>
		<div class="popover-group-label">{tabName(tab)}</div>
		<div class="db-test-result">{tab === 'describe' ? t().drawDefaultsHintDescribe : tab === 'image' ? t().drawDefaultsHintImage
			: tab === 'batch_text' ? t().drawDefaultsHintBatchText : t().drawDefaultsHintBatchImage}</div>
		<div class="draw-defaults-fields" onchange={() => void save(tab)}>
			{#if !image}
			<div class="db-backup-grid">
				<div class="settings-field" data-draw-option="route">
					<span id={`route-label-${tab}`}>{t().drawDefaultsRoute}</span>
					<div class="settings-radio-set" role="radiogroup" aria-labelledby={`route-label-${tab}`}>
						<label class="setting-toggle"><input type="radio" name={`route-${tab}`} value="read_and_draw" bind:group={draft[tab].route} /><span>{t().drawDefaultsRead}</span></label>
						<label class="setting-toggle"><input type="radio" name={`route-${tab}`} value="stages" bind:group={draft[tab].route} /><span>{t().drawDefaultsStages}</span></label>
					</div>
				</div>
				<div class="settings-field" data-draw-option="placement">
					<span id={`placement-label-${tab}`}>{t().drawDefaultsPlacement}</span>
					<div class="settings-radio-set" role="radiogroup" aria-labelledby={`placement-label-${tab}`} aria-describedby={`placement-hint-${tab}`}>
						<label class="setting-toggle"><input type="radio" name={`placement-${tab}`} value="words" bind:group={draft[tab].placement} /><span>{t().placementWords}</span></label>
						<label class="setting-toggle"><input type="radio" name={`placement-${tab}`} value="numbers" bind:group={draft[tab].placement} /><span>{t().placementNumbers}</span></label>
					</div>
					<div class="export-scope-note" id={`placement-hint-${tab}`}>{t().drawDefaultsPlacementHint}</div>
				</div>
			</div>
			<div class="settings-radio-set">
				{#each switches as [key, word] (key)}
					<label class="setting-toggle" data-draw-option={key}>
						<input type="checkbox" checked={draft[tab][key] === 'on'} onchange={(event) => (draft[tab][key] = event.currentTarget.checked ? 'on' : 'off')} />
						<span>{word}</span>
					</label>
				{/each}
			</div>
			{/if}
			<div class="db-backup-grid">
			<label data-draw-option="catalog"><span>{t().colorCatalogButton}</span><select value={draft[tab].catalog.mode === 'auto' ? 'auto' : draft[tab].catalog.id} onchange={(event) => chooseCatalog(tab, event.currentTarget.value)}><option value="auto">{t().colorCatalogAuto}</option>{#each catalogs as catalog (catalog.id)}<option value={catalog.id}>{catalog.name}</option>{/each}</select></label>
			<label data-draw-option="canvas_aspect"><span>{t().drawDefaultsCanvas}</span><select bind:value={draft[tab].canvas_aspect}>{#if image}<option value="image">{t().imageCanvasAspect}</option>{/if}{#each canvases as canvas (canvas.id)}<option value={canvas.id}>{canvas.label}</option>{/each}</select></label>
			<div class="draw-defaults-model" data-draw-option="models">
				<span>{image ? t().drawDefaultsVision : t().drawDefaultsModel}</span>
				<div class="download-folder-row">
					<span class="download-folder-name">{modelDisplayName((image ? draft[tab].models.vision : draft[tab].models.stage1) ?? '', image ? visionProviderGroups : providerGroups)}</span>
					<button type="button" class="ghost-btn" onclick={() => void chooseModel(tab)}>{t().editButton}</button>
				</div>
			</div>
		</div>
		</div>
		{#if message?.tab === tab}
			<div class="settings-inline-actions">
				<div class="inline-message error-text" role="alert">{t().drawDefaultsSaveFailed}</div>
				{#if message.kind === 'save'}
					<button type="button" class="ghost-btn has-icon" onclick={() => void save(tab)}><InkuIcon name="btn-save" />{t().drawDefaultsSaveRetry}</button>
				{/if}
			</div>
		{/if}
		{#if tab === 'image'}<ImageProvenanceSettings />{:else if tab === 'batch_text'}<BatchRetrySettings />{/if}
	</div>
{/each}

<!-- The automatic title is the account's, not a tab's, so it is not one of
     the conditions the input panel shows (2026-11-28, the author's choice). -->
<div class="popover-group" data-setting="auto_title">
	<div class="popover-group-label">{t().workTitleLabel}</div>
	<div class="db-test-result">{t().autoTitleHint}</div>
	<label class="setting-toggle" data-draw-option="auto_title">
		<input type="checkbox" checked={autoTitleSettings.enabled} onchange={(event) => autoTitleSettings.setEnabled(event.currentTarget.checked)} />
		<span>{t().autoTitleLabel}</span>
	</label>
</div>

{#if pickerTab}
	<div class="picker-backdrop" role="presentation" onclick={() => (pickerTab = null)}></div>
	<div class="picker-dialog" role="dialog" aria-modal="true" aria-label={t().modelSelectButton}>
		<ModelSelectionSettings stage1Provider={pickerProvider} stage1Model={pickerModel} visionProvider={pickerProvider} visionModel={pickerModel}
			{providerGroups} {visionProviderGroups} allowVisionSelection={false} visionOnlySelection={isImageTab(pickerTab)}
			onSetStage1Provider={(v) => (pickerProvider = v)} onSetStage1Model={(v) => (pickerModel = v)} onSetStage2Provider={() => {}} onSetStage2Model={() => {}}
			onSetVisionProvider={(v) => (pickerProvider = v)} onSetVisionModel={(v) => (pickerModel = v)} onCancel={() => (pickerTab = null)} onConfirm={confirmModel} />
	</div>
{/if}

<style>
	.draw-defaults-model { display: flex; flex-direction: column; align-items: flex-start; gap: 6px; font-size: var(--ui-font-size-13); }
	.picker-backdrop { position: fixed; inset: 0; z-index: 1600; background: #0008; }
	.picker-dialog { position: fixed; inset: 8vh 8vw; z-index: 1601; display: flex; flex-direction: column; background: var(--bg); border: 1px solid var(--border); border-radius: var(--r); overflow: auto; }
</style>
