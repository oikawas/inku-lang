<script lang="ts">
	// Under the picture while its things are moved: what it came to, what moves
	// together, a way without the picture, and to keep the picture or not.
	import { tick } from 'svelte';
	import { getLang, t } from '$lib/i18n/index.svelte';
	import PlacePads from '../canvas/PlacePads.svelte';
	import { placeOfBox, type PlaceId } from '../canvas/place';
	import { placeName } from '../composition-record/composition-names';
	import { unitName } from './moves';
	import type { GrabSession } from './session.svelte';
	import { grabNoticeText } from './words';

	let { session, onQuit }: { session: GrabSession; onQuit: () => void } = $props();

	let band: HTMLDivElement;
	let listButton = $state<HTMLButtonElement | null>(null);
	let list = $state<HTMLDivElement | null>(null);

	export function focus(): void {
		band?.focus({ preventScroll: true });
	}

	/** Closes the list, back to the button that opened it. */
	export function closeList(): void {
		session.listOpen = false;
		listButton?.focus();
	}

	const isJapanese = $derived(getLang() === 'ja');
	const things = $derived(session.units.filter((unit) => unit.alone));
	const chosen = $derived(things.find((unit) => unit.id === session.chosen?.id) ?? null);
	const nowAt = $derived(chosen ? placeOfBox(chosen.alone!.box) : null);
	const saving = $derived(session.phase === 'saving' || session.phase === 'saved');
	const said = $derived.by(() => {
		if (session.notice) return grabNoticeText(session.notice, t());
		if (saving) return t().grabKeeping;
		if (session.result) {
			const { unit, place } = session.result, name = unitName(unit);
			return place ? t().grabMovedTo(name, placeName(place, isJapanese)) : t().grabMoved(name);
		}
		return session.phase === 'on' && session.canMove ? t().grabHint : '';
	});

	async function toggleList(): Promise<void> {
		if (session.listOpen) { closeList(); return; }
		session.chosen = session.held?.unit ?? things[0] ?? null;
		session.listOpen = true;
		await tick();
		list?.querySelector<HTMLInputElement>('input:checked')?.focus();
	}

	const title = (at: PlaceId): string => {
		const name = placeName(at, isJapanese);
		return nowAt !== at ? name : isJapanese ? `${name}（${t().compositionTargetNow}）` : `${name} (${t().compositionTargetNow})`;
	};
	const scopes = $derived([[true, t().grabWithOverlaps], [false, t().grabOnlyThis]] as const);
</script>

