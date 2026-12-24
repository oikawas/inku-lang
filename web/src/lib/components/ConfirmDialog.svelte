<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import type { Confirmation } from '$lib/confirmation';
	import { onDestroy, onMount } from 'svelte';

	type Props = {
		action: Confirmation;
		onCancel: () => void;
		onRun: () => void;
		onSecondary: () => void;
	};

	let { action, onCancel, onRun, onSecondary }: Props = $props();
	let dialog = $state<HTMLDialogElement>();
	let firstButton = $state<HTMLButtonElement>();
	let opener: HTMLElement | null = null;
	let pressedOutside = false;
	// The second press of a double-click lands outside a window its first press
	// opened (a lineage card), and is not an answer to a question nobody has read.
	const DOUBLE_PRESS_MS = 500;
	let openedAt = 0;
	// One question takes one answer, however many ways of closing report it.
	let answered = false;

	onMount(() => {
		opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
	});

	// showModal() puts the window over every other one, a <dialog> included. It
	// runs again when one question follows another in the same window (a restore
	// asks twice), and Cancel takes the focus each time.
	$effect(() => {
		void action;
		answered = false;
		if (dialog && !dialog.open) {
			dialog.showModal();
			openedAt = performance.now();
		}
		firstButton?.focus();
	});

	// Taken away unanswered: the element is already out of the page, so the browser
	// does not give the focus back by itself.
	onDestroy(() => {
		answered = true;
		if (!dialog?.open) return;
		dialog.close();
		if (opener?.isConnected) opener.focus();
	});

	/** Close first: what lies behind can take the focus again, and the browser
	 *  returns it to where it was before the answer runs. */
	function answer(respond: () => void): void {
		if (answered) return;
		answered = true;
		dialog?.close();
		respond();
	}

	/** Every way out but the buttons: Escape, a press outside, the browser's own close.
	 *  The close event of an answered window arrives late, when its question is gone. */
	function dismiss(): void {
		if (answered) return;
		answer(action.hideCancel ? onRun : onCancel);
	}
</script>

<!-- The keyboard belongs to this window while it is open. The page and the panels
     listen on the document and the window and would close what lies behind it on the
     same Escape; stopping the key here leaves the browser's cancel to this window. -->
<svelte:window onkeydowncapture={(event) => event.stopPropagation()} />

<dialog
	bind:this={dialog}
	class="confirm-dialog"
	aria-labelledby="confirm-heading"
	aria-describedby="confirm-message"
	oncancel={(event) => { event.preventDefault(); dismiss(); }}
	onclose={() => { if (!dialog?.open) dismiss(); }}
	onpointerdown={(event) => { pressedOutside = event.target === dialog && performance.now() - openedAt > DOUBLE_PRESS_MS; }}
	onclick={(event) => { if (pressedOutside && event.target === dialog) dismiss(); }}
>
	<div class="confirm-box">
		<h2 id="confirm-heading">{action.heading}</h2>
		<p id="confirm-message">{action.message}</p>
		<div class="confirm-actions">
			{#if action.hideCancel}
				<button class="confirm-btn" bind:this={firstButton} onclick={() => answer(onRun)}>{action.runLabel ?? t().confirmOk}</button>
			{:else}
				<button class="ghost-btn" bind:this={firstButton} onclick={() => answer(onCancel)}>{action.cancelLabel ?? t().confirmCancel}</button>
				<button class={action.destructive ? 'danger-btn' : 'confirm-btn'} onclick={() => answer(onRun)}>{action.runLabel ?? (action.destructive ? t().deleteButton : t().confirmRun)}</button>
			{/if}
			{#if action.secondaryRun}
				<button class={action.secondaryPlain ? 'confirm-btn' : 'paint-action'} onclick={() => answer(onSecondary)}>{action.secondaryLabel ?? t().confirmRun}</button>
			{/if}
		</div>
	</div>
</dialog>

<style>
	.confirm-dialog {
		margin: auto; padding: 0; border: none; border-radius: var(--r-lg);
		background: var(--panel); color: var(--fg);
		box-shadow: 0 8px 32px rgba(0,0,0,0.18);
		max-width: calc(100vw - 32px); max-height: calc(100dvh - 32px);
	}
	.confirm-dialog::backdrop { background: rgba(0,0,0,0.3); }
	/* The padding is here and not on the dialog, so a press on it is a press inside. */
	.confirm-box { box-sizing: border-box; padding: 22px 24px; min-width: 280px; text-align: center; }
	.confirm-box h2 { margin: 0 0 10px; font-size: var(--ui-font-size-14); font-weight: 600; line-height: 1.5; }
	/* A message may hold paragraphs (the picture upload warning); a long one wraps
	   instead of widening the box past the window. */
	.confirm-box p { margin: 0 auto 16px; max-width: 520px; font-size: var(--ui-font-size-13); color: var(--fg); white-space: pre-line; }
	.confirm-actions { display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; }
	.danger-btn, .confirm-btn {
		padding: var(--btn-sm-padding); border: none; border-radius: var(--btn-sm-radius);
		font-size: var(--btn-sm-font-size); cursor: pointer; font-family: inherit;
	}
	/* The second action starts a drawing, so it wears the paint shell (no ▶ mark). */
	.paint-action {
		padding: var(--btn-sm-padding);
		border: 1px solid var(--action-bg);
		border-radius: var(--btn-sm-radius);
		background: var(--action-bg);
		color: var(--action-fg);
		font-size: var(--btn-sm-font-size);
		cursor: pointer;
		font-family: inherit;
	}
	.paint-action:hover { background: var(--action-hover); border-color: var(--action-hover); }
	.danger-btn { background: var(--danger-bg); color: var(--danger-fg); }
	.confirm-btn {
		background: var(--accent);
		color: var(--accent-fg);
		border: 1px solid color-mix(in srgb, var(--accent) 82%, #000);
	}
	.confirm-btn:hover {
		filter: brightness(0.96);
	}
</style>
