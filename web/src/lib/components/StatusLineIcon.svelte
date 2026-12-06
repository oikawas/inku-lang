<script lang="ts">
	// Why the glyph is snapped to the screen's pixels (the author, 2026-12-06):
	// the 16 x 16 shapes are drawn so that a 1x screen maps them one to one and
	// the lines do not blur, but where the row puts the svg has a fraction (the
	// line height, the em lift, the width of the words before it). snapToDevicePixel
	// measures that fraction and shifts only the svg by less than a device pixel.
	import { snapToDevicePixel } from '$lib/actions/snapToDevicePixel';
	// The status line's label icon (the author, 2026-12-06): one glyph in place
	// of the written label. The written label is never dropped: it is the
	// glyph's name for hover (title) and for a screen reader (aria-label), and
	// the glyph itself is hidden from assistive technology so it is not read
	// twice. Two measures (the author, 2026-12-06): the glyph is lifted by 0.09em
	// of the value's own font size (1px at 11px) because the centre of the line
	// box sits below the centre of the letters, which put the glyph's foot under
	// the baseline; and it is sized in calc(16px * --ui-text-scale), so it grows
	// with the text setting (exactly 16px at scale 1). The created clock alone is lifted a further 0.06em
	// (0.15em in all, about 1.65px at 11px): its circle is larger and its hands
	// point down-right, so against the flat-bottomed digits it looked low.
	// The glyphs are drawn on a 16 x 16 grid (viewBox 0 0 16 16, stroke-width 1.4,
	// round caps and joins, about 1.5 units of padding, centred on (8, 8)) so that a
	// 1x screen shows them without blur (the icon design data, 2026-12-06-r2).
	// The lift widths above were measured on the old 24 grid shapes; they are to be
	// measured again on the 16 grid.
	// translate does not touch the flex flow. The label arrives from the caller, so the model icon keeps the
	// picture tab's "Image model" and the size and created labels stay localized.
	export type StatusLineIconName =
		| 'canvas_aspect' | 'models' | 'catalog' | 'route' | 'sketch'
		| 'composition' | 'wild' | 'svg_size' | 'created';
	let { name, label }: { name: StatusLineIconName; label: string } = $props();
</script>

<span class="render-meta-label render-meta-icon" class:render-meta-icon-created={name === 'created'} role="img" aria-label={label} title={label}>
	<svg use:snapToDevicePixel viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
		{#if name === 'canvas_aspect'}
			<rect x="1.5" y="2.5" width="13" height="11" rx="1.5" /><path d="M4.5 7V5.5H6M11.5 9v1.5H10" />
		{:else if name === 'models'}
			<path d="M8 2.5v11" opacity="0.65" /><path d="M8 3.2a2.4 2.4 0 0 0-4.3 1.4 2.3 2.3 0 0 0-1.3 3.7 2.4 2.4 0 0 0 1.2 4A2.3 2.3 0 0 0 8 12.8" /><path d="M8 3.2a2.4 2.4 0 0 1 4.3 1.4 2.3 2.3 0 0 1 1.3 3.7 2.4 2.4 0 0 1-1.2 4A2.3 2.3 0 0 1 8 12.8" /><path d="M5.2 7.5h1.3M9.5 7.5h1.3" />
		{:else if name === 'catalog'}
			<path d="M8 2a6 6 0 1 0 0 12h1a1.4 1.4 0 0 0 1.1-2.3 1.3 1.3 0 0 1 1-2.2h1.2A1.7 1.7 0 0 0 14 7.8 5.8 5.8 0 0 0 8 2Z" /><circle cx="5.2" cy="7.2" r="0.95" fill="currentColor" stroke="none" /><circle cx="8" cy="4.8" r="0.95" fill="currentColor" stroke="none" /><circle cx="10.8" cy="6.4" r="0.95" fill="currentColor" stroke="none" />
		{:else if name === 'route'}
			<path d="M8 1.5l4.5 5.2-2.2 6.3H5.7L3.5 6.7Z" /><path d="M8 1.5v5.6" /><circle cx="8" cy="8.6" r="1.15" /><path d="M4.5 14.5h7" />
		{:else if name === 'sketch'}
			<path d="M1.5 4.5V2.5a1 1 0 0 1 1-1h2M14.5 4.5V2.5a1 1 0 0 0-1-1h-2M1.5 11.5v2a1 1 0 0 0 1 1h2M14.5 11.5v2a1 1 0 0 1-1 1h-2" /><path d="M3.5 8c1.2-2 2.8-3 4.5-3s3.3 1 4.5 3c-1.2 2-2.8 3-4.5 3S4.7 10 3.5 8Z" /><circle cx="8" cy="8" r="1.25" fill="currentColor" stroke="none" />
		{:else if name === 'composition'}
			<rect x="1.5" y="2.5" width="13" height="11" rx="1.5" /><path d="M9.5 2.5v11M9.5 8.5h5" opacity="0.6" /><path d="M1.5 13.5A8 8 0 0 1 9.5 5.5a5 5 0 0 1 5 5 2.8 2.8 0 0 1-2.8 2.8" />
		{:else if name === 'wild'}
			<path d="M2 11.5c1.6-4.4 3.8-6 5.5-3.2s3.5 3.3 6.5-4" stroke-width="1.6" /><circle cx="4.2" cy="4.2" r="1.0" fill="currentColor" stroke="none" /><circle cx="13" cy="11.2" r="1.05" fill="currentColor" stroke="none" /><circle cx="10.5" cy="13.3" r="0.8" fill="currentColor" stroke="none" />
		{:else if name === 'svg_size'}
			<path d="M4 1.5h5.5L13 5v8.5a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1Z" /><path d="M9.5 1.5V5H13" /><path d="M5.5 8.5h5M5.5 11.5h3" />
		{:else if name === 'created'}
			<circle cx="8" cy="8" r="6" /><path d="M8 4.5V8l2.5 1.5" />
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
	.render-meta-icon svg { display: block; width: calc(16px * var(--ui-text-scale)); height: calc(16px * var(--ui-text-scale)); }
</style>
