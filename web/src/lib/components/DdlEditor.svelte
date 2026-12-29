<script lang="ts">
	import { Placements } from '$lib/features/ddl-editor/placements.svelte';
    import RunStatus from './RunStatus.svelte';
	import { PipelineApi, PipelineApiError, type PipelineView } from '$lib/features/pipeline/api';
	import { PipelineController } from '$lib/features/pipeline/controller';
	import { STOP_NOTICE, type StopNotice } from '$lib/features/pipeline/stop-notice';
	import { describeDrawingApiErrorDetail } from '$lib/apiError';
	import {type PlacementAction, placementWord, placementRequest, placementStateBody, placementCheck, placementHintCount} from '$lib/features/ddl-editor/placement-states';
    import { getContext, onMount, tick } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { pluginDisplayName } from '$lib/plugin-names';
	import { resolveInstructionLang } from '$lib/instructionLang';
	import { createDdlEditor, rangeMoveInput, type DdlEditorControl, type DdlEditorOptions } from '$lib/features/ddl-editor/codemirror';
	import type { RangeAnswer, RangeEdit, RangeEditorStatus } from '$lib/features/ddl-editor/codemirror-ranges';
	import type { CompletionRangeWork } from '$lib/features/ddl-editor/completion-range-states';
	import type { ApiFetch } from '$lib/transport/api-fetch';
	import Tooltip from './Tooltip.svelte';
	import SaijikiInline from './SaijikiInline.svelte';
	import type { PluginEntry, PreviewForPlugin, PreviewForWord, SaijikiPreview } from '$lib/features/ddl-editor/types';
	import { PluginCallsQuery, type PluginCall } from '$lib/features/ddl-editor/plugin-calls';

	type Props = {
		placements?:Placements;
        historyId?:string;
		placementModel?:string;
		modelLabel?:string;
		/** The stroke limit a child placed again is drawn with: the work's recorded one (2026-11-19, the author). */
		repositionWild?:boolean;
        onReposition?:(id:string,node:string)=>Promise<void>;
        value?: string;
		isJapanese: boolean;
		disabled?: boolean;
		/** The Describe box uses the same editor without the dialog's panels. */
		compact?: boolean;
		pluginEntries?: PluginEntry[];
		previewForWord: PreviewForWord;
		previewForPlugin: PreviewForPlugin;
		completionWork?: CompletionRangeWork | null;
		apiFetch?: ApiFetch;
		onRanges?: (status: RangeEditorStatus) => void;
		onChange?: (value: string) => void;
		/** The lines (from 0) of the chunk whose thing is pointed at (step 1c). */
		activeLines?: readonly number[];
		onLineHover?: (line: number | null) => void;
	};

	let {
		placements = new Placements(),historyId,placementModel,modelLabel,repositionWild,onReposition,
        value = $bindable(''),
		isJapanese,
		disabled = false,
		compact = false,
		pluginEntries = [],
		previewForWord,
		previewForPlugin,
		completionWork = null,
		apiFetch,
		onRanges,
		onChange,
		activeLines = [],
		onLineHover,
	}: Props = $props();

	const placementWork = $derived(historyId ? { history_id: historyId } : completionWork);
	const count = $derived(placements.source === value ? placements.pending : 0);
	let rangeAnswer = $state.raw<RangeAnswer>();
	let following: Promise<void> | undefined;
	let composing: Promise<void> | undefined;
	let finishComposition: (() => void) | undefined;
	let compositionVersion = 0;
	function setComposing(active: boolean) {
		if (active && !composing) {
			compositionVersion++;
			composing = new Promise<void>(resolve => { finishComposition = resolve; });
		} else if (!active && composing) {
			finishComposition?.();
			finishComposition = undefined;
			composing = undefined;
		}
	}
	let checkNow: ((refresh?: boolean) => Promise<boolean>) | undefined;
	export async function readyToDraw(): Promise<boolean> {
		await tick();
		if (composing) return false;
		await following;
		if (composing || following) return false;
		const original = value, editor = placements, draft = placements.draft;
		await tick();
		if (original !== value) return false;
		if (checkNow && !(await checkNow())) return false;
		await tick();
		return alive && editor === placements && draft === placements.draft &&
			original === value && placements.source === original && !placements.failed &&
			!composing && !following && !rangeAnswer?.rows.some(r => !r.valid);
	}
	const active = $derived(placements.hover >= 0 ? placements.hover : placements.selected);
	let choice = $state<{action:PlacementAction;index:number}>();
	let failure = $state('');
	let run = $state.raw<PipelineView|null>(null);
	let statusNode = $state<HTMLDivElement>();
	let sending = $state(false);
	$effect(()=>{
		if(failure || sending) void tick().then(()=>statusNode?.scrollIntoView({block:'center'}));
	});
	let actionButton = $state<HTMLButtonElement>();
	let stopped = false;
	const stops = getContext<StopNotice | undefined>(STOP_NOTICE);
	let controller: PipelineController | undefined;
	function offer(action:PlacementAction,index:number) {
		if (disabled || placements.busy || placements.source!==value || (action==='again' && (!historyId || !onReposition))) return;
		placements.selected=index;
		choice={action,index};
		void tick().then(()=>actionButton?.scrollIntoView({block:'center'}));
	}
	const tags = $derived({ source: placements.source, rows: placements.rows, strings: t(), active, onAction:disabled?undefined:offer });
	let alive = true;
	onMount(() => {
		const attached = placements;
		return () => {
			alive = false;
			setComposing(false);
			attached.move = undefined;
			attached.previewTurn = undefined;
			attached.offer=undefined;
			attached.rows = [];
		};
	});
	$effect(() => {
		const source = value, fetch = apiFetch;
		const body = placementStateBody(source, placementWork, placements.draft);
		// A new query may have the same text but a different record or migration budget.
		placements.pending = 0;
		choice=undefined;
		failure='';
		if (!body || !fetch) {
			rangeAnswer = {source, rows: []}; placements.rows=[]; placements.source=source; placements.pending=0; placements.failed=false;
			return;
		}
		const controller = new AbortController();
		const check = async () => {
			try {
				const result = await placementRequest(
					fetch,
					'placement-states',
					body,
					controller.signal
				);
				if (!controller.signal.aborted && result.schema === 'inku.placement-states.v1') {
					const pending = placementHintCount(result);
					placements.failed=false;
					placements.source=source;
					placements.pending=pending;
					placements.rows = result.placements;
					rangeAnswer = { source, rows: result.ranges ?? [] };
					if (!placements.rows.some((p) => placementWord(p) && p.index === placements.selected)) placements.selected = -1;
					return true;
				}
			} catch {
				if (!controller.signal.aborted) {
					placements.failed=true; placements.rows=[]; placements.pending=0; placements.source=source;
				}
			}
			return false;
		};
		let ensure = placementCheck(check);
		const timer = setTimeout(ensure, 140);
		checkNow = (refresh = false) => {
			clearTimeout(timer);
			if (refresh) ensure = placementCheck(check);
			return ensure();
		};
		return () => {
			checkNow = undefined;
			clearTimeout(timer);
			controller.abort();
		};
	});
	async function change(
		operation: 'bind' | 'move' | 'refit' | 'again',
		index = placements.selected,
		drag?: number[]
	) {
		if (!apiFetch || disabled || placements.busy || placements.source!==value || !placements.rows.length) return;
		choice=undefined;
		failure='';
		const source = value,
			work = placementWork;
		placements.busy = true;
		placements.failed = false;
		try {
			const body = { source, placement_draft: placements.draft };
			if (operation === 'again') {
				if (!historyId || !onReposition) return;
				sending=true;
				stopped=false;
				controller=new PipelineController(new PipelineApi(apiFetch),()=>({}),v=>{run=v;});
				const view=await controller.reposition(historyId,source,index,placementModel,placements.draft,repositionWild);
				if (stopped || !alive || source!==value || work!==placementWork) return;
				const child=view.result;
				if (child?.history_id && child.lineage_node_id) await onReposition(child.history_id,child.lineage_node_id);
				else {
					const reason=view.provider_failure?.failure || view.phase.reason || view.view?.reason;
					failure=reason==='placement_failed'?t().placementRejected:
						reason?describeDrawingApiErrorDetail({code:reason,message:reason},409,t()):t().placementFailed;
				}
				return;
			}
			const result = await placementRequest(apiFetch, 'placement-rewrite', {
				...body,
				...work,
				operation,
				index: index < 0 ? undefined : index,
				drag,
				opened_source: drag && placements.rows.find(p => p.index === index)?.kind === 'range' ? source : undefined
			});
			if (!alive || disabled || source !== value || work !== placementWork) return;
			if (result.placement_draft) placements.draft = result.placement_draft;
			if (result.source && result.source !== value) control?.replaceValueWithHistory(result.source);
		} catch (cause) {
			if(!stopped || operation!=='again') failure=cause instanceof PipelineApiError
				? describeDrawingApiErrorDetail(cause.detail,cause.status,t())
				: t().placementFailed;
		} finally {
			sending=false; run=null; controller=undefined;
			placements.busy = false;
		}
	}
	$effect(() => {
		placements.offer=disabled?undefined:offer;
		placements.previewTurn = disabled || !apiFetch ? undefined : async (index, drag, signal) => {
			if (!apiFetch || placements.source !== value) return;
			const result = await placementRequest(apiFetch, 'placement-rewrite', {
				...placementWork, source: value, placement_draft: placements.draft, operation: 'move', index, drag
			}, signal);
			return result.overlay;
		};
		placements.move = disabled
			? undefined
			: (i, d) => {
					void change('move', i, d);
				};
	});
    let editorHost = $state<HTMLDivElement | null>(null);
	let control = $state.raw<DdlEditorControl | null>(null);
	let activeSaijikiPreview = $state<SaijikiPreview | null>(null);
	let showVocabulary = $state(true);
	let showGuide = $state(false);
	// Ask core only on leaving a numeric edit. A stale answer cannot edit a
	// different revision, record, or work, or replace an IME preedit.
	function followRange(edit: RangeEdit) {
		const work = placementWork, draft = placements.draft, editor = placements;
		const current = () => alive && !disabled && editor === placements &&
			work === placementWork && draft === editor.draft && following === task;
		const follow = async (): Promise<void> => {
			let lastVersion = composing ? undefined : compositionVersion;
			while (true) {
				await tick();
				if (!apiFetch || !current()) return;
				// Preedit text can temporarily change even the prefix. Recheck the
				// committed source after composition ends, never the preedit.
				if (composing) {
					await composing;
					continue;
				}
				if (!value.startsWith(edit.source.slice(0, edit.end))) return;
				const source = value;
				const version = compositionVersion;
				const stale = () => source !== value || version !== compositionVersion;
				const checked = await checkNow?.(version !== lastVersion);
				lastVersion = version;
				if (!current()) return;
				if (stale()) continue;
				const input = checked && rangeMoveInput(edit, source, rangeAnswer);
				if (!input) return;
				try {
					const result = await placementRequest(apiFetch, 'placement-rewrite', {
						...work, ...input, placement_draft: draft
					});
					if (!current()) return;
					if (stale()) continue;
					if (result.source !== source && control?.followName(edit, source, result.source) === 'composing') {
						// Native input can precede the editor's composition report.
						setComposing(true);
						continue;
					}
					if (result.placement_draft) editor.draft = result.placement_draft;
				} catch {
					if (!current()) return;
					if (stale()) continue;
					editor.failed = true;
				}
				return;
			}
		};
		const task: Promise<void> = follow().finally(() => { if (following === task) following = undefined; });
		following = task;
	}
	const pluginQuery = new PluginCallsQuery();
	let calls = $state.raw<PluginCall[]>([]);
	let workEntries = $state.raw<PluginEntry[]>([]);
	let catalogKey = '';
	let callSource = $state('');
	$effect(() => {
		const source = value, work = completionWork, fetchCalls = apiFetch;
		const lang = resolveInstructionLang(source, isJapanese ? 'ja' : 'en');
		pluginQuery.cancel(); calls = []; callSource = '';
		const nextKey = JSON.stringify(work);
		if (nextKey !== catalogKey) { workEntries = []; catalogKey = nextKey; }
		if (!fetchCalls) return;
		const timer = setTimeout(() => { void pluginQuery.load(fetchCalls, work, source, lang, (result, entries) => { calls = result; workEntries = entries; callSource = source; }); }, 180);
		return () => { clearTimeout(timer); pluginQuery.cancel(); };
	});

	const lineNumbers = $derived(value.split('\n'));
	const unknownNames = $derived(calls.filter(call => call.status !== 'resolved'));
	const visibleEntries = $derived(completionWork ? workEntries : pluginEntries);
	const wordLang = $derived(resolveInstructionLang(value, isJapanese ? 'ja' : 'en'));
	function reason(call: PluginCall): string {
		const display = (name: string) => {
			const entry = visibleEntries.find(e => e.qualified_name === name || [...(e.surface_ja ?? []), ...(e.surface_en ?? [])].some(n => n.normalize('NFKC').toLowerCase() === name.normalize('NFKC').toLowerCase()));
			return entry ? pluginDisplayName(entry, wordLang) : name.includes('.') ? name : wordLang === 'ja' ? `｛${name}｝` : `{${name}}`;
		};
		return t().ddlPluginReason(call.status, call.suggestion ? display(call.suggestion) : null, (call.candidates ?? []).map(display));
	}

	function configuration(): DdlEditorOptions {
		return { isJapanese, disabled, pluginEntries: visibleEntries, rangeAnswer, onRangeEdit: followRange, previewForWord, previewForPlugin,
			pluginCallSource: callSource, pluginCalls: calls, pluginReason: reason,
			placement:tags,onPlacement:(index,select)=>{if(select)placements.selected=index;else placements.hover=index;},
			lineNumbers: !compact, cursorAtEnd: compact,
			label: t().ddlEditorInstructions, placeholder: t().ddlEditPlaceholder,
			onChange: (next) => { value = next; onChange?.(next); }, onPreview: (next) => activeSaijikiPreview = next, onRanges: (status) => { setComposing(status.composing); onRanges?.(status); },
			onLineHover: onLineHover ? (line) => onLineHover?.(line) : undefined };
	}

	onMount(() => {
		if (!editorHost) return;
		const mounted = createDdlEditor(editorHost, value, configuration());
		control = mounted;
		return () => { control = null; mounted.destroy(); onRanges?.({ preview: null, invalid: false, composing: false }); };
	});

	$effect(() => {
		control?.setValue(value);
		control?.configure(configuration());
	});

	$effect(() => { control?.highlightLines(activeLines); });

	export function revealLine(line: number): void { control?.revealLine(line); }
	export function focus(): void { void tick().then(() => control?.focus()); }
	export function insertWord(word: string): void { if (!disabled) control?.insertWord(word); }
	export function replaceValueWithHistory(next: string): void { if (!disabled) control?.replaceValueWithHistory(next); }
