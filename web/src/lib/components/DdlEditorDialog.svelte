<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { onDestroy, tick } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import DdlEditor from './DdlEditor.svelte';
	import DdlRangePreview from './DdlRangePreview.svelte';
	import RunStatus from './RunStatus.svelte';
	import { restoreWorkActionFocus } from './WorkActionMenu.svelte';
	import type { PluginEntry, PreviewForPlugin, PreviewForWord } from '$lib/features/ddl-editor/types';
	import type { DdlEditorEdit } from '$lib/features/ddl-editor/ddl-draft';
	import { importDdl, type ImportedPlugin } from '$lib/features/ddl-editor/ddl-import';
	import type { ProviderAttemptCount } from '$lib/paintStream';
	import type { RangeEditorStatus } from '$lib/features/ddl-editor/codemirror-ranges';
	import type { CompletionRangeWork } from '$lib/features/ddl-editor/completion-range-states';
	import type { ApiFetch } from '$lib/transport/api-fetch';
	import type { Confirmation } from '$lib/confirmation';
	import { askBeforeUnload } from '$lib/features/work/page-leave';
	import { editorCloseQuestion } from '$lib/features/work/unfinished-writing';
	import { clearDdlDraft, openingDdl, readDdlDraft, writeDdlDraft } from '$lib/features/ddl-editor/ddl-draft';

	type Props = {
		open: boolean;
		mode: 'new' | 'edit';
		/** The edit a sign-in puts back into the window. */
		restored?: DdlEditorEdit | null;
		isJapanese: boolean;
		initialDdl: string;
		savedDdl?: string | null;
		discardDisabled?: boolean;
		onConfirmDiscard?: (run: () => void, cancel: () => void) => void;
		returnFocusTo?: HTMLElement | null;
		drawing: boolean;
		/** The model the run draws with: the input panel's tab's (2026-11-06, the author). */
		stage2ModelLabel: string;
		runTokensIn: number | null;
		runTokensOut: number | null;
		runAttempt?: ProviderAttemptCount | null;
		runProgress?: import('$lib/paintStream').PaintProgressEvent | null;
		error: string | null;
		previewForWord: PreviewForWord;
		previewForPlugin: PreviewForPlugin;
		pluginEntries?: PluginEntry[];
		placements?:import('$lib/features/ddl-editor/placements.svelte').Placements;
		completionWork?: CompletionRangeWork | null;
		apiFetch: ApiFetch;
		artworkUrl?: string | null;
		/** Where Save keeps this target's draft in the browser; null keeps none (2026-12-09). */
		draftKey?: string | null;
		/** Imported plugin definitions travel only with a new work. */
		onDraw: (ddl: string, signal?: AbortSignal, importedPlugins?: ImportedPlugin[]) => void | Promise<void>;
		/** The page's one question window: closing asks there when the edits would go. */
		onRequestConfirmation: (confirmation: Confirmation) => void;
		onClose: () => void;
	};

	let {
		open, mode, restored = null, isJapanese, initialDdl, savedDdl = null, discardDisabled = false, onConfirmDiscard, returnFocusTo = null, drawing,
		stage2ModelLabel,
		runTokensIn, runTokensOut, runAttempt = null, runProgress = null, error, previewForWord, previewForPlugin,
		pluginEntries = [], placements, completionWork = null, apiFetch, artworkUrl = null, draftKey = null, onDraw, onRequestConfirmation, onClose,
	}: Props = $props();

	let value = $state('');
	let importedPlugins = $state<ImportedPlugin[]>([]);
	let importedNames = $state<string[]>([]);
	let importedEdits = $state<number | null>(null);
	let importError = $state<string | null>(null);
	let importInput = $state<HTMLInputElement>();
	let rangeStatus = $state<RangeEditorStatus>({ preview: null, invalid: false, composing: false });
	// The draft this dialog opened with, and the text Save last kept.
	let openedValue = '';
	let openedFromDraft = $state(false);
	let savedDraft = $state<string | null>(null);
	let draftRefused = $state(false);

	function saveDraft(): void {
		savedDraft = writeDdlDraft(draftKey, value) ? value : null;
		draftRefused = savedDraft === null;
	}
	function forgetDraft(): void {
		clearDdlDraft(draftKey);
		openedFromDraft = false;
		savedDraft = null;
	}

	async function importFile(event: Event): Promise<void> {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file) return;
		importError = null;
		try {
			const read = await importDdl(await file.text(), isJapanese ? 'ja' : 'en', apiFetch);
			value = read.ddl;
			importedPlugins = read.plugins;
			importedNames = read.names;
			importedEdits = read.edits;
		} catch (error) {
			importError = error instanceof Error && error.message === 'ddl_export_requires_v2'
				? t().ddlImportRequiresV2 : t().ddlImportInvalid;
		}
	}
	let editor = $state<DdlEditor>();
	let dialogEl = $state<HTMLDivElement>();
	let lastOpen = false;
	let fallbackFocus: HTMLElement | null = null;
	let elapsedMs = $state(0);
	let drawController: AbortController | null = null;
	const title = $derived(mode === 'new' ? t().ddlNewDialogTitle : t().ddlEditButton);
	const subtitle = $derived(mode === 'new' ? t().ddlNewDialogSubtitle : t().ddlEditDialogSubtitle);

	onDestroy(() => drawController?.abort());
	onDestroy(restoreFocus);

	function restoreFocus(): void {
		const target = returnFocusTo ?? fallbackFocus;
		void tick().then(() => {
			if (target?.isConnected && target.getClientRects().length > 0 && !target.closest('[inert]')) target.focus();
			else restoreWorkActionFocus();
		});
	}

	$effect(() => {
		if (open && !lastOpen) {
			fallbackFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
			const opening = openingDdl(initialDdl, readDdlDraft(draftKey));
			value = openedValue = opening.ddl;
			openedFromDraft = opening.fromDraft;
			if (restored) { value = restored.value; openedValue = restored.opened; openedFromDraft = false; }
			savedDraft = null;
			draftRefused = false;
			importedPlugins = restored?.plugins ?? [];
			importedNames = restored?.names ?? [];
			importedEdits = restored?.edits ?? null;
			importError = null;
			rangeStatus = { preview: null, invalid: false, composing: false };
			void tick().then(() => editor?.focus());
		} else if (!open && lastOpen) {
			restoreFocus();
		}
		lastOpen = open;
	});

	$effect(() => {
		if (!drawing) return;
		elapsedMs = 0;
		const startedAt = Date.now();
		const handle = setInterval(() => { elapsedMs = Date.now() - startedAt; }, 100);
		return () => clearInterval(handle);
	});

	/** The edit in the window that exists nowhere else, also while it is being drawn. */
	export function editToKeep(): DdlEditorEdit | null {
		const question = editorCloseQuestion({ value, opened: openedValue, draft: readDdlDraft(draftKey), canKeepDraft: false });
		return open && question !== 'none' ? { value, opened: openedValue, plugins: importedPlugins, names: importedNames, edits: importedEdits } : null;
	}

	/** What closing now would ask; a text being drawn becomes a work. */
	function closeQuestion(): ReturnType<typeof editorCloseQuestion> {
		if (!open || drawing) return 'none';
		return editorCloseQuestion({ value, opened: openedValue, draft: readDdlDraft(draftKey), canKeepDraft: !!draftKey });
	}

	function requestClose(): void {
		if (drawing) return;
		const question = closeQuestion();
		if (question === 'none') { onClose(); return; }
		const target = editor;
		onRequestConfirmation({
			heading: t().leaveWritingCloseHeading, message: t().leaveWritingMessage([t().leaveWritingInstructions]),
			runLabel: t().leaveWritingCloseRun, destructive: true, run: onClose, cancelLabel: t().leaveWritingStay,
			cancelRun: () => { if (open && editor === target) target?.focus(); },
			...(question === 'discard-or-draft' ? {
				secondaryLabel: t().leaveWritingKeepDraft, secondaryPlain: true,
				// A browser that would not keep the draft leaves the editor open.
				secondaryRun: () => { saveDraft(); if (savedDraft !== null) onClose(); else draftRefused = true; },
			} : {}),
		});
	}

	function canDiscardEdits(): boolean {
		return open && mode === 'edit' && savedDdl !== null && !!onConfirmDiscard
			&& !drawing && !discardDisabled && !rangeStatus.composing && value !== savedDdl;
	}
	function requestDiscardEdits(): void {
		const target = editor, original = savedDdl;
		if (!canDiscardEdits() || !target || original === null) return;
		onConfirmDiscard?.(() => {
			if (!canDiscardEdits() || editor !== target || savedDdl !== original) return;
			target.replaceValueWithHistory(original);
			forgetDraft();
		}, () => { if (open && editor === target) target.focus(); });
	}

	async function requestDraw(): Promise<void> {
		if (drawing || drawController || rangeStatus.invalid || rangeStatus.composing || !value.trim()) return;
		drawController = new AbortController();
		try {
			if (!await editor?.readyToDraw() || drawController.signal.aborted) return;
			await onDraw(value, drawController.signal, mode === 'new' && importedPlugins.length ? importedPlugins : undefined);
		} finally {
			drawController = null;
		}
	}

	/** Draw the text again, as the Draw button does: after the model was chosen anew. */
	export function redraw(): Promise<void> {
		return requestDraw();
	}

	function stopDraw(): void {
		drawController?.abort();
	}

	function handleKeydown(event: KeyboardEvent): void {
		// A nested dialog owns its keyboard events and focus boundary.
		if (!dialogEl || (event.target as Element).closest('[role="dialog"]') !== dialogEl) return;
		event.stopPropagation();
		if (event.isComposing || event.defaultPrevented) return;
		if (event.key === 'Escape') {
			event.preventDefault();
			requestClose();
		} else if (event.key === 'Tab') {
			const controls = [...dialogEl.querySelectorAll<HTMLElement>('button:not(:disabled), textarea:not(:disabled), input:not(:disabled), select:not(:disabled), summary, [tabindex="0"]')]
				.filter((el) => el.getClientRects().length > 0 && !el.closest('[inert]') && el.closest('[role="dialog"]') === dialogEl);
			const first = controls[0];
			const last = controls.at(-1);
			if (!first || !last) {
				event.preventDefault();
				dialogEl.focus();
			} else if (event.shiftKey && (document.activeElement === first || document.activeElement === dialogEl)) {
				event.preventDefault();
				last.focus();
			} else if (!event.shiftKey && (document.activeElement === last || document.activeElement === dialogEl)) {
				event.preventDefault();
				first.focus();
			}
		}
	}
