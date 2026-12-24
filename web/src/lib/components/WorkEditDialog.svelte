<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { trimBatchWhitespace } from '$lib/features/batch/batch-lines';
	import { getContext, onDestroy, onMount, tick } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import SketchSelect from './SketchSelect.svelte';
	import RunStatus from './RunStatus.svelte';
	import WildToggle from './WildToggle.svelte';
	import DescriptionMeter from './DescriptionMeter.svelte';
	import RefinementModelSelection from '$lib/features/canvas/RefinementModelSelection.svelte';
	import { normalizeSketchState, sketchStateNote, type SketchMode } from '$lib/sketch';
	import type { LineageNode } from '$lib/features/history/types';
	import type { ProviderAttemptCount } from '$lib/paintStream';
	import type { Confirmation } from '$lib/confirmation';
	import { askBeforeUnload } from '$lib/features/work/page-leave';
	import { holdsUnsavedWriting } from '$lib/features/work/unfinished-writing';
	import { DESCRIPTION_WINDOW, type DescriptionEdit, type DescriptionWindow } from '$lib/features/work/description-window';
	import { restoreWorkActionFocus } from './WorkActionMenu.svelte';

	type Props = {
		node: LineageNode;
		mode: 'description' | 'sketch-grain';
		/** What the author had here when their session ended. */
		restored?: DescriptionEdit | null;
		isJapanese: boolean;
		stageLabel: string;
		refinementInitialModel: () => string;
		refinementModelLabel: (model: string) => string;
		onChooseRefinementModel: (model: string, accept: (model: string) => void) => void;
		tokensIn: number | null;
		tokensOut: number | null;
		attempt?: ProviderAttemptCount | null;
		progress?: import('$lib/paintStream').PaintProgressEvent | null;
		onRequestConfirmation: (confirmation: Confirmation) => void;
		onClose: () => void;
		/** Both answer false when the author declined to go on, so the dialog stays open. */
		onDrawDescription: (node: LineageNode, text: string, signal?: AbortSignal, wild?: boolean | null, model?: string) => Promise<boolean>;
		onDrawSketchGrain: (node: LineageNode, mode: SketchMode, signal?: AbortSignal, wild?: boolean, model?: string) => Promise<boolean>;
	};

	let { node, mode, restored = null, isJapanese, stageLabel, refinementInitialModel, refinementModelLabel, onChooseRefinementModel, tokensIn, tokensOut, attempt = null, progress = null, onRequestConfirmation, onClose, onDrawDescription, onDrawSketchGrain }: Props = $props();
	let selectedModel = $state('');
	let draft = $state('');
	let openedDraft = '';
	let wildOverride = $state(false);
	let sketchMode = $state<SketchMode>('on');
	let drawing = $state(false);
	let error = $state<string | null>(null);
	let elapsedMs = $state(0);
	let controller: AbortController | null = null;
	let initializedKey = $state('');
	let dialogEl = $state<HTMLDialogElement | null>(null);
	let fallbackFocus: HTMLElement | null = null;

	onMount(() => {
		selectedModel = refinementInitialModel();
		if (restored?.model) selectedModel = restored.model;
		fallbackFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
		dialogEl?.showModal();
	});

	let leaving = false;
	onDestroy(() => { leaving = true; controller?.abort(); dialogEl?.close(); if (page?.toKeep === toKeep) page.toKeep = null; });

	// A changed description outlives the end of the session, also one being
	// drawn: the drawing ends with the session.
	const page = getContext<DescriptionWindow | undefined>(DESCRIPTION_WINDOW);
	const toKeep = (): DescriptionEdit | null => mode !== 'description' || draft === openedDraft ? null
		: { node, text: draft, opened: openedDraft, wild: wildOverride, model: selectedModel };
	if (page) page.toKeep = toKeep;

	$effect(() => {
		const nextKey = `${node.id}:${mode}`;
		if (nextKey === initializedKey) return;
		initializedKey = nextKey;
		draft = openedDraft = mode === 'description' ? (node.history?.source_text ?? node.history?.input ?? '') : '';
		wildOverride = node.history?.draw_options?.wild === 'on';
		if (restored) {
			draft = restored.text;
			openedDraft = restored.opened;
			wildOverride = restored.wild;
		}
		// Offer the other side of what the work was drawn with.
		sketchMode = node.history?.sketch_text ? 'off' : 'on';
		error = null;
	});

	$effect(() => {
		if (!drawing) return;
		elapsedMs = 0;
		const startedAt = Date.now();
		const handle = setInterval(() => { elapsedMs = Date.now() - startedAt; }, 100);
		return () => clearInterval(handle);
	});

	function close(): void {
		if (drawing) return;
		onClose();
		void tick().then(() => {
			if (!restoreWorkActionFocus()) fallbackFocus?.focus();
		});
	}

	/** Whether the window holds a changed description; one being drawn becomes a work. */
	function holdsChange(): boolean {
		return holdsUnsavedWriting({ text: draft, settled: openedDraft, drawing });
	}

	/** The author's own ways out: a description changed here asks first. */
	function requestClose(): void {
		if (drawing) return;
		if (!holdsChange()) { close(); return; }
		onRequestConfirmation({
			heading: t().leaveWritingCloseHeading, message: t().leaveWritingMessage([t().inputSectionLabel]),
			runLabel: t().leaveWritingCloseRun, cancelLabel: t().leaveWritingStay, destructive: true, run: close,
		});
	}

	/** A browser closes the window by itself on a second Escape with nothing
	 *  pressed in between, without asking `cancel`: bring it back and ask. */
	function closedByBrowser(): void {
		if (leaving || !dialogEl || dialogEl.open) return;
		dialogEl.showModal();
		requestClose();
	}

	async function draw(): Promise<void> {
		if (drawing || (mode === 'description' && !trimBatchWhitespace(draft))) return;
		drawing = true;
		error = null;
		controller = new AbortController();
		let saved = false;
		try {
			if (mode === 'description') saved = await onDrawDescription(node, draft, controller.signal, wildOverride, selectedModel);
			else saved = await onDrawSketchGrain(node, sketchMode, controller.signal, wildOverride, selectedModel);
		} catch (cause) {
			if (!(cause instanceof Error && cause.name === 'AbortError')) error = cause instanceof Error ? cause.message : String(cause);
		} finally {
			controller = null;
			drawing = false;
			if (saved) close();
		}
	}
