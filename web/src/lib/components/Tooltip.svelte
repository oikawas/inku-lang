<script lang="ts">
	import { tooltipShiftX, visibleSpan } from '$lib/tooltipShift';

	type Props = {
		text: string;
		placement?: 'top' | 'bottom' | 'left' | 'right' | 'bottom-left' | 'bottom-right' | 'top-left' | 'top-right';
		wide?: boolean;
		disabled?: boolean;
		children: import('svelte').Snippet;
	};

	let { text, placement = 'top', wide = false, disabled = false, children }: Props = $props();

	let wrapEl: HTMLSpanElement | undefined = $state();
	let bubbleEl: HTMLSpanElement | undefined = $state();
	let shiftX = $state(0);
	let shown = false;

	// A bubble above or below its control can run past the edge of a scrolling
	// or clipping box (a library card at the end of a row). When it is shown,
	// slide it sideways just enough to stay inside; the arrow stays on the
	// control. A bubble that already fits is not moved.
	function fit() {
		if (!bubbleEl || placement === 'left' || placement === 'right') return;
		const rect = bubbleEl.getBoundingClientRect();
		const bubble = { left: rect.left - shiftX, right: rect.right - shiftX };
		shiftX = tooltipShiftX(bubble, visibleSpan(bubbleEl));
	}

	$effect(() => {
		const wrap = wrapEl;
		if (!wrap) return;
		const show = () => { shown = true; fit(); };
		const hide = () => { shown = false; };
		wrap.addEventListener('pointerenter', show);
		wrap.addEventListener('focusin', show);
		wrap.addEventListener('pointerleave', hide);
		wrap.addEventListener('focusout', hide);
		return () => {
			wrap.removeEventListener('pointerenter', show);
			wrap.removeEventListener('focusin', show);
			wrap.removeEventListener('pointerleave', hide);
			wrap.removeEventListener('focusout', hide);
		};
	});

	// The text can change while shown ("Copied"); fit the new width.
	$effect(() => {
		void text;
		if (shown) requestAnimationFrame(fit);
	});
</script>

<span class="tooltip-wrap" class:disabled bind:this={wrapEl}>
	{@render children()}
	<span
		bind:this={bubbleEl}
		style:--tooltip-shift-x={shiftX ? `${shiftX}px` : null}
		class="tooltip-bubble"
		class:bottom={placement === 'bottom'}
		class:left={placement === 'left'}
		class:right={placement === 'right'}
		class:bottom-left={placement === 'bottom-left'}
		class:bottom-right={placement === 'bottom-right'}
		class:top-left={placement === 'top-left'}
		class:top-right={placement === 'top-right'}
		class:wide
		role="tooltip"
	>{text}</span>
</span>

