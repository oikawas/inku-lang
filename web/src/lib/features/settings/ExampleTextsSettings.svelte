<script lang="ts">
	// The account's example descriptions: rewritten, added, removed and put in
	// order here, and kept only when Save is pressed.
	import { tick, untrack } from 'svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { exampleLanguages, type ExampleLanguage, type ExampleTextsController } from '$lib/features/examples/examples.svelte';
	import './export-settings.css';

	let { examples }: { examples: ExampleTextsController } = $props();
	const languages = $derived(exampleLanguages(t().code));
	let chosen = $state<ExampleLanguage | null>(null);
	const language = $derived(chosen ?? languages[0]);
	const rows = $derived(examples.rows?.[language] ?? []);
	const languageName = (code: ExampleLanguage) => code === 'ja' ? t().historyLanguageJapanese : t().historyLanguageEnglish;
	let listEl = $state<HTMLOListElement | null>(null);
	let tabsEl = $state<HTMLElement | null>(null);
	let saveRowEl = $state<HTMLElement | null>(null);

	$effect(() => {
		if (examples.saved && !examples.rows) untrack(() => examples.startEditing());
	});

	const rowPart = (id: number, part: string) => listEl?.querySelector<HTMLElement>(`[data-example="${id}"] ${part}`);
	async function add(): Promise<void> {
		const id = examples.add(language);
		await tick();
		if (id !== null) rowPart(id, 'textarea')?.focus();
	}
	/** The button pressed keeps the focus where its row goes; at an end the other one takes it. */
	async function move(id: number, step: -1 | 1): Promise<void> {
		examples.move(language, id, step);
		await tick();
		const pressed = rowPart(id, step < 0 ? '.example-up' : '.example-down');
		(pressed?.matches(':disabled') ? rowPart(id, step < 0 ? '.example-down' : '.example-up') : pressed)?.focus();
	}
	/** A button that switches itself off drops the focus out of the window: Save takes it, or the open language. */
	async function keepFocus(run: () => void | Promise<void>): Promise<void> {
		await run();
		await tick();
		// The browser lets go of a disabled button only later.
		const held = document.activeElement;
		if (held && held !== document.body && !held.matches(':disabled')) return;
		const save = saveRowEl?.querySelector<HTMLButtonElement>('button:enabled');
		(save ?? tabsEl?.querySelector<HTMLButtonElement>('[aria-pressed="true"]'))?.focus({ preventScroll: true });
	}
	async function remove(id: number): Promise<void> {
		const at = rows.findIndex((row) => row.id === id);
		examples.remove(language, id);
		await tick();
		const next = rows[Math.min(at, rows.length - 1)];
		(next ? rowPart(next.id, 'textarea') : document.querySelector<HTMLElement>('.example-add'))?.focus();
	}
</script>

