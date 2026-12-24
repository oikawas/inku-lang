<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { getContext, tick } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import ModelStatusBadges from '$lib/components/ModelStatusBadges.svelte';
	import { isModelUnselectable, modelFold, modelFolds, modelFoldTitle, modelStatusLabel, modelStatusParts, modelRecommendation, modelSpeed, recommendationTierOfLevel, sortModels, type ModelFold } from '$lib/modelMeta';
	import { costFieldDisplay, isSignInGroup, providerGroupLabel, type ModelOption, type Provider, type ProviderGroup } from '$lib/models';
	import type { ChatGPTDraft, ChatGPTDraftEdit, ModelAdministration, ModelProviderSetting } from './model-administration.svelte';
	import './model-administration-settings.css';

	type Props = {
		administration: ModelAdministration;
		providerGroups: ProviderGroup[];
		personalOnly?: boolean;
	};

	let { administration, providerGroups, personalOnly = false }: Props = $props();
	const modelSettings = $derived(administration.modelSettings);
	const modelSettingsStatus = $derived(administration.modelSettingsStatus);
	const modelFetchResults = $derived(administration.modelFetchResults);
	const modelSettingsLoading = $derived(administration.modelSettingsLoading);
	const onUpdateModelProvider = (provider: Provider, patch: Partial<ModelProviderSetting>) => administration.updateModelProvider(provider, patch);
	const onAddModelProvider = (provider: Provider, patch: Partial<ModelProviderSetting>) => administration.addModelProvider(provider, patch);
	const onAskDeleteModelProvider = (provider: Provider) => administration.askDeleteModelProvider(provider);
	const onAskClearModelApiKey = (provider: Provider) => administration.askClearModelApiKey(provider);
	const onFetchModelList = (provider: Provider) => administration.fetchProviderModels(provider);
	const onSaveModelProviderName = (provider: Provider, label: string) => administration.saveModelProviderName(provider, label);
	const onSaveModelProviderMemo = (provider: Provider, memo: string) => administration.saveModelProviderMemo(provider, memo);
	const onSaveModelProvider = (provider: Provider, patch?: Partial<ModelProviderSetting>) => administration.saveModelProvider(provider, patch);
	let newProviderId = $state('');
	let newProviderLabel = $state('');
	let newProviderKind = $state('openai_compatible');
	let newProviderBaseUrl = $state('');
	let newProviderApiKey = $state('');
	let showAddServiceDialog = $state(false);
	let modelPickerProviderId = $state<Provider | null>(null);
	let modelPickerSearch = $state('');
	let modelPickerFilter = $state<'all' | 'published' | 'unpublished' | 'llm' | 'vision'>('all');
	let modelPickerEnabledDraft = $state<Record<string, boolean>>({});
	let modelPickerPurposeDraft = $state<Record<string, ('llm' | 'vision')[]>>({});
	let modelPickerMetadataDraft = $state<Record<string, ModelOption>>({});
	let modelPickerInitialDraft = $state('');
	let modelPickerError = $state<string | null>(null);
	// The folds the administrator has opened. Selecting or clearing what is shown
	// takes the older models only while their fold is open.
	let modelPickerOpenFolds = $state<Partial<Record<ModelFold, boolean>>>({});
	let serviceDialogError = $state<string | null>(null);
	let activeProviderId = $state<Provider | null>(null);
	const requestedProvider = getContext<{ get: () => string | null; clear: () => void } | undefined>('model-settings-target');
	$effect(() => { const id = requestedProvider?.get(); if (id && settingsProviderGroups.some((provider) => provider.id === id)) { activeProviderId = id; requestedProvider?.clear(); } });
	let editProviderId = $state<Provider | null>(null);
	let editProviderLabel = $state('');
	let memoProviderId = $state<Provider | null>(null);
	let memoProviderLabel = $state('');
	let memoProviderText = $state('');
	let baseUrlDrafts = $state<Record<string, string>>({});
	type RateField = 'rpm' | 'tpm' | 'rpd';
	let rateLimitDrafts = $state<Record<string, Partial<Record<RateField, string>>>>({});
	const rateFields: RateField[] = ['rpm', 'tpm', 'rpd'];

	function rateValue(provider: Provider, setting: ModelProviderSetting, field: RateField): string {
		return rateLimitDrafts[provider]?.[field] ?? String(setting.rate_limits?.[field] ?? 0);
	}

	function setRateDraft(provider: Provider, field: RateField, value: string) {
		rateLimitDrafts = { ...rateLimitDrafts, [provider]: { ...rateLimitDrafts[provider], [field]: value } };
	}

	function rateDraftValid(provider: Provider, setting: ModelProviderSetting): boolean {
		return rateFields.every((field) => {
			const text = rateValue(provider, setting, field);
			const number = Number(text);
			return text.trim() !== '' && Number.isSafeInteger(number) && number >= 0 && number <= 1_000_000_000;
		});
	}

	async function saveRateLimits(provider: Provider, setting: ModelProviderSetting) {
		if (!rateDraftValid(provider, setting)) return;
		const rate_limits = {
			rpm: Number(rateValue(provider, setting, 'rpm')),
			tpm: Number(rateValue(provider, setting, 'tpm')),
			rpd: Number(rateValue(provider, setting, 'rpd')),
		};
		if (await onSaveModelProvider(provider, { rate_limits })) {
			const next = { ...rateLimitDrafts };
			delete next[provider];
			rateLimitDrafts = next;
		}
	}

	function trapDialogFocus(node: HTMLElement, close: () => void) {
		const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
		const focusable = () => Array.from(node.querySelectorAll<HTMLElement>('a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), summary, textarea:not([disabled]), [tabindex]:not([tabindex="-1"])')).filter((element) => element.tabIndex >= 0 && element.getClientRects().length > 0);
		const onKeydown = (event: KeyboardEvent) => {
			if (!node.isConnected) return;
			if (event.key === 'Escape') {
				event.preventDefault();
				event.stopPropagation();
				close();
				return;
			}
			if (event.key !== 'Tab') return;
			event.stopPropagation();
			const elements = focusable();
			if (!elements.length) {
				event.preventDefault();
				node.focus();
				return;
			}
			const active = document.activeElement as HTMLElement | null;
			if (!active || !node.contains(active)) {
				event.preventDefault();
				(event.shiftKey ? elements[elements.length - 1] : elements[0])?.focus();
			} else if (event.shiftKey && (active === elements[0] || active === node)) {
				event.preventDefault();
				elements[elements.length - 1]?.focus();
			} else if (!event.shiftKey && active === elements[elements.length - 1]) {
				event.preventDefault();
				elements[0].focus();
			}
		};
		document.addEventListener('keydown', onKeydown);
		void tick().then(() => {
			if (node.isConnected) node.querySelector<HTMLElement>('[data-dialog-focus]')?.focus();
		});
		return {
			destroy() {
				document.removeEventListener('keydown', onKeydown);
				if (opener?.isConnected) opener.focus();
			}
		};
	}

	async function addModelProvider() {
		const id = newProviderId.trim().toLowerCase();
		const label = newProviderLabel.trim() || id;
		if (!id || !label || !newProviderBaseUrl.trim()) return;
		serviceDialogError = null;
		try {
			await onAddModelProvider(id, {
				label,
				kind: newProviderKind,
				base_url: newProviderBaseUrl.trim(),
				default_base_url: newProviderBaseUrl.trim(),
				requires_api_key: !!newProviderApiKey.trim(),
				api_key: newProviderApiKey.trim() || undefined,
				models: [],
				enabled_models: {},
			});
		} catch {
			serviceDialogError = modelSettingsStatus ?? t().settingsLoadFailed;
			return;
		}
		newProviderId = '';
		newProviderLabel = '';
		newProviderKind = 'openai_compatible';
		newProviderBaseUrl = '';
		newProviderApiKey = '';
		showAddServiceDialog = false;
	}

	function openEditProvider(provider: ProviderGroup) {
		serviceDialogError = null;
		editProviderId = provider.id;
		editProviderLabel = provider.label;
	}

	async function saveEditProvider() {
		if (!editProviderId || !editProviderLabel.trim()) return;
		if (await onSaveModelProviderName(editProviderId, editProviderLabel.trim())) {
			editProviderId = null;
			editProviderLabel = '';
		} else serviceDialogError = modelSettingsStatus ?? t().settingsLoadFailed;
	}

	function openMemoProvider(provider: ProviderGroup) {
		serviceDialogError = null;
		memoProviderId = provider.id;
		memoProviderLabel = provider.label;
		memoProviderText = provider.memo ?? '';
	}

	async function saveMemoProvider() {
		if (!memoProviderId) return;
		if (await onSaveModelProviderMemo(memoProviderId, memoProviderText)) {
			memoProviderId = null;
			memoProviderLabel = '';
			memoProviderText = '';
		} else serviceDialogError = modelSettingsStatus ?? t().settingsLoadFailed;
	}

	function baseUrlValue(provider: Provider, setting: ModelProviderSetting): string {
		return baseUrlDrafts[provider] ?? setting.base_url ?? '';
	}

	function baseUrlChanged(provider: Provider, setting: ModelProviderSetting): boolean {
		return baseUrlDrafts[provider] != null && baseUrlDrafts[provider] !== (setting.base_url ?? '');
	}

	function setBaseUrlDraft(provider: Provider, value: string) {
		baseUrlDrafts = { ...baseUrlDrafts, [provider]: value };
	}

	async function saveBaseUrl(provider: Provider, setting: ModelProviderSetting) {
		const value = baseUrlValue(provider, setting).trim();
		const saved = await onSaveModelProvider(provider, { base_url: value });
		if (!saved) return;
		const nextDrafts = { ...baseUrlDrafts };
		delete nextDrafts[provider];
		baseUrlDrafts = nextDrafts;
	}

	// Sign in with ChatGPT's publication draft is the shared core's answer (step 2,
	// 2026-11-14): each edit goes to the core, which returns the draft, each row's state,
	// whether it changed and the save body. The other providers keep the drafts below.
	let chatgptAnswer = $state<ChatGPTDraft | null>(null);
	let chatgptQueue: Promise<void> = Promise.resolve();
	const signInPicker = () => modelPickerProviderId === 'chatgpt';
	function chatgptRow(modelId: string) {
		return chatgptAnswer?.rows.find((row) => row.id === modelId);
	}
	function chatgptEdit(edit: ChatGPTDraftEdit | null, fromPublication = false): Promise<void> {
		chatgptQueue = chatgptQueue.then(async () => {
			if (!signInPicker()) return;
			try {
				const answer = await administration.chatgptDraft({
					draft: fromPublication ? null : chatgptAnswer?.draft ?? null, edit,
					assessment_drafts: personalOnly ? {} : modelPickerMetadataDraft
				});
				if (!signInPicker()) return;
				chatgptAnswer = answer;
				modelPickerEnabledDraft = { ...answer.draft.selected };
				modelPickerPurposeDraft = { ...answer.draft.purposes };
			} catch (error) {
				modelPickerError = error instanceof Error ? error.message : String(error);
			}
		});
		return chatgptQueue;
	}

	function setAllPublishedModels(models: ModelOption[], enabled: boolean) {
		if (signInPicker()) { void chatgptEdit({ kind: 'select_all', ids: models.map((model) => model.id), selected: enabled }); return; }
		modelPickerEnabledDraft = {
			...modelPickerEnabledDraft,
			// A retired or plan-only model is never published; the Server refuses it too.
			// Nor is one with no purpose, so publishing everything never chooses a
			// purpose the model did not answer.
			...Object.fromEntries(models.map((model) => [model.id, enabled && !isModelUnselectable(model)
				&& (modelPickerPurposeDraft[model.id] ?? model.purposes ?? ['llm']).length > 0])),
		};
	}

	function openModelPicker(provider: Provider) {
		const setting = modelSettings?.providers[provider];
		modelPickerSearch = '';
		modelPickerFilter = 'all';
		modelPickerEnabledDraft = { ...(setting?.enabled_models ?? {}) };
		const catalogProvider = providerGroups.find((group) => group.id === provider);
		modelPickerPurposeDraft = Object.fromEntries((catalogProvider?.models ?? []).map((model) => [model.id, model.purposes ?? ['llm']]));
		modelPickerMetadataDraft = Object.fromEntries((catalogProvider?.models ?? []).map((model) => [model.id, { ...model }]));
		modelPickerError = null;
		modelPickerOpenFolds = {};
		modelPickerInitialDraft = pickerDraftSignature(catalogProvider?.models ?? []);
		modelPickerProviderId = provider;
		chatgptAnswer = null;
		if (provider === 'chatgpt') void chatgptEdit(null, true);
	}

	function closeModelPicker() {
		modelPickerProviderId = null;
		chatgptAnswer = null;
		modelPickerSearch = '';
		modelPickerFilter = 'all';
		modelPickerEnabledDraft = {};
		modelPickerPurposeDraft = {};
		modelPickerMetadataDraft = {};
		modelPickerInitialDraft = '';
		modelPickerError = null;
	}

	function modelEnabled(setting: ModelProviderSetting, modelId: string): boolean {
		return setting.enabled_models?.[modelId] !== false;
	}

	function modelPickerDraftEnabled(modelId: string): boolean {
		if (signInPicker()) return chatgptRow(modelId)?.selected === true;
		return modelPickerEnabledDraft[modelId] !== false;
	}

	// Whether a row's publish box can be pressed.
	function modelPickerCanToggle(model: ModelOption): boolean {
		if (signInPicker()) return chatgptRow(model.id)?.can_toggle === true;
		return !isModelUnselectable(model) && (modelDraft(model).purposes?.length ?? 0) > 0;
	}

	function setModelPublished(model: ModelOption, published: boolean): void {
		if (signInPicker()) { void chatgptEdit({ kind: 'toggle_model', id: model.id, selected: published }); return; }
		modelPickerEnabledDraft = { ...modelPickerEnabledDraft, [model.id]: published };
	}

	function modelPurposeSelected(modelId: string, purpose: 'llm' | 'vision'): boolean {
		return (modelPickerPurposeDraft[modelId] ?? ['llm']).includes(purpose);
	}

	function toggleModelPurpose(modelId: string, purpose: 'llm' | 'vision'): void {
		if (signInPicker()) { void chatgptEdit({ kind: 'toggle_purpose', id: modelId, purpose }); return; }
		const current = modelPickerPurposeDraft[modelId] ?? ['llm'];
		const next = current.includes(purpose) ? current.filter((item) => item !== purpose) : [...current, purpose];
		modelPickerPurposeDraft = { ...modelPickerPurposeDraft, [modelId]: next };
		modelPickerEnabledDraft = { ...modelPickerEnabledDraft, [modelId]: next.length > 0 };
	}

	function modelDraft(model: ModelOption): ModelOption {
		const purposes = modelPickerPurposeDraft[model.id] ?? model.purposes ?? ['llm'];
		return {
			...model,
			...(modelPickerMetadataDraft[model.id] ?? {}),
			purposes,
		};
	}

	function pickerDraftSignature(models: ModelOption[]): string {
		return JSON.stringify({
			enabled: modelPickerEnabledDraft,
			purposes: modelPickerPurposeDraft,
			models: models.map((model) => modelDraft(model)),
		});
	}

	function updateModelMetadata(model: ModelOption, patch: Partial<ModelOption>): void {
		modelPickerMetadataDraft = {
			...modelPickerMetadataDraft,
			[model.id]: { ...modelDraft(model), ...patch },
		};
		// The core says which shared assessments changed.
		if (signInPicker()) void chatgptEdit(null);
	}

	// The editor offers the three tiers the cards print (the author, 2026-10-13). A
	// tier is stored as a level the cards read back as that tier: 5, 3 or 2.
	type RecommendationKey = 'recommendation_llm' | 'recommendation_stage1' | 'recommendation_stage2' | 'recommendation_vision' | 'drawing_quality_llm';
	const TIER_LEVEL: Record<number, number> = { 3: 5, 2: 3, 1: 2 };
	function tierStars(tier: number): string {
		return `${'★'.repeat(tier)}${'☆'.repeat(3 - tier)}`;
	}
	function setRecommendationTier(model: ModelOption, key: RecommendationKey, tier: number): void {
		updateModelMetadata(model, { [key]: TIER_LEVEL[tier] });
	}

	// The measured reference numbers the cards print. Shared settings only: the
	// ChatGPT plan's personal assessments take the eight older keys.
	type MeasuredKey = 'cost_usd_llm' | 'cost_usd_vision' | 'speed_llm_seconds' | 'speed_vision_seconds';
	const MEASURED_FIELDS: { key: MeasuredKey; label: string }[] = [
		{ key: 'cost_usd_llm', label: '概算コスト LLM（USD・描画1回）/ LLM est. cost (USD per drawing)' },
		{ key: 'cost_usd_vision', label: '概算コスト Vision（USD・画像1枚）/ Vision est. cost (USD per picture)' },
		{ key: 'speed_llm_seconds', label: '平均秒数 LLM（参考値）/ LLM mean seconds (reference)' },
		{ key: 'speed_vision_seconds', label: '平均秒数 Vision（参考値）/ Vision mean seconds (reference)' }
	];
	// A cost the catalog does not give is shown N/A; the 0 the core gives a free
	// or local provider's model is shown as the word Free (costFieldDisplay).
	// The box stays editable: the core keeps a nonzero cost written on such a row.
	function measuredDisplay(model: ModelOption, key: MeasuredKey): { value: number | ''; placeholder: string | undefined } {
		const draft = modelDraft(model);
		if (key === 'cost_usd_llm' || key === 'cost_usd_vision') return costFieldDisplay(draft, key, t().settingsModelCostFree);
		return { value: draft[key] ?? '', placeholder: undefined };
	}
	function setMeasured(model: ModelOption, key: MeasuredKey, text: string): void {
		const value = Number(text);
		updateModelMetadata(model, { [key]: text.trim() === '' || !Number.isFinite(value) ? undefined : value });
	}

	// A ChatGPT plan model's purposes are each person's own; a model the sign-in
	// answer does not list cannot be pressed.
	function purposeLocked(model: ModelOption): boolean {
		return signInPicker() && !chatgptRow(model.id);
	}


	function serviceIdLabel(provider: Provider): string {
		return `${t().settingsModelServiceId}: ${provider}`;
	}

	async function saveModelPicker() {
		if (!modelPickerProvider) return;
		if (signInPicker()) await chatgptQueue;
		const models = modelPickerProvider.models.map((model) => modelDraft(model));
		modelPickerError = null;
		const saved = await onSaveModelProvider(modelPickerProvider.id, { models, enabled_models: modelPickerEnabledDraft });
		if (saved) closeModelPicker();
		else modelPickerError = modelSettingsStatus ?? t().settingsLoadFailed;
	}

	async function fetchModelPickerModels() {
		if (!modelPickerProvider || modelPickerDirty) return;
		const providerId = modelPickerProvider.id;
		await onFetchModelList(providerId);
		const setting = modelSettings?.providers[providerId];
		modelPickerEnabledDraft = { ...(setting?.enabled_models ?? {}) };
		const provider = providerGroups.find((group) => group.id === providerId);
		modelPickerPurposeDraft = Object.fromEntries((provider?.models ?? []).map((model) => [model.id, model.purposes ?? ['llm']]));
		modelPickerMetadataDraft = Object.fromEntries((provider?.models ?? []).map((model) => [model.id, { ...model }]));
		modelPickerInitialDraft = pickerDraftSignature(provider?.models ?? []);
		if (providerId === 'chatgpt') { chatgptAnswer = null; await chatgptEdit(null, true); }
	}

	function hasPendingApiKey(setting: ModelProviderSetting): boolean {
		return !setting.api_key_set && !!setting.api_key?.trim();
	}

	function apiKeyInputValue(setting: ModelProviderSetting): string {
		return setting.api_key_set ? '' : (setting.api_key ?? '');
	}

	function selectedModels(provider: ProviderGroup, setting: ModelProviderSetting, purpose: 'llm' | 'vision') {
		const models = provider.models.filter((model) => modelEnabled(setting, model.id) && (model.purposes ?? ['llm']).includes(purpose));
		return provider.id === 'chatgpt' ? models : sortModels(models, purpose);
	}

	// Ollama is brought forward, but never ahead of a sign-in service's group, which the
	// Server already put first (the author, 2026-11-14: Sign in with ChatGPT leads every list).
	const settingsProviderGroups = $derived.by(() => {
		const priority = (provider: ProviderGroup) =>
			isSignInGroup(provider) ? -1 : ({ "ollama-cloud": 0, ollama: 1 } as Record<string, number>)[provider.id] ?? 2;
		return providerGroups
			.map((provider, index) => ({ provider, index }))
			.sort((a, b) => priority(a.provider) - priority(b.provider) || a.index - b.index)
			.map(({ provider }) => provider);
	});
	const modelPickerProvider = $derived(providerGroups.find((provider) => provider.id === modelPickerProviderId) ?? null);
	const modelPickerSetting = $derived(
		modelPickerProviderId && modelSettings
			? (modelSettings.providers[modelPickerProviderId] ?? { base_url: '', api_key_set: false, api_key_hint: null, enabled_models: {} })
			: null
	);
	const activeProvider = $derived(settingsProviderGroups.find((provider) => provider.id === activeProviderId) ?? settingsProviderGroups[0] ?? null);
	const activeProviderSetting = $derived(
		activeProvider && modelSettings
			? (modelSettings.providers[activeProvider.id] ?? { base_url: '', api_key_set: false, api_key_hint: null, enabled_models: {} })
			: null
	);
	// For Sign in with ChatGPT the core says whether the draft changed (an administrator's
	// changed assessment included).
	const modelPickerDirty = $derived(!modelPickerProvider ? false
		: modelPickerProvider.id === 'chatgpt' ? chatgptAnswer?.dirty === true
		: pickerDraftSignature(modelPickerProvider.models) !== modelPickerInitialDraft);
	const modelPickerPublishedCount = $derived(
		modelPickerProvider ? modelPickerProvider.models.filter((model) => modelPickerDraftEnabled(model.id)).length : 0
	);

	function publishedModelCount(provider: ProviderGroup, setting: ModelProviderSetting): number {
		return provider.models.filter((model) => modelEnabled(setting, model.id)).length;
	}
	const filteredModelPickerModels = $derived.by(() => {
		const provider = modelPickerProvider;
		if (!provider) return [];
		const query = modelPickerSearch.trim().toLowerCase();
		const models = provider.models.filter((model) => {
				const text = `${model.id} ${model.label ?? ''} ${model.notes ?? ''} ${model.speed_label ?? ''} ${model.comment_ja ?? ''} ${model.comment_en ?? ''}`.toLowerCase();
				if (!text.includes(query)) return false;
				if (modelPickerFilter === 'published') return modelPickerDraftEnabled(model.id);
				if (modelPickerFilter === 'unpublished') return !modelPickerDraftEnabled(model.id);
				if (modelPickerFilter === 'llm' || modelPickerFilter === 'vision') return modelPurposeSelected(model.id, modelPickerFilter);
				return true;
			});
		return provider.id === 'chatgpt' ? models : sortModels(models);
	});
	// Each model is filed into the fold of its last label -- not measured, older,
	// paid-plan only, measured to answer nothing, not supported, retired -- below the
	// list and closed at first (the author, 2026-10-13). The folds and their order are
	// the catalog's label table. The search and the filter still count them.
	const modelPickerSections = $derived.by(() => {
		const sections: Record<'main' | ModelFold, ModelOption[]> = { main: [] };
		for (const fold of modelFolds()) sections[fold] = [];
		for (const model of filteredModelPickerModels) (sections[modelFold(model) ?? 'main'] ??= []).push(model);
		return sections;
	});
	const modelPickerShownModels = $derived([
		...modelPickerSections.main,
		...modelFolds().flatMap((fold) => (modelPickerOpenFolds[fold] ? modelPickerSections[fold] ?? [] : []))
	]);

