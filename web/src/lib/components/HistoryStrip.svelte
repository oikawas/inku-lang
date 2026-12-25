<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { panelFoldSettings } from '$lib/features/canvas/panel-folds-settings.svelte';
	import HistoryThumbnail from '$lib/components/HistoryThumbnail.svelte';
	import LibraryPageInput from '$lib/components/LibraryPageInput.svelte';
	import CanvasWorkSearch from '$lib/features/canvas/CanvasWorkSearch.svelte';
	import { formatHistoryStripEngineVersion, historyStripHeightKey, type HistoryStripField } from '$lib/historyStripFields';
	import { textSizeSettings } from '$lib/features/appearance/text-size.svelte';
	import { groupDigits } from '$lib/formatNumber';
	import { heldBy, heldWords } from '$lib/features/history/hand-moves';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import { tooltipLayer } from '$lib/tooltipLayer';
	import LibraryModelFilterSelect from '$lib/components/LibraryModelFilterSelect.svelte';
	import type { LibraryModelFilter } from '$lib/features/library/model-filter';
	import type { ApiFetch } from '$lib/transport/api-fetch';

	import type { HistoryItem as StoredHistoryItem } from '$lib/historyManagerState.svelte';
	// The fields the strip reads, from the one HistoryItem (11-28 review F,
	// W2-09). `svg` is empty here; `svg_bytes` is the work's own weight.
	type HistoryItem = Pick<StoredHistoryItem,
		'id' | 'input' | 'source_text' | 'image_provenance' | 'ddl' | 'thinking' | 'score' | 'svg' | 'svg_bytes'
		| 'at' | 'elapsed_ms' | 'stage1_model' | 'stage2_model' | 'tokens_in' | 'tokens_out' | 'catalog_id'
		| 'render_engine_id' | 'render_engine_version' | 'lineage_generation' | 'tenkei' | 'lineage_state'
		| 'trashed' | 'starred' | 'note' | 'description_locked'
		| 'lineage_node_id' | 'lineage_parent_node_id' | 'derivation_kind' | 'derivation_metadata'>;

	type Props = {
		historyItems: HistoryItem[];
		historyTotal: number;
		historyCursor: number;
		historyPage: number;
		historyTotalPages: number;
		historyNavSpan: number;
		onOpenManager: () => void;
		onNewerPage: () => void | Promise<void>;
		onOlderPage: () => void | Promise<void>;
		onLatestPage: () => void | Promise<void>;
		onOldestPage: () => void | Promise<void>;
		onJumpPage: (page: number) => void | Promise<void>;
		onLoadItem: (item: HistoryItem) => void;
		/** ← and → on a picture: the next work newer or older, across pages, opened. */
		onNewerWork?: () => void | Promise<void>;
		onOlderWork?: () => void | Promise<void>;
		onToggleStar: (item: HistoryItem, event?: Event) => void | Promise<void>;
		interactionLocked: boolean;
		// Counted in works, so this button and the canvas's "Latest" are never in
		// disagreement about whether the newest work is already on screen.
		navLatestDisabled: boolean;
		navNewerPageDisabled: boolean;
		navOlderPageDisabled: boolean;
		// Counted in works too, so the two ends of the listing answer alike.
		navOldestDisabled: boolean;
		/** Said when the filter was cleared for the user rather than by them. */
		starredFilterClearedNotice: string | null;
		historyStarredOnly: boolean;
		onSetStarredOnly: (value: boolean) => void;
		historyForRevisionOnly: boolean;
		onSetForRevisionOnly: (value: boolean) => void;
		historyForShareOnly: boolean;
		onSetForShareOnly: (value: boolean) => void;
		/** The model filter (2026-12-08); null for every model. */
		historyModelFilter?: LibraryModelFilter | null;
		onSetModelFilter?: (value: LibraryModelFilter | null) => void;
		/** Asks the Server which models the works used, for the model filter. */
		apiFetch?: ApiFetch;
		singleUserMode?: boolean;
		historyIndexLabel: (index: number) => number;
		historyModelStage1Short: (item: HistoryItem) => string;
		historyModelStage1Full: (item: HistoryItem) => string;
		historyModelStage2Full: (item: HistoryItem) => string;
		formatHistoryDate: (at: number) => string;
		catalogName: (id: string | null | undefined) => string;
		isJapanese: boolean;
		developerMode: boolean;
		/** Up to three, in the order they are declared. Empty means pictures only. */
		historyStripFields: HistoryStripField[];
		search: string;
		searchBusy: boolean;
		searchFailed: boolean;
		/** A search or a mark narrows the listing, so none found is an answer, not an empty history. */
		filtered: boolean;
		onSearch: (value: string) => void;
		/** Turns every filter off and empties the search. */
		onClearFilters: () => void;
	};

	let {
		historyItems,
		historyTotal,
		historyCursor,
		historyPage,
		historyTotalPages,
		historyNavSpan,
		onOpenManager,
		onNewerPage,
		onOlderPage,
		onLatestPage,
		onOldestPage,
		onJumpPage,
		onLoadItem,
		onNewerWork,
		onOlderWork,
		onToggleStar,
		interactionLocked,
		navLatestDisabled,
		navNewerPageDisabled,
		navOlderPageDisabled,
		navOldestDisabled,
		starredFilterClearedNotice,
		historyStarredOnly,
		onSetStarredOnly,
		historyForRevisionOnly,
		onSetForRevisionOnly,
		historyForShareOnly,
		onSetForShareOnly,
		historyModelFilter = null,
		onSetModelFilter = () => {},
		apiFetch,
		singleUserMode = false,
		historyIndexLabel,
		historyModelStage1Short,
		historyModelStage1Full,
		historyModelStage2Full,
		formatHistoryDate,
		catalogName,
		isJapanese,
		developerMode,
		historyStripFields,
		search = $bindable(''),
		searchBusy,
		searchFailed,
		filtered,
		onSearch,
		onClearFilters
	}: Props = $props();

	/** What a picture is of, over it while the pointer is there. The work's own facts
	 *  and no help text, so turning the tooltips off leaves it. */
	function workTooltip(bubble: HTMLElement) {
		return tooltipLayer(bubble.parentElement!, bubble, { placement: () => 'top', gap: 6, onFocus: false });
	}

	// Kept in this browser (2026-12-08): see features/canvas/panel-folds.ts.
	const historyCollapsed = $derived(panelFoldSettings.historyCollapsed);
	// Kept on screen while it finds nothing, so the search and the filters that
	// emptied it are still there to be changed.
	const noCandidates = $derived(filtered && historyTotal === 0 && !searchBusy && !searchFailed);
	// A search, and clearing one, empties the strip before it asks; once the
	// strip has held works, the tile holds the place until the answer.
	let heldWorks = $state(false);
	$effect(() => {
		if (historyTotal > 0) heldWorks = true;
	});
	const searching = $derived((filtered || heldWorks) && historyItems.length === 0 && searchBusy);
	// Within one text size and field set, a shorter page does not move the canvas.
	let stripHeight = $state(0);
	let keptHeights = $state<Record<string, number>>({});
	const heightKey = $derived(historyStripHeightKey(historyStripFields, textSizeSettings.step));
	const keptHeight = $derived(keptHeights[heightKey] ?? 0);
	$effect(() => {
		const height = stripHeight;
		untrack(() => {
			if (height > (keptHeights[heightKey] ?? 0)) keptHeights[heightKey] = height;
		});
	});
	// A new key can have the same measured height as the previous one, so the
	// clientHeight binding may not change. Measure after the new style applies.
	$effect(() => {
		const key = heightKey;
		let active = true;
		void tick().then(() => {
			if (!active) return;
			const height = thumbStrip?.clientHeight ?? 0;
			untrack(() => {
				if (height > (keptHeights[key] ?? 0)) keptHeights[key] = height;
			});
		});
		return () => { active = false; };
	});

	function lineageGenerationLabel(item: HistoryItem): string {
		if (!item.lineage_generation) return isJapanese ? '独立作品' : 'Standalone';
		return isJapanese ? `第${item.lineage_generation}世代` : `Gen. ${item.lineage_generation}`;
	}

	/** The work's own size, as the file the reader would export.
	 *
	 *  Read from `svg_bytes`, never counted from `item.svg`: the listing that
	 *  fills this strip asks for `include_svg=false`, so `svg` arrives empty and
	 *  counting it reported every work but the open one as 0 B. */
	function fileSizeLabel(item: HistoryItem): string {
		const bytes = item.svg_bytes ?? 0;
		if (bytes < 1024) return `${bytes} B`;
		if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
		return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
	}

	/** What one chosen field says about one work, and what the hover shows.
	 *
	 *  The tile uses compact model tokens; the hover keeps the full name. */
	function stripFieldText(field: HistoryStripField, item: HistoryItem): { short: string; full: string } {
		if (field === 'generation') {
			const label = lineageGenerationLabel(item);
			return { short: label, full: label };
		}
		if (field === 'model') {
			return { short: historyModelStage1Short(item), full: historyModelStage1Full(item) };
		}
		if (field === 'engine_version') {
			const version = formatHistoryStripEngineVersion(item.render_engine_version, t().historyVersionNotRecorded);
			return { short: version, full: version };
		}
		const size = fileSizeLabel(item);
		return { short: size, full: size };
	}

	function lineageStateLabel(item: HistoryItem): string {
		if (item.lineage_state === 'tombstone') return isJapanese ? '削除済み' : 'Deleted';
		return item.lineage_generation ? (isJapanese ? '通常作品' : 'Active') : (isJapanese ? '系譜なし' : 'No lineage');
	}

	// The work, not where it was sitting. A position is only the work that was
	// pressed for as long as the listing stands still, and it does not: a save in
	// another window is taken in at the front every twelve seconds.
	function handleThumbKeydown(event: KeyboardEvent, item: HistoryItem) {
		if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
			event.preventDefault();
			if (interactionLocked) return;
			// The strip runs newest on the left, as the buttons above it do.
			void moveByKey(event.key === 'ArrowLeft' ? onNewerWork : onOlderWork);
			return;
		}
		if (event.key !== 'Enter' && event.key !== ' ') return;
		event.preventDefault();
		if (interactionLocked) return;
		onLoadItem(item);
	}


	let thumbStrip = $state<HTMLDivElement | null>(null);

	// The move may fetch another page, which replaces the picture that had the
	// focus, so the focus follows the work that opened rather than the old tile.
	async function moveByKey(move: (() => void | Promise<void>) | undefined): Promise<void> {
		if (!move) return;
		await move();
		await tick();
		const current = thumbStrip?.querySelector<HTMLElement>('.thumb.current');
		current?.focus();
		current?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
	}