</script>

<svelte:window onbeforeunload={(event) => askBeforeUnload(event, closeQuestion() !== 'none')} />

{#if open}
	<div class="ddled-backdrop" role="presentation" onclick={requestClose}></div>
	<div class="ddled-dialog" role="dialog" aria-modal="true" aria-labelledby="ddled-title" aria-describedby="ddled-subtitle" tabindex="-1" bind:this={dialogEl} onkeydown={handleKeydown}>
		<header class="ddled-head">
			<div>
				<h2 id="ddled-title">{title}</h2>
				<p id="ddled-subtitle">{subtitle}</p>
			</div>
			<button class="close-btn" type="button" disabled={drawing} onclick={requestClose} aria-label={t().closeLabel}><InkuIcon name="btn-close" /></button>
		</header>
		<div class="ddled-body">
			<DdlEditor bind:this={editor} bind:value {isJapanese} disabled={drawing} {pluginEntries} {placements} {completionWork} {apiFetch} {previewForWord} {previewForPlugin} onRanges={(status) => (rangeStatus = status)} />
			<DdlRangePreview {artworkUrl} preview={rangeStatus.preview} />
		</div>
		{#if rangeStatus.invalid}<p class="ddled-range-invalid" role="alert">{t().ddlRangeInvalid}</p>{/if}
		<div class="ddled-bottom">
			<div class="ddled-conditions">
				{#if mode === 'new'}
					<div class="ddled-import" inert={drawing}>
						<input bind:this={importInput} type="file" accept=".json,.txt,.ddl,application/json,text/plain" hidden onchange={(event) => void importFile(event)} />
						<button type="button" onclick={() => importInput?.click()}>{t().ddlImportButton}</button>
						{#if importedNames.length}<span class="ddled-import-note" role="status">{t().ddlImportedPlugins(importedNames)}</span>{/if}
						{#if importedEdits !== null}<span class="ddled-import-note" role="status">{t().ddlImportMigrated(importedEdits)}</span>{/if}
						{#if importError}<span class="ddled-error" role="alert">{importError}</span>{/if}
					</div>
				{/if}
				{#if savedDraft !== null && savedDraft === value}<span class="ddled-import-note" role="status">{t().ddlDraftSaved}</span>
				{:else if openedFromDraft}<span class="ddled-import-note" role="status">{t().ddlDraftLoaded}</span>{/if}
			</div>
			<footer class="ddled-foot">
				{#if error}<div class="ddled-error" role="alert">{error}</div>{/if}
				{#if draftRefused}<div class="ddled-error" role="alert">{t().ddlDraftRefused}</div>{/if}
				{#if drawing}
					<RunStatus variant="inline" label={t().stageImageGenerating} stage2Model={stage2ModelLabel} {elapsedMs} tokensIn={runTokensIn} tokensOut={runTokensOut} attempt={runAttempt} progress={runProgress} onStop={stopDraw} />
				{:else}
					<div class="ddled-actions">
						{#if mode === 'edit' && savedDdl !== null && onConfirmDiscard}
							<button type="button" disabled={!canDiscardEdits()} onclick={requestDiscardEdits}>{t().ddlDiscardEdits}</button>
						{/if}
						<button type="button" class="ddled-save" disabled={!draftKey || !value.trim()} onclick={saveDraft}><InkuIcon name="btn-save" />{t().ddlSaveDraft}</button>
						<button type="button" class="ddled-cancel" onclick={requestClose}>{t().pipelineCancel}</button>
						<button type="button" class="ddled-draw" disabled={!!placements?.busy || !value.trim() || rangeStatus.invalid || rangeStatus.composing} onclick={requestDraw}>{t().submitBtn}</button>
					</div>
				{/if}
			</footer>
		</div>
	</div>
{/if}

<style>
	.ddled-backdrop { position: fixed; inset: 0; z-index: 1450; background: rgba(0, 0, 0, .28); backdrop-filter: blur(2px); }
	.ddled-dialog {
		position: fixed; inset: 0; margin: auto; z-index: 1451;
		box-sizing: border-box; width: min(1360px, calc(100vw - 40px)); height: min(940px, calc(100dvh - 40px));
		display: flex; flex-direction: column; border: 1px solid var(--border2); border-radius: 12px;
		background: var(--panel2); box-shadow: 0 18px 56px rgba(0, 0, 0, .22); overflow: hidden;
	}
	.ddled-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; padding: 14px 18px; border-bottom: 1px solid var(--border); flex-shrink: 0; }
	.ddled-head h2 { margin: 0; color: var(--fg); font-size: var(--ui-font-size-16); font-weight: 500; }
	.ddled-head p { margin: 4px 0 0; color: var(--fg3); font-size: var(--ui-font-size-12); line-height: 1.5; }
	.ddled-body { display: flex; gap: 16px; min-height: 0; flex: 1; padding: 14px 18px; }
	.ddled-range-invalid { margin: 0; padding: 0 18px 10px; color: var(--danger); font-size: var(--ui-font-size-12); }
	.ddled-bottom { display: flex; align-items: flex-end; gap: 16px; padding: 10px 18px 14px; border-top: 1px solid var(--border); flex-shrink: 0; }
	.ddled-conditions { display: flex; align-items: center; gap: 18px; min-width: 0; flex: 1; }
	.ddled-import { display: flex; align-items: center; gap: 8px; min-width: 0; }
	.ddled-import button { border: 1px solid var(--border2); border-radius: var(--btn-sm-radius); padding: 6px 12px; background: var(--panel); color: var(--fg2); font: inherit; font-size: var(--btn-sm-font-size); cursor: pointer; white-space: nowrap; }
	.ddled-import-note { color: var(--fg3); font-size: var(--ui-font-size-12); line-height: 1.4; }
	.ddled-foot { display: flex; flex-direction: column; gap: 8px; min-width: 0; max-width: 44%; }
	.ddled-error { max-height: 80px; overflow: auto; color: var(--danger); font-size: var(--ui-font-size-12); overflow-wrap: anywhere; }
	.ddled-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; }
	.ddled-actions button { border: 1px solid var(--border2); border-radius: var(--btn-sm-radius); padding: 8px 18px; background: var(--panel); color: var(--fg2); font: inherit; font-size: var(--btn-sm-font-size); cursor: pointer; }
	.ddled-actions .ddled-save { display: inline-flex; align-items: center; justify-content: center; gap: 5px; }
	.ddled-actions .ddled-draw { border-color: var(--action-bg); background: var(--action-bg); color: var(--action-fg); min-width: 96px; }
	.ddled-actions .ddled-draw:hover:not(:disabled) { background: var(--action-hover); }
	button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
	button:disabled { opacity: .5; cursor: not-allowed; }
	@media (max-width: 760px) {
		.ddled-dialog { width: calc(100vw - 16px); height: calc(100dvh - 16px); }
		.ddled-head { padding: 12px; gap: 8px; }
		.ddled-body { padding: 10px 12px; flex-direction: column; gap: 8px; }
		.ddled-bottom { flex-direction: column; align-items: stretch; gap: 10px; padding: 8px 12px 12px; }
		.ddled-conditions { gap: 8px; flex-wrap: wrap; max-height: 26dvh; overflow: auto; }
		.ddled-foot { max-width: none; }
	}
</style>
