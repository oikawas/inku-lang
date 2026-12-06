<script lang="ts">
	// The status line's label icon (the author, 2026-12-06): one glyph in place
	// of the written label. The written label is never dropped: it is the
	// glyph's name for hover (title) and for a screen reader (aria-label), and
	// the glyph itself is hidden from assistive technology so it is not read
	// twice. Two measures (the author, 2026-12-06): the glyph is lifted by 0.09em
	// of the value's own font size (1px at 11px) because the centre of the line
	// box sits below the centre of the letters, which put the glyph's foot under
	// the baseline; and it is sized in calc(14px * --ui-text-scale), so it grows
	// with the text setting. The created clock alone is lifted a further 0.06em
	// (0.15em in all, about 1.65px at 11px): its circle is larger and its hands
	// point down-right, so against the flat-bottomed digits it looked low.
	// translate does not touch the flex flow. The label arrives from the caller, so the model icon keeps the
	// picture tab's "Image model" and the size and created labels stay localized.
	export type StatusLineIconName =
		| 'canvas_aspect' | 'models' | 'catalog' | 'route' | 'sketch'
		| 'composition' | 'wild' | 'svg_size' | 'created';
	let { name, label }: { name: StatusLineIconName; label: string } = $props();
</script>

<span class="render-meta-label render-meta-icon" class:render-meta-icon-created={name === 'created'} role="img" aria-label={label} title={label}>
	<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
		{#if name === 'canvas_aspect'}
			<rect x="3" y="4.5" width="18" height="15" rx="2" /><path d="M7 10.5V8.5h2M17 13.5v2h-2" />
		{:else if name === 'models'}
			<path d="M12 4.5v15" opacity="0.55" /><path d="M12 5.2a3.3 3.3 0 0 0-5.8 1.9 3.1 3.1 0 0 0-1.9 4.9 3.2 3.2 0 0 0 1.5 5.4A3.2 3.2 0 0 0 12 18.8" /><path d="M12 5.2a3.3 3.3 0 0 1 5.8 1.9 3.1 3.1 0 0 1 1.9 4.9 3.2 3.2 0 0 1-1.5 5.4A3.2 3.2 0 0 1 12 18.8" /><path d="M8.5 9.5c.8.6 1.8.6 2.5 0M15.5 9.5c-.8.6-1.8.6-2.5 0M8.2 14.2c1-.5 2-.2 2.8.5M15.8 14.2c-1-.5-2-.2-2.8.5" opacity="0.7" />
		{:else if name === 'catalog'}
			<path d="M12 3.5a8.5 8.5 0 1 0 0 17h1.4a2.1 2.1 0 0 0 1.6-3.5 1.8 1.8 0 0 1 1.4-3h1.6a2.5 2.5 0 0 0 2.5-2.5A8 8 0 0 0 12 3.5Z" /><circle cx="8" cy="10.5" r="1.15" fill="currentColor" stroke="none" /><circle cx="11.5" cy="7.5" r="1.15" fill="currentColor" stroke="none" /><circle cx="15.5" cy="9" r="1.15" fill="currentColor" stroke="none" /><circle cx="8.5" cy="14.8" r="1.15" fill="currentColor" stroke="none" />
		{:else if name === 'route'}
			<path d="M12 3.5l6.5 7.5-3.2 8.5H8.7L5.5 11Z" /><path d="M12 3.5v8.2" /><circle cx="12" cy="13.2" r="1.5" /><path d="M7.5 20.5h9" />
		{:else if name === 'sketch'}
			<path d="M3.5 7.5V5a1.5 1.5 0 0 1 1.5-1.5h2.5M20.5 7.5V5A1.5 1.5 0 0 0 19 3.5h-2.5M3.5 16.5V19A1.5 1.5 0 0 0 5 20.5h2.5M20.5 16.5V19a1.5 1.5 0 0 1-1.5 1.5h-2.5" /><path d="M5.5 12c1.8-2.8 4.1-4.2 6.5-4.2s4.7 1.4 6.5 4.2c-1.8 2.8-4.1 4.2-6.5 4.2s-4.7-1.4-6.5-4.2Z" /><circle cx="12" cy="12" r="1.8" />
		{:else if name === 'composition'}
			<rect x="3.5" y="4.5" width="17" height="15" rx="2" /><path d="M13.5 4.5v15M13.5 13h7" opacity="0.5" /><path d="M3.5 19.5A10 10 0 0 1 13.5 9.5a6.5 6.5 0 0 1 6.5 6.5a3.5 3.5 0 0 1-3.5 3.5a2 2 0 0 1-2-2" />
		{:else if name === 'wild'}
			<path d="M3.5 16.5c2.2-6 5.2-8.5 7.5-4.5s4.8 4.8 9.5-5.5" stroke-width="2.1" /><circle cx="6.5" cy="6.8" r="1.25" fill="currentColor" stroke="none" /><circle cx="18.8" cy="16.2" r="1.45" fill="currentColor" stroke="none" /><circle cx="15.5" cy="18.8" r="0.95" fill="currentColor" stroke="none" />
		{:else if name === 'svg_size'}
			<path d="M6 3.5h8l4.5 4.5v12.5a1.5 1.5 0 0 1-1.5 1.5H6a1.5 1.5 0 0 1-1.5-1.5V5A1.5 1.5 0 0 1 6 3.5Z" /><path d="M14 3.5V8h4.5" /><path d="M8.5 13h7M8.5 16.5h4.5" />
		{:else if name === 'created'}
			<circle cx="12" cy="12" r="8.5" /><path d="M12 7.5v4.8l3.2 1.8" />
		{/if}
	</svg>
</span>

<style>
	/* Quiet by default; the value beside it carries the state in words, so the
	   colour never has to. Halfway between the value's fg2 and fg3, because fg3 alone
	   is 2.65:1 in the light theme and a figure needs 3:1. Theme tokens only. */
	.render-meta-icon {
		display: inline-flex;
		align-items: center;
		flex: 0 0 auto;
		align-self: center;
		/* The same size as the value beside it, so that em means the same thing. */
		font-size: var(--ui-font-size-11);
		translate: 0 -0.09em;
		color: color-mix(in srgb, var(--fg2) 50%, var(--fg3));
	}
	/* Replaces the shared 0.09em; it does not add to it. */
	.render-meta-icon.render-meta-icon-created { translate: 0 -0.15em; }
	.render-meta-icon svg { display: block; width: calc(14px * var(--ui-text-scale)); height: calc(14px * var(--ui-text-scale)); }
</style>
