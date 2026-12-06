<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import { descriptionFirstLine } from '$lib/historyDescriptionLine';

	let { text, className = '' }: { text: string; className?: string } = $props();
	let expanded = $state(false);
	let clipped = $state(false);
	// Folded, only the first line shows: the characters up to the first line break.
	const folded = $derived(descriptionFirstLine(text));
	// The first line is measured against the whole row, not against the room left
	// beside the "…" button, so showing the button cannot keep the line counted as clipped.
	function measure(row: HTMLElement, _line: string) {
		const update = () => {
			const line = row.querySelector<HTMLElement>('.history-description-line');
			if (line) clipped = line.scrollWidth > row.clientWidth + 1;
		};
		const observer = new ResizeObserver(update);
		observer.observe(row);
		update();
		return { update, destroy: () => observer.disconnect() };
	}
</script>

<div class:expanded class={`history-description ${className}`}>
	{#if expanded}
		<span class="history-description-text">{text}<button
			type="button"
			class="history-description-toggle"
			aria-expanded="true"
			title={t().historyDescriptionCollapseTitle}
			aria-label={t().historyDescriptionCollapseTitle}
			onclick={() => (expanded = false)}
		>▴</button></span>
	{:else}
		<span class="history-description-row" use:measure={folded.firstLine}>
			<span class="history-description-line">{folded.firstLine}</span>
			{#if clipped || folded.hasMoreLines}<button
				type="button"
				class="history-description-toggle"
				aria-expanded="false"
				title={t().historyDescriptionExpandTitle}
				aria-label={t().historyDescriptionExpandTitle}
				onclick={() => (expanded = true)}
			>…</button>{/if}
		</span>
	{/if}
</div>

<style>
	.history-description { min-width: 0; }
	/* Folded: one line cut by overflow (no text-overflow ellipsis, which cannot be
	   pressed); the pressable "…" sits right after the visible characters. */
	.history-description-row {
		display: flex;
		align-items: baseline;
		min-width: 0;
		max-width: 100%;
	}
	.history-description-line {
		flex: 0 1 auto;
		min-width: 0;
		overflow: hidden;
		white-space: pre;
	}
	.history-description-text {
		display: block;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.history-description-toggle {
		flex: none;
		margin: 0 0 0 2px;
		padding: 0 2px;
		border: 0;
		background: transparent;
		color: var(--accent);
		font: inherit;
		line-height: inherit;
		border-radius: var(--btn-sm-radius);
		cursor: pointer;
		vertical-align: baseline;
	}
	.history-description-toggle:hover { text-decoration: underline; }
	.history-description-toggle:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
