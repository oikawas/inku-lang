<script lang="ts">
	// A decorative icon placed beside words (the author, 2026-12-06, the icon
	// design data describe-tab-v1). The written word is never dropped: it stays the
	// label, aria-label and Tooltip of its place, so the glyph is hidden from
	// assistive technology and is not read twice. 16 x 16 CSS px everywhere
	// (calc(16px * --ui-text-scale), exactly 16px at scale 1) so that a 1x screen
	// maps the shapes one to one; snapToDevicePixel pulls it onto the pixel grid.
	// Colour is currentColor (the neighbouring word's colour); `dim` is for a place
	// whose word is drawn in --fg3 alone, which is 2.65:1 in the light theme and a
	// figure needs 3:1, so it takes halfway between fg2 and fg3 as the status line does.
	// The shapes live in one table (icons/inkuIconShapes.ts).
	// `heading` is for a page title beside a larger word (the settings page
	// heading). Until the designer's own heading shapes arrive it draws the same
	// 16 x 16 shape larger; the size comes from the title's own stylesheet
	// (--inku-heading-icon-size, already multiplied by --ui-text-scale) so that
	// it follows the title's font size, 22px by default. Every other icon stays 16px.
	import { snapToDevicePixel } from '$lib/actions/snapToDevicePixel';
	import { INKU_ICON_SHAPES, type InkuIconName } from '$lib/icons/inkuIconShapes';
	let { name, dim = false, heading = false }: { name: InkuIconName; dim?: boolean; heading?: boolean } = $props();
</script>

<svg class="inku-icon" class:dim class:heading use:snapToDevicePixel viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">{@html INKU_ICON_SHAPES[name]}</svg>

<style>
	.inku-icon { display: block; flex: none; width: calc(16px * var(--ui-text-scale)); height: calc(16px * var(--ui-text-scale)); }
	.inku-icon.heading { width: var(--inku-heading-icon-size, calc(22px * var(--ui-text-scale))); height: var(--inku-heading-icon-size, calc(22px * var(--ui-text-scale))); }
	.inku-icon.dim { color: color-mix(in srgb, var(--fg2) 50%, var(--fg3)); }
</style>