<nav class="export-section-tabs" bind:this={tabsEl} aria-label={t().examplesLanguageLabel}>
	{#each languages as code (code)}
		<button type="button" aria-pressed={language === code} class:active={language === code} onclick={() => (chosen = code)}>{languageName(code)}{examples.changed(code) ? ` (${t().settingsExportTemplateUnsaved})` : ''}</button>
	{/each}
</nav>

{#if examples.rows}
	<div class="popover-group">
		<div class="popover-group-label">{t().examplesListLabel(languageName(language), rows.length, examples.limits.count)}</div>
		<div class="db-test-result">{t().examplesSettingsNote}</div>
		<ol class="example-rows" bind:this={listEl}>
			{#each rows as row, index (row.id)}
				<li data-example={row.id}>
					<div class="example-row-text">
						<textarea rows="3" lang={language} spellcheck="false" disabled={examples.saving} aria-label={t().examplesTextLabel(index + 1)}
							aria-invalid={examples.tooLong(row)} bind:value={row.text}></textarea>
						{#if examples.tooLong(row)}<div class="error-text" role="alert">{t().examplesTooLong(examples.limits.text)}</div>{/if}
					</div>
					<div class="example-row-actions">
						<Tooltip text={t().examplesMoveUp(index + 1)}><button type="button" class="ghost-btn example-up" disabled={index === 0 || examples.saving} aria-label={t().examplesMoveUp(index + 1)} onclick={() => void move(row.id, -1)}><InkuIcon name="nav-arrow-left" /></button></Tooltip>
						<Tooltip text={t().examplesMoveDown(index + 1)}><button type="button" class="ghost-btn example-down" disabled={index === rows.length - 1 || examples.saving} aria-label={t().examplesMoveDown(index + 1)} onclick={() => void move(row.id, 1)}><InkuIcon name="nav-arrow-right" /></button></Tooltip>
						<button type="button" class="ghost-btn" disabled={examples.saving} aria-label={t().examplesRemove(index + 1)} onclick={() => void remove(row.id)}>{t().settingsExportTemplateDelete}</button>
					</div>
				</li>
			{/each}
		</ol>
		{#if rows.length === 0}<div class="inline-message">{t().examplesNone}</div>{/if}
		<div class="settings-inline-actions">
			<button type="button" class="ghost-btn example-add" disabled={rows.length >= examples.limits.count || examples.saving} onclick={() => void add()}>{t().examplesAdd}</button>
			<button type="button" class="ghost-btn" disabled={examples.isFirst(language) || examples.saving} onclick={() => void keepFocus(() => examples.putBack(language))}>{t().examplesPutBack(languageName(language))}</button>
		</div>
	</div>
	<div class="settings-inline-actions example-save" bind:this={saveRowEl}>
		<button type="button" class="ghost-btn primary-inline has-icon" disabled={!examples.canSave} onclick={() => void keepFocus(() => examples.save())}><InkuIcon name="btn-save" />{t().settingsExportTemplateSave}</button>
		<button type="button" class="ghost-btn" disabled={!examples.dirty || examples.saving} onclick={() => void keepFocus(() => examples.discard())}>{t().settingsExportTemplateReset}</button>
		{#if examples.saveError}<div class="inline-message error-text" role="alert">{t().examplesSaveFailed} {examples.saveError}</div>{/if}
		<div role="status">{#if !examples.saveError && examples.dirty}<div class="inline-message">{t().examplesUnsaved}</div>{:else if examples.justSaved}<div class="inline-message">{t().examplesSaved}</div>{/if}</div>
	</div>
{:else if examples.loadFailed}
	<div class="inline-message" role="alert">{t().examplesLoadFailed}</div>
	<div class="settings-inline-actions">
		<button type="button" class="ghost-btn has-icon" onclick={() => void examples.load()}><InkuIcon name="btn-refresh" />{t().examplesLoadAgain}</button>
	</div>
{:else}
	<div class="inline-message">{t().examplesLoading}</div>
{/if}

<style>
	.example-rows { display: flex; flex-direction: column; margin: 12px 0; padding: 0; list-style: none; counter-reset: example; }
	.example-rows li { display: grid; grid-template-columns: 22px minmax(0, 1fr) auto; gap: 10px; align-items: start; padding: 10px 0; border-top: 1px solid var(--border); counter-increment: example; }
	.example-rows li::before { content: counter(example); padding-top: 7px; color: var(--fg2); font-size: var(--ui-font-size-12); text-align: end; font-variant-numeric: tabular-nums; }
	textarea { display: block; width: 100%; padding: 7px 9px; border: 1px solid var(--border2); border-radius: var(--r); background: var(--panel); color: var(--fg); font: inherit; font-size: var(--ui-font-size-14); line-height: 1.6; field-sizing: content; resize: vertical; }
	textarea[aria-invalid='true'] { border-color: var(--danger); }
	.example-row-actions { display: flex; align-items: center; gap: 4px; }
	/* Ten texts are taller than the page: Save stays in sight, and says when there is something to save. */
	.example-save { position: sticky; bottom: -28px; z-index: 1; margin-bottom: -28px; padding: 12px 0; border-top: 1px solid var(--border); background: var(--panel2); }
	/* The sideways arrows of the icon table, turned. */
	.example-up :global(.inku-icon), .example-down :global(.inku-icon) { rotate: 90deg; }
	@media (max-width: 680px) {
		.example-save { bottom: -16px; margin-bottom: -16px; }
		.example-rows li { grid-template-columns: 22px minmax(0, 1fr); }
		.example-row-actions { grid-column: 2; }
	}
</style>
