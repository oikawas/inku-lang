<script lang="ts">
	import Tooltip from './Tooltip.svelte';
	import type { TooltipPlacement } from '$lib/tooltipShift';

	type Props = { text: string; placement?: TooltipPlacement };
	let { text, placement = 'bottom-right' }: Props = $props();
</script>

<!-- One mark for a further explanation: the pointer, the keyboard's focus and a
     press all show it, also when the tooltips are off, since the words are nowhere
     else on the page. Kept outside a <label>, whose press would go to its input. -->
<Tooltip {text} {placement} wide explains>
	<button type="button" class="info-mark" aria-label={text}>i</button>
</Tooltip>

<style>
	.info-mark {
		position: relative;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex: 0 0 auto;
		width: 15px;
		height: 15px;
		padding: 0;
		border: 1px solid var(--border2);
		border-radius: 50%;
		background: transparent;
		color: var(--fg3);
		font-family: inherit;
		font-size: var(--ui-font-size-10);
		font-weight: 600;
		line-height: 1;
		cursor: help;
	}
	/* The mark is small; what can be pressed is 24px. */
	.info-mark::after { content: ''; position: absolute; inset: -5px; }
	.info-mark:hover, .info-mark:focus-visible { color: var(--fg); border-color: var(--fg2); }
</style>
