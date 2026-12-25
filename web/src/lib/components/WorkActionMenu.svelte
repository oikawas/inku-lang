<script module lang="ts">
	export type WorkAction = 'grab' | 'layout' | 'color-catalog' | 'color-arrangement' | 'ground' | 'tool' | 'description' | 'instructions' | 'sketch-grain' | 'models' | 'composition-form';

	let lastWorkActionTrigger: HTMLButtonElement | null = null;

	export function restoreWorkActionFocus(): boolean {
		if (!lastWorkActionTrigger?.isConnected) return false;
		lastWorkActionTrigger.focus();
		return true;
	}
</script>

<script lang="ts">
	import { placementWord } from '$lib/features/ddl-editor/placement-states';
	import { getContext, tick } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import type { InkuIconName } from '$lib/icons/inkuIconShapes';
	import { heldBy, heldWords } from '$lib/features/history/hand-moves';
	import type { LineageGraph, LineageNode } from '$lib/features/history/types';

	type Props = {
		placements?: import('$lib/features/ddl-editor/placements.svelte').Placements;
		node: LineageNode | null;
		/** The lineage the node was read from: it tells why the description is held. */
		graph: LineageGraph | null;
		isJapanese: boolean;
		variant: 'card' | 'header';
		open: boolean;
		available?: boolean;
		unavailableReason?: string;
		/** Why the things of this work cannot be moved; null when they can. */
		grabBlocked?: string | null;
		onRequestOpen?: () => void | Promise<void>;
		onOpenChange: (open: boolean) => void;
		onAction: (action: WorkAction, node: LineageNode) => void | Promise<void>;
	};

	let { placements, node, graph, isJapanese, variant, open, available = undefined, unavailableReason, grabBlocked = null, onRequestOpen, onOpenChange, onAction }: Props = $props();
	const ddlToolsVisible = getContext<(() => boolean) | undefined>('ddl-tools-visible');
	// A decorative icon at the left of each choice, decided by the action and not by
	// the shown word, so the English screen carries the same glyph (icon design data extra-v2).
	const ACTION_ICON = {
		'color-catalog': 'color-catalog',
		'color-arrangement': 'label-color-scheme',
		ground: 'menu-ground',
		tool: 'menu-tool',
		grab: 'btn-grab',
		layout: 'btn-change-layout',
		instructions: 'btn-ddl-editor',
		description: 'tab-describe',
		'composition-form': 'btn-change-comp',
		'sketch-grain': 'sketch',
		models: 'drawing-model',
	} as const satisfies Record<WorkAction, InkuIconName>;
	const READS_THE_DESCRIPTION = new Set<WorkAction>(['description', 'sketch-grain', 'models', 'composition-form']);
	let triggerEl = $state<HTMLButtonElement | null>(null);
	let menuEl = $state<HTMLDivElement | null>(null);
	let wrapperEl = $state<HTMLDivElement | null>(null);
	$effect(() => {
		if (open && node) void tick().then(() => menuEl?.querySelector<HTMLButtonElement>('button')?.focus());
	});

	const selected = $derived(placements?.rows.find(p => placementWord(p) && p.index===placements?.selected));
	function choosePlacement(action:'bind'|'refit'|'again',index:number) {
		onOpenChange(false);
		placements?.offer?.(action,index);
	}
	const ddlOrigin = $derived(node?.history?.display_label === 'DDL');
	// Held by its edited DDL: the actions that read the description again are
	// shown, not offered, with the reason -- hiding them would read as missing.
	const descriptionLocked = $derived(!ddlOrigin && node?.history?.description_locked === true);
	const held = $derived(heldWords(t(), heldBy({ ...node?.history, lineage_node_id: node?.id }, graph)));
	const enabled = $derived(available ?? (!!node?.history?.id && !node?.history?.trashed));

	function toggle(event: MouseEvent): void {
		event.stopPropagation();
		if (!enabled) return;
		if (!open && onRequestOpen) {
			void onRequestOpen();
			return;
		}
		onOpenChange(!open);
	}

	function select(action: WorkAction, event: MouseEvent): void {
		event.stopPropagation();
		if (!node) return;
		if (descriptionLocked && READS_THE_DESCRIPTION.has(action)) return;
		if (action === 'grab' && grabBlocked) return;
		lastWorkActionTrigger = triggerEl;
		triggerEl?.focus();
		onOpenChange(false);
		void onAction(action, node);
	}

	function closeAndRestoreFocus(): void {
		if (!open) return;
		lastWorkActionTrigger = triggerEl;
		onOpenChange(false);
		void tick().then(() => restoreWorkActionFocus());
	}

	function onWindowKeydown(event: KeyboardEvent): void {
		if (event.key !== 'Escape' || !open) return;
		event.preventDefault();
		event.stopPropagation();
		closeAndRestoreFocus();
	}

	function onMenuKeydown(event: KeyboardEvent): void {
		if (event.key === 'Escape') { onWindowKeydown(event); return; }
		if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
		const buttons = [...(menuEl?.querySelectorAll<HTMLButtonElement>('button') ?? [])];
		if (!buttons.length) return;
		event.preventDefault();
		event.stopPropagation();
		const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
		const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1
			: (current + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
		buttons[next]?.focus();
	}
</script>

{#snippet llmMark()}<span class="work-action-llm" role="img" aria-label={t().workActionLlmMarkLabel}>LLM</span>{/snippet}

<svelte:window onkeydown={onWindowKeydown} onclick={(event) => {
	if (open && event.target instanceof Node && !wrapperEl?.contains(event.target)) onOpenChange(false);
}} />

<div bind:this={wrapperEl} data-lang={isJapanese ? 'ja' : 'en'} class:card={variant === 'card'} class:header={variant === 'header'} class="work-action-menu">
	<button
		bind:this={triggerEl}
		type="button"
		class="work-action-trigger"
		class:open
		disabled={!enabled}
		aria-haspopup="menu"
		aria-expanded={open}
		aria-label={t().workActionOpenMenu}
		title={!enabled ? unavailableReason : undefined}
		onclick={toggle}
	>
		{#if variant === 'card'}
			<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="1"></circle><circle cx="19" cy="12" r="1"></circle><circle cx="5" cy="12" r="1"></circle></svg>
		{:else}
			<InkuIcon name="btn-refine" /><span>{t().workActionRefine}</span><span aria-hidden="true">▾</span>
		{/if}
	</button>
	{#if open && node}
		<div bind:this={menuEl} class="work-action-dropdown" role="menu" tabindex="-1" onkeydown={onMenuKeydown}>
			<div class="work-action-title">
				{t().workActionMenuTitle}
				{#if ddlOrigin}<span class="work-action-origin">{t().workActionDdlOrigin}</span>{/if}
				{#if descriptionLocked}<span class="work-action-origin">{held.mark}</span>{/if}
			</div>
			{#if placements?.offer && placements.rows.some(placementWord)}
				<div class="work-action-group" role="group" aria-label={t().placementAll}>
					{#if selected && (selected.state==='placed'||selected.state==='unrecorded')}
						<div class="work-action-group-label">{selected.label}</div>
						{#if selected.state==='unrecorded' || selected.flags.includes('reference_moved')}
							<button type="button" role="menuitem" onclick={()=>choosePlacement('bind',selected!.index)}><span class="work-action-no-icon"></span><span class="work-action-label">{t().placementBind}</span></button>
						{/if}
						<button type="button" role="menuitem" onclick={()=>choosePlacement('again',selected!.index)}><InkuIcon name="btn-placement" /><span class="work-action-label">{t().placementAgain}</span>{@render llmMark()}</button>
					{/if}
					<div class="work-action-group-label">{t().placementAll}</div>
					{#if placements.rows.some(p=>p.flags.includes('off_law'))}
						<button type="button" role="menuitem" onclick={()=>choosePlacement('refit',-1)}><span class="work-action-no-icon"></span><span class="work-action-label">{t().placementFit}</span></button>
					{/if}
					<button type="button" role="menuitem" onclick={()=>choosePlacement('again',-1)}><InkuIcon name="btn-placement" /><span class="work-action-label">{t().placementAgain}</span>{@render llmMark()}</button>
				</div>
			{/if}
			<!-- Lightest first: the saved Score redrawn without the LLM, then the
			     instructions, then a new reading of the description.
			     The mark goes on the items that always call the LLM; layout and the
			     instruction editor call it only to fill a hole left in the text. -->
			<div class="work-action-group" role="group" aria-label={t().workActionGroupLook}>
				<div class="work-action-group-label" aria-hidden="true">{t().workActionGroupLook}</div>
				<button type="button" role="menuitem" onclick={(event) => select('color-catalog', event)}><InkuIcon name={ACTION_ICON['color-catalog']} /><span class="work-action-label">{t().canvasVaryColor}</span></button>
				<button type="button" role="menuitem" onclick={(event) => select('color-arrangement', event)}><InkuIcon name={ACTION_ICON['color-arrangement']} /><span class="work-action-label">{t().workActionColorArrangement}</span></button>
				<button type="button" role="menuitem" onclick={(event) => select('ground', event)}><InkuIcon name={ACTION_ICON['ground']} /><span class="work-action-label">{t().workActionGround}</span></button>
				<button type="button" role="menuitem" onclick={(event) => select('tool', event)}><InkuIcon name={ACTION_ICON['tool']} /><span class="work-action-label">{t().workActionTool}</span></button>
			</div>
			<div class="work-action-group" role="group" aria-label={t().workActionGroupForm}>
				<div class="work-action-group-label" aria-hidden="true">{t().workActionGroupForm}</div>
				<button type="button" role="menuitem" aria-disabled={!!grabBlocked} class:held={!!grabBlocked} title={grabBlocked ?? undefined} onclick={(event) => select('grab', event)}><InkuIcon name={ACTION_ICON['grab']} /><span class="work-action-label">{t().grabMoveThing}</span></button>
				{#if grabBlocked}<p class="work-action-held-note">{grabBlocked}</p>{/if}
				<button type="button" role="menuitem" onclick={(event) => select('layout', event)}><InkuIcon name={ACTION_ICON['layout']} /><span class="work-action-label">{t().canvasVaryComposition}</span></button>
				{#if ddlToolsVisible?.() !== false}<button type="button" role="menuitem" onclick={(event) => select('instructions', event)}><InkuIcon name={ACTION_ICON['instructions']} /><span class="work-action-label">{t().workActionInstructions}</span></button>{/if}
			</div>
			{#if !ddlOrigin}
				<div class="work-action-group" role="group" aria-label={t().workActionGroupDescription}>
					<div class="work-action-group-label" aria-hidden="true">{t().workActionGroupDescription}</div>
					<button type="button" role="menuitem" aria-disabled={descriptionLocked} class:held={descriptionLocked} title={descriptionLocked ? held.reason : undefined} onclick={(event) => select('description', event)}><InkuIcon name={ACTION_ICON['description']} /><span class="work-action-label">{t().workActionDescription}</span>{@render llmMark()}</button>
					<button type="button" role="menuitem" aria-disabled={descriptionLocked} class:held={descriptionLocked} title={descriptionLocked ? held.reason : undefined} onclick={(event) => select('composition-form', event)}><InkuIcon name={ACTION_ICON['composition-form']} /><span class="work-action-label">{t().workActionComposition}</span>{@render llmMark()}</button>
					<button type="button" role="menuitem" aria-disabled={descriptionLocked} class:held={descriptionLocked} title={descriptionLocked ? held.reason : undefined} onclick={(event) => select('sketch-grain', event)}><InkuIcon name={ACTION_ICON['sketch-grain']} /><span class="work-action-label">{t().workActionSketchGrain}</span>{@render llmMark()}</button>
					<button type="button" role="menuitem" aria-disabled={descriptionLocked} class:held={descriptionLocked} title={descriptionLocked ? held.reason : undefined} onclick={(event) => select('models', event)}><InkuIcon name={ACTION_ICON['models']} /><span class="work-action-label">{t().workActionModels}</span>{@render llmMark()}</button>
					{#if descriptionLocked}<p class="work-action-held-note">{held.reason}</p>{/if}
				</div>
			{/if}
		</div>
	{/if}
</div>

<style>
	.work-action-menu { position: relative; display: inline-flex; }
	.work-action-menu.card { position: absolute; top: 6px; right: 6px; z-index: 3; }
	.work-action-trigger { border: 1px solid var(--border2); background: var(--panel); color: var(--fg); font: inherit; cursor: pointer; }
	.work-action-trigger:disabled { cursor: default; opacity: .55; }
	.work-action-dropdown button.held, .work-action-dropdown button.held:hover { opacity: .5; cursor: not-allowed; background: transparent; }
	.work-action-held-note { margin: 4px 10px 6px; max-width: 260px; color: var(--fg3); font-size: var(--ui-font-size-10); line-height: 1.5; white-space: normal; }
	.work-action-menu.card .work-action-trigger { display: grid; place-items: center; width: 28px; height: 28px; border: 0; padding: 0; border-radius: var(--btn-sm-radius); background: color-mix(in srgb, var(--panel) 88%, transparent); color: var(--fg2); }
	.work-action-menu.card .work-action-trigger:hover:not(:disabled) { background: var(--bg2); color: var(--fg); }
	.work-action-menu.header .work-action-trigger { display: inline-flex; align-items: center; gap: 5px; border-radius: var(--btn-sm-radius); padding: var(--btn-sm-padding); font-size: var(--btn-sm-font-size); font-weight: 600; white-space: nowrap; }
	.work-action-menu.header .work-action-trigger:hover:not(:disabled), .work-action-menu.header .work-action-trigger.open { border-color: var(--accent); background: var(--accent-light); }
	.work-action-dropdown { position: absolute; z-index: 100; min-width: 210px; border: 1px solid var(--border2); border-radius: 6px; padding: 0 0 4px; overflow: hidden; background: var(--panel); box-shadow: 0 6px 20px rgba(0, 0, 0, 0.35); display: flex; flex-direction: column; }
	.work-action-menu.card .work-action-dropdown { top: 27px; right: 0; }
	.work-action-menu.header .work-action-dropdown { top: calc(100% + 6px); right: 0; }
	.work-action-dropdown button { border: 0; background: transparent; color: var(--fg); padding: 6px 13px; font: inherit; font-size: var(--ui-font-size-12); line-height: 1.35; text-align: left; cursor: pointer; width: 100%; box-sizing: border-box; }
	.work-action-dropdown button:hover { background: var(--bg2); }
	/* Icon at the left, the word beside it (flex: 1), the LLM mark at the right edge; every word starts at the same place with or without a mark. */
	.work-action-dropdown button[role='menuitem'] { display: flex; align-items: center; gap: 6px; }
	/* An item with no icon keeps the icon's room, so its word lines up with the others. */
	.work-action-no-icon { flex: none; width: calc(16px * var(--ui-text-scale)); }
	.work-action-label { flex: 1; min-width: 0; }
	.work-action-dropdown button:has(.work-action-llm) .work-action-llm { margin-left: 6px; }
	/* One line each: the menu widens to its longest item with its mark rather
	   than folding "写生なし／ありで描き直す" under it (210px wrapped it on Build 1269). */
	.work-action-dropdown > .work-action-group > button { white-space: nowrap; }
	.work-action-group + .work-action-group { margin-top: 4px; border-top: 1px solid var(--border); }
	.work-action-group-label { padding: 6px 13px 2px; color: var(--fg3); font-size: var(--ui-font-size-10); font-weight: 600; letter-spacing: 0.04em; }
	.work-action-llm { flex-shrink: 0; padding: 0 4px; border: 1px solid var(--border2); border-radius: 3px; color: var(--fg3); font-size: var(--ui-font-size-9); font-weight: 600; line-height: 1.5; letter-spacing: 0.04em; }
	.work-action-title { margin-bottom: 4px; padding: 7px 13px; border-bottom: 1px solid var(--accent); background: color-mix(in srgb, var(--accent) 14%, var(--panel)); color: var(--fg); font-size: var(--ui-font-size-12); font-weight: 700; letter-spacing: 0.08em; }
	.work-action-origin { display: block; margin-top: 2px; color: var(--fg2); font-size: var(--ui-font-size-12); font-weight: 500; letter-spacing: 0.02em; }
</style>