</script>

{#if historyTotal > 0 || filtered || searching}
	<div class="history-strip" class:collapsed={historyCollapsed} class:locked={interactionLocked}>
		<div class="history-head">
			<div class="history-head-left">
				<button class="history-title-btn" onclick={onOpenManager} disabled={interactionLocked}>
					<InkuIcon name="btn-history" /><span>{t().historyTitle} <span class="history-count">({groupDigits(historyTotal)})</span> ▸</span>
					<!-- Folded, the strip shows none of its filters, so the button says they are on. -->
					{#if historyCollapsed && filtered}<span class="history-filtering">{t().historyFiltering}</span>{/if}
				</button>
				{#if historyCollapsed && filtered}
					<button class="ghost-btn" type="button" disabled={interactionLocked} onclick={onClearFilters}>{t().historyClearConditions}</button>
				{/if}
				{#if !historyCollapsed}
					<div class="history-filter-group" role="group" aria-label={t().historyFilterLabel}>
						<span class="history-filter-label">{t().historyFilterLabel}</span>
						<button
							class="ghost-btn history-filter-btn"
							class:ghost-active={historyStarredOnly}
							aria-pressed={historyStarredOnly}
							onclick={() => onSetStarredOnly(!historyStarredOnly)}
						><InkuIcon name={historyStarredOnly ? 'btn-star-filled' : 'btn-star'} />{t().historyStarredOnly}</button>
						<button
							class="ghost-btn history-filter-btn"
							class:ghost-active={historyForRevisionOnly}
							aria-pressed={historyForRevisionOnly}
							onclick={() => onSetForRevisionOnly(!historyForRevisionOnly)}
						><InkuIcon name="btn-flag" />{t().historyForRevisionOnly}</button>
						{#if !singleUserMode}
							<button
								class="ghost-btn history-filter-btn"
								class:ghost-active={historyForShareOnly}
								aria-pressed={historyForShareOnly}
								onclick={() => onSetForShareOnly(!historyForShareOnly)}
							><InkuIcon name="btn-share" />{t().historyForShareOnly}</button>
						{/if}
						{#if apiFetch}
							<Tooltip placement="bottom" wide text={t().tooltipHistoryModelFilter}>
								<LibraryModelFilterSelect value={historyModelFilter} {apiFetch} onChange={onSetModelFilter} />
							</Tooltip>
						{/if}
					</div>
					<CanvasWorkSearch bind:value={search} busy={searchBusy} failed={searchFailed} {onSearch} />
					<!-- Always holds its place, so turning a condition on moves nothing. -->
					<button class="ghost-btn history-clear-conditions" type="button" disabled={!filtered} onclick={onClearFilters}>{t().historyClearConditions}</button>
				{/if}
				{#if interactionLocked}
					<div class="history-lock-badge" role="status" aria-live="polite">
						<span class="lock-icon" aria-hidden="true">◇</span>
						<span>{t().historyLockedDuringDemo}</span>
					</div>
				{/if}
			</div>
			<div class="history-head-actions">
				{#if !historyCollapsed}
					<div class="history-page-nav">
						<button class="ghost-btn history-latest-btn" onclick={onLatestPage} disabled={interactionLocked || navLatestDisabled}>{t().historyLatest}</button>
						<button class="ghost-btn has-icon history-nav-btn" onclick={onNewerPage} disabled={interactionLocked || navNewerPageDisabled}><InkuIcon name="nav-arrow-left" />{t().historyNewerPage(historyNavSpan)}</button>
						<span class="history-page-indicator"><LibraryPageInput current={historyPage + 1} total={historyTotalPages} disabled={interactionLocked || searchBusy || historyTotal === 0} onJump={onJumpPage} /></span>
						<button class="ghost-btn has-icon history-nav-btn" onclick={onOlderPage} disabled={interactionLocked || navOlderPageDisabled}>{t().historyOlderPage(historyNavSpan)}<InkuIcon name="nav-arrow-right" /></button>
						<button class="ghost-btn history-oldest-btn" onclick={onOldestPage} disabled={interactionLocked || navOldestDisabled}>{t().historyOldest}</button>
					</div>
				{/if}
				<button
					class="ghost-btn history-collapse-btn"
					onclick={panelFoldSettings.toggleHistory}
					aria-label={historyCollapsed ? t().historyExpand : t().historyCollapse}
					title={historyCollapsed ? t().historyExpand : t().historyCollapse}
				>
					<InkuIcon name={historyCollapsed ? 'history-expand' : 'history-collapse'} />
				</button>
			</div>
		</div>
		{#if starredFilterClearedNotice}
			<div class="history-filter-notice" role="status" aria-live="polite">{starredFilterClearedNotice}</div>
		{/if}
		{#if !historyCollapsed}
			<div class="thumb-strip" bind:this={thumbStrip} bind:clientHeight={stripHeight} style:min-height={keptHeight ? `${keptHeight}px` : null}>
				{#each historyItems as it, i (it.id ?? it.at)}
					<div
						class="thumb"
						class:current={i === historyCursor}
						data-selects-work
						onclick={() => !interactionLocked && onLoadItem(it)}
						onkeydown={(event) => handleThumbKeydown(event, it)}
						role="button"
						aria-label={it.image_provenance ?? it.source_text ?? it.input}
						tabindex={interactionLocked ? -1 : 0}
					>
						<div class="thumb-tooltip" popover="manual" use:workTooltip>
							<div class="tooltip-title">#{historyIndexLabel(i)}</div>
							<div class="tooltip-row tooltip-description"><span>{it.image_provenance != null ? t().imageProvenanceLabel : t().inputSectionLabel}</span><strong>{it.image_provenance ?? it.source_text ?? it.input}</strong></div>
							<div class="tooltip-row"><span>{t().historyModelInterpretation}</span><strong>{historyModelStage1Full(it)}</strong></div>
							<div class="tooltip-row"><span>{t().historyModelCompletion}</span><strong>{historyModelStage2Full(it)}</strong></div>
							<div class="tooltip-row"><span>{t().historyTooltipSavedAt}</span><strong>{formatHistoryDate(it.at)}</strong></div>
							<div class="tooltip-row"><span>{isJapanese ? '世代' : 'Gen.'}</span><strong>{lineageGenerationLabel(it)}</strong></div>
							<!-- Only a work saved before the staffage axis was folded away (v2.11.0)
							     carries a level, and only a developer is shown it. -->
							{#if developerMode && it.tenkei}<div class="tooltip-row"><span>{isJapanese ? '添景' : 'Staffage'}</span><strong>{it.tenkei}</strong></div>{/if}
							<div class="tooltip-row"><span>{isJapanese ? '状態' : 'State'}</span><strong>{lineageStateLabel(it)}</strong></div>
							{#if it.description_locked}<div class="tooltip-row"><span>{t().inputSectionLabel}</span><strong>{heldWords(t(), heldBy(it, null)).mark}</strong></div>{/if}
							<div class="tooltip-row"><span>{t().historyTooltipColorCatalog}</span><strong>{catalogName(it.catalog_id)}</strong></div>
							<div class="tooltip-row"><span>{t().historyPreviewRenderVersion}</span><strong>{it.render_engine_version || t().historyVersionNotRecorded}</strong></div>
						</div>
						<!-- The badge sits on the picture, so a taller meta row under it
						     cannot cover the badge or be covered by it. -->
						<div class="thumb-picture">
							<HistoryThumbnail item={it} size="strip" />
							{#if i === historyCursor}
								<div class="thumb-current-badge">{t().historyCurrentBadge}</div>
							{/if}
						</div>
						{#if it.description_locked}
							<!-- Held by its DDL: a mark, not a control. -->
							{@const heldMark = heldWords(t(), heldBy(it, null)).badge}
							<span class="thumb-held-badge" title={heldMark} aria-label={heldMark}><svg viewBox="0 0 24 24" width="10" height="10" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2"></rect><path d="M8 11V7a4 4 0 0 1 8 0v4"></path></svg></span>
						{/if}
						<Tooltip placement="right" text={it.starred ? t().starOn : t().starOff}>
							<button
								class="thumb-star"
								class:starred={!!it.starred}
								onclick={(event) => onToggleStar(it, event)}
								aria-label={it.starred ? t().starOn : t().starOff}
							>
								<InkuIcon name={it.starred ? 'btn-star-filled' : 'btn-star'} />
							</button>
						</Tooltip>
						<!-- Nothing at all when nothing was chosen: an empty row
						     would still take its height and leave a gap under
						     every picture. -->
						{#if historyStripFields.length > 0}
							<div class="thumb-meta">
								{#each historyStripFields as field, index (field)}
									{@const text = stripFieldText(field, it)}
									<span class={index === 0 ? 'thumb-meta-first' : 'thumb-meta-rest'} class:thumb-meta-model={field === 'model'} title={text.full}>{text.short}</span>
								{/each}
							</div>
						{/if}
					</div>
				{/each}
				{#if noCandidates || searching}
					<div class="thumb thumb-empty" role="status">
						<div class="thumb-empty-picture">{searching ? (filtered ? t().historySearching : t().historyLoading) : t().historyNoCandidates}</div>
					</div>
				{/if}
			</div>
		{/if}
	</div>
{/if}

<style>
	.history-strip {
		position: relative;
		z-index: 30;
		border-top: 1px solid var(--border);
		background: var(--bg);
		padding: 8px 16px 10px;
		flex-shrink: 0;
	}
	.history-strip.locked {
		background:
			repeating-linear-gradient(135deg, transparent 0, transparent 10px, rgba(122, 91, 47, 0.055) 10px, rgba(122, 91, 47, 0.055) 20px),
			var(--bg);
	}
	.history-strip.collapsed {
		padding: 6px 16px;
	}
	.history-head {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: center;
		gap: 8px;
		margin-bottom: 7px;
	}
	.history-strip.collapsed .history-head {
		margin-bottom: 0;
	}
	.history-title-btn {
		flex: 0 0 auto;
		white-space: nowrap;
		border: 1px solid var(--border2);
		border-radius: 16px;
		background: var(--panel);
		color: var(--fg2);
		font-size: var(--ui-font-size-12);
		font-weight: 500;
		cursor: pointer;
		font-family: inherit;
		display: inline-flex;
		align-items: center;
		gap: 5px;
		padding: 5px 12px;
		box-shadow: 0 1px 3px rgba(0,0,0,0.06);
		transition: background 0.12s, border-color 0.12s, color 0.12s, box-shadow 0.12s;
	}
	.history-title-btn:disabled { opacity: 0.45; cursor: not-allowed; }
	.history-title-btn:hover:not(:disabled) {
		color: var(--fg);
		background: var(--accent-light);
		border-color: var(--accent);
		box-shadow: 0 2px 8px rgba(42,74,114,0.16);
	}
	.history-filtering { padding: 0 7px; border-radius: 999px; background: var(--action-bg); color: var(--action-fg); font-size: var(--ui-font-size-11); }
	.history-clear-conditions { flex: 0 0 auto; white-space: nowrap; }
	.history-clear-conditions:disabled { visibility: hidden; }
	.history-count { color: var(--fg3); font-weight: 400; }
	/* Takes the row's spare width, which goes to the search. */
	.history-head-left { flex: 1 1 0; display: flex; align-items: center; gap: 6px; min-width: min-content; }
	.history-filter-group { display: flex; flex: 0 0 auto; align-items: center; gap: 4px; margin-left: 1em; white-space: nowrap; }
	.history-filter-label {
		color: var(--fg3);
		font-size: var(--ui-font-size-12);
		font-weight: 400;
	}
	.history-lock-badge {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		border: 1px solid rgba(122, 91, 47, 0.28);
		border-radius: 999px;
		background: rgba(122, 91, 47, 0.09);
		color: var(--fg2);
		font-size: var(--btn-sm-font-size);
		padding: var(--btn-sm-padding);
		margin-left: 10px;
	}
	.lock-icon {
		color: var(--fg3);
		font-size: var(--ui-font-size-10);
	}
	.history-head-actions { display: flex; align-items: center; gap: 8px; }
	.history-page-nav { display: flex; align-items: center; gap: 6px; }
	.history-page-indicator {
		font-size: var(--ui-font-size-11);
		color: var(--fg3);
		font-variant-numeric: tabular-nums;
		min-width: 30px;
		text-align: center;
	}
	.history-filter-notice {
		font-size: var(--btn-sm-font-size);
		color: var(--fg2);
		border: 1px solid var(--border2);
		border-radius: var(--btn-sm-radius);
		background: var(--panel);
		padding: var(--btn-sm-padding);
		margin-bottom: 7px;
	}
	.history-nav-btn { min-width: 92px; }
	/* Both ends of the listing, sized alike so the row does not shuffle. */
	.history-latest-btn,
	.history-oldest-btn { min-width: 54px; }
	.history-filter-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 5px;
		min-width: 76px;
		height: 28px;
		padding: 4px 3px;
		font-weight: 400;
	}
	.history-filter-btn.ghost-active {
		background: var(--action-bg);
		color: var(--action-fg);
		border-color: var(--action-bg);
	}
	.history-filter-btn.ghost-active:hover:not(:disabled) {
		background: var(--action-hover);
		color: var(--action-fg);
		border-color: var(--action-hover);
	}
	.history-filter-btn:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.history-collapse-btn {
		width: 28px;
		min-width: 28px;
		height: 24px;
		padding: 0;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}
	.thumb-strip {
		display: flex;
		gap: 7px;
		overflow: visible;
	}
	.thumb {
		flex-shrink: 0;
		width: 82px;
		border: 2px solid transparent;
		border-radius: var(--r);
		overflow: hidden;
		background: var(--panel);
		cursor: pointer;
		padding: 0;
		font-family: inherit;
		position: relative;
		transition: border-color 0.1s;
	}
	.thumb.current { border-color: var(--accent); }
	.history-strip.locked .thumb {
		opacity: 0.58;
		cursor: not-allowed;
	}
	.history-strip.locked .thumb::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: var(--r);
		background: rgba(247, 245, 239, 0.28);
		pointer-events: none;
		z-index: 18;
	}
	:global([data-theme="dark"]) .history-strip.locked .thumb::after {
		background: rgba(20, 20, 20, 0.22);
	}
	/* The star's Tooltip wrapper stands in the corner; the star fills it. */
	.thumb > :global(.tooltip-wrap) { position: absolute; top: 3px; right: 3px; z-index: 20; }
	.thumb-star {
		width: 18px;
		height: 18px;
		border: 1px solid var(--thumb-plate-border);
		border-radius: 50%;
		background: var(--thumb-plate-bg);
		color: var(--thumb-plate-fg);
		cursor: pointer;
		padding: 0;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}
	.thumb-star.starred { color: var(--star-fg); background: var(--star-bg); border-color: var(--star-border); }
	/* A grid of names and values, the name column as wide as the longest name. The
	   display is set only while it is open: closed, the browser hides it. */
	.thumb-tooltip {
		position: fixed;
		inset: auto;
		margin: 0;
		box-sizing: border-box;
		width: max-content;
		max-width: min(360px, calc(100vw - 24px));
		height: auto;
		overflow: visible;
		padding: 8px 10px;
		border: none;
		border-radius: var(--r);
		background: var(--tooltip-bg);
		color: var(--tooltip-fg);
		font-size: var(--ui-font-size-11);
		line-height: 1.7;
		text-align: left;
		white-space: nowrap;
		box-shadow: 0 4px 18px rgba(0,0,0,0.18);
		pointer-events: none;
	}
	.thumb-tooltip:popover-open {
		display: grid;
		grid-template-columns: max-content minmax(0, 1fr);
		column-gap: 8px;
		align-items: start;
		animation: thumb-tooltip-in 0.15s ease;
	}
	@keyframes thumb-tooltip-in { from { opacity: 0; } }
	.tooltip-title { grid-column: 1 / -1; font-weight: 500; margin-bottom: 3px; }
	.tooltip-row { display: contents; }
	.tooltip-row span { color: var(--tooltip-muted); }
	/* A long value (a model's full name) goes on to the next line in its own column. */
	.tooltip-row strong {
		font-weight: 500;
		color: var(--tooltip-fg);
		white-space: normal;
		overflow-wrap: anywhere;
	}
	.tooltip-description strong { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
	.thumb-meta {
		padding: 3px 5px;
		border-top: 1px solid var(--border);
		display: flex;
		flex-direction: column;
		gap: 1px;
	}
	/* Keep long model labels inside the narrow thumbnail. */
	.thumb-meta-first { font-size: var(--ui-font-size-10); line-height: 1.3; font-weight: 650; color: var(--fg2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.thumb-meta-rest { font-size: var(--ui-font-size-10); line-height: 1.3; color: var(--fg2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.thumb-meta-model {
		font-size: var(--ui-font-size-9);
		line-height: 1.1;
		font-weight: 500;
		letter-spacing: -0.02em;
		color: var(--fg);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.thumb-held-badge {
		position: absolute;
		top: 3px;
		left: 3px;
		display: inline-flex;
		padding: 2px;
		border-radius: 3px;
		background: color-mix(in srgb, var(--bg) 78%, transparent);
		color: var(--fg2);
		pointer-events: none;
	}
	.thumb-picture { position: relative; }
	.thumb-empty {
		display: grid;
		place-items: center;
		border: 1px dashed var(--border2);
		background: transparent;
		cursor: default;
	}
	.thumb-empty-picture {
		display: grid;
		place-items: center;
		min-height: 58px;
		color: var(--fg3);
		font-size: var(--ui-font-size-11);
	}
	.thumb-current-badge {
		position: absolute;
		bottom: 3px;
		right: 3px;
		background: var(--accent);
		color: var(--accent-fg);
		font-size: var(--ui-font-size-9);
		padding: 1px 4px;
		border-radius: 2px;
	}
	/* One row at 1280 too: the group keeps its name for a screen reader. */
	@media (max-width: 1340px) {
		.history-filter-label { display: none; }
		.history-filter-group { margin-left: 4px; }
		.history-filter-btn { min-width: 0; padding-inline: 7px; }
		.history-nav-btn { min-width: 0; }
		.history-filter-group :global(.library-model-filter) { max-width: 8.5rem; }
	}
	@media (max-width: 920px) {
		.history-head { align-items: flex-start; flex-wrap: wrap; }
		.history-head-left { flex: 1 1 100%; flex-wrap: wrap; }
		.history-filter-group { flex: 1 1 100%; flex-wrap: wrap; margin-left: 0; }
		.history-head-actions { margin-left: auto; }
	}
</style>
