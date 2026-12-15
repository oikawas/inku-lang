<script lang="ts">
    import type {Placements} from '$lib/features/ddl-editor/placements.svelte';
	import Tooltip from './Tooltip.svelte';
	import InkuIcon from './InkuIcon.svelte';
	import type { ResolvedInstructionLang } from '$lib/instructionLang';
	import { t } from '$lib/i18n/index.svelte';
	import { hasDdlBody } from '$lib/ddl-source';
	import DdlEditor from './DdlEditor.svelte';
	import type { RangeEditorStatus } from '$lib/features/ddl-editor/codemirror-ranges';
	import type { CompletionRangeWork } from '$lib/features/ddl-editor/completion-range-states';
	import type { ApiFetch } from '$lib/transport/api-fetch';
	import type { PluginEntry, PreviewForPlugin, PreviewForWord } from '$lib/features/ddl-editor/types';
	import { scanNumericRanges, type CompositionRange, type RangePreview } from '$lib/composition-ranges';

	type Props = {
		/** The single source used for display, editing, and replay. */
		ddl: string;
		savedDdl?: string | null;
		onConfirmDiscard?: (run: () => void, cancel: () => void) => void;
		label: string;
		newAction?: import('svelte').Snippet;
		onEdit?: (() => void) | null;
		editDisabled?: boolean;
		/** Perform the shown DDL again through Stage 2. Omitted = no button. */
		onPaint?: (() => void) | null;
		/** Set by the caller while a run is in flight; empty DDL disables on its own. */
		paintDisabled?: boolean;
		/** Status + stop panel for the run this button started. Sits under the button. */
		runStatus?: import('svelte').Snippet | null;
		/** The language the DDL is read in; it names the heading. Omitted = `label`. */
		lang?: ResolvedInstructionLang | null;
		ranges?: CompositionRange[];
		placements?: Placements;
        historyId?:string; placementModel?:string; modelLabel?:string; onReposition?:(id:string,node:string)=>Promise<void>;
        completionWork?: CompletionRangeWork | null;
		apiFetch?: ApiFetch;
		workKey?: unknown;
		onDdlChange?: ((ddl: string) => void) | null;
		onRangePreview?: ((preview: RangePreview | null) => void) | null;
		pluginEntries?: PluginEntry[];
		previewForWord: PreviewForWord;
		previewForPlugin: PreviewForPlugin;
		/** The lines (from 0) of the chunk whose thing is pointed at, and the line under the pointer (step 1c). */
		activeLines?: readonly number[];
		onLineHover?: ((line: number | null) => void) | null;
	};

	let { ddl, savedDdl = null, onConfirmDiscard, label, newAction, onEdit = null, editDisabled = false, onPaint = null, paintDisabled = false, runStatus = null, lang = null, ranges = [], placements, historyId,placementModel,modelLabel,onReposition,completionWork = null, apiFetch, workKey = null, onDdlChange = null, onRangePreview = null, pluginEntries = [], previewForWord, previewForPlugin, activeLines = [], onLineHover = null }: Props = $props();
	let editor = $state<DdlEditor | null>(null);
	let rangeStatus = $state<RangeEditorStatus>({ preview: null, invalid: false, composing: false });

	const primaryLabel = $derived(lang ? t().ddlLabelIn(lang) : label);
	const readOnly = $derived(editDisabled || !onDdlChange);
	const invalidSource = $derived(rangeStatus.invalid || scanNumericRanges(ddl).some((range) => !range.bounds));
	const paintBlocked = $derived(paintDisabled || !hasDdlBody(ddl) || !!placements?.busy || invalidSource || rangeStatus.composing);

	function updateRangeStatus(status: RangeEditorStatus): void {
		rangeStatus = status;
		onRangePreview?.(status.preview);
	}
	export function insertWord(word: string): void { if (!readOnly) editor?.insertWord(word); }
	export function revealLine(line: number): void { editor?.revealLine(line); }
	function canDiscardEdits(): boolean {
		return savedDdl !== null && !!onConfirmDiscard && !readOnly && !paintDisabled && !rangeStatus.composing && ddl !== savedDdl;
	}
	function requestDiscardEdits(): void {
		const target = editor, original = savedDdl, targetWork = workKey;
		if (!canDiscardEdits() || !target || original === null) return;
		onConfirmDiscard?.(() => {
			if (!canDiscardEdits() || editor !== target || workKey !== targetWork || savedDdl !== original) return;
			placements?.reset();
			target.replaceValueWithHistory(original);
		}, () => { if (editor === target && workKey === targetWork) target.focus(); });
	}
