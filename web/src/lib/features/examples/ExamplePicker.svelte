<script lang="ts">
	// The list the Examples button opens. Choosing a text starts a new work with it
	// in the description box; nothing is drawn. Two languages, the screen's first.
	import { onDestroy, onMount } from 'svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { exampleLanguages, type ExampleLanguage, type ExampleTextsController } from './examples.svelte';

	type Props = {
		examples: ExampleTextsController;
		onChoose: (text: string) => void;
		onEdit: () => void;
		onClose: () => void;
	};
	let { examples, onChoose, onEdit, onClose }: Props = $props();
	const languages = $derived(exampleLanguages(t().code));
	let chosen = $state<ExampleLanguage | null>(null);
	const language = $derived(chosen ?? languages[0]);
	const texts = $derived(examples.saved?.[language] ?? null);
	let dialogEl = $state<HTMLDialogElement | null>(null);
	let opener: HTMLElement | null = null;

	onMount(() => {
		opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
		dialogEl?.showModal();
		void examples.load();
	});
	onDestroy(() => {
		dialogEl?.close();
		if (opener?.isConnected) opener.focus();
	});
</script>

<dialog bind:this={dialogEl} class="example-picker" aria-labelledby="example-picker-title"
	oncancel={(event) => { event.preventDefault(); onClose(); }}
	onclose={onClose}
	onclick={(event) => { if (event.target === dialogEl) onClose(); }}
	onkeydown={(event) => event.stopPropagation()}>
	<div class="example-picker-frame">
		<header>
			<div>
				<h2 id="example-picker-title"><InkuIcon name="btn-examples" heading />{t().examplesTitle}</h2>
				<p>{t().examplesPickerHint}</p>
			</div>
			<button type="button" class="close-btn" aria-label={t().closeLabel} onclick={onClose}><InkuIcon name="btn-close" /></button>
		</header>
		<div class="example-languages" role="group" aria-label={t().examplesLanguageLabel}>
			{#each languages as code (code)}
				<button type="button" aria-pressed={language === code} class:active={language === code} onclick={() => (chosen = code)}>{code === 'ja' ? t().historyLanguageJapanese : t().historyLanguageEnglish}</button>
			{/each}
		</div>
		{#key language}
		<div class="example-texts" lang={language}>
			{#if texts?.length}
				<ul>
					{#each texts as text, index (index)}
						<li><button type="button" class="example-text" onclick={() => onChoose(text)}>{text}</button></li>
					{/each}
				</ul>
			{:else if texts}
				<p class="example-note" lang={t().code}>{t().examplesEmpty}</p>
			{:else if examples.loadFailed}
				<p class="example-note" lang={t().code} role="alert">{t().examplesLoadFailed}</p>
				<button type="button" class="ghost-btn has-icon" lang={t().code} onclick={() => void examples.load()}><InkuIcon name="btn-refresh" />{t().examplesLoadAgain}</button>
			{:else}
				<p class="example-note" lang={t().code}>{t().settingsLoading}</p>
			{/if}
		</div>
		{/key}
		<footer>
			<button type="button" class="ghost-btn has-icon" onclick={onEdit}><InkuIcon name="btn-change" />{t().examplesEdit}</button>
		</footer>
	</div>
</dialog>

<style>
	.example-picker::backdrop { background: #0009; }
	.example-picker { box-sizing: border-box; width: min(680px, 96vw); max-height: 86vh; margin: auto; padding: 0; overflow: hidden; border: 1px solid var(--border2); border-radius: 12px; background: var(--panel); color: var(--fg); box-shadow: 0 24px 80px #000a; }
	.example-picker-frame { display: flex; flex-direction: column; max-height: calc(86vh - 2px); }
	header { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; padding: 18px 20px 14px; }
	h2 { display: flex; align-items: center; gap: 8px; margin: 0; font-size: var(--ui-font-size-18); line-height: 1.35; font-weight: 600; }
	header p { margin: 5px 0 0; color: var(--fg2); font-size: var(--ui-font-size-13); line-height: 1.6; }
	.example-languages { display: flex; gap: 4px; padding: 0 20px; border-bottom: 1px solid var(--border); }
	.example-languages button { min-height: 36px; padding: 6px 14px; border: 0; border-bottom: 2px solid transparent; background: none; color: var(--fg2); font: inherit; font-size: var(--ui-font-size-14); cursor: pointer; }
	.example-languages button:hover { color: var(--fg); }
	.example-languages button.active { border-bottom-color: var(--accent); color: var(--fg); font-weight: 600; }
	.example-texts { min-height: 0; overflow-y: auto; overscroll-behavior: contain; padding: 12px 20px; }
	ul { display: flex; flex-direction: column; gap: 8px; margin: 0; padding: 0; list-style: none; }
	.example-text { display: block; width: 100%; padding: 10px 12px; border: 1px solid var(--border); border-radius: var(--r); background: var(--panel); color: var(--fg); font: inherit; font-size: var(--ui-font-size-14); line-height: 1.65; text-align: start; white-space: pre-wrap; overflow-wrap: anywhere; cursor: pointer; }
	.example-text:hover { border-color: var(--border2); background: var(--bg2); }
	button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
	.example-note { margin: 8px 0 12px; color: var(--fg2); font-size: var(--ui-font-size-13); line-height: 1.6; }
	footer { display: flex; justify-content: flex-end; padding: 12px 20px; border-top: 1px solid var(--border); }
</style>
