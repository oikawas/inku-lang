<script lang="ts">
	// The work's title over the thesis line (2026-11-28). A title is optional:
	// a work the author may edit shows "Add a title" when it has none, and one
	// they may not shows no line. Pressing it opens one line; Enter saves,
	// Escape cancels, and saving it empty removes the title.
	import { t } from '$lib/i18n/index.svelte';
	import { HistoryMutationError } from '$lib/features/history/mutations';
	import { titleError, MAX_WORK_TITLE_CHARS } from './title';

	let {
		workId,
		title,
		canEdit,
		locked = false,
		onSave
	}: {
		workId: string | null;
		title: string | null | undefined;
		canEdit: boolean;
		locked?: boolean;
		onSave: (workId: string, title: string) => Promise<string | null>;
	} = $props();

	let editing = $state(false);
	let draft = $state('');
	let saving = $state(false);
	let error = $state<string | null>(null);
	// What this line saved, until the work on screen changes: the run's result
	// may not carry it back.
	let saved = $state<{ id: string; title: string | null } | null>(null);
	let input = $state<HTMLInputElement | null>(null);

	const shown = $derived(saved && saved.id === workId ? saved.title : (title ?? null));

	$effect(() => {
		void workId;
		editing = false;
		error = null;
	});

	function open() {
		if (!canEdit || locked || !workId) return;
		draft = shown ?? '';
		error = null;
		editing = true;
		queueMicrotask(() => input?.focus());
	}

	async function save() {
		if (!workId || saving) return;
		const local = titleError(draft);
		if (local) {
			error = local === 'too_long' ? t().workTitleTooLong : t().workTitleOneLine;
			return;
		}
		saving = true;
		try {
			const id = workId;
			const result = await onSave(id, draft);
			saved = { id, title: result };
			if (workId === id) editing = false;
		} catch (failure) {
			const detail = failure instanceof HistoryMutationError ? failure.detail : null;
			error = detail === 'title_too_long' ? t().workTitleTooLong
				: detail === 'title_control_character' ? t().workTitleOneLine
				: t().workTitleFailed;
		} finally {
			saving = false;
		}
	}

	function keydown(event: KeyboardEvent) {
		if (event.isComposing) return;
		if (event.key === 'Enter') {
			event.preventDefault();
			void save();
		} else if (event.key === 'Escape') {
			event.preventDefault();
			editing = false;
			error = null;
		}
	}
</script>

{#if editing}
	<div class="work-title-line editing">
		<span class="work-title-label">{t().workTitleLabel}</span>
		<input
			bind:this={input}
			bind:value={draft}
			class="work-title-input"
			type="text"
			maxlength={MAX_WORK_TITLE_CHARS + 20}
			placeholder={t().workTitlePlaceholder}
			aria-label={t().workTitleLabel}
			aria-invalid={error ? 'true' : undefined}
			disabled={saving}
			onkeydown={keydown}
		/>
		<button class="work-title-button" type="button" disabled={saving} onclick={() => void save()}>{t().workTitleSave}</button>
		<button class="work-title-button" type="button" disabled={saving} onclick={() => { editing = false; error = null; }}>{t().workTitleCancel}</button>
		{#if error}<span class="work-title-error" role="alert">{error}</span>{/if}
	</div>
{:else if shown}
	<div class="work-title-line">
		<span class="work-title-label">{t().workTitleLabel}</span>
		{#if canEdit}
			<button class="work-title-text editable" type="button" title={`${shown} — ${t().workTitleEdit}`} disabled={locked} onclick={open}>{shown}</button>
		{:else}
			<span class="work-title-text" title={shown}>{shown}</span>
		{/if}
	</div>
{:else if canEdit && workId}
	<div class="work-title-line">
		<button class="work-title-add" type="button" disabled={locked} onclick={open}>{t().workTitleAdd}</button>
	</div>
{/if}

<style>
	.work-title-line { display: flex; align-items: baseline; gap: 10px; flex-shrink: 0; padding: 6px 16px 6px 32px; border-bottom: 1px solid var(--border); background: var(--bg); min-width: 0; }
	.work-title-line.editing { align-items: center; }
	.work-title-label { flex: 0 0 auto; color: var(--fg3); font-size: var(--ui-font-size-11); line-height: 1.5; }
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
