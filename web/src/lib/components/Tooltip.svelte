<script lang="ts">
	import { untrack } from 'svelte';
	import { tooltipLayer } from '$lib/tooltipLayer';
	import type { TooltipPlacement } from '$lib/tooltipShift';

	type Props = {
		text: string;
		placement?: TooltipPlacement;
		wide?: boolean;
		disabled?: boolean;
		/** The words are the whole of the control: a press keeps them open, and
		 * turning the tooltips off leaves them. */
		explains?: boolean;
		children: import('svelte').Snippet;
	};

	let { text, placement = 'top', wide = false, disabled = false, explains = false, children }: Props = $props();

	let wrapEl: HTMLSpanElement | undefined = $state();
	let bubbleEl: HTMLSpanElement | undefined = $state();
	let layer = $state.raw<ReturnType<typeof tooltipLayer>>();

	$effect(() => {
		if (!wrapEl || !bubbleEl) return;
		const made = tooltipLayer(wrapEl, bubbleEl, { placement: () => placement, enabled: () => !disabled, pressKeeps: () => explains });
		layer = made;
		return made.destroy;
	});

	// The text can change while the control is pointed at ("Copied").
	$effect(() => {
		void text;
		const shown = layer;
		untrack(() => shown?.textChanged());
	});

	$effect(() => {
		if (disabled) layer?.hide();
	});
</script>

<span class="tooltip-wrap" bind:this={wrapEl}>
	{@render children()}
	<span bind:this={bubbleEl} class="tooltip-bubble" class:wide class:explains popover="manual" role="tooltip">{text}</span>
</span>

<style>
	.tooltip-wrap {
		position: relative;
		display: inline-flex;
		align-items: center;
		min-width: 0;
	}
	/* Closed, the browser keeps it out of the page (a display set here would undo
	   that). Open, it is fixed to the window; tooltipLayer() writes left and top.
	   inset, margin, height and overflow undo the browser's own popover box. */
	.tooltip-bubble {
		position: fixed;
		inset: auto;
		margin: 0;
		box-sizing: border-box;
		width: max-content;
		max-width: min(260px, calc(100vw - 32px));
		height: auto;
		overflow: visible;
		padding: 6px 8px;
		border: 1px solid var(--tooltip-border);
		border-radius: var(--r);
		background: var(--tooltip-bg);
		color: var(--tooltip-fg);
		font-size: var(--ui-font-size-11);
		line-height: 1.45;
		font-weight: 400;
		letter-spacing: 0;
		text-align: left;
		white-space: normal;
		overflow-wrap: anywhere;
		box-shadow: var(--tooltip-shadow);
		pointer-events: none;
	}
	.tooltip-bubble.wide {
		max-width: min(440px, calc(100vw - 48px));
		white-space: pre-line;
	}
	.tooltip-bubble:popover-open { animation: tooltip-in 0.12s ease; }
	/* Against the page's rule for html[data-tooltips='off']. */
	.tooltip-bubble.explains:popover-open { display: block !important; }
	@keyframes tooltip-in { from { opacity: 0; } }

	/* The arrow stands on the edge facing the control, at the control's middle. */
	.tooltip-bubble::after {
		content: "";
		position: absolute;
		border: 5px solid transparent;
	}
	.tooltip-bubble:global([data-side='top'])::after { top: 100%; left: var(--tooltip-arrow); margin-left: -5px; border-top-color: var(--tooltip-bg); }
	.tooltip-bubble:global([data-side='bottom'])::after { bottom: 100%; left: var(--tooltip-arrow); margin-left: -5px; border-bottom-color: var(--tooltip-bg); }
	.tooltip-bubble:global([data-side='left'])::after { left: 100%; top: var(--tooltip-arrow); margin-top: -5px; border-left-color: var(--tooltip-bg); }
	.tooltip-bubble:global([data-side='right'])::after { right: 100%; top: var(--tooltip-arrow); margin-top: -5px; border-right-color: var(--tooltip-bg); }
</style>
