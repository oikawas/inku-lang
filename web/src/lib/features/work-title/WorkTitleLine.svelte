<script lang="ts">
	// The work's title over the thesis line (2026-11-28). A title is optional:
	// a work the author may edit shows "Add a title" when it has none, and one
	// they may not shows no line. Pressing it opens one line; Enter saves,
	// Escape cancels, and saving it empty removes the title. A title still being
	// typed when the picture is replaced stays, named as the previous work's,
	// over the line of the work now shown (WorkTitleEdit).
	import { untrack } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import type { WorkTitleEdit } from './edit.svelte';
	import { MAX_WORK_TITLE_CHARS } from './title';

	let {
		edit,
		workId,
		title,
		description,
		canEdit,
		locked = false,
		onSave
	}: {
		edit: WorkTitleEdit;
		workId: string | null;
		title: string | null | undefined;
		description: string | null | undefined;
		canEdit: boolean;
		locked?: boolean;
		onSave: (workId: string, title: string) => Promise<string | null>;
	} = $props();

	let input = $state<HTMLInputElement | null>(null);

	const shown = $derived(edit.saved && edit.saved.id === workId ? edit.saved.title : (title ?? null));
	const forPrevious = $derived(edit.workId !== null && edit.workId !== workId);
	const error = $derived(edit.error && { too_long: t().workTitleTooLong, control_character: t().workTitleOneLine, failed: t().workTitleFailed }[edit.error]);

	// Only a change of work closes an unchanged editor, not typing the old text again.
	$effect(() => { const now = workId; untrack(() => edit.follow(now)); });

	function open() {
		if (!canEdit || locked || !workId || !edit.open(workId, shown, description ?? '')) return;
		queueMicrotask(() => input?.focus());
	}

	function keydown(event: KeyboardEvent) {
		if (event.isComposing) return;
		if (event.key === 'Enter') {
			event.preventDefault();
			void edit.save(onSave);
		} else if (event.key === 'Escape') {
			event.preventDefault();
			edit.close();
		}
	}
</script>

{#if edit.workId}
	<div class="work-title-line editing">
		<span class="work-title-label">{forPrevious ? t().workTitlePreviousLabel : t().workTitleLabel}</span>
		{#if forPrevious && edit.of}<span class="work-title-of">{edit.of}</span>{/if}
		<input
			bind:this={input}
			bind:value={edit.draft}
			class="work-title-input"
			type="text"
			maxlength={MAX_WORK_TITLE_CHARS + 20}
			placeholder={t().workTitlePlaceholder}
			aria-label={forPrevious ? t().workTitlePreviousLabel : t().workTitleLabel}
			aria-invalid={error ? 'true' : undefined}
			disabled={edit.saving}
			onkeydown={keydown}
		/>
		<button class="work-title-button" type="button" disabled={edit.saving} onclick={() => void edit.save(onSave)}>{t().workTitleSave}</button>
		<button class="work-title-button" type="button" disabled={edit.saving} onclick={() => edit.close()}>{t().workTitleCancel}</button>
		{#if error}<span class="work-title-error" role="alert">{error}</span>{/if}
	</div>
{/if}
{#if shown && (!edit.workId || forPrevious)}
	<div class="work-title-line">
		<span class="work-title-label">{t().workTitleLabel}</span>
		{#if canEdit && !forPrevious}
			<button class="work-title-text editable" type="button" title={`${shown} — ${t().workTitleEdit}`} disabled={locked} onclick={open}>{shown}</button>
		{:else}
			<span class="work-title-text" title={shown}>{shown}</span>
		{/if}
	</div>
{:else if canEdit && workId && !edit.workId}
	<div class="work-title-line">
		<button class="work-title-add" type="button" disabled={locked} onclick={open}>{t().workTitleAdd}</button>
	</div>
{/if}

<style>
	.work-title-line { display: flex; align-items: baseline; gap: 10px; flex-shrink: 0; padding: 6px 16px 6px 32px; border-bottom: 1px solid var(--border); background: var(--bg); min-width: 0; }
	.work-title-line.editing { align-items: center; }
	.work-title-label { flex: 0 0 auto; color: var(--fg3); font-size: var(--ui-font-size-11); line-height: 1.5; }
	.work-title-of { flex: 0 1 auto; max-width: 30%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fg2); font-size: var(--ui-font-size-12); }
	.work-title-text { flex: 1 1 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fg); font-size: var(--ui-font-size-14); font-weight: 600; line-height: 1.5; text-align: left; }
	button.work-title-text { padding: 0; border: 0; background: none; cursor: text; font: inherit; font-size: var(--ui-font-size-14); font-weight: 600; }
	button.work-title-text:hover:not(:disabled) { text-decoration: underline; text-decoration-color: var(--border2); }
	.work-title-add { padding: 0; border: 0; background: none; color: var(--fg3); font-size: var(--ui-font-size-12); line-height: 1.5; cursor: pointer; }
	.work-title-add:hover:not(:disabled) { color: var(--fg2); text-decoration: underline; }
	.work-title-input { flex: 1 1 0; min-width: 0; padding: 2px 6px; border: 1px solid var(--border2); border-radius: 4px; background: var(--bg); color: var(--fg); font-size: var(--ui-font-size-13); }
	.work-title-input[aria-invalid='true'] { border-color: var(--danger, #c33); }
	.work-title-button { flex: 0 0 auto; padding: 2px 8px; border: 1px solid var(--border2); border-radius: 4px; background: var(--bg2, var(--bg)); color: var(--fg2); font-size: var(--ui-font-size-12); cursor: pointer; }
	.work-title-error { flex: 0 0 auto; color: var(--danger, #c33); font-size: var(--ui-font-size-11); }
</style>
