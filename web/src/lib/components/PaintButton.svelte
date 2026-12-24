<script lang="ts">
	import InkuIcon from './InkuIcon.svelte';
	type Props = {
		disabled?: boolean;
		/** A lesser choice beside the main one: the frame alone. */
		outline?: boolean;
		onclick: () => void | Promise<void>;
		children: import('svelte').Snippet;
	};

	let { disabled = false, outline = false, onclick, children }: Props = $props();
</script>

<button class="paint-btn block" class:outline {onclick} {disabled}>
	<InkuIcon name="btn-paint" />
	<span>{@render children()}</span>
</button>

<style>
	/* The words' line is 21px tall (line-height normal), and the centre of the
	   letters sits about 1.3px above its middle, so a centred icon looked 1.3px low
	   (measured on 5173, Build 1571, the author's 2026-12-06 icon pass). Lifted by
	   0.05em (0.7px at 14px), which follows the button's font size; snapping to the
	   pixel then makes it a whole 1px lift, 0.3px from the letters' centre (0.09em
	   snapped to 2px and left it 0.7px high). `top` rather than `translate`,
	   because snapToDevicePixel owns the svg's translate. */
	.paint-btn :global(.inku-icon) { position: relative; top: -0.05em; }
	.paint-btn {
		padding: 9px;
		font-size: var(--ui-font-size-14);
		font-weight: 500;
		background: var(--action-bg);
		color: var(--action-fg);
		border: none;
		border-radius: var(--r);
		letter-spacing: 0.08em;
		cursor: pointer;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		font-family: inherit;
		transition: background 0.15s;
	}
	.paint-btn.block {
		width: 100%;
		margin-top: 8px;
	}
	.paint-btn:hover:not(:disabled) { background: var(--action-hover); }
	.paint-btn.outline { border: 1px solid var(--border2); background: var(--panel); color: var(--fg); }
	.paint-btn.outline:hover:not(:disabled) { background: var(--bg2); }
	.paint-btn:disabled {
		background: var(--action-disabled-bg);
		color: var(--action-disabled-fg);
		cursor: not-allowed;
	}
</style>