</script>

<svelte:window onbeforeunload={(event) => askBeforeUnload(event, holdsChange())} />

<dialog bind:this={dialogEl} class="work-edit-dialog" aria-labelledby="work-edit-title"
	oncancel={(event) => { if (event.cancelable) { event.preventDefault(); requestClose(); } }}
	onclose={closedByBrowser}
	onkeydown={(event) => event.stopPropagation()}>
	<header>
		<div>
			<h2 id="work-edit-title">{mode === 'description' ? t().workEditDescriptionTitle : t().workEditSketchTitle}</h2>
			<p>{mode === 'description' ? t().workEditDescriptionHelp : t().workEditSketchHelp}</p>
		</div>
		<button type="button" class="close-btn" disabled={drawing} aria-label={t().closeLabel} onclick={requestClose}><InkuIcon name="btn-close" /></button>
	</header>
	<div class="work-edit-body">
		{#if mode === 'description'}
			<label for="work-edit-text">{t().inputSectionLabel}</label>
			<textarea id="work-edit-text" rows="9" bind:value={draft} spellcheck disabled={drawing}></textarea>
			<DescriptionMeter text={draft} />
		{:else}
			<SketchSelect compact value={sketchMode} modes={['off', 'on']} {isJapanese} disabled={drawing} onSelect={(next: SketchMode) => (sketchMode = next)} />
			{#if node.history?.sketch_text}<p class="sketch-parent-prose">{node.history.sketch_text}</p>
			{:else}<p class="sketch-parent-prose empty">{t().workEditNoSketch}</p>{/if}
		{/if}
		{#if error}<div class="work-edit-error">{error}</div>{/if}
	</div>
	<footer>
		{#if drawing}
			<RunStatus variant="inline" label={stageLabel || t().pipelineWorking} stage1Model={refinementModelLabel(selectedModel)} stage2Model={refinementModelLabel(selectedModel)} {elapsedMs} tokensIn={tokensIn} tokensOut={tokensOut} {attempt} {progress} onStop={() => controller?.abort()} />
		{:else}
				<WildToggle value={wildOverride} onSelect={(next) => (wildOverride = next)} />
			<RefinementModelSelection bind:model={selectedModel} label={refinementModelLabel} onChoose={onChooseRefinementModel} />
			{#if mode !== 'description'}
				<span class="sketch-current">{t().workEditParentGrain}: {node.history?.sketch_text ? (isJapanese ? 'あり' : 'With sketch') : (sketchStateNote(normalizeSketchState(node.history?.sketch_state), isJapanese) || (isJapanese ? 'なし' : 'None'))}</span>
			{/if}
			<button type="button" onclick={requestClose}>{t().pipelineCancel}</button>
			<button type="button" class="work-edit-draw" disabled={mode === 'description' && !trimBatchWhitespace(draft)} onclick={draw}>{t().submitBtn}</button>
		{/if}
	</footer>
</dialog>

<style>
	.work-edit-dialog::backdrop { background: #0009; }
	.work-edit-dialog { margin: 0; padding: 0; color: var(--fg); }
	.work-edit-dialog { position: fixed; z-index: 1461; top: 50%; left: 50%; transform: translate(-50%, -50%); box-sizing: border-box; width: min(780px, 96vw); max-height: 92vh; overflow: hidden; display: flex; flex-direction: column; border: 1px solid var(--border2); border-radius: 12px; background: var(--panel); box-shadow: 0 24px 80px #000a; }
	.work-edit-dialog > header { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; padding: 18px 20px 14px; margin: 0; border-bottom: 1px solid var(--border); }
	.work-edit-dialog > header h2 { margin: 0 0 4px; font-size: 1.05rem; }
	.work-edit-dialog > header p { margin: 0; color: var(--fg2); font-size: var(--ui-font-size-12); }
	.work-edit-body { min-height: 0; overflow-y: auto; display: grid; gap: 8px; padding: 18px 20px; }
	.work-edit-body label { color: var(--fg2); font-size: var(--ui-font-size-12); font-weight: 700; }
	.work-edit-body textarea { box-sizing: border-box; width: 100%; min-height: 180px; resize: vertical; border: 1px solid var(--border2); border-radius: 8px; padding: 12px 14px; background: var(--bg); color: var(--fg); font: inherit; line-height: 1.65; }
	.work-edit-dialog > footer { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: 8px; padding: 12px 20px 16px; border-top: 1px solid var(--border); }
	.work-edit-dialog > footer :global(.wild-inline), .sketch-current { margin-right: auto; }
	.work-edit-dialog > footer button { border: 1px solid var(--border2); border-radius: 7px; padding: 9px 15px; background: var(--panel); color: var(--fg); cursor: pointer; }
	.work-edit-dialog > footer .work-edit-draw { border-color: var(--action-bg); background: var(--action-bg); color: var(--action-fg); font-weight: 700; }
	.work-edit-dialog > footer .work-edit-draw:hover:not(:disabled) { border-color: var(--action-hover); background: var(--action-hover); }
	.work-edit-dialog button:disabled, .work-edit-dialog textarea:disabled { opacity: .55; cursor: default; }
	.sketch-parent-prose { margin: 0; font-size: var(--ui-font-size-12); line-height: 1.7; color: var(--fg2); white-space: pre-wrap; }
	.sketch-parent-prose.empty, .sketch-current { color: var(--fg2); }
	.sketch-current { font-size: var(--ui-font-size-12); }
	.work-edit-error { color: var(--danger, #9b3d32); white-space: pre-line; }
</style>
