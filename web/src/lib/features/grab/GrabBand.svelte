<script lang="ts">
	// Under the picture while its things are moved: what it came to, what moves
	// together, a way without the picture, and to keep the picture or not.
	import { getLang, t } from '$lib/i18n/index.svelte';
	import { placeName } from '../composition-record/composition-names';
	import GrabList from './GrabList.svelte';
	import { cut } from '$lib/features/history/hand-moves';
	import { unitName } from './moves';
	import type { GrabSession } from './session.svelte';
	import { grabNoticeText } from './words';

	let { session, listBeside, onOpenList, onQuit }: {
		session: GrabSession;
		/** The list stands beside the picture, not here. */
		listBeside: boolean;
		/** Opens it, with the focus in it. */
		onOpenList: () => void;
		onQuit: () => void;
	} = $props();

	let band: HTMLDivElement;
	let listButton = $state<HTMLButtonElement | null>(null);
	let list = $state<ReturnType<typeof GrabList> | null>(null);

	export function focus(): void {
		band?.focus({ preventScroll: true });
	}

	export function focusList(): void {
		list?.focus();
	}

	/** Closes the list, back to the button that opened it. */
	export function closeList(): void {
		session.showList(false);
		listButton?.focus();
	}

	const saving = $derived(session.phase === 'saving' || session.phase === 'saved');
	const said = $derived.by(() => {
		if (session.notice) return grabNoticeText(session.notice, t());
		if (saving) return t().grabKeeping;
		if (session.slow) return t().grabDrawing;
		if (session.result) {
			const { unit, place } = session.result, name = cut(unit.title ?? '');
			return place ? t().grabMovedTo(name, placeName(place, getLang() === 'ja')) : t().grabMoved(name);
		}
		return '';
	});

	const scopes = $derived([[true, t().grabWithOverlaps], [false, t().grabOnlyThis]] as const);
</script>

<!-- The buttons that must wait stay in the focus order: a key press that starts a move keeps its place. -->
<div class="grab-band" role="group" aria-label={t().grabMoveThing} aria-describedby="grab-hint" tabindex="-1" bind:this={band} aria-busy={session.settling || saving || session.phase === 'entering'}>
	{#if session.listOpen && !listBeside}<GrabList bind:this={list} {session} beside={false} />{/if}
	<div class="grab-row">
		<!-- The hint is there to be read, not to be read out each time the last word goes. -->
		<p class="grab-said" class:notice={!!session.notice}><span role="status">{said}</span>{#if !said && session.phase === 'on' && session.canMove}<span id="grab-hint">{t().grabHint}</span>{/if}</p>
		{#if session.showsScope && (!session.listOpen || session.chosen?.id === session.held?.unit.id)}
			<div class="grab-scope" role="group" aria-label={session.held ? unitName(session.held.unit) : undefined}>
				{#each scopes as [together, word] (together)}
					<button type="button" class:selected={session.held?.together === together} aria-pressed={session.held?.together === together}
						aria-disabled={!session.ready} onclick={() => session.setTogether(together)}>{word}</button>
				{/each}
			</div>
		{/if}
		<div class="grab-buttons">
			{#if session.stalled}<button type="button" class="ghost-btn" onclick={() => { focus(); void session.again(); }}>{t().grabAgain}</button>{/if}
			{#if session.canMove}
				<button bind:this={listButton} type="button" class="ghost-btn" aria-expanded={session.listOpen} aria-controls="grab-list" aria-disabled={saving}
					onclick={() => { if (saving) return; if (session.listOpen) closeList(); else onOpenList(); }}>{t().grabChooseFromList}</button>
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
	/* A hand's own size where a finger presses. */
	@media (pointer: coarse) {
		.grab-buttons button, .grab-scope button { min-height: 40px; }
		.grab-band { --choices: 46px; }
	}
	/* Wide enough, everything is in one line. The band can be narrow in a wide window: then the words and the two choices, and the buttons under them. */
	@container grab-band (min-width: 680.02px) {
		.grab-row, .grab-buttons { flex-wrap: nowrap; }
		.grab-said { flex-basis: 0; }
		.grab-scope, .grab-buttons { flex: 0 0 auto; }
	}
	@container grab-band (max-width: 680px) {
		.grab-said { flex: 1 1 100px; min-height: var(--choices); align-content: center; }
		.grab-buttons { width: 100%; margin-left: 0; }
		.grab-buttons button { flex: 1 1 auto; padding-inline: 6px; }
	}
	/* A phone: the two choices stay beside the words. */
	@container grab-band (max-width: 440px) {
		.grab-said { flex-basis: 80px; }
		.grab-scope button { padding-inline: 7px; }
	}
</style>