</script>

<section class="ddl-editor" class:compact>
	{#if !compact}
	<div class="ddl-editor-toolbar">
		<!-- The Server resolves the language by the same rule when the DDL is drawn. -->
		<Tooltip placement="bottom-right" text={t().tooltipDdlLang}>
			<div class="ddl-editor-toolbar-title">{t().ddlLabelIn(wordLang)}</div>
		</Tooltip>
		<div class="ddl-editor-toolbar-actions">
			<button
				type="button"
				class:active={showVocabulary}
				aria-pressed={showVocabulary}
				onclick={() => (showVocabulary = !showVocabulary)}
			>{t().ddlEditorVocabulary}</button>
			<button
				type="button"
				class:active={showGuide}
				aria-expanded={showGuide}
				aria-controls="ddl-editor-guide"
				onclick={() => (showGuide = !showGuide)}
			>{t().ddlEditorSyntaxGuideToggle}</button>
		</div>
		<div class="ddl-editor-status">{t().ddlEditorStatus(lineNumbers.length, value.length)}</div>
	</div>
	{/if}

	<div class="ddl-editor-workspace" class:with-vocabulary={!compact && showVocabulary} class:with-support={!compact && (showGuide || unknownNames.length > 0)}>
		<div class="ddl-editor-main">
			<div class="ddl-editor-frame" class:readonly={disabled} bind:this={editorHost}></div>
			{#if count}<p class="ddl-completion-hint" role="status"><strong>{t().placementLlm}</strong> {t().placementHint(count)}</p>{/if}
			{#if choice}
				<button type="button" bind:this={actionButton} class="placement-action" disabled={disabled || placements.busy}
					onclick={()=>choice && change(choice.action,choice.index)}>
					{choice.action==='bind'?t().placementBind:choice.action==='refit'?t().placementFit:t().placementAgain+' · '+t().placementLlm+' · '+modelLabel}
				</button>
			{/if}
			{#if sending || failure}
			<div bind:this={statusNode}>
			{#if sending}
				<RunStatus variant="inline" label={t().placementAgain} model={modelLabel}
					progress={run?.progress?{event:'progress',...run.progress}:null}
					onStop={()=>{stopped=true;if(controller)stops?.watch(controller.cancel());}} />
			{/if}
			{#if failure}<p role="alert">{failure}</p>{/if}
			</div>
			{/if}
            {#if placements.failed}<p role="alert">{t().placementFailed}</p>{/if}

			{#if !compact && (unknownNames.length > 0 || showGuide)}
				<div class="ddl-editor-support">
					{#if unknownNames.length > 0}
						<div class="ddl-unknown-names">
							<span class="ddl-unknown-title">{t().ddlUnknownNameTitle}</span>
							{#each unknownNames as unknown (unknown.start_byte)}
								<span class="ddl-unknown-row">
									<code class="ddl-unknown-name">{unknown.text}</code>
									<span class="ddl-unknown-hint">
										{reason(unknown)}
									</span>
								</span>
							{/each}
						</div>
					{/if}
					{#if showGuide}
						<details id="ddl-editor-guide" class="ddl-editor-guide" bind:open={showGuide}>
							<summary>{t().ddlEditorSyntaxGuideToggle}</summary>
							<p>{t().ddlSyntaxGuide}</p>
						</details>
					{/if}
				</div>
			{/if}
		</div>

		{#if !compact && showVocabulary}
			<div class="ddl-editor-vocabulary">
				<SaijikiInline
					bind:activePreview={activeSaijikiPreview}
					{wordLang}
					pluginEntries={visibleEntries}
					onInsertWord={insertWord}
					{previewForWord}
					{previewForPlugin}
					{disabled}
				/>
			</div>
		{/if}
	</div>
</section>

<style>
    :global(button.cm-ddl-completion-tag){cursor:pointer;text-decoration:underline}
    .placement-action{font:inherit;color:var(--fg);background:var(--bg2);border:1px solid var(--border2);padding:4px 6px;border-radius:4px;max-width:100%}
    :global(.cm-placement){text-decoration:underline dotted;text-underline-offset:3px;cursor:pointer}
    :global(.cm-placement-active){background:color-mix(in srgb,currentColor 18%,transparent)}

	.ddl-completion-hint { margin: 6px 0 0; color: var(--fg2); font-size: var(--ui-font-size-12); white-space: normal; }
	:global(.cm-ddl-completion-tag) { margin-left: 0.35em; padding: 0.08em 0.4em; border: 1px solid var(--border2); border-radius: 4px; color: var(--fg2); background: var(--bg2); font-size: var(--ui-font-size-11); white-space: nowrap; user-select: none; }
	.ddl-editor {
		display: flex;
		flex: 1;
		flex-direction: column;
		min-height: 0;
		min-width: 0;
		gap: 8px;
	}
	.ddl-editor-toolbar {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
		font-size: var(--btn-sm-font-size);
	}
	.ddl-editor-toolbar-title {
		color: var(--fg2);
		font-weight: 500;
		letter-spacing: 0.04em;
		white-space: nowrap;
	}
	.ddl-editor-toolbar-actions {
		display: flex;
		gap: 5px;
		min-width: 0;
	}
	.ddl-editor-toolbar button {
		border: 1px solid var(--border2);
		border-radius: var(--btn-sm-radius);
		padding: var(--btn-sm-padding);
		background: var(--panel);
		color: var(--fg2);
		font: inherit;
		font-size: var(--btn-sm-font-size);
		line-height: 1.25;
		cursor: pointer;
	}
	.ddl-editor-toolbar button:hover,
	.ddl-editor-toolbar button:focus-visible {
		border-color: var(--accent);
		color: var(--fg);
		outline: none;
	}
	.ddl-editor-toolbar button.active {
		border-color: var(--accent);
		background: var(--accent-light);
		color: var(--accent);
	}
	.ddl-editor-status {
		margin-left: auto;
		color: var(--fg3);
		white-space: nowrap;
	}
	.ddl-editor-workspace {
		display: grid;
		flex: 1;
		min-height: 0;
		min-width: 0;
	}
	.ddl-editor-workspace.with-vocabulary {
		grid-template-rows: minmax(180px, 50%) minmax(0, 1fr);
		gap: 10px;
	}
	.ddl-editor-workspace.with-vocabulary.with-support {
		grid-template-rows: minmax(160px, 36%) minmax(0, 1fr);
	}
	.ddl-editor-main,
	.ddl-editor-vocabulary {
		display: flex;
		flex-direction: column;
		min-width: 0;
		min-height: 0;
	}
	.ddl-editor-frame {
		flex: 1;
		min-height: 80px;
		border: 1px solid var(--accent);
		border-radius: var(--r);
		background: var(--panel);
		overflow: hidden;
	}
	.ddl-editor-frame :global(.cm-editor) { height: 100%; color: var(--fg); font-size: var(--ui-font-size-14); }
	.ddl-editor-frame :global(.cm-focused) { outline: none; }
	.ddl-editor-frame :global(.cm-scroller) { font-family: inherit; line-height: 1.7; overflow: auto; scrollbar-gutter: stable; }
	.ddl-editor-frame :global(.cm-content) { padding: 10px 11px; caret-color: var(--fg); }
	.ddl-editor-frame :global(.cm-gutters) { background: var(--bg2); color: var(--fg3); border-right: 1px solid var(--border2); }
	.ddl-editor-frame :global(.cm-lineNumbers .cm-gutterElement) { padding: 0 8px; min-width: 36px; font-variant-numeric: tabular-nums; }
	.ddl-editor-frame :global(.cm-cursor) { border-left-color: var(--fg); }
	.ddl-editor-frame :global(.cm-selectionBackground) { background: color-mix(in srgb, var(--accent) 28%, transparent) !important; }
	.ddl-editor-frame :global(.cm-placeholder) { color: var(--fg3); }
	/* The chunk of the thing pointed at (step 1c). */
	.ddl-editor-frame :global(.cm-ddl-chunk-active) { background: color-mix(in srgb, var(--accent) 14%, transparent); }
	.ddl-editor-frame :global(.cm-ddl-range-name) { text-decoration: underline dotted; text-underline-offset: 3px; cursor: pointer; }
	.ddl-editor-frame :global(.cm-tooltip) { border: 1px solid var(--border2); background: var(--panel); color: var(--fg); }
	.ddl-editor-frame :global(.cm-tooltip:has(.cm-ddl-plugin-hover)) { border: 1px solid var(--tooltip-border); border-radius: var(--r); background: var(--tooltip-bg); color: var(--tooltip-fg); box-shadow: var(--tooltip-shadow); }
	.ddl-editor-frame :global(.cm-ddl-plugin-hover) { max-width: min(440px, calc(100vw - 48px)); padding: 6px 8px; font-size: var(--ui-font-size-11); line-height: 1.45; overflow-wrap: anywhere; }
	.ddl-editor-frame :global(.cm-ddl-plugin-hover-text) { white-space: pre-line; }
	.ddl-editor-frame :global(.cm-ddl-plugin-hover img) { display: block; max-width: 100%; width: 216px; height: auto; margin-top: 6px; }
	.ddl-editor-frame :global(.cm-tooltip-autocomplete li[aria-selected]) { background: var(--accent); color: var(--panel); }
	.ddl-editor-frame.readonly { opacity: .72; }
	.compact { gap: 0; }
	.compact .ddl-editor-frame {
		min-height: 2.5em;
		border: none;
		border-radius: 0;
		background: transparent;
	}
	.compact .ddl-editor-frame :global(.cm-editor) { height: auto; }
	.compact .ddl-editor-frame :global(.cm-scroller) { max-height: none; overflow: visible; scrollbar-gutter: auto; }
	.compact .ddl-editor-frame :global(.cm-content) { padding: 2px 0; }
	.compact .ddl-editor-frame.readonly { opacity: 1; }
	.ddl-editor-support {
		display: flex;
		flex-direction: column;
		gap: 7px;
		max-height: min(210px, 35%);
		overflow: auto;
		padding-top: 8px;
	}
	.ddl-unknown-names {
		display: flex;
		flex-direction: column;
		gap: 4px;
		padding: 8px 10px;
		border: 1px solid var(--ddl-token-unknown-border);
		border-radius: var(--r);
		background: var(--ddl-token-unknown-bg);
		font-size: var(--ui-font-size-11);
		line-height: 1.5;
	}
	.ddl-unknown-title,
	.ddl-unknown-name { color: var(--ddl-token-unknown-fg); }
	.ddl-unknown-title { font-weight: 500; }
	.ddl-unknown-name { font-family: inherit; }
	.ddl-unknown-row { display: flex; flex-wrap: wrap; align-items: baseline; gap: 8px; }
	.ddl-unknown-hint { color: var(--fg2); }
	.ddl-editor-guide {
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg3);
		font-size: var(--ui-font-size-11);
		line-height: 1.55;
	}
	.ddl-editor-guide summary {
		padding: 8px 10px;
		color: var(--fg2);
		cursor: pointer;
	}
	.ddl-editor-guide p { margin: 0; padding: 0 10px 10px; white-space: pre-line; }
	.ddl-editor-vocabulary :global(.saijiki-inline) { height: 100%; }
	@media (max-width: 760px) {
		.ddl-editor-toolbar { flex-wrap: wrap; }
		.ddl-editor-status { margin-left: 0; }
	}
</style>
