<script lang="ts">
	// A decorative icon placed beside words (the author, 2026-12-06, the icon
	// design data describe-tab-v1). The written word is never dropped: it stays the
	// label, aria-label and Tooltip of its place, so the glyph is hidden from
	// assistive technology and is not read twice. 16 x 16 CSS px
	// (calc(16px * --ui-text-scale), exactly 16px at scale 1) so that a 1x screen
	// maps the shapes one to one; snapToDevicePixel pulls it onto the pixel grid.
	// Colour is currentColor (the neighbouring word's colour); `dim` is for a place
	// whose word is drawn in --fg3 alone, which is 2.65:1 in the light theme and a
	// figure needs 3:1, so it takes halfway between fg2 and fg3 as the status line does.
	// The shapes live in one table (icons/inkuIconShapes.ts).
	// `heading` is for the settings page title beside its 20px word: it draws the
	// designer's own heading shape (settings-v2 heading_icons), a 22 x 22 grid with
	// stroke-width 2, at 22 CSS px (calc(22px * --ui-text-scale)) on every screen
	// width, so that a 1x screen maps it one to one. The app rail's inku button draws
	// rail-logo-inku the same way: a heading shape with no 16 shape, every part of it
	// filled with its own colour and stroke="none".
	// `rail` is for the app rail's buttons: the 16 shape at 20 CSS px (calc(20px *
	// --ui-text-scale)), which the author chose for the rail's 30px squares on 2026-12-24
	// although a 1x screen does not map it one to one. Every other icon stays 16px.
	import { snapToDevicePixel } from '$lib/actions/snapToDevicePixel';
	import { INKU_HEADING_ICON_SHAPES, INKU_ICON_SHAPES, type InkuHeadingIconName, type InkuIconName } from '$lib/icons/inkuIconShapes';
	type Props =
		| { name: InkuIconName; dim?: boolean; rail?: boolean; heading?: false }
		| { name: InkuHeadingIconName; dim?: boolean; rail?: false; heading: true };
	let { name, dim = false, rail = false, heading = false }: Props = $props();
</script>

<svg class="inku-icon" class:dim class:heading class:rail use:snapToDevicePixel viewBox={heading ? '0 0 22 22' : '0 0 16 16'} fill="none" stroke="currentColor" stroke-width={heading ? '2' : '1.4'} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">{@html heading ? INKU_HEADING_ICON_SHAPES[name as InkuHeadingIconName] : INKU_ICON_SHAPES[name as InkuIconName]}</svg>

<style>
	.inku-icon { display: block; flex: none; width: calc(16px * var(--ui-text-scale)); height: calc(16px * var(--ui-text-scale)); }
	.inku-icon.heading { width: calc(22px * var(--ui-text-scale)); height: calc(22px * var(--ui-text-scale)); }
	.inku-icon.rail { width: calc(20px * var(--ui-text-scale)); height: calc(20px * var(--ui-text-scale)); }
	.inku-icon.dim { color: color-mix(in srgb, var(--fg2) 50%, var(--fg3)); }
</style>
