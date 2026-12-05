<script lang="ts">
	// The status badges of a model row, shared by the model chooser, the settings picker and
	// the published-model list in model administration (2026-12-05). Measured is a filled pill
	// in the accent colour with a check; Unmeasured is an unfilled pill with a dashed muted
	// border and an empty circle; Paid plan only is an amber outlined pill; End of life is a
	// danger outlined pill. All colours are theme tokens, so light and dark follow the theme.
	// The elements are <i>, so no row's span/em/small rule restyles them.
	import { modelStatusParts } from '$lib/modelMeta';
	import type { ModelOption } from '$lib/models';

	let { model, isJapanese }: { model: ModelOption; isJapanese: boolean } = $props();
	const parts = $derived(modelStatusParts(model, isJapanese));
	const MARK: Record<string, string> = { measured: '✓', unmeasured: '○', subscription: '◆', eol: '×' };
</script>

{#if parts.length > 0}
	<i class="model-badges">
		{#each parts as part (part.id)}
			<i class="model-badge" data-kind={part.id} class:blocking={part.blocking}><i class="badge-mark" aria-hidden="true">{MARK[part.id] ?? '·'}</i>{part.text}</i>
		{/each}
	</i>
{/if}

<style>
	.model-badges { display: flex; flex-wrap: wrap; gap: 4px; font-style: normal; }
	.model-badge {
		display: inline-flex; align-items: center; gap: 4px; box-sizing: border-box;
		min-height: 20px; padding: 0 8px; border-radius: 999px; border: 1px solid var(--border2);
		font-size: var(--ui-font-size-11); font-style: normal; font-weight: 600; line-height: 1.2; white-space: nowrap;
		background: transparent; color: var(--fg3);
	}
	.badge-mark { font-style: normal; font-size: 0.9em; line-height: 1; }
	.model-badge[data-kind='measured'] { color: var(--accent); background: var(--accent-light); border-color: var(--accent); }
	.model-badge[data-kind='unmeasured'] { color: var(--fg3); background: transparent; border-style: dashed; border-color: var(--border2); font-weight: 500; }
	.model-badge[data-kind='subscription'] { color: var(--ddl-token-unknown-fg); background: transparent; border-color: var(--ddl-token-unknown-border); }
	.model-badge.blocking { color: var(--danger); background: transparent; border-color: var(--danger); }
</style>