<style>
	.tooltip-wrap {
		position: relative;
		display: inline-flex;
		align-items: center;
		min-width: 0;
	}
	/* Shown for the pointer on hover and for the keyboard on :focus-visible.
	   Not :focus-within: a clicked button keeps focus, so its bubble stayed up
	   after the pointer had left, drawn over whatever the click opened -- the
	   user menu, a confirmation, the heading of the tab it switched to. */
	.tooltip-wrap:hover,
	.tooltip-wrap:has(:focus-visible) {
		z-index: 1010;
	}
	.tooltip-wrap.disabled {
		z-index: auto;
	}
	.tooltip-bubble {
		position: absolute;
		left: 50%;
		bottom: calc(100% + 8px);
		z-index: 900;
		max-width: min(260px, calc(100vw - 32px));
		width: max-content;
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
		opacity: 0;
		pointer-events: none;
		transform: translate(-50%, 2px);
		transition: opacity 0.12s ease, transform 0.12s ease;
		/* Set only when the bubble would be clipped at a side; see fit(). */
		translate: var(--tooltip-shift-x, 0px) 0;
	}
	.tooltip-bubble.wide {
		max-width: min(440px, calc(100vw - 48px));
		white-space: pre-line;
	}
	.tooltip-bubble::after {
		content: "";
		position: absolute;
		left: 50%;
		top: 100%;
		border: 5px solid transparent;
		border-top-color: var(--tooltip-bg);
		transform: translateX(-50%);
		/* Undo the bubble's shift so the arrow still points at the control. */
		translate: calc(-1 * var(--tooltip-shift-x, 0px)) 0;
	}

	.tooltip-bubble.bottom {
		bottom: auto;
		top: calc(100% + 8px);
		transform: translate(-50%, -2px);
	}
	.tooltip-bubble.bottom::after {
		top: auto;
		bottom: 100%;
		border-top-color: transparent;
		border-bottom-color: var(--tooltip-bg);
	}

	.tooltip-bubble.left {
		bottom: auto;
		left: auto;
		right: calc(100% + 8px);
		top: 50%;
		transform: translate(-2px, -50%);
	}
	.tooltip-bubble.left::after {
		top: 50%;
		left: 100%;
		bottom: auto;
		border-top-color: transparent;
		border-left-color: var(--tooltip-bg);
		transform: translateY(-50%);
	}

	.tooltip-bubble.right {
		bottom: auto;
		left: calc(100% + 8px);
		top: 50%;
		transform: translate(2px, -50%);
	}
	.tooltip-bubble.right::after {
		top: 50%;
		right: 100%;
		left: auto;
		bottom: auto;
		border-top-color: transparent;
		border-right-color: var(--tooltip-bg);
		transform: translateY(-50%);
	}

	/* bottom-left placement */
	.tooltip-bubble.bottom-left {
		bottom: auto;
		left: auto;
		right: 0;
		top: calc(100% + 8px);
		transform: translate(0, -2px);
	}
	.tooltip-bubble.bottom-left::after {
		top: auto;
		bottom: 100%;
		left: auto;
		right: 12px;
		border-top-color: transparent;
		border-bottom-color: var(--tooltip-bg);
		transform: none;
	}

	/* bottom-right placement */
	.tooltip-bubble.bottom-right {
		bottom: auto;
		left: 0;
		right: auto;
		top: calc(100% + 8px);
		transform: translate(0, -2px);
	}
	.tooltip-bubble.bottom-right::after {
		top: auto;
		bottom: 100%;
		left: 12px;
		right: auto;
		border-top-color: transparent;
		border-bottom-color: var(--tooltip-bg);
		transform: none;
	}

	/* top-left placement */
	.tooltip-bubble.top-left {
		bottom: calc(100% + 8px);
		left: auto;
		right: 0;
		top: auto;
		transform: translate(0, 2px);
	}
	.tooltip-bubble.top-left::after {
		top: 100%;
		bottom: auto;
		left: auto;
		right: 12px;
		border-bottom-color: transparent;
		border-top-color: var(--tooltip-bg);
		transform: none;
	}

	/* top-right placement */
	.tooltip-bubble.top-right {
		bottom: calc(100% + 8px);
		left: 0;
		right: auto;
		top: auto;
		transform: translate(0, 2px);
	}
	.tooltip-bubble.top-right::after {
		top: 100%;
		bottom: auto;
		left: 12px;
		right: auto;
		border-bottom-color: transparent;
		border-top-color: var(--tooltip-bg);
		transform: none;
	}

	.tooltip-wrap:hover .tooltip-bubble,
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble {
		opacity: 1;
	}
	.tooltip-wrap.disabled .tooltip-bubble {
		opacity: 0;
		visibility: hidden;
	}
	.tooltip-wrap:hover .tooltip-bubble:not(.bottom):not(.left):not(.right):not(.bottom-left):not(.bottom-right):not(.top-left):not(.top-right),
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble:not(.bottom):not(.left):not(.right):not(.bottom-left):not(.bottom-right):not(.top-left):not(.top-right) {
		transform: translate(-50%, 0);
	}
	.tooltip-wrap:hover .tooltip-bubble.bottom,
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble.bottom {
		transform: translate(-50%, 0);
	}
	.tooltip-wrap:hover .tooltip-bubble.left,
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble.left {
		transform: translate(0, -50%);
	}
	.tooltip-wrap:hover .tooltip-bubble.right,
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble.right {
		transform: translate(0, -50%);
	}
	.tooltip-wrap:hover .tooltip-bubble.bottom-left,
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble.bottom-left,
	.tooltip-wrap:hover .tooltip-bubble.bottom-right,
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble.bottom-right,
	.tooltip-wrap:hover .tooltip-bubble.top-left,
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble.top-left,
	.tooltip-wrap:hover .tooltip-bubble.top-right,
	.tooltip-wrap:has(:focus-visible) .tooltip-bubble.top-right {
		transform: translate(0, 0);
	}
</style>
