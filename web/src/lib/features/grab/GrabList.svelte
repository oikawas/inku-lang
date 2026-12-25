<script lang="ts">
	// The things of the picture and the nine places, to move one without the
	// picture. Beside the picture where there is room; else low, in the band,
	// with the things in one line.
	import { getLang, t } from '$lib/i18n/index.svelte';
	import PlacePads from '../canvas/PlacePads.svelte';
	import { placeOfBox, type PlaceId } from '../canvas/place';
	import { placeName } from '../composition-record/composition-names';
	import { unitName, type GrabUnit } from './moves';
	import type { GrabSession } from './session.svelte';

	let { session, beside }: { session: GrabSession; /** Beside the picture, not under it. */ beside: boolean } = $props();

	let list: HTMLDivElement;

	export function focus(): void {
		list?.querySelector<HTMLElement>('input:checked, select')?.focus({ preventScroll: true });
	}

	const isJapanese = $derived(getLang() === 'ja');
	const things = $derived(session.units.filter((unit) => unit.alone));
	const chosen = $derived(things.find((unit) => unit.id === session.chosen?.id) ?? null);
	const nowAt = $derived(chosen ? placeOfBox(chosen.alone!.box) : null);
	const stuck = (at: PlaceId): boolean => !!chosen && nowAt !== at && session.reach(chosen, at) === 'stuck';
	const whereNow = (unit: GrabUnit): string => {
		const at = placeOfBox(unit.alone!.box);
		return at ? t().placeNow(placeName(at, isJapanese)) : '';
	};

	const title = (at: PlaceId): string => {
		const name = placeName(at, isJapanese);
		if (nowAt === at) return isJapanese ? `${name}（${t().compositionTargetNow}）` : `${name} (${t().compositionTargetNow})`;
		if (stuck(at)) return `${name}: ${t().grabNotice('cannotPlace')}`;
		return chosen && session.reach(chosen, at) === 'short' ? `${name}${t().placeClamped}` : name;
	};
</script>

<div class="grab-list" class:beside id="grab-list" bind:this={list}>
	{#if beside}
		<div class="grab-things" role="radiogroup" aria-label={t().placeThingsHead}>
			<div class="grab-head" aria-hidden="true">{t().placeThingsHead}</div>
			{#each things as unit (unit.id)}
				<label class="grab-thing" class:on={unit.id === chosen?.id}>
					<input type="radio" name="grab-thing" value={unit.id} checked={unit.id === chosen?.id} onchange={() => session.choose(unit)} />
					<span class="grab-name">{unitName(unit)}</span>
					{#if whereNow(unit)}<span class="grab-at">{whereNow(unit)}</span>{/if}
				</label>
			{/each}
		</div>
	{:else}
		<label class="grab-things">
			<span class="grab-head">{t().placeThingsHead}</span>
			<select value={String(chosen?.id)} onchange={(event) => session.choose(things.find((unit) => String(unit.id) === event.currentTarget.value) ?? null)}>
				{#each things as unit (unit.id)}<option value={String(unit.id)}>{unitName(unit)}</option>{/each}
			</select>
			{#if chosen}<span class="grab-at">{whereNow(chosen)}</span>{/if}
		</label>
	{/if}
	<div class="grab-places" role="group" aria-label={t().placePlacesHead}>
		{#if beside}<div class="grab-head" aria-hidden="true">{t().placePlacesHead}</div>{/if}
		<PlacePads now={nowAt} {title} size={84} held={stuck} pressable={(at) => !!chosen && session.ready && !stuck(at)}
			onPress={(at) => { if (chosen) session.place(chosen, at); }} />
	</div>
</div>

<style>
	.grab-list { display: flex; gap: 12px; align-items: flex-start; }
	.grab-head { color: var(--fg); font-size: var(--ui-font-size-12); font-weight: 600; }
	.grab-things { flex: 1 1 0; min-width: 0; }
	label.grab-things { display: grid; gap: 4px; }
	select { width: 100%; min-width: 0; min-height: 30px; padding: 3px 6px; border: 1px solid var(--border2); border-radius: var(--btn-sm-radius); background: var(--bg); color: var(--fg); font: inherit; font-size: var(--ui-font-size-12); }
	select:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
	.grab-places { flex: 0 0 auto; }
	.beside { box-sizing: border-box; flex: 0 0 auto; flex-direction: column; align-items: stretch; width: calc(242px + 2 * 14px + 1px); min-height: 0; padding: 12px 14px; border-left: 1px solid var(--border); background: var(--bg); overflow-y: auto; }
	.beside .grab-head { margin-bottom: 6px; }
	.beside .grab-things { flex: 0 1 auto; min-height: 96px; overflow-y: auto; }
	.grab-thing { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 8px; align-items: center; padding: 5px 8px; border: 1px solid transparent; border-radius: var(--r); cursor: pointer; }
	.grab-thing.on { border-color: var(--accent); background: var(--accent-light); }
	.grab-thing input { margin: 0; accent-color: var(--accent); }
	.grab-name { overflow: hidden; color: var(--fg); font-size: var(--ui-font-size-12); text-overflow: ellipsis; white-space: nowrap; }
	.grab-at { min-height: 1.5em; color: var(--fg3); font-size: var(--ui-font-size-11); }
	.grab-thing .grab-at { min-height: 0; white-space: nowrap; }
	/* In the band, as low as it can be: a pad says itself which it is. */
	.grab-list:not(.beside) :global(.pad-name) { display: none; }
	@container grab-band (max-width: 440px) {
		.grab-list:not(.beside) { flex-direction: column; align-items: stretch; gap: 8px; }
		label.grab-things { grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 8px; }
		.grab-list:not(.beside) .grab-places { align-self: center; }
	}
	@media (pointer: coarse) {
		select { min-height: 40px; }
	}
</style>