</script>

<div class="ddl-viewer" class:placing={placements?.busy}>
	<div class="ddl-viewer-head">
		<!-- The slot, not the label, pushes the buttons right: the note wraps the label. -->
		<span class="ddl-viewer-label-slot">
			{#if lang}
				<!-- The note opens up and to the right of the heading's start: the
				     panel clips it at its bottom edge and must not widen. -->
				<Tooltip placement="top-right" text={t().tooltipDdlLang}>
					<span class="ddl-viewer-label"><InkuIcon name="label-ddl" />{primaryLabel}</span>
				</Tooltip>
			{:else}
				<span class="ddl-viewer-label"><InkuIcon name="label-ddl" />{primaryLabel}</span>
			{/if}
		</span>
		{#if newAction}<span class="ddl-new-action">{@render newAction()}</span>{/if}
		{#if onEdit}
			<Tooltip placement="left" text={t().tooltipDdlEdit}>
				<button class="ghost-btn has-icon" type="button" disabled={editDisabled} onclick={() => onEdit?.()}><InkuIcon name="btn-ddl-editor" />{t().ddlEditButton}</button>
			</Tooltip>
		{/if}
	</div>
	<div class="ddl-viewer-body">
		{#key workKey}
			<DdlEditor
				bind:this={editor}
				value={ddl}
				isJapanese={t().code === 'ja'}
				disabled={readOnly}
				compact
				{ranges}
				{completionWork} {placements} {historyId} {placementModel} {modelLabel} {onReposition}
				{apiFetch}
				{pluginEntries}
				{previewForWord}
				{previewForPlugin}
				onChange={onDdlChange ?? undefined}
				onRanges={updateRangeStatus}
				{activeLines}
				onLineHover={onLineHover ?? undefined}
			/>
		{/key}
	</div>
	{#if invalidSource}<div class="ddl-range-error" role="status">{t().ddlRangeInvalid}</div>{/if}
	{#if onPaint || (savedDdl !== null && onConfirmDiscard)}
		<div class="ddl-viewer-actions">
			{#if savedDdl !== null && onConfirmDiscard}
				<button class="ghost-btn has-icon" type="button" disabled={!canDiscardEdits()} onclick={requestDiscardEdits}><InkuIcon name="btn-discard" />{t().ddlDiscardEdits}</button>
			{/if}
			{#if onPaint}
				<Tooltip placement="left" text={t().tooltipDdlPaint}>
					<button class="ghost-btn has-icon" type="button" disabled={paintBlocked} onclick={async () => { if (await editor?.readyToDraw() && !paintBlocked) await onPaint?.(); }}><InkuIcon name="btn-replay-ddl" />{t().replayFromDdlButton}</button>
				</Tooltip>
			{/if}
		</div>
	{/if}
	{#if runStatus}{@render runStatus()}{/if}
</div>

<style>
	.ddl-viewer {
		display: flex;
		flex-direction: column;
		gap: 8px;
		min-width: 0;
	}
	.ddl-viewer-head {
		position: sticky; top: -14px; z-index: 3; background: var(--bg);
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 8px;
	}
	.ddl-viewer-label-slot {
		margin-right: auto;
	}
	.ddl-viewer-label {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		font-size: var(--ui-font-size-12);
		font-weight: 600;
		color: var(--fg2);
	}
	.ddl-viewer-body {
		padding: 2px 0 2px 12px;
		border-left: 2px solid var(--border2);
		background: transparent;
		color: var(--fg);
		font-family: inherit;
		font-size: var(--ui-font-size-14);
		line-height: 1.78;
		white-space: pre-wrap;
		word-break: break-word;
		tab-size: 4;
		overflow-x: auto;
	}
	.ddl-viewer-actions {
		position: sticky; bottom: -14px; z-index: 3; background: var(--bg);
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
		justify-content: flex-end;
	}
	.placing .ddl-viewer-head, .placing .ddl-viewer-actions { position: static; }
	.ddl-range-error { color: var(--error); font-size: var(--ui-font-size-12); }
</style>
