<script lang="ts">
	import { onDestroy } from 'svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import type { ApiFetch } from '$lib/transport/api-fetch';

	type Plan = { works: number; skipped: number; skipped_trashed: number; refinements: number; titles: string[] };
	let { disabled, apiFetch, describeApiError, onImported }: {
		disabled: boolean;
		apiFetch: ApiFetch;
		describeApiError: (detail: unknown, status: number) => string;
		onImported: (ids: string[]) => void;
	} = $props();
	let input: HTMLInputElement;
	let selected = $state<File | null>(null);
	let plan = $state<Plan | null>(null);
	let busy = $state(false);
	let error = $state('');
	const controller = new AbortController();
	onDestroy(() => controller.abort());

	async function send(path: string, file: File): Promise<Response> {
		const body = new FormData();
		body.set('file', file);
		const response = await apiFetch(path, { method: 'POST', body, signal: controller.signal });
		if (!response.ok) {
			const payload = await response.json().catch(() => ({})) as { detail?: unknown };
			throw new Error(describeApiError(payload.detail, response.status));
		}
		return response;
	}

	async function preview(event: Event): Promise<void> {
		const target = event.currentTarget as HTMLInputElement;
		const file = target.files?.[0];
		target.value = '';
		if (!file || disabled || busy) return;
		busy = true;
		error = '';
		selected = null;
		plan = null;
		try {
			const response = await send('/api/history/import-workpack/plan', file);
			plan = await response.json() as Plan;
			selected = file;
		} catch (cause) {
			error = cause instanceof Error ? cause.message : String(cause);
		} finally {
			busy = false;
		}
	}

	async function accept(): Promise<void> {
		if (disabled || busy || !selected || !plan?.works) return;
		busy = true;
		error = '';
		try {
			const response = await send('/api/history/import-workpack', selected);
			const { ids } = await response.json() as { ids: string[] };
			if (controller.signal.aborted) return;
			plan = null;
			selected = null;
			onImported(ids);
		} catch (cause) {
			error = cause instanceof Error ? cause.message : String(cause);
		} finally {
			busy = false;
		}
	}
</script>

<div class="workpack-import">
	<input type="file" accept=".inkupack" hidden bind:this={input} onchange={preview} />
	<Tooltip placement="bottom-right" text={t().historyWorkPackImport}>
		<button class="ghost-btn has-icon" type="button" aria-label={t().historyWorkPackImport} disabled={disabled || busy} onclick={() => input.click()}><InkuIcon name="lib-import-pack" /></button>
	</Tooltip>
	{#if plan}
		<section class="workpack-preview" aria-label={t().historyWorkPackPreview}>
			<p>{t().historyWorkPackCounts(plan.works, plan.skipped - plan.skipped_trashed, plan.refinements)}</p>
			{#if plan.skipped_trashed > 0}<p>{t().historyWorkPackTrashed(plan.skipped_trashed)}</p>{/if}
			{#if plan.titles.length}
				<ul>{#each plan.titles as title}<li>{title}</li>{/each}</ul>
			{/if}
			{#if busy}<p role="status">{t().historyLoading}</p>{/if}
			{#if error}<p class="workpack-error" role="alert">{error}</p>{/if}
			<div class="workpack-actions">
				<button type="button" class="ghost-btn has-icon" disabled={busy} onclick={() => { plan = null; selected = null; error = ''; }}><InkuIcon name="btn-close" />{t().historyWorkPackClose}</button>
				<button type="button" disabled={disabled || busy || plan.works === 0} onclick={accept}>{t().historyWorkPackAccept}</button>
			</div>
		</section>
	{/if}
	{#if !plan && (busy || error)}
		<div class="workpack-preview workpack-note">
			{#if busy}<p role="status">{t().historyLoading}</p>
			{:else}<p class="workpack-error" role="alert">{error}</p>
				<div class="workpack-actions"><button type="button" class="ghost-btn has-icon" onclick={() => { error = ''; }}><InkuIcon name="btn-close" />{t().historyWorkPackClose}</button></div>{/if}
		</div>
	{/if}
</div>

<style>
	.workpack-import { position: relative; }
	.workpack-preview { position: absolute; z-index: 20; top: 100%; inset-inline-start: 0; width: min(22rem, 80vw); padding: 12px; border: 1px solid var(--border); border-radius: var(--r); background: var(--panel); color: var(--fg); }
	.workpack-note { width: max-content; max-width: min(22rem, 80vw); }
	.workpack-preview p, .workpack-preview ul { margin: 0 0 10px; }
	.workpack-note p:last-child { margin: 0; }
	.workpack-preview li, .workpack-error { overflow-wrap: anywhere; }
	.workpack-actions { display: flex; justify-content: flex-end; gap: 8px; }
	.workpack-error { color: var(--danger, #b3261e); }
</style>
