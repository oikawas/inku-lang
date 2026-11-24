<script lang="ts">
	import { captionParts, withHighlight } from '$lib/captionText';

	// `highlight` lights the words the thing pointed at quotes (step 1c).
	type Props = { text: string; vertical?: boolean; highlight?: { start: number; end: number } | null };
	let { text, vertical = false, highlight = null }: Props = $props();
	const parts = $derived(withHighlight(captionParts(text), highlight));
</script>

{#snippet formattedText()}{#each parts as part, index (index)}{#if part.kind !== 'text' || part.lit}<span class:note={part.kind === 'note'} class:upright={vertical && part.kind === 'batch'} class:lit={part.lit}>{part.text}</span>{:else}{part.text}{/if}{/each}{/snippet}

{#if !vertical}<span class="caption-measure" data-caption-measure aria-hidden="true">{@render formattedText()}</span>{/if}<span data-caption-text>{@render formattedText()}</span>

<style>
	.caption-measure { position: absolute; visibility: hidden; pointer-events: none; width: max-content; white-space: pre; }
	.note { color: rgba(255,253,248,0.62); }
	.upright { text-orientation: upright; }
	.lit { background: color-mix(in srgb, var(--accent) 28%, transparent); color: inherit; border-radius: 2px; }
</style>