<!-- The buttons that must wait stay in the focus order: a key press that starts a move keeps its place. -->
<div class="grab-band" role="group" aria-label={t().grabMoveThing} tabindex="-1" bind:this={band} aria-busy={session.settling || saving || session.phase === 'entering'}>
	{#if session.listOpen}
		<div class="grab-list" id="grab-list" bind:this={list}>
			<div class="grab-things" role="radiogroup" aria-label={t().placeThingsHead}>
				<div class="grab-head" aria-hidden="true">{t().placeThingsHead}</div>
				{#each things as unit (unit.id)}
					{@const at = placeOfBox(unit.alone!.box)}
					<label class="grab-thing" class:on={unit.id === chosen?.id}>
						<input type="radio" name="grab-thing" value={unit.id} checked={unit.id === chosen?.id} onchange={() => (session.chosen = unit)} />
						<span class="grab-name">{unitName(unit)}</span>
						{#if at}<span class="grab-at">{t().placeNow(placeName(at, isJapanese))}</span>{/if}
					</label>
				{/each}
			</div>
			<div class="grab-places" role="group" aria-label={t().placePlacesHead}>
				<div class="grab-head" aria-hidden="true">{t().placePlacesHead}</div>
				<PlacePads now={nowAt} {title} size={92} held={() => false} pressable={() => !!chosen && session.ready} onPress={(at) => { if (chosen) session.place(chosen, at); }} />
			</div>
		</div>
	{/if}
	<div class="grab-row">
		<p class="grab-said" class:notice={!!session.notice} role="status">{said}</p>
		{#if session.showsScope && (!session.listOpen || chosen?.id === session.held?.unit.id)}
			<div class="grab-scope" role="group" aria-label={session.held ? unitName(session.held.unit) : undefined}>
				{#each scopes as [together, word] (together)}
					<button type="button" class:selected={session.held?.together === together} aria-pressed={session.held?.together === together}
						aria-disabled={!session.ready} onclick={() => session.setTogether(together)}>{word}</button>
				{/each}
			</div>
		{/if}
		<div class="grab-buttons">
			{#if session.canMove}
				<button bind:this={listButton} type="button" class="ghost-btn" aria-expanded={session.listOpen} aria-controls="grab-list" aria-disabled={saving}
					onclick={() => { if (!saving) void toggleList(); }}>{t().grabChooseFromList}</button>
			{/if}
			<button type="button" class="ghost-btn" aria-disabled={saving} onclick={() => { if (!saving) onQuit(); }}>{t().grabCancel}</button>
			<button type="button" class="ghost-btn ghost-active" aria-disabled={!session.canKeep} onclick={() => void session.keep()}>{t().grabKeep}</button>
		</div>
	</div>
</div>

<style>
	.grab-band { container: grab-band / inline-size; flex: 0 0 auto; display: grid; gap: 8px; padding: 8px 16px; border-top: 1px solid var(--border); background: var(--bg); outline: none; }
	.grab-band:focus-visible { box-shadow: inset 0 0 0 2px var(--accent); }
	/* As high as the two choices, so the picture stays where it is when they come: they do while a thing is pulled. */
	.grab-band { --choices: 36px; }
	.grab-row { min-height: var(--choices); display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; min-width: 0; }
	/* One line at most widths, two at the most: the row does not grow while a thing is moved. */
	.grab-said { flex: 1 1 200px; min-width: 0; margin: 0; color: var(--fg2); font-size: var(--ui-font-size-12); line-height: 1.5; overflow-wrap: anywhere;
		display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
	.grab-said.notice { color: var(--fg); font-weight: 600; }
	.grab-buttons { display: flex; flex-wrap: wrap; gap: 8px; margin-left: auto; }
	.grab-buttons button, .grab-scope button { min-height: 30px; }
	.grab-buttons button { padding-inline: 12px; }
	button[aria-disabled='true'] { opacity: 0.55; cursor: not-allowed; }
	button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
	.grab-scope { display: flex; gap: 2px; padding: 2px; border: 1px solid var(--border2); border-radius: 7px; background: var(--bg); }
	.grab-scope button { padding: 0 10px; border: 0; border-radius: 5px; background: transparent; color: var(--fg2); font-family: inherit; font-size: var(--ui-font-size-12); white-space: nowrap; cursor: pointer; }
	.grab-scope button.selected { background: var(--bg3); color: var(--fg); font-weight: 600; }
	.grab-list { display: flex; flex-wrap: wrap; gap: 10px 24px; max-height: min(260px, 38vh); overflow-y: auto; }
	.grab-things { flex: 1 1 220px; min-width: 0; max-height: 160px; overflow-y: auto; }
	.grab-head { margin-bottom: 4px; color: var(--fg); font-size: var(--ui-font-size-12); font-weight: 600; }
	.grab-thing { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 8px; align-items: center; padding: 5px 8px; border: 1px solid transparent; border-radius: var(--r); cursor: pointer; }
	.grab-thing.on { border-color: var(--accent); background: var(--accent-light); }
	.grab-thing input { margin: 0; accent-color: var(--accent); }
	.grab-name { overflow: hidden; color: var(--fg); font-size: var(--ui-font-size-12); text-overflow: ellipsis; white-space: nowrap; }
	.grab-at { color: var(--fg3); font-size: var(--ui-font-size-11); white-space: nowrap; }
	/* A hand's own size where a finger presses. */
	@media (pointer: coarse) {
		.grab-buttons button, .grab-scope button { min-height: 40px; }
		.grab-band { --choices: 46px; }
	}
	/* The band can be narrow in a wide window: the words and the two choices, then the buttons. */
	@container grab-band (max-width: 760px) {
		.grab-said { flex: 1 1 100px; min-height: var(--choices); align-content: center; }
		.grab-buttons { width: 100%; margin-left: 0; }
		.grab-buttons button { flex: 1 1 auto; padding-inline: 6px; }
	}
	@container grab-band (max-width: 520px) {
		.grab-list { max-height: min(220px, 26vh); }
		.grab-things { max-height: 100px; }
	}
</style>
