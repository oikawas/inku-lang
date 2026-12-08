<script lang="ts">
	// The model filter of the library and the history strip (2026-12-08). The
	// choices come from the Server's counts over every readable work, asked
	// again each time the menu is about to open, so a work drawn meanwhile
	// shows up. The chosen filter belongs to the caller's state owner.
	import { onMount } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { groupDigits } from '$lib/formatNumber';
	import { modelDisplayName } from '$lib/models';
	import type { ApiFetch } from '$lib/transport/api-fetch';
	import {
		modelFilterChoices,
		modelFilterKey,
		type HistoryModelCounts,
		type LibraryModelFilter,
		type ModelFilterChoice,
	} from '$lib/features/library/model-filter';

	type Props = {
		value: LibraryModelFilter | null;
		apiFetch: ApiFetch;
		onChange: (value: LibraryModelFilter | null) => void;
		disabled?: boolean;
	};

	let { value, apiFetch, onChange, disabled = false }: Props = $props();

	let counts = $state<HistoryModelCounts | null>(null);
	let request = 0;

	const choices = $derived<ModelFilterChoice[]>(
		counts ? modelFilterChoices(counts, (model) => modelDisplayName(model), t().historyDescriptionModelNoRecord) : []
	);
	const selectedKey = $derived(modelFilterKey(value));
	// A chosen filter stays in the menu while the counts are on their way, or
	// after its last work has gone: the menu must be able to say what is on.
	const shown = $derived<ModelFilterChoice[]>(
		selectedKey && !choices.some((choice) => modelFilterKey(choice) === selectedKey) && value
			? [...choices, { ...value, count: 0 }]
			: choices
	);

	async function loadCounts(): Promise<void> {
		const id = ++request;
		try {
			const response = await apiFetch('/api/history/models', { cache: 'no-store' });
			if (!response.ok || id !== request) return;
			const data = await response.json() as HistoryModelCounts;
			if (id === request) counts = data;
		} catch {
			// The menu keeps the choices it has; the listing itself is unaffected.
		}
	}

	function choose(key: string): void {
		const choice = shown.find((item) => modelFilterKey(item) === key) ?? null;
		onChange(choice ? { label: choice.label, models: [...choice.models], unrecorded: choice.unrecorded } : null);
	}

	onMount(() => { void loadCounts(); });
</script>

<select
	class="library-model-filter"
	class:active={!!selectedKey}
	aria-label={t().historyModelFilterLabel}
	value={selectedKey}
	{disabled}
	onpointerdown={() => void loadCounts()}
	onfocus={() => void loadCounts()}
	onchange={(event) => choose(event.currentTarget.value)}
>
	<option value="">{t().historyModelFilterAll}</option>
	{#each shown as choice (modelFilterKey(choice))}
		<option value={modelFilterKey(choice)}>{choice.count > 0 ? t().historyModelFilterChoice(choice.label, groupDigits(choice.count)) : choice.label}</option>
	{/each}
</select>

<style>
	/* Sized and coloured as the mark buttons beside it (.history-filter-btn). */
	.library-model-filter {
		height: 28px;
		max-width: 15rem;
		min-width: 0;
		padding: 2px 6px;
		border: 1px solid color-mix(in srgb, var(--border2) 70%, var(--fg2));
		border-radius: 4px;
		background: color-mix(in srgb, var(--panel) 88%, var(--fg2));
		color: var(--fg);
		font: inherit;
		font-size: var(--ui-font-size-12);
		text-overflow: ellipsis;
	}
	.library-model-filter.active {
		background: var(--action-bg);
		color: var(--action-fg);
		border-color: var(--action-bg);
	}
	.library-model-filter:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.library-model-filter:disabled {
		opacity: 0.5;
	}
</style>
