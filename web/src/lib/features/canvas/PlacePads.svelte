<script lang="ts">
	// The nine places of the paper as three pads. A place that cannot be pressed
	// still says why when pointed at: not disabled, aria-disabled.
	import { t } from '$lib/i18n/index.svelte';
	import { PLACES, type PlaceId } from './place';

	let { now, title, pressable, done = () => false, held, size = 128, onPress }: {
		now: PlaceId | null;
		title: (at: PlaceId) => string;
		pressable: (at: PlaceId) => boolean;
		done?: (at: PlaceId) => boolean;
		/** The thing cannot take the place. */
		held: (at: PlaceId) => boolean;
		size?: number;
		onPress: (at: PlaceId) => void;
	} = $props();
</script>

<div class="pads" style:--pad="{size}px">
	{#each [['golden', t().placePadGolden], ['third', t().placePadThirds], ['center', t().placePadCenter]] as [pad, name] (pad)}
		<div class="pad-wrap"><div class="pad {pad}">
			{#if pad === 'golden'}<i style="left:38.2%"></i><i style="left:61.8%"></i><b style="top:38.2%"></b><b style="top:61.8%"></b>{/if}
			{#each PLACES.filter((place) => place.pad === pad) as place (place.id)}
				<button type="button" class={place.x !== null && place.y !== null ? 'pad-point' : place.x !== null ? 'pad-line v' : 'pad-line h'}
					class:now={now === place.id} class:done={done(place.id)} class:held={held(place.id)}
					style={place.x !== null && place.y !== null ? `left:${place.x * 100}%;top:${place.y * 100}%` : place.x !== null ? `left:${place.x * 100}%` : `top:${(place.y ?? 0) * 100}%`}
					title={title(place.id)} aria-label={title(place.id)} aria-disabled={!pressable(place.id)}
					onclick={() => onPress(place.id)}></button>
			{/each}
		</div><div class="pad-name">{name}</div></div>
	{/each}
</div>

<style>
	.pads { display: flex; gap: 16px; align-items: flex-start; }
	.pad-wrap { display: flex; flex-direction: column; align-items: center; gap: 6px; }
	.pad { position: relative; width: var(--pad); height: var(--pad); border: 1px solid var(--border2); border-radius: 3px; background: var(--bg); }
	.pad.center { width: calc(var(--pad) / 2); height: calc(var(--pad) / 2); margin-top: calc(var(--pad) / 4); }
	.pad i, .pad b { position: absolute; background: var(--border2); }
	.pad i { top: 0; bottom: 0; width: 1px; }
	.pad b { left: 0; right: 0; height: 1px; }
	.pad-point { position: absolute; width: 18px; height: 18px; margin: -9px 0 0 -9px; padding: 0; border: 1.5px solid var(--fg2); border-radius: 50%; background: var(--bg); cursor: pointer; }
	.pad-line { position: absolute; padding: 0; border: 1.5px solid var(--fg2); border-radius: 3px; background: var(--bg); cursor: pointer; }
	.pad-line.v { top: 6px; bottom: 6px; width: 7px; margin-left: -3.5px; }
	.pad-line.h { left: 6px; right: 6px; height: 7px; margin-top: -3.5px; }
	.pad-point:not([aria-disabled='true']):hover, .pad-line:not([aria-disabled='true']):hover { border-color: var(--accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 30%, transparent); }
	.pad-point.now, .pad-line.now { background: var(--fg3); border-color: var(--fg3); cursor: default; }
	.pad-point.done, .pad-line.done { background: var(--accent); border-color: var(--accent); cursor: default; }
	.pad-point.held:not(.now), .pad-line.held:not(.now) { opacity: .35; border-style: dashed; cursor: not-allowed; }
	.pad-point[aria-disabled='true'], .pad-line[aria-disabled='true'] { cursor: default; }
	.pad-name { color: var(--fg3); font-size: var(--ui-font-size-11); }
	.pad-point:focus-visible, .pad-line:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