</script>


		{#if modelSettingsLoading && !modelSettings}
				<div class="popover-group"><div class="inline-message">{t().settingsLoading}</div></div>
			{:else if !modelSettings}
				<div class="popover-group"><div class="inline-message">{t().modelCatalogLoadFailed}{#if modelSettingsStatus} ({modelSettingsStatus}){/if} <button type="button" class="ghost-btn" onclick={() => void administration.loadModelSettings()}>{t().modelCatalogRetry}</button></div></div>
			{/if}
		{#if modelSettings}
			<div class="popover-group">
				<div class="model-connections-heading">
					<div class="popover-group-label">{t().settingsModelConnectionsTitle}</div>
					<div class="model-security-note">{personalOnly ? t().chatgptPersonalModels : t().settingsModelSecurityNote}</div>
				</div>
				<div class="model-provider-selector" aria-label={t().settingsModelConnectionsTitle}>
					{#each settingsProviderGroups as provider (provider.id)}
						{@const setting = modelSettings.providers[provider.id] ?? { base_url: '', api_key_set: false, api_key_hint: null, enabled_models: {} }}
						<button
							type="button"
							class="model-provider-choice"
							class:active={activeProvider?.id === provider.id}
							aria-pressed={activeProvider?.id === provider.id}
							onclick={() => (activeProviderId = provider.id)}
						>
							<span class="model-provider-choice-label">{providerGroupLabel(provider, t().code)}</span>
							<span class="model-provider-choice-meta">{provider.id} · {provider.id === 'chatgpt' ? t().chatgptStatus('chatgpt_' + (administration.chatgptState ?? 'connected')) : setting.api_key_set ? t().settingsModelApiKeySet : t().settingsModelApiKeyUnset}</span>
							<span class="model-provider-choice-count">{t().settingsModelPublishedCount(publishedModelCount(provider, setting))}</span>
						</button>
					{/each}
				</div>
				{#if activeProvider && activeProviderSetting}
					<div class="model-provider-editor">
						<div class="model-provider-editor-head">
							<div><strong>{activeProvider.label}</strong><span>{serviceIdLabel(activeProvider.id)}</span></div>
							{#if activeProvider.id !== 'chatgpt'}<button class="ghost-btn model-provider-edit" onclick={() => openEditProvider(activeProvider)} disabled={modelSettingsLoading}>{t().editButton}</button>{/if}
						</div>
						{#if activeProvider.id === 'chatgpt'}<p>{t().chatgptPersonalModels}</p>{/if}
						<section class="model-publish-summary" aria-label={t().settingsModelPublishedModels}>
							<div class="model-publish-head">
								<div><div class="model-publish-title">{t().settingsModelPublishedModels}</div><strong>{t().settingsModelPublishedCount(publishedModelCount(activeProvider, activeProviderSetting))}</strong></div>
								<button class="ghost-btn primary-inline" onclick={() => openModelPicker(activeProvider.id)} disabled={modelSettingsLoading}>{t().settingsModelSelectModels}</button>
							</div>
							{#if selectedModels(activeProvider, activeProviderSetting, 'llm').length || selectedModels(activeProvider, activeProviderSetting, 'vision').length}
								<!-- One row per purpose, so the purpose is read once, not on every model. -->
								<div class="model-publish-selected">
									{#each ['llm', 'vision'] as purpose (purpose)}
										{@const models = selectedModels(activeProvider, activeProviderSetting, purpose as 'llm' | 'vision')}
										{#if models.length}
											<div class="model-publish-group">
												<div class="model-publish-group-title">{purpose === 'llm' ? 'LLM' : 'Vision'}<span>{models.length}</span></div>
												<div class="model-publish-chips">
													{#each models as model, modelIndex (`${purpose}:${model.id}:${modelIndex}`)}
														<span>{model.id}</span>
													{/each}
												</div>
											</div>
										{/if}
									{/each}
								</div>
							{:else}<div class="model-publish-empty">{t().settingsModelNoPublishedModels}</div>{/if}
						</section>
						{#if activeProvider.id !== 'chatgpt'}
						<details class="model-connection-details">
							<summary>{t().settingsModelRateLimits}</summary>
							<div class="model-connection-fields model-rate-fields">
								{#each rateFields as field (field)}
									{@const label = field === 'rpm' ? t().settingsModelRpm : field === 'tpm' ? t().settingsModelTpm : t().settingsModelRpd}
									<label>
										<span>{label}</span>
										<input type="number" min="0" max="1000000000" step="1" value={rateValue(activeProvider.id, activeProviderSetting, field)} oninput={(e) => setRateDraft(activeProvider!.id, field, e.currentTarget.value)} />
									</label>
								{/each}
								<div class="model-connection-actions"><button class="ghost-btn has-icon" onclick={() => saveRateLimits(activeProvider!.id, activeProviderSetting!)} disabled={modelSettingsLoading || !rateLimitDrafts[activeProvider.id] || !rateDraftValid(activeProvider.id, activeProviderSetting)}><InkuIcon name="btn-save" />{t().profileSaveButton}</button></div>
							</div>
						</details>
						{#key activeProvider.id}
						<details class="model-connection-details" open={activeProvider.requires_api_key === true && !activeProviderSetting.api_key_set}>
							<summary>{t().settingsModelConnectionDetails}</summary>
							<div class="model-connection-fields">
								<label><span>{t().settingsModelBaseUrl}</span><div class="model-base-url-row"><input value={baseUrlValue(activeProvider.id, activeProviderSetting)} oninput={(e) => setBaseUrlDraft(activeProvider!.id, (e.currentTarget as HTMLInputElement).value)} /><button class="ghost-btn has-icon" onclick={() => saveBaseUrl(activeProvider!.id, activeProviderSetting!)} disabled={modelSettingsLoading || !baseUrlChanged(activeProvider.id, activeProviderSetting)}><InkuIcon name="btn-save" />{t().profileSaveButton}</button></div></label>
								<label><span>{t().settingsModelApiKey}</span><div class="model-api-key-row"><input type="password" autocomplete="off" autocapitalize="off" spellcheck="false" value={apiKeyInputValue(activeProviderSetting)} placeholder={activeProviderSetting.api_key_set ? t().settingsModelKeepApiKey : t().settingsModelApiKeyPlaceholder} disabled={activeProviderSetting.api_key_set} oninput={(e) => onUpdateModelProvider(activeProvider!.id, { api_key: (e.currentTarget as HTMLInputElement).value, clear_api_key: false })} />{#if hasPendingApiKey(activeProviderSetting)}<button class="ghost-btn primary-inline has-icon" onclick={() => onSaveModelProvider(activeProvider!.id)} disabled={modelSettingsLoading}><InkuIcon name="btn-save" />{t().profileSaveButton}</button>{:else}<button class="ghost-btn" onclick={() => onAskClearModelApiKey(activeProvider!.id)} disabled={!activeProviderSetting.api_key_set || modelSettingsLoading}>{t().deleteButton}</button>{/if}</div></label>
								<div class="model-connection-actions"><button class="ghost-btn" onclick={() => openMemoProvider(activeProvider!)} disabled={modelSettingsLoading}>{t().settingsModelServiceMemoButton}</button><button class="ghost-btn model-service-delete" onclick={() => onAskDeleteModelProvider(activeProvider!.id)} disabled={modelSettingsLoading}>{t().settingsModelDeleteService}</button></div>
							</div>
						</details>
						{/key}
						{/if}
					</div>
				{/if}
				{#if modelSettingsStatus}
						<div class="inline-message">{modelSettingsStatus}</div>
					{/if}
				</div>
				{#if !personalOnly}<div class="settings-inline-actions model-settings-footer-actions">
				<button class="ghost-btn" onclick={() => { serviceDialogError = null; showAddServiceDialog = true; }} disabled={modelSettingsLoading}>{t().settingsModelAddServiceButton}</button>
				</div>{/if}
			{/if}
{#if showAddServiceDialog}
	<div class="modal-backdrop add-service-backdrop" onclick={() => (showAddServiceDialog = false)} aria-hidden="true"></div>
		<div class="add-service-dialog" role="dialog" aria-modal="true" aria-labelledby="add-service-title" tabindex="-1" data-settings-nested-dialog use:trapDialogFocus={() => (showAddServiceDialog = false)}>
			<div class="modal-head">
				<div id="add-service-title" class="catalog-modal-title">{t().settingsModelAddServiceTitle}</div>
				<button class="close-btn" aria-label={t().closeLabel} onclick={() => (showAddServiceDialog = false)}><InkuIcon name="btn-close" /></button>
		</div>
		<div class="add-service-body">
			<div class="model-add-grid">
				<label>
					<span>{t().settingsModelServiceId}</span>
						<input bind:value={newProviderId} placeholder="my-openai" data-dialog-focus />
				</label>
				<label>
					<span>{t().settingsModelServiceName}</span>
					<input bind:value={newProviderLabel} placeholder="My OpenAI-compatible server" />
				</label>
				<label>
					<span>{t().settingsModelServiceKind}</span>
					<select bind:value={newProviderKind}>
						<option value="openai_compatible">OpenAI compatible</option>
						<option value="mlx">MLX (mlx-vlm)</option>
						<option value="anthropic">Claude API</option>
						<option value="gemini">Gemini API</option>
					</select>
				</label>
				<label>
					<span>{t().settingsModelBaseUrl}</span>
					<input bind:value={newProviderBaseUrl} placeholder="http://127.0.0.1:11434/v1" />
				</label>
				<label>
					<span>{t().settingsModelApiKey}</span>
						<input bind:value={newProviderApiKey} type="password" autocomplete="new-password" autocapitalize="off" spellcheck="false" placeholder={t().settingsModelApiKeyPlaceholder} />
				</label>
				</div>
			</div>
			{#if serviceDialogError}<div class="model-dialog-error" role="alert">{serviceDialogError}</div>{/if}
			<div class="add-service-actions">
			<button class="ghost-btn" onclick={() => (showAddServiceDialog = false)}>{t().confirmCancel}</button>
			<button class="ghost-btn primary-inline" onclick={addModelProvider} disabled={modelSettingsLoading}>{t().addButton}</button>
		</div>
	</div>
{/if}

{#if editProviderId}
	<div class="modal-backdrop add-service-backdrop" onclick={() => (editProviderId = null)} aria-hidden="true"></div>
		<div class="service-edit-dialog" role="dialog" aria-modal="true" aria-labelledby="edit-service-title" tabindex="-1" data-settings-nested-dialog use:trapDialogFocus={() => (editProviderId = null)}>
			<div class="modal-head">
				<div id="edit-service-title" class="catalog-modal-title">{t().settingsModelEditServiceTitle}</div>
				<button class="close-btn" aria-label={t().closeLabel} onclick={() => (editProviderId = null)}><InkuIcon name="btn-close" /></button>
		</div>
		<div class="add-service-body">
			<div class="model-add-grid">
				<div class="model-add-readonly-field">
					<span>{t().settingsModelServiceId}</span>
					<div class="readonly-service-id">{editProviderId}</div>
				</div>
				<label>
					<span>{t().settingsModelServiceName}</span>
						<input bind:value={editProviderLabel} data-dialog-focus />
				</label>
				</div>
			</div>
			{#if serviceDialogError}<div class="model-dialog-error" role="alert">{serviceDialogError}</div>{/if}
			<div class="add-service-actions">
			<button class="ghost-btn" onclick={() => (editProviderId = null)}>{t().confirmCancel}</button>
			<button class="ghost-btn primary-inline has-icon" onclick={saveEditProvider} disabled={modelSettingsLoading || !editProviderLabel.trim()}><InkuIcon name="btn-save" />{t().profileSaveButton}</button>
		</div>
	</div>
{/if}

{#if memoProviderId}
	<div class="modal-backdrop add-service-backdrop" onclick={() => (memoProviderId = null)} aria-hidden="true"></div>
		<div class="service-memo-dialog" role="dialog" aria-modal="true" aria-labelledby="service-memo-title" tabindex="-1" data-settings-nested-dialog use:trapDialogFocus={() => (memoProviderId = null)}>
			<div class="modal-head">
				<div id="service-memo-title" class="catalog-modal-title">{t().settingsModelServiceMemoTitle(memoProviderLabel)}</div>
				<button class="close-btn" aria-label={t().closeLabel} onclick={() => (memoProviderId = null)}><InkuIcon name="btn-close" /></button>
		</div>
		<div class="add-service-body">
			<label class="model-service-memo-field">
				<span>{t().settingsModelServiceMemoLabel}</span>
				<textarea
					bind:value={memoProviderText}
						rows="8"
						data-dialog-focus
					spellcheck="false"
					placeholder={t().settingsModelServiceMemoPlaceholder}
				></textarea>
				</label>
			</div>
			{#if serviceDialogError}<div class="model-dialog-error" role="alert">{serviceDialogError}</div>{/if}
			<div class="add-service-actions">
			<button class="ghost-btn" onclick={() => (memoProviderId = null)}>{t().confirmCancel}</button>
			<button class="ghost-btn primary-inline has-icon" onclick={saveMemoProvider} disabled={modelSettingsLoading}><InkuIcon name="btn-save" />{t().profileSaveButton}</button>
		</div>
	</div>
{/if}

	{#if modelPickerProvider && modelPickerSetting}
		<!-- One model's row, in the list or in a fold below it. -->
		{#snippet modelPickerEntry(model: ModelOption)}
						<article class="model-picker-entry">
							<div class="model-picker-row">
								<label class="model-picker-publish">
								<input
									type="checkbox"
								checked={!isModelUnselectable(model) && modelPickerDraftEnabled(model.id)}
									disabled={!modelPickerCanToggle(model)}
								onchange={(e) => setModelPublished(model, (e.currentTarget as HTMLInputElement).checked)}
								/>
									<span><strong>{model.id}</strong><ModelStatusBadges {model} isJapanese={t().code === 'ja'} />{#if model.notes}<em>{model.notes}</em>{/if}</span>
								</label>
								<div class="model-purpose-controls" aria-label={`${model.id} LLM / Vision`}>
									{#each ['llm', 'vision'] as const as purpose (purpose)}
										<button type="button" class:active={modelPurposeSelected(model.id, purpose)} aria-pressed={modelPurposeSelected(model.id, purpose)} disabled={purposeLocked(model)} onclick={() => toggleModelPurpose(model.id, purpose)}>{purpose === 'llm' ? 'LLM' : 'Vision'}</button>
									{/each}
								</div>
							</div>
							<!-- Assessments are shared model settings (2026-10-13): an administrator edits them. -->
							{#if !personalOnly}
							<details class="model-metadata-editor">
								<summary>{t().settingsModelMetadataDetails}</summary>
							<div class="model-metadata-fields">
										{#each ['recommendation_llm', 'recommendation_vision', 'drawing_quality_llm'] as key}
											{@const recommendationKey = key as RecommendationKey}
											<label><span>{t().settingsModelRecommendationFields[recommendationKey]}</span><select value={recommendationTierOfLevel(Number(modelDraft(model)[recommendationKey] ?? 0))} onchange={(event) => setRecommendationTier(model, recommendationKey, Number(event.currentTarget.value))}><option value={0}>N/A</option>{#each [3, 2, 1] as tier}<option value={tier}>{tierStars(tier)}</option>{/each}</select></label>
										{/each}
										{#each MEASURED_FIELDS as field (field.key)}
											{@const shown = measuredDisplay(model, field.key)}
											<label><span>{field.label}</span><input type="number" min="0" step="any" placeholder={shown.placeholder} value={shown.value} oninput={(event) => setMeasured(model, field.key, event.currentTarget.value)} /></label>
										{/each}
								<label class="wide"><span>速度ラベル（平均秒数が無いときに表示）/ Speed label (shown without mean seconds)</span><input value={modelDraft(model).speed_label ?? ''} oninput={(event) => updateModelMetadata(model, { speed_label: event.currentTarget.value })} /></label>
								<label class="wide"><span>評価コメント（日本語）</span><textarea rows="2" value={modelDraft(model).comment_ja ?? ''} oninput={(event) => updateModelMetadata(model, { comment_ja: event.currentTarget.value })}></textarea></label>
								<label class="wide"><span>Evaluation comment (English)</span><textarea rows="2" value={modelDraft(model).comment_en ?? ''} oninput={(event) => updateModelMetadata(model, { comment_en: event.currentTarget.value })}></textarea></label>
								</div>
							</details>
							{/if}
						</article>
		{/snippet}
		<div class="modal-backdrop model-picker-backdrop" onclick={closeModelPicker} aria-hidden="true"></div>
		<div class="model-picker-dialog" role="dialog" aria-modal="true" aria-labelledby="model-picker-title" tabindex="-1" data-settings-nested-dialog use:trapDialogFocus={closeModelPicker}>
			<div class="modal-head">
				<div id="model-picker-title" class="catalog-modal-title">{t().settingsModelSelectModelsTitle(modelPickerProvider.label)}</div>
				<button class="close-btn" aria-label={t().closeLabel} onclick={closeModelPicker}><InkuIcon name="btn-close" /></button>
			</div>
			<div class="model-picker-toolbar">
				<input
					class="model-picker-search"
					type="search"
					bind:value={modelPickerSearch}
					placeholder={t().settingsModelSearchPlaceholder}
					aria-label={t().settingsModelSearchPlaceholder}
					autocomplete="off"
					spellcheck="false"
					data-dialog-focus
				/>
				<label class="model-picker-filter"><span>{t().settingsModelFilterLabel}</span><select bind:value={modelPickerFilter}><option value="all">{t().settingsModelFilterAll}</option><option value="published">{t().settingsModelFilterPublished}</option><option value="unpublished">{t().settingsModelFilterUnpublished}</option><option value="llm">{t().settingsModelFilterLlm}</option><option value="vision">{t().settingsModelFilterVision}</option></select></label>
				<div class="model-picker-actions">
					<button class="ghost-btn" title={modelPickerDirty ? t().settingsModelFetchDisabledWhileDirty : undefined} onclick={fetchModelPickerModels} disabled={modelSettingsLoading || modelPickerDirty}>{t().settingsModelFetchModels}</button>
					<button class="ghost-btn" onclick={() => setAllPublishedModels(modelPickerShownModels, true)} disabled={modelSettingsLoading}>{t().settingsModelSelectVisible}</button>
					<button class="ghost-btn" onclick={() => setAllPublishedModels(modelPickerShownModels, false)} disabled={modelSettingsLoading}>{t().settingsModelClearVisible}</button>
				</div>
				<div class="model-picker-count">{t().settingsModelPickerCount(filteredModelPickerModels.length, modelPickerProvider.models.length)}</div>
			</div>
			<div class="model-picker-body">
				<div class="model-picker-list" aria-label={t().settingsModelPublishedModels}>
					{#each modelPickerSections.main as model, modelIndex (`${model.id}:${modelIndex}`)}
						{@render modelPickerEntry(model)}
					{/each}
					{#each modelFolds() as fold (fold)}
						{#if modelPickerSections[fold]?.length}
							<details class="model-picker-fold" bind:open={modelPickerOpenFolds[fold]}>
								<summary>{modelFoldTitle(fold, modelPickerSections[fold].length, t().code === 'ja')}</summary>
								<div class="model-picker-list">
									{#each modelPickerSections[fold] as model, modelIndex (`${model.id}:${modelIndex}`)}
										{@render modelPickerEntry(model)}
									{/each}
								</div>
							</details>
						{/if}
					{/each}
			</div>
		</div>
			<div class="model-picker-footer">
				<div class="model-picker-summary"><span>{t().settingsModelPublishedCount(modelPickerPublishedCount)}</span>{#if modelPickerDirty}<strong>{t().settingsModelDraftChanges}</strong>{/if}</div>
				{#if modelPickerError}
					<div class="model-picker-result error">{modelPickerError}</div>
				{:else if modelFetchResults[modelPickerProvider.id]}
					<div class:error={modelFetchResults[modelPickerProvider.id].type === 'error'} class="model-picker-result">{modelFetchResults[modelPickerProvider.id].message}</div>
			{/if}
			<button class="ghost-btn" onclick={closeModelPicker}>{t().confirmCancel}</button>
			<button class="ghost-btn primary-inline has-icon" onclick={saveModelPicker} disabled={modelSettingsLoading}><InkuIcon name="btn-save" />{t().profileSaveButton}</button>
		</div>
	</div>
{/if}
