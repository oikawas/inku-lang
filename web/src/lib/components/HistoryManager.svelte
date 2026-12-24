<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { trimBatchWhitespace } from '$lib/features/batch/batch-lines';
	import { scheduleGroupSearch } from '$lib/features/library/group-search-delay';
	import type { HistoryMarks } from '$lib/features/history/mutations';
	import { copyText } from '$lib/clipboardText';
	import WorkPackImport from './WorkPackImport.svelte';
	import { selectionOrder } from '$lib/features/history/selection-order';
	import Tooltip from './Tooltip.svelte';
	import { onMount, tick, untrack } from 'svelte';
	import { t } from '$lib/i18n/index.svelte';
	import HistoryThumbnail from '$lib/components/HistoryThumbnail.svelte';
	import { libraryPagePosition, libraryRelativePage } from '$lib/libraryPagePosition';
	import LibraryPageInput from '$lib/components/LibraryPageInput.svelte';
	import SavedWorkExportMenu from '$lib/components/SavedWorkExportMenu.svelte';
	import type { ExportTemplate } from '$lib/exportTemplates';
	import type { AnimationExportSettings } from '$lib/animationExport';
	import type { SheetVariant } from '$lib/contactSheet';
	import type { SvgProfile } from '$lib/features/export/download';
	import type { ExportSaveActionResult } from '$lib/features/export/save-result';
	import type { SavedWorkExportItem, SavedWorkExportScope, SavedWorkExportSnapshot } from '$lib/features/export/saved-work';
	import { formatByteSize, groupDigits } from '$lib/formatNumber';
	import { modelShortName } from '$lib/models';
	import LibraryModelFilterSelect from '$lib/components/LibraryModelFilterSelect.svelte';
	import type { LibraryModelFilter } from '$lib/features/library/model-filter';
	import { appendHistoryFilters, historyFiltered, historyFiltersKey, type HistoryFilters } from '$lib/features/library/history-filters';
	import { formatHistoryMinute, historyListDescription } from '$lib/historyManagerPresentation';
	import { historyGridPageSize } from '$lib/historyManagerSizing';
	import { getCanvasAspectOption } from '$lib/plugins/system/canvas-aspect';
	import HistoryDescription from '$lib/components/HistoryDescription.svelte';
	import { libraryArrowDestination, libraryPageTargetIndex } from '$lib/features/library/arrow-navigation';
	import { LINEAGE_CHUNK_SIZE, visibleLineageCount } from '$lib/features/library/lineage-pagination';
	import { groupedDisplayMode, type HistoryDisplayMode, type HistoryItem as StoredHistoryItem } from '$lib/historyManagerState.svelte';
	import { descriptionColumns, descriptionModelColumns, descriptionTimeline, modelHeadParts, workComposition, type DescriptionOrder } from '$lib/features/library/description-columns';
	import CompositionFigure from '$lib/features/composition-record/CompositionFigure.svelte';
	import { formName, lawName } from '$lib/features/composition-record/composition-names';
	import { derivationKindLabel } from '$lib/derivation';

	// The fields the library reads, from the one HistoryItem (11-28 review F,
	// W2-09). `shared` is set only when the work is somebody else's, reached
	// through a group scope or an explicit grant.
	type HistoryItem = Pick<StoredHistoryItem,
		'shared' | 'has_acl_shares' | 'id' | 'input' | 'image_ddl' | 'image_provenance' | 'source_text'
		| 'display_label' | 'batch_line_number' | 'batch_run_id' | 'lineage_generation' | 'ddl' | 'thinking' | 'score' | 'svg' | 'svg_bytes' | 'at'
		| 'elapsed_ms' | 'stage1_model' | 'stage2_model' | 'tokens_in' | 'tokens_out' | 'catalog_id' | 'render_hash'
		| 'render_hash_short' | 'render_platform' | 'render_build_number' | 'render_engine_id' | 'render_engine_version'
		| 'render_color_catalog_id' | 'render_color_catalog_name' | 'render_color_catalog_sub'
		| 'render_canvas_aspect_id' | 'render_canvas_aspect' | 'render_canvas_aspect_ratio' | 'variation_amplitude'
		| 'variation_seed' | 'render_seed' | 'composition_seed' | 'interpretation_seed' | 'lineage_node_id'
		| 'lineage_root_node_id' | 'trashed' | 'starred' | 'for_revision' | 'for_share' | 'share_group_id' | 'note' | 'title'>;

	type LineageHistoryGroup = { root_node_id: string; representative: HistoryItem; item_count: number; starred_count: number; for_revision_count: number; latest_at: number };
	type ApiFetch = (path: string, init?: RequestInit) => Promise<Response>;

	type Props = {
		/** Kept mounted between library visits so its list, scroll, and preview survive. */
		active: boolean;
		historyDisplayMode?: HistoryDisplayMode;
		onDisplayModeChange?: (mode: HistoryDisplayMode) => void;
		descriptionOrder?: DescriptionOrder;
		onDescriptionOrderChange?: (order: DescriptionOrder) => void;
		singleUserMode?: boolean;
		historyManagerView: 'active' | 'trash';
		historyManagerTab: 'thumbs' | 'list';
		historyManagerPage: number;
		historyManagerAnchored?: boolean;
		focusRequest?: { id: string; visit: number; rootId?: string | null } | null;
		historyManagerLoading: boolean;
		historyManagerLoadFailed: boolean;
		historyManagerTotalPages: number;
		/** Where the pages start: the selected work's place, or 0 at the newest. */
		historyManagerStartOffset: number;
		historyManagerPageSize: number;
		historyManagerOffset: number;
		historyManagerShownTo: number;
		managedHistoryItems: HistoryItem[];
		managedHistoryTotal: number;
		// One source for how many works are in the trash. The page holds it and
		// both routes that learn a new count write it there.
		trashTotal: number;
		selectedHistoryIds: string[];
		animationExportSettings: AnimationExportSettings;
		pngTemplates?: ExportTemplate[];
		onDownloadSavedWorkSVG?: (profile: SvgProfile, snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult;
		onDownloadSavedWorkPNG?: (height: number, snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult;
		onDownloadSavedWorkCard?: (historyId: string, snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult;
		onDownloadSavedWorkDdl?: (snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult;
		onDownloadSavedWorkAnimation: (snapshot: SavedWorkExportSnapshot, settings: AnimationExportSettings, directory?: FileSystemDirectoryHandle) => ExportSaveActionResult;
		onDownloadSavedWorkContactSheet: (snapshot: SavedWorkExportSnapshot, variant: SheetVariant) => ExportSaveActionResult;
		onValidateSavedWorkExport: (snapshot: SavedWorkExportSnapshot) => boolean | Promise<boolean>;
		historySearch: string;
		historyManagerStarredOnly: boolean;
		historyManagerForRevisionOnly: boolean;
		historyManagerForShareOnly: boolean;
		/** The model filter (2026-12-08); null for every model. */
		historyManagerModelFilter?: LibraryModelFilter | null;
		historyManagerInstructionLang?: 'ja' | 'en' | null;
		selectionResetReason?: 'query' | 'filter' | 'trash' | null;
		onClose: () => void;
		onSetView: (view: 'active' | 'trash') => void;
		/** The works last moved to the trash or deleted. */
		removedIds?: string[];
		onSetPage: (page: number) => void;
		onSetLatestPage: () => void | Promise<void>;
		onSetFirstPage: () => void | Promise<void>;
		onSetPageSize: (pageSize: number) => void;
		onRetryLoad: () => void;
		onSetStarredOnly: (value: boolean) => void;
		onSetForRevisionOnly: (value: boolean) => void;
		onSetForShareOnly: (value: boolean) => void;
		onSetModelFilter?: (value: LibraryModelFilter | null) => void;
		onSetInstructionLang?: (value: 'ja' | 'en' | null) => void;
		/** Turns every filter off and empties the search. */
		onClearFilters: () => void;
		onToggleForRevision: (item: HistoryItem, event?: Event) => void | Promise<void>;
		onSelectAll: () => void;
		onClearSelection: () => void;
		onAskTrash: (ids: string[]) => void;
		onRestore: (ids: string[]) => void;
		onAskPermanentDelete: (ids: string[]) => void;
		onToggleSelection: (id: string) => void;
		onOpenArtwork: (item: HistoryItem) => void;
		onOpenLineage: (item: HistoryItem) => void;
		onRefine: (item: HistoryItem) => void;
		onToggleStar: (item: HistoryItem, event?: Event) => void | Promise<void>;
		/** Save the work's comment (its note); resolves with the saved work. */
		onSaveNote: (item: HistoryItem, note: string) => Promise<HistoryMarks>;
		// Absent in single-user mode, where there is nobody to share with.
		onShareItem?: ((item: HistoryItem) => void) | null;
		aclShareStatus?: Record<string, boolean>;
		groupShareStatus?: Record<string, boolean>;
		isJapanese?: boolean;
		historyModelFull: (model: string) => string;
		formatHistoryDate: (at: number) => string;
		catalogName: (id: string | null | undefined) => string;
		historyPreviewText: (text: string) => string;
		shortModel: (model: string | null | undefined) => string;
		apiFetch: ApiFetch;
		workPackImportDisabled: boolean;
		describeApiError: (detail: unknown, status: number) => string;
		onWorkPackImported: (ids: string[]) => void;
		currentHistoryId?: string | null;
		currentLineageRootId?: string | null;
	};

	let {
		active,
		historyDisplayMode = 'chronological', onDisplayModeChange = () => {},
		descriptionOrder = 'composition', onDescriptionOrderChange = () => {},
		singleUserMode = false,
		historyManagerView,
		historyManagerTab = $bindable('thumbs'),
		historyManagerPage,
		historyManagerAnchored = false,
		focusRequest = null,
		historyManagerLoading,
		historyManagerLoadFailed,
		historyManagerTotalPages,
		historyManagerStartOffset,
		historyManagerPageSize,
		historyManagerOffset,
		historyManagerShownTo,
		managedHistoryItems,
		managedHistoryTotal,
		trashTotal,
		selectedHistoryIds,
		animationExportSettings,
		pngTemplates = [],
		onDownloadSavedWorkSVG,
		onDownloadSavedWorkPNG,
		onDownloadSavedWorkCard, onDownloadSavedWorkDdl,
		onDownloadSavedWorkAnimation,
		onDownloadSavedWorkContactSheet,
		onValidateSavedWorkExport,
		historySearch = $bindable(''),
		historyManagerStarredOnly,
		historyManagerForRevisionOnly,
		historyManagerForShareOnly,
		historyManagerModelFilter = null,
		historyManagerInstructionLang = null,
		selectionResetReason = null,
		onClose,
		onSetView,
		removedIds = [],
		onSetPage,
		onSetLatestPage,
		onSetFirstPage,
		onSetPageSize,
		onRetryLoad,
		onSetStarredOnly,
		onSetForRevisionOnly,
		onSetForShareOnly,
		onSetModelFilter = () => {},
		onSetInstructionLang = () => {},
		onClearFilters,
		onToggleForRevision,
		onSelectAll,
		onClearSelection,
		onAskTrash,
		onRestore,
		onAskPermanentDelete,
		onToggleSelection,
		onOpenArtwork,
		onOpenLineage,
		onRefine,
		onToggleStar,
		onSaveNote,
		onShareItem = null,
		aclShareStatus = {},
		groupShareStatus = {},
		isJapanese = false,
		historyModelFull,
		formatHistoryDate,
		catalogName,
		historyPreviewText,
		shortModel,
		apiFetch,
		workPackImportDisabled,
		describeApiError,
		onWorkPackImported,
		currentHistoryId = null,
		currentLineageRootId = null
	}: Props = $props();

	function hasAclShares(item: HistoryItem): boolean {
		return item.id && Object.hasOwn(aclShareStatus, item.id)
			? aclShareStatus[item.id]
			: !!item.has_acl_shares;
	}

	function isGroupShared(item: HistoryItem): boolean {
		return item.id && Object.hasOwn(groupShareStatus, item.id)
			? groupShareStatus[item.id]
			: !!item.for_share;
	}

	// A batch line's display label (`#12`, features/batch/state.svelte.ts) repeats
	// the number the card already shows on its image (.manager-batch-line).
	function isBatchLineLabel(label: string): boolean {
		return /^#\d+$/.test(label);
	}

	let thumbGridWrapEl = $state<HTMLDivElement | null>(null);
	let pendingArrow = $state<{ offset: number; position: number; query: string; tab: 'thumbs' | 'list'; pageSize: number; event: KeyboardEvent } | null>(null);
	let searchInputEl = $state<HTMLInputElement | null>(null);
	let visibleLineageCounts = $state<Record<string, number>>({});
	let lineageGroups = $state<LineageHistoryGroup[]>([]);
	let lineageGroupTotal = $state(0);
	let lineageGroupPage = $state(0);
	let lineageStartOffset = $state(0);
	let lineageAnchorVisit = -1;
	let lineageIncludeId: string | null = null;
	let focusedVisit = -1;
	let lineageQueryKey = '';
	let groupSearch = $state(trimBatchWhitespace(historySearch));
	let groupSearchComposing = $state(false);
	let lineageGroupLoading = $state(false);
	let lineageLoadFailed = $state(false);
	let expandedRootIds = $state<string[]>([]);
	let lineageGroupItems = $state<Record<string, HistoryItem[]>>({});
	let lineageMemberLoadingIds = $state<string[]>([]);
	let lineageRequestId = 0;
	let lineageGroupController: AbortController | null = null;
	const lineageMemberControllers = new Map<string, AbortController>();
	let copiedHistoryId = $state<string | null>(null);
	let previewItem = $state<HistoryItem | null>(null);
	// The comment being typed in the preview, per work, until it is saved.
	let noteDraft = $state<{ id: string; text: string } | null>(null);
	let noteSaving = $state(false);
	let noteSaveFailed = $state(false);
	const previewNote = $derived.by(() => {
		const draft = noteDraft;
		if (!previewItem) return '';
		return draft && draft.id === previewItem.id ? draft.text : (previewItem.note ?? '');
	});
	const previewNoteChanged = $derived(!!previewItem && previewNote.trim() !== (previewItem.note ?? '').trim());

	async function savePreviewNote(): Promise<void> {
		const item = previewItem;
		if (!item || noteSaving) return;
		noteSaving = true;
		noteSaveFailed = false;
		try {
			const saved = await onSaveNote(item, previewNote);
			// The preview holds its own copy of the work, so it takes the saved
			// comment itself; the listing takes it through the shared projection.
			const current = previewItem;
			if (current && current.id === item.id) previewItem = { ...current, note: saved.note ?? null };
			if (noteDraft?.id === item.id) noteDraft = null;
		} catch {
			noteSaveFailed = true;
		} finally {
			noteSaving = false;
		}
	}
	let previewLoading = $state(false);
	let previewError = $state(false);
	let previewRequestId = 0;
	let previewController: AbortController | null = null;
	let previewReturnElement: HTMLElement | null = null;
	let selectedExportItems = $state<Record<string, SavedWorkExportItem>>({});
	const checkedExportScope = $derived.by((): SavedWorkExportScope | null => {
		if (historyManagerView !== 'active' || selectedHistoryIds.length === 0) return null;
		const works = selectedHistoryIds.map((id) => selectedExportItems[id]);
		// A selection can outlive its visible page. It must be complete before the
		// menu takes a snapshot: exporting the page-local subset would be wrong.
		if (works.some((work) => !work)) return null;
		return { kind: 'selection', works: works as SavedWorkExportItem[] };
	});
	const previewReady = $derived(active && historyManagerView === 'active' && !!previewItem && !previewLoading && !previewError);
	const previewExportScope = $derived.by((): SavedWorkExportScope | null => {
		if (!previewReady || !previewItem?.id) return null;
		return {
			kind: 'current',
			works: [{ id: previewItem.id, at: previewItem.at, trashed: previewItem.trashed }],
		};
	});

	function exportItem(item: HistoryItem): SavedWorkExportItem | null {
		return item.id ? {
			id: item.id,
			at: item.at,
			trashed: item.trashed,
			description: item.image_provenance ?? item.source_text ?? item.input,
			preview: item.svg || null,
		} : null;
	}

	function rememberExportItem(item: HistoryItem): void {
		const work = exportItem(item);
		if (work) selectedExportItems = { ...selectedExportItems, [work.id]: work };
	}

	function toggleSelection(item: HistoryItem): void {
		if (!item.id) return;
		if (!selectedHistoryIds.includes(item.id)) rememberExportItem(item);
		onToggleSelection(item.id);
	}

	function selectAllVisible(): void {
		for (const item of managedHistoryItems) rememberExportItem(item);
		for (const item of Object.values(lineageGroupItems).flat()) rememberExportItem(item);
		onSelectAll();
	}

	function sameExportItems(left: Record<string, SavedWorkExportItem>, right: Record<string, SavedWorkExportItem>): boolean {
		const leftIds = Object.keys(left);
		return leftIds.length === Object.keys(right).length
			&& leftIds.every((id) => left[id].at === right[id]?.at && left[id].trashed === right[id]?.trashed);
	}

	$effect(() => {
		const selected = new Set(selectedHistoryIds);
		const visible = [
			...managedHistoryItems,
			...Object.values(lineageGroupItems).flat(),
		];
		const next: Record<string, SavedWorkExportItem> = {};
		for (const id of selected) {
			const item = visible.find((candidate) => candidate.id === id);
			const work = item ? exportItem(item) : selectedExportItems[id];
			if (work) next[id] = work;
		}
		if (!sameExportItems(selectedExportItems, next)) selectedExportItems = next;
	});
	let copiedHistoryIdTimer: number | null = null;
	const lineageGroupPageSize = 8;
	const lineageGroupTotalPages = $derived(Math.max(1, Math.ceil((lineageGroupTotal - lineageStartOffset) / lineageGroupPageSize)));
	// The pagers print pages counted from the newest; `page` and the start offset still count from the start.
	const lineagePosition = $derived(libraryPagePosition(lineageStartOffset, lineageGroupPage, lineageGroupPageSize, lineageGroupTotal));
	const managerPosition = $derived(libraryPagePosition(historyManagerStartOffset, historyManagerPage, historyManagerPageSize, managedHistoryTotal));

	function focusWork(element: HTMLElement, id: string | undefined) {
		$effect(() => {
			const request = focusRequest;
			if (!active || historyManagerLoading || (groupedDisplayMode(historyDisplayMode) && lineageGroupLoading) || !request || id !== request.id || focusedVisit === request.visit) return;
			void tick().then(() => {
				if (!active || historyManagerLoading || (groupedDisplayMode(historyDisplayMode) && lineageGroupLoading) || !element.isConnected || focusRequest !== request || focusedVisit === request.visit) return;
				focusedVisit = request.visit;
				element.focus({ preventScroll: true });
				element.scrollIntoView({ block: 'nearest', inline: 'nearest' });
				if (previewItem && previewItem.id !== id) {
					const item = [...managedHistoryItems, ...Object.values(lineageGroupItems).flat()].find((item) => item.id === id);
					if (item) void openPreview(item);
				}
			});
		});
	}

	onMount(() => {
		return () => {
			previewController?.abort();
			lineageGroupController?.abort();
			for (const controller of lineageMemberControllers.values()) controller.abort();
			if (copiedHistoryIdTimer !== null) window.clearTimeout(copiedHistoryIdTimer);
		};
	});

	function setHistoryDisplayMode(mode: HistoryDisplayMode) {
		// The groups of the other grouped mode are keyed differently; never show them under this one.
		lineageGroups = [];
		lineageGroupItems = {};
		lineageIncludeId = null;
		focusedVisit = -1;
		onDisplayModeChange(mode);
		lineageGroupPage = 0;
		lineageStartOffset = 0;
		lineageAnchorVisit = -1;
		expandedRootIds = [];
		try { localStorage.setItem('inku-history-display-mode', mode); } catch {}
	}

	// The thumbnail tab and the list tab page over different sets in lineage mode
	// (the thumbnail tab asks for min_items=2), so an offset carried across the
	// switch would land on a page that does not exist in the other set.
	function selectHistoryManagerTab(tab: 'thumbs' | 'list') {
		if (tab === historyManagerTab) return;
		focusedVisit = -1;
		historyManagerTab = tab;
		if (groupedDisplayMode(historyDisplayMode)) {
			lineageGroupPage = 0;
			lineageStartOffset = 0;
			lineageAnchorVisit = -1;
			expandedRootIds = [];
		}
	}

	function recordedModel(model: string | null | undefined): string | null {
		return model && model.trim() ? model : null;
	}

	// compactName names the model in the always-visible line; the thumbnail
	// card passes modelShortName (no provider), the list and preview keep shortModel.
	function modelLines(item: HistoryItem, compactName: (model: string) => string = shortModel): { label: string | null; compact: string; full: string }[] {
		const interpretation = recordedModel(item.stage1_model);
		const drawing = recordedModel(item.stage2_model);
		if (interpretation && drawing && interpretation === drawing) {
			return [{ label: null, compact: compactName(interpretation), full: historyModelFull(interpretation) }];
		}
		return [
			{ label: t().historyModelInterpretation, compact: interpretation ? compactName(interpretation) : t().historyModelUnrecorded, full: interpretation ? historyModelFull(interpretation) : t().historyModelUnrecorded },
			{ label: t().historyModelDrawing, compact: drawing ? compactName(drawing) : t().historyModelUnrecorded, full: drawing ? historyModelFull(drawing) : t().historyModelUnrecorded }
		];
	}

	// The thumbnail tab of either grouped mode (lineage, or description since step 1e).
	const lineageThumbsMode = $derived(
		groupedDisplayMode(historyDisplayMode) && historyManagerTab === 'thumbs',
	);
	const byDescription = $derived(historyDisplayMode === 'description');
	/** Why a grouped view is empty: the thumbnails leave out groups of one work, so none there is not none at all. */
	const groupsEmptyMessage = $derived(lineageThumbsMode
		? (byDescription ? t().historyDescriptionThumbsEmpty : t().historyLineageThumbsEmpty)
		: (byDescription ? t().historyDescriptionEmpty : t().historyLineageEmpty));
	// The groups' route: the lineage groups, or the description groups (step 1e).
	/** The library's four filters, as the requests and keys below take them. */
	const historyManagerFilters = $derived<HistoryFilters>({
		starredOnly: historyManagerStarredOnly,
		forRevisionOnly: historyManagerForRevisionOnly,
		forShareOnly: historyManagerForShareOnly,
		modelFilter: historyManagerModelFilter,
		instructionLang: historyManagerInstructionLang,
	});
	const conditioned = $derived(historyFiltered(historyManagerFilters) || !!trimBatchWhitespace(historySearch));
	const groupsRoute = $derived(byDescription ? '/api/history/description-groups' : '/api/history/lineage-groups');
	// The description of the displayed work is whichever group holds it once loaded.
	function isCurrentGroup(group: LineageHistoryGroup): boolean {
		if (!byDescription) return currentLineageRootId === group.root_node_id;
		return !!currentHistoryId && (group.representative.id === currentHistoryId || !!lineageGroupItems[group.root_node_id]?.some((item) => item.id === currentHistoryId));
	}

	// Generation order, not time order: the point of laying a lineage out is to
	// show what came from what, and a sibling made later than its cousin would
	// otherwise sit between a parent and its child. `at` breaks ties inside a
	// generation, and a work with no recorded generation sorts to the front so it
	// never hides between two numbered ones.
	function membersInGenerationOrder(items: HistoryItem[] | undefined): HistoryItem[] {
		return [...(items ?? [])].sort(
			(a, b) =>
				(a.lineage_generation ?? 0) - (b.lineage_generation ?? 0)
				|| (a.at ?? 0) - (b.at ?? 0),
		);
	}

	function lineageLaneItems(group: LineageHistoryGroup): HistoryItem[] {
		const ordered = membersInGenerationOrder(lineageGroupItems[group.root_node_id]);
		const rootIndex = ordered.findIndex((item) => item.lineage_node_id === group.root_node_id);
		if (rootIndex <= 0) return ordered;
		return [ordered[rootIndex], ...ordered.slice(0, rootIndex), ...ordered.slice(rootIndex + 1)];
	}

	function visibleLineageItems(group: LineageHistoryGroup): HistoryItem[] {
		return lineageLaneItems(group).slice(0, visibleLineageCount(visibleLineageCounts[group.root_node_id]));
	}

	function showMoreLineage(root: string): void {
		visibleLineageCounts = { ...visibleLineageCounts, [root]: visibleLineageCount(visibleLineageCounts[root]) + LINEAGE_CHUNK_SIZE };
	}

	async function fetchLineageGroups(): Promise<void> {
		if (!active) return;
		const requestId = ++lineageRequestId;
		lineageGroupController?.abort();
		// The members of the page being replaced are not wanted either; a typed
		// search letter used to leave up to eight of them running (11-28 review B4).
		for (const member of lineageMemberControllers.values()) member.abort();
		const controller = new AbortController();
		lineageGroupController = controller;
		lineageGroupLoading = true;
		lineageLoadFailed = false;
		// A card draws from its thumbnail and a preview reads its one SVG when opened.
		const params = new URLSearchParams({ offset: String(lineageStartOffset + lineageGroupPage * lineageGroupPageSize), limit: String(lineageGroupPageSize), q: groupSearch, include_svg: 'false' });
		const anchor = focusRequest && focusRequest.visit !== lineageAnchorVisit ? focusRequest : null;
		// A description's key is the Server's; the group that holds the anchor is the one it puts first.
		const anchorRootId = byDescription ? null : focusRequest?.rootId ?? currentLineageRootId;
		const route = groupsRoute;
		if (anchor) params.set('anchor_id', anchor.id);
		if (anchor?.id ?? lineageIncludeId) params.set('include_id', (anchor?.id ?? lineageIncludeId)!);
		if (historyManagerView === 'trash') params.set('trashed', 'true');
		appendHistoryFilters(params, historyManagerFilters);
		// The thumbnail tab lays a lineage's works out side by side, so a lineage
		// holding one work has nothing to lay out. The server drops them, because
		// dropping them here would leave short pages and a total that disagrees.
		if (lineageThumbsMode) params.set('min_items', '2');
		try {
			const response = await apiFetch(route + '?' + params.toString(), { cache: 'no-store', signal: controller.signal });
			if (!response.ok) throw new Error('HTTP ' + response.status);
			const raw = await response.json() as { groups: (LineageHistoryGroup & { key?: string })[]; total: number; offset: number };
			if (!active || requestId !== lineageRequestId || route !== groupsRoute) return;
			// A description group is keyed by its key; the rest of the view keys every group by root_node_id.
			const data = { ...raw, groups: raw.groups.map((group) => (byDescription ? { ...group, root_node_id: group.key ?? '' } : group)) };
			if (anchor) {
				lineageAnchorVisit = anchor.visit;
				lineageIncludeId = anchor.id;
				const anchorFirst = byDescription
					? !!data.groups[0] && data.offset !== lineageStartOffset + lineageGroupPage * lineageGroupPageSize
					: data.groups[0]?.root_node_id === anchorRootId;
				if (anchorFirst) {
					lineageStartOffset = data.offset;
					lineageGroupPage = 0;
				}
			}
			lineageGroups = data.groups;
			lineageGroupTotal = data.total;
			lineageGroupItems = {};
			visibleLineageCounts = {};
			expandedRootIds = [];
			if (lineageThumbsMode) {
				// The works are the point of this view, so they load with the page
				// instead of waiting for a click on every group.
				expandedRootIds = data.groups.map((group) => group.root_node_id);
				await Promise.all(data.groups.map((group) => loadLineageMembers(group.root_node_id)));
			} else if (focusRequest && anchorRootId && data.groups.some((group) => group.root_node_id === anchorRootId)) {
				expandedRootIds = [anchorRootId];
				await loadLineageMembers(anchorRootId);
			} else if (byDescription && anchor && data.groups[0]) {
				// The anchor's description comes first; open it so the work can be focused.
				expandedRootIds = [data.groups[0].root_node_id];
				await loadLineageMembers(data.groups[0].root_node_id);
			}
		} catch (error) {
			if (!(error instanceof DOMException && error.name === 'AbortError') && requestId === lineageRequestId) {
				lineageLoadFailed = true;
				lineageGroups = [];
				lineageGroupTotal = 0;
				lineageGroupItems = {};
				expandedRootIds = [];
				clearPreview();
			}
		} finally {
			if (requestId === lineageRequestId) lineageGroupLoading = false;
			if (lineageGroupController === controller) lineageGroupController = null;
		}
	}

	async function toggleLineageGroup(rootNodeId: string): Promise<void> {
		if (expandedRootIds.includes(rootNodeId)) {
			expandedRootIds = expandedRootIds.filter((id) => id !== rootNodeId);
			return;
		}
		expandedRootIds = [...expandedRootIds, rootNodeId];
		if (lineageGroupItems[rootNodeId]) return;
		await loadLineageMembers(rootNodeId);
	}

	async function loadLineageMembers(rootNodeId: string): Promise<void> {
		if (!active) return;
		if (lineageGroupItems[rootNodeId]) return;
		lineageMemberLoadingIds = [...lineageMemberLoadingIds, rootNodeId];
		lineageMemberControllers.get(rootNodeId)?.abort();
		const controller = new AbortController();
		const requestId = lineageRequestId;
		lineageMemberControllers.set(rootNodeId, controller);
		// Thumbnails, like the listing: a whole lineage with every SVG in it could
		// run to hundreds of megabytes. A preview reads its one SVG when opened.
		const params = new URLSearchParams({ limit: '10000', q: groupSearch, include_svg: 'false' });
		if (historyManagerView === 'trash') params.set('trashed', 'true');
		appendHistoryFilters(params, historyManagerFilters);
		try {
			const response = await apiFetch(groupsRoute + '/' + encodeURIComponent(rootNodeId) + '/items?' + params.toString(), { cache: 'no-store', signal: controller.signal });
			if (!response.ok) throw new Error('HTTP ' + response.status);
			const data = await response.json() as { items: HistoryItem[] };
			if (active && requestId === lineageRequestId && !controller.signal.aborted) {
				lineageGroupItems = { ...lineageGroupItems, [rootNodeId]: data.items };
				const index = data.items.findIndex((item) => item.id === focusRequest?.id);
				if (index >= 200) visibleLineageCounts = { ...visibleLineageCounts, [rootNodeId]: Math.ceil((index + 1) / 200) * 200 };
			}
		} catch (error) {
			if (requestId === lineageRequestId && !(error instanceof DOMException && error.name === 'AbortError')) {
				lineageLoadFailed = true;
				lineageGroups = [];
				lineageGroupTotal = 0;
				lineageGroupItems = {};
				expandedRootIds = [];
				clearPreview();
			}
		} finally {
			lineageMemberLoadingIds = lineageMemberLoadingIds.filter((id) => id !== rootNodeId);
			if (lineageMemberControllers.get(rootNodeId) === controller) lineageMemberControllers.delete(rootNodeId);
		}
	}

	// Mirrors toggleLineageMemberStar: the parent owns the request, this keeps the
	// group's own copy of the member and its count in step.
	async function toggleLineageMemberForRevision(item: HistoryItem, event: MouseEvent): Promise<void> {
		event.preventDefault();
		event.stopPropagation();
		const nextForRevision = !item.for_revision;
		await onToggleForRevision(item, event);
		for (const [rootId, members] of Object.entries(lineageGroupItems)) {
			if (!members.some((member) => member.id === item.id)) continue;
			lineageGroupItems = { ...lineageGroupItems, [rootId]: members.map((member) => member.id === item.id ? { ...member, for_revision: nextForRevision } : member) };
			lineageGroups = lineageGroups.map((group) => group.root_node_id === rootId ? { ...group, for_revision_count: Math.max(0, group.for_revision_count + (nextForRevision ? 1 : -1)), representative: group.representative.id === item.id ? { ...group.representative, for_revision: nextForRevision } : group.representative } : group);
		}
	}

	async function toggleLineageMemberStar(item: HistoryItem, event: MouseEvent): Promise<void> {
		event.preventDefault();
		event.stopPropagation();
		const nextStarred = !item.starred;
		await onToggleStar(item, event);
		for (const [rootId, members] of Object.entries(lineageGroupItems)) {
			if (!members.some((member) => member.id === item.id)) continue;
			lineageGroupItems = { ...lineageGroupItems, [rootId]: members.map((member) => member.id === item.id ? { ...member, starred: nextStarred } : member) };
			lineageGroups = lineageGroups.map((group) => group.root_node_id === rootId ? { ...group, starred_count: Math.max(0, group.starred_count + (nextStarred ? 1 : -1)), representative: group.representative.id === item.id ? { ...group.representative, starred: nextStarred } : group.representative } : group);
		}
	}

	function setLineageGroupPage(page: number): void {
		// Counted from the start, so a typed page can move it from any page, not
		// only from the start's own page as "Newer" does.
		if (page < 0 && lineageStartOffset > 0) {
			lineageStartOffset = Math.max(0, lineageStartOffset + page * lineageGroupPageSize);
			if (lineageGroupPage !== 0) {
				// Its effect fetches the new start along with the page.
				lineageGroupPage = 0;
				return;
			}
			// The relative page stays zero, so its effect will not fetch this move.
			void fetchLineageGroups();
			return;
		}
		lineageGroupPage = Math.max(0, Math.min(page, lineageGroupTotalPages - 1));
	}

	function latestLineagePage(): void {
		lineageStartOffset = 0;
		if (lineageGroupPage !== 0) {
			// Its effect fetches the start; fetching here too sent the page twice.
			lineageGroupPage = 0;
			return;
		}
		void fetchLineageGroups();
	}

	function selectLineageGroup(rootNodeId: string): void {
		for (const item of lineageGroupItems[rootNodeId] ?? []) {
			if (item.id && !selectedHistoryIds.includes(item.id)) toggleSelection(item);
		}
	}

	async function openPreview(item: HistoryItem): Promise<void> {
		if (!active || historyManagerView !== 'active' || !item.id) return;
		previewReturnElement = document.activeElement instanceof HTMLElement ? document.activeElement : null;
		const requestId = ++previewRequestId;
		previewController?.abort();
		const controller = new AbortController();
		previewController = controller;
		previewItem = item;
		previewLoading = true;
		previewError = false;
		try {
			// The listing intentionally omits SVG text. Read it only for this one,
			// explicitly selected preview; a list page never causes a full-SVG read.
			const response = await apiFetch(`/api/history/${encodeURIComponent(item.id)}/svg`, {
				cache: 'no-store', signal: controller.signal
			});
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			const svg = await response.text();
			if (!active || requestId !== previewRequestId) return;
			previewItem = { ...item, svg };
		} catch (error) {
			if (requestId === previewRequestId && !(error instanceof DOMException && error.name === 'AbortError')) previewError = true;
		} finally {
			if (requestId === previewRequestId) previewLoading = false;
			if (previewController === controller) previewController = null;
		}
	}

	function clearPreview(restoreFocus = false): void {
		previewRequestId += 1;
		previewController?.abort();
		previewController = null;
		previewItem = null;
		previewLoading = false;
		previewError = false;
		if (restoreFocus) {
			const returnElement = previewReturnElement;
			requestAnimationFrame(() => returnElement?.isConnected && returnElement.focus());
		}
		previewReturnElement = null;
	}

	function previewArtwork(): void {
		if (previewReady && previewItem) onOpenArtwork(previewItem);
	}

	function openThumbnail(item: HistoryItem): void {
		if (!active || historyManagerView !== 'active' || item.trashed) return;
		// Either grouped mode opens a work's lineage on a second press, as the lineage view always has.
		if (groupedDisplayMode(historyDisplayMode)) onOpenLineage(item);
		else onOpenArtwork(item);
	}

	function activatePreviewArtwork(event: MouseEvent): void {
		// Keyboard activation and touch use one press; a mouse uses a double-click.
		if (event.detail === 0 || ('pointerType' in event && event.pointerType === 'touch')) previewArtwork();
	}

	function previewLineage(): void {
		if (previewReady && previewItem) onOpenLineage(previewItem);
	}

	function previewRefine(): void {
		if (previewReady && previewItem) onRefine(previewItem);
	}

	function handleThumbKeydown(event: KeyboardEvent, item: HistoryItem) {
		if (handleLibraryArrow(event, item)) return;
		if (event.key !== 'Enter' && event.key !== ' ') return;
		event.preventDefault();
		void openPreview(item);
	}

	function arrowQuery(): string {
		return JSON.stringify([historySearch, historyManagerView, historyFiltersKey(historyManagerFilters)]);
	}

	function focusAndPreview(item: HistoryItem): void {
		if (!item.id) return;
		const selector = `[data-library-work-id="${CSS.escape(item.id)}"]`;
		const element = document.querySelector<HTMLElement>(selector);
		if (!element) return;
		element.focus({ preventScroll: true });
		element.scrollIntoView({ block: 'nearest', inline: 'nearest' });
		void openPreview(item);
	}

	function handleLibraryArrow(event: KeyboardEvent, item: HistoryItem): boolean {
		if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(event.key)) return false;
		if (!active || event.isComposing || event.shiftKey || event.ctrlKey || event.altKey || event.metaKey || historyManagerView !== 'active' || historyDisplayMode !== 'chronological' || historyManagerLoading) return false;
		const index = managedHistoryItems.indexOf(item);
		const grid = (event.currentTarget as HTMLElement).closest('.history-thumb-grid');
		const columns = historyManagerTab === 'list' ? 1 : Math.max(1, grid ? getComputedStyle(grid).gridTemplateColumns.trim().split(/\s+/).length : 1);
		const destination = libraryArrowDestination(index, managedHistoryItems.length, columns, event.key);
		event.preventDefault();
		if (destination.kind === 'index') focusAndPreview(managedHistoryItems[destination.index]);
		else if (destination.kind === 'previous-page' || destination.kind === 'next-page') {
			const previous = destination.kind === 'previous-page';
			if (previous ? historyManagerOffset === 0 : historyManagerPage >= historyManagerTotalPages - 1) return true;
			pendingArrow = { offset: previous ? Math.max(0, historyManagerOffset - historyManagerPageSize) : historyManagerOffset + historyManagerPageSize, position: previous ? historyManagerOffset - 1 : historyManagerOffset + managedHistoryItems.length, query: arrowQuery(), tab: historyManagerTab, pageSize: historyManagerPageSize, event };
			onSetPage(historyManagerPage + (previous ? -1 : 1));
		}
		return true;
	}

	function cancelPendingArrow(event: Event): void {
		if (pendingArrow && event !== pendingArrow.event) pendingArrow = null;
	}

	$effect(() => {
		const pending = pendingArrow;
		if (!pending) return;
		if (!active || historyDisplayMode !== 'chronological' || historyManagerTab !== pending.tab || historyManagerPageSize !== pending.pageSize || arrowQuery() !== pending.query || historyManagerLoadFailed) {
			pendingArrow = null;
			return;
		}
		if (historyManagerLoading || historyManagerOffset !== pending.offset) return;
		const index = libraryPageTargetIndex(pending.position, historyManagerOffset, managedHistoryItems.length);
		const item = index === null ? null : managedHistoryItems[index];
		void tick().then(() => {
			if (pendingArrow !== pending || historyManagerLoading || historyManagerOffset !== pending.offset || arrowQuery() !== pending.query) return;
			pendingArrow = null;
			if (item) focusAndPreview(item);
		});
	});

	// The `#` buttons copy the work's UUID, not its render hash: two saved works
	// can share one rh3, and a stored rh3 is rewritten when its scheme changes.
	async function copyWorkId(item: HistoryItem, event: MouseEvent): Promise<void> {
		event.stopPropagation();
		event.preventDefault();
		const id = item.id;
		if (!id) return;
		try {
			await copyText(id);
			copiedHistoryId = id;
			if (copiedHistoryIdTimer !== null) window.clearTimeout(copiedHistoryIdTimer);
			copiedHistoryIdTimer = window.setTimeout(() => {
				if (copiedHistoryId === id) copiedHistoryId = null;
				copiedHistoryIdTimer = null;
			}, 1200);
		} catch {
			copiedHistoryId = null;
		}
	}

	function thumbnailPromptText(text: string): string {
		return historyPreviewText(text.replace(/^\s*#\d+\s*/, ''));
	}

	function toggleStarFromThumb(item: HistoryItem, event: MouseEvent) {
		event.preventDefault();
		event.stopPropagation();
		void onToggleStar(item, event);
	}

	// The canonical page size: measured from the real grid, so this is the number
	// one page of the manager holds. The page's estimatedHistoryManagerPageSize()
	// is only a prediction for the first fetch made before the manager opens.
	// minCardWidth mirrors the minmax() in the .history-thumb-grid rule below and
	// must move whenever the CSS does. Card metadata is variable-height, so the
	// painted cards, rather than a fixed chrome estimate, own each row's height.
	function calculatePageSize(element: HTMLElement): number {
		const grid = element.querySelector('.history-thumb-grid');
		const elementStyle = getComputedStyle(element);
		const cssPixels = (value: string): number => Number.parseFloat(value) || 0;
		const width = grid instanceof HTMLElement
			? grid.getBoundingClientRect().width
			: Math.max(0, element.clientWidth - cssPixels(elementStyle.paddingLeft) - cssPixels(elementStyle.paddingRight));
		const height = Math.max(0, element.getBoundingClientRect().height - cssPixels(elementStyle.paddingTop) - cssPixels(elementStyle.paddingBottom));
		if (width <= 0 || height <= 0) return 1;
		const computed = grid ? getComputedStyle(grid) : null;
		const gap = computed ? Number.parseFloat(computed.rowGap || computed.gap || '8') || 8 : 8;
		const minCardWidth = 142;
		const cardHeights = grid instanceof HTMLElement
			? [...grid.querySelectorAll('.manager-thumb-wrap')]
				.filter((card): card is HTMLElement => card instanceof HTMLElement)
				.map((card) => card.getBoundingClientRect().height)
			: [];
		return historyGridPageSize({ width, height, gap, minCardWidth, cardHeights });
	}

	$effect(() => {
		const query = trimBatchWhitespace(historySearch);
		if (!groupSearchComposing && query === groupSearch) return;
		return scheduleGroupSearch(query, groupSearchComposing, (next) => { groupSearch = next; });
	});

	$effect(() => {
		if (!active || !groupedDisplayMode(historyDisplayMode)) return;
		if (groupSearchComposing || trimBatchWhitespace(historySearch) !== groupSearch) {
			untrack(() => {
				lineageRequestId += 1;
				lineageGroupController?.abort();
				for (const controller of lineageMemberControllers.values()) controller.abort();
				lineageGroupLoading = false;
			});
			return;
		}
		const filtersKey = historyFiltersKey(historyManagerFilters);
		const queryKey = JSON.stringify([historyDisplayMode, historyManagerView, groupSearch, filtersKey]);
		if (lineageQueryKey && lineageQueryKey !== queryKey) {
			lineageStartOffset = 0;
			lineageIncludeId = null;
			lineageGroupPage = 0;
		}
		lineageQueryKey = queryKey;
		// historyManagerTab is a dependency because the thumbnail tab asks the
		// server for a different set (min_items=2) than the list tab does.
		historyManagerView; groupSearch; filtersKey; lineageGroupPage; managedHistoryTotal; trashTotal; historyManagerTab; focusRequest;
		void untrack(fetchLineageGroups);
	});

	$effect(() => {
		const element = thumbGridWrapEl;
		if (!active || !element || historyManagerTab !== 'thumbs' || historyDisplayMode !== 'chronological') return;
		let frame = 0;
		let debounceTimeout = 0;
		let pageSizeCeiling = 100;
		let viewportWidth = -1;
		let viewportHeight = -1;
		let lastReportedPageSize = 0;
		const reportPageSize = () => {
			const viewport = element.getBoundingClientRect();
			const nextViewportWidth = Math.round(viewport.width * 2) / 2;
			const nextViewportHeight = Math.round(viewport.height * 2) / 2;
			if (nextViewportWidth !== viewportWidth || nextViewportHeight !== viewportHeight) {
				viewportWidth = nextViewportWidth;
				viewportHeight = nextViewportHeight;
				pageSizeCeiling = 100;
			}
			// Changing the page changes which cards can be measured. Within one
			// viewport, only shrink the capacity so different card content cannot
			// make the manager alternate between two page sizes.
			pageSizeCeiling = Math.min(pageSizeCeiling, calculatePageSize(element));
			if (pageSizeCeiling === lastReportedPageSize) return;
			lastReportedPageSize = pageSizeCeiling;
			onSetPageSize(pageSizeCeiling);
		};
		const update = () => {
			cancelAnimationFrame(frame);
			clearTimeout(debounceTimeout);
			debounceTimeout = window.setTimeout(() => {
				frame = requestAnimationFrame(reportPageSize);
			}, 200);
		};
		// Initial calculation runs synchronously to avoid empty display flash
		reportPageSize();

		const observer = new ResizeObserver(update);
		observer.observe(element);
		const grid = element.querySelector('.history-thumb-grid');
		if (grid) observer.observe(grid);
		return () => {
			cancelAnimationFrame(frame);
			clearTimeout(debounceTimeout);
			observer.disconnect();
		};
	});

	$effect(() => {
		if (!historyManagerLoadFailed) return;
		clearPreview();
	});

	// A preview belongs to the listing it was opened from: the trash and the
	// works do not share one. Closing the library changes neither.
	let previewView = untrack(() => historyManagerView);
	$effect(() => {
		if (historyManagerView === previewView) return;
		previewView = historyManagerView;
		untrack(() => clearPreview());
	});

	// The previewed work itself went to the trash or was deleted.
	$effect(() => {
		const gone = removedIds;
		untrack(() => { if (previewItem?.id && gone.includes(previewItem.id)) clearPreview(); });
	});

	$effect(() => {
		const remembered = untrack(() => previewItem);
		if (active) {
			if (remembered?.id) void untrack(() => openPreview(remembered));
			return;
		}
		previewController?.abort();
		previewController = null;
		untrack(() => { previewRequestId += 1; });
		previewLoading = false;
		// Remember the target across visits, but read its authorized SVG again.
		if (remembered) previewItem = { ...remembered, svg: '' };
		lineageGroupController?.abort();
		for (const controller of lineageMemberControllers.values()) controller.abort();
	});
</script>

<svelte:window onpointerdown={cancelPendingArrow} onkeydown={cancelPendingArrow} />

{#snippet shareStatus(item: HistoryItem)}
	{#if !singleUserMode && (item.shared || hasAclShares(item) || isGroupShared(item))}
		<span class="share-statuses">
			{#if item.shared}<span class="share-status" title={isJapanese ? '他の利用者が所有する作品' : 'Owned by another member'}>{isJapanese ? '他の人の作品' : 'Another member’s work'}</span>{/if}
			{#if hasAclShares(item)}<span class="share-status" title={isJapanese ? '利用者またはグループに個別の権限を設定済み' : 'Individual access grants are set'}>{isJapanese ? '個別共有中' : 'Shared with guests'}</span>{/if}
			{#if isGroupShared(item)}<span class="share-status" title={isJapanese ? '共有先グループへの閲覧を許可中' : 'Group reading is enabled'}>{isJapanese ? 'グループ共有中' : 'Shared with group'}</span>{/if}
		</span>
	{/if}
{/snippet}

{#snippet noMatch(message: string)}
	<div class="history-no-match">
		<p>{message}</p>
		<div class="history-no-match-actions">
			{#if lineageThumbsMode}<button class="ghost-btn" type="button" onclick={() => setHistoryDisplayMode('chronological')}>{t().historyShowChronological}</button>{/if}
			{#if conditioned}<button class="ghost-btn" type="button" onclick={onClearFilters}>{t().historyClearConditions}</button>{/if}
		</div>
	</div>
{/snippet}

<section class="history-library" class:library-hidden={!active} aria-label={t().historyLibraryTitle} aria-hidden={!active} inert={!active} tabindex="-1">
	<div class="history-bars">
	<div class="modal-head" class:with-order={byDescription}>
		<div class="history-head-left">
			<div class="catalog-modal-title">{t().historyLibraryTitle}</div>
			<WorkPackImport disabled={workPackImportDisabled} {apiFetch} {describeApiError} onImported={onWorkPackImported} />
			<div class="history-control-group">
				<span class="bar-label">{t().historyGrouping}</span>
				<div class="library-segments history-group-tabs" role="group" aria-label={t().historyGrouping}>
				<Tooltip placement="bottom-right" text={t().tooltipHistoryChronological}>
					<button type="button" class:selected={historyDisplayMode === 'chronological'} aria-pressed={historyDisplayMode === 'chronological'} onclick={() => setHistoryDisplayMode('chronological')} aria-label={t().historyChronologicalMode}><InkuIcon name="lib-chronological" /><span class="bar-mode">{t().historyChronologicalMode}</span></button>
				</Tooltip>
				<Tooltip placement="bottom-right" text={t().tooltipHistoryLineageGrouped}>
					<button type="button" class:selected={historyDisplayMode === 'lineage'} aria-pressed={historyDisplayMode === 'lineage'} onclick={() => setHistoryDisplayMode('lineage')} aria-label={t().historyLineageMode}><InkuIcon name="btn-lineage-vertical" /><span class="bar-mode">{t().historyLineageMode}</span></button>
				</Tooltip>
				<Tooltip placement="bottom-right" text={t().tooltipHistoryDescriptionGrouped}>
					<button type="button" class:selected={historyDisplayMode === 'description'} aria-pressed={historyDisplayMode === 'description'} onclick={() => setHistoryDisplayMode('description')} aria-label={t().historyDescriptionMode}><InkuIcon name="tab-describe" /><span class="bar-mode">{t().historyDescriptionMode}</span></button>
				</Tooltip>
				</div>
			</div>
			{#if byDescription}
				<div class="history-control-group">
					<span class="bar-label">{t().historyDescriptionOrder}</span>
					<div class="library-segments history-group-tabs" role="group" aria-label={t().historyDescriptionOrder}>
					<Tooltip placement="bottom-right" text={t().tooltipHistoryOrderComposition}>
						<button type="button" class:selected={descriptionOrder === 'composition'} aria-pressed={descriptionOrder === 'composition'} onclick={() => onDescriptionOrderChange('composition')}>{t().historyOrderComposition}</button>
					</Tooltip>
					<Tooltip placement="bottom-right" text={t().tooltipHistoryOrderModel}>
						<button type="button" class:selected={descriptionOrder === 'model'} aria-pressed={descriptionOrder === 'model'} onclick={() => onDescriptionOrderChange('model')}>{t().historyOrderModel}</button>
					</Tooltip>
					<Tooltip placement="bottom-right" text={t().tooltipHistoryOrderChronological}>
						<button type="button" class:selected={descriptionOrder === 'chronological'} aria-pressed={descriptionOrder === 'chronological'} onclick={() => onDescriptionOrderChange('chronological')}>{t().historyOrderChronological}</button>
					</Tooltip>
					</div>
				</div>
			{/if}
			<div class="history-control-group">
				<span class="bar-label">{t().historyDisplayFormat}</span>
				<div class="library-segments history-mode-tabs" role="group" aria-label={t().historyDisplayFormat}>
				<Tooltip placement="bottom-right" text={t().tooltipHistoryThumbsTab}>
					<button type="button" class:selected={historyManagerTab === 'thumbs'} aria-pressed={historyManagerTab === 'thumbs'} onclick={() => selectHistoryManagerTab('thumbs')} aria-label={t().historyThumbsTab}><InkuIcon name="lib-thumbs" /><span class="bar-word">{t().historyThumbsTab}</span></button>
				</Tooltip>
				<Tooltip placement="bottom-right" text={t().tooltipHistoryListTab}>
					<button type="button" class:selected={historyManagerTab === 'list'} aria-pressed={historyManagerTab === 'list'} onclick={() => selectHistoryManagerTab('list')} aria-label={t().historyListTab}><InkuIcon name="lib-list" /><span class="bar-word">{t().historyListTab}</span></button>
				</Tooltip>
				</div>
			</div>
			<span class="history-manager-count">
				{#if lineageThumbsMode}
					<!-- The thumbnail tab lists only groups of two works or more
					     (min_items=2); without saying so, every single work seemed gone. -->
					<Tooltip placement="bottom-right" wide text={byDescription ? t().tooltipHistoryDescriptionThumbsCount : t().tooltipHistoryLineageThumbsCount}>
						<span class="partial-count">{groupDigits(lineageGroupTotal)} {byDescription ? t().historyDescriptionGroups : t().historyLineageGroups}<span class="bar-note">{t().historyGroupsOfTwoNote}</span></span>
					</Tooltip>
				{:else if groupedDisplayMode(historyDisplayMode)}
					{groupDigits(lineageGroupTotal)} {byDescription ? t().historyDescriptionGroups : t().historyLineageGroups}
				{:else if managedHistoryTotal === 0}
					0 / 0
				{:else}
					{groupDigits(historyManagerOffset + 1)}-{groupDigits(historyManagerShownTo)} / {groupDigits(managedHistoryTotal)}
				{/if}
			</span>
		</div>
		<div class="history-head-actions">
			<div class="history-manager-pager">
				<!-- A search left in the box from an earlier visit narrowed the library
				     with nothing to say so; the author placed this left of 最新 (2026-10-27). -->
				{#if trimBatchWhitespace(historySearch)}
					<button class="history-search-active" type="button" title={`${t().historySearchActive(trimBatchWhitespace(historySearch))} — ${t().historySearchClear}`}
						onclick={() => { historySearch = ''; }}>{t().historySearchActive(trimBatchWhitespace(historySearch))} ×</button>
				{/if}
				{#if groupedDisplayMode(historyDisplayMode)}
					<Tooltip placement="bottom-left" text={t().tooltipHistoryLatestPage}>
						<button class="ghost-btn history-latest-btn" onclick={latestLineagePage} disabled={(lineageGroupPage <= 0 && lineageStartOffset === 0) || lineageGroupLoading}>{t().historyLatest}</button>
					</Tooltip>
					<Tooltip placement="bottom-left" text={t().tooltipHistoryNewerPage}>
						<button class="ghost-btn has-icon history-nav-btn" aria-label={t().historyNewer} onclick={() => setLineageGroupPage(lineageGroupPage - 1)} disabled={(lineageGroupPage <= 0 && lineageStartOffset === 0) || lineageGroupLoading}><InkuIcon name="nav-arrow-left" /><span class="bar-word">{t().historyNewer}</span></button>
					</Tooltip>
					{#if lineageGroupLoading}<span>{t().historyLoading}</span>{:else}<LibraryPageInput current={lineagePosition.current} total={lineagePosition.total} onJump={(page) => setLineageGroupPage(libraryRelativePage(page, lineageStartOffset, lineageGroupPageSize, lineageGroupTotal))} />{/if}
					<Tooltip placement="bottom-left" text={t().tooltipHistoryOlderPage}>
						<button class="ghost-btn has-icon history-nav-btn" aria-label={t().historyOlder} onclick={() => setLineageGroupPage(lineageGroupPage + 1)} disabled={lineageGroupPage >= lineageGroupTotalPages - 1 || lineageGroupLoading}><span class="bar-word">{t().historyOlder}</span><InkuIcon name="nav-arrow-right" /></button>
					</Tooltip>
					<Tooltip placement="bottom-left" text={t().tooltipHistoryOldestPage}>
						<button class="ghost-btn history-latest-btn" onclick={() => setLineageGroupPage(lineageGroupTotalPages - 1)} disabled={lineageGroupPage >= lineageGroupTotalPages - 1 || lineageGroupLoading}>{t().historyOldest}</button>
					</Tooltip>
				{:else}
					<Tooltip placement="bottom-left" text={t().tooltipHistoryLatestPage}>
						<button class="ghost-btn history-latest-btn" onclick={onSetLatestPage} disabled={(historyManagerPage <= 0 && !historyManagerAnchored) || historyManagerLoading}>{t().historyLatest}</button>
					</Tooltip>
					<Tooltip placement="bottom-left" text={t().tooltipHistoryNewerPage}>
						<button class="ghost-btn has-icon history-nav-btn" aria-label={t().historyNewer} onclick={() => onSetPage(historyManagerPage - 1)} disabled={historyManagerOffset === 0 || historyManagerLoading}><InkuIcon name="nav-arrow-left" /><span class="bar-word">{t().historyNewer}</span></button>
					</Tooltip>
					{#if historyManagerLoading}<span>{t().historyLoading}</span>{:else}<LibraryPageInput current={managerPosition.current} total={managerPosition.total} onJump={(page) => onSetPage(libraryRelativePage(page, historyManagerStartOffset, historyManagerPageSize, managedHistoryTotal))} />{/if}
					<Tooltip placement="bottom-left" text={t().tooltipHistoryOlderPage}>
						<button class="ghost-btn has-icon history-nav-btn" aria-label={t().historyOlder} onclick={() => onSetPage(historyManagerPage + 1)} disabled={historyManagerPage >= historyManagerTotalPages - 1 || historyManagerLoading}><span class="bar-word">{t().historyOlder}</span><InkuIcon name="nav-arrow-right" /></button>
					</Tooltip>
					<Tooltip placement="bottom-left" text={t().tooltipHistoryOldestPage}>
						<button class="ghost-btn history-latest-btn" onclick={onSetFirstPage} disabled={historyManagerPage >= historyManagerTotalPages - 1 || historyManagerLoading}>{t().historyOldest}</button>
					</Tooltip>
				{/if}
			</div>
			<Tooltip placement="bottom-left" text={t().historyLibraryReturn}>
				<button class="ghost-btn history-return" type="button" onclick={onClose}>{t().historyLibraryReturn}</button>
			</Tooltip>
		</div>
	</div>
	<div class="history-tools">
		<!-- Drawn like the history strip's search, which searches differently. -->
		<div class="history-search" role="search" aria-label={t().historySearchLabel}>
			<div class="history-search-input" class:searching={!!trimBatchWhitespace(historySearch)}>
				<input id="library-history-search" type="search" bind:this={searchInputEl} bind:value={historySearch}
					oncompositionstart={() => { groupSearchComposing = true; }}
					oncompositionend={() => { groupSearchComposing = false; }}
					aria-label={t().historySearchLabel} placeholder={t().historySearchPlaceholder} title={t().historySearchHint} />
				<button
					class="history-search-clear"
					type="button"
					aria-label={t().historySearchClear}
					title={t().historySearchClear}
					disabled={!historySearch}
					onclick={() => { historySearch = ''; searchInputEl?.focus(); }}
				>×</button>
			</div>
		</div>
		<div class="history-filter-group" role="group" aria-label={t().historyFilterLabel}>
			<span class="history-filter-label bar-label">{t().historyFilterLabel}</span>
			<Tooltip placement="bottom-right" text={t().tooltipHistoryStarredOnly}>
				<button
					class="ghost-btn history-filter-btn"
					class:ghost-active={historyManagerStarredOnly}
					aria-pressed={historyManagerStarredOnly}
					aria-label={t().historyStarredOnly}
					onclick={() => onSetStarredOnly(!historyManagerStarredOnly)}
				><InkuIcon name={historyManagerStarredOnly ? 'btn-star-filled' : 'btn-star'} /><span class="bar-word">{t().historyStarredOnly}</span></button>
			</Tooltip>
			<Tooltip placement="bottom-right" text={t().tooltipHistoryForRevisionOnly}>
				<button
					class="ghost-btn history-filter-btn"
					class:ghost-active={historyManagerForRevisionOnly}
					aria-pressed={historyManagerForRevisionOnly}
					aria-label={t().historyForRevisionOnly}
					onclick={() => onSetForRevisionOnly(!historyManagerForRevisionOnly)}
				><InkuIcon name="btn-refine" /><span class="bar-word">{t().historyForRevisionOnly}</span></button>
			</Tooltip>
			{#if !singleUserMode}
			<Tooltip placement="bottom-right" text={t().tooltipHistoryForShareOnly}>
				<button
					class="ghost-btn history-filter-btn"
					class:ghost-active={historyManagerForShareOnly}
					aria-pressed={historyManagerForShareOnly}
					aria-label={t().historyForShareOnly}
					onclick={() => onSetForShareOnly(!historyManagerForShareOnly)}
				><InkuIcon name="btn-share" /><span class="bar-word">{t().historyForShareOnly}</span></button>
			</Tooltip>
			{/if}
			<Tooltip placement="bottom-right" wide text={t().tooltipHistoryModelFilter}>
				<LibraryModelFilterSelect value={historyManagerModelFilter} {apiFetch} onChange={onSetModelFilter} />
			</Tooltip>
			<!-- The Library's own segments: only a language that narrows is filled as a condition. -->
			<div class="history-language-filter" role="group" aria-label={t().historyDescriptionLanguage.replace(/[：:]$/, '')}>
				<span class="history-filter-label bar-label">{t().historyDescriptionLanguage}</span>
				<div class="library-segments language-segments">
				{#each [{ value: null, label: t().historyLanguageAll }, { value: 'ja', label: t().historyLanguageJapanese }, { value: 'en', label: t().historyLanguageEnglish }] as option}
					<button type="button" class:selected={historyManagerInstructionLang === option.value} class:narrowing={option.value !== null}
						aria-pressed={historyManagerInstructionLang === option.value}
						onclick={() => onSetInstructionLang(option.value as 'ja' | 'en' | null)}>{option.label}</button>
				{/each}
				</div>
			</div>
			<!-- Always holds its place, so turning a condition on moves nothing. -->
			<button class="ghost-btn history-clear-conditions" type="button" disabled={!conditioned} onclick={onClearFilters}>{t().historyClearConditions}</button>
		</div>
		<div class="history-tool-group">
			<Tooltip placement="bottom-right" text={t().tooltipHistorySelectAll}>
				<button class="ghost-btn has-icon" aria-label={t().historySelectAll} onclick={selectAllVisible}><InkuIcon name="btn-select-all" /><span class="bar-word">{t().historySelectAll}</span></button>
			</Tooltip>
			<Tooltip placement="bottom-right" text={t().tooltipHistoryClearSelection}>
				<button class="ghost-btn" onclick={onClearSelection} disabled={selectedHistoryIds.length === 0}>{t().historyClearSelection}</button>
			</Tooltip>
			<!-- The number has its place before anything is chosen. -->
			<span class="history-selection-count" class:none={selectedHistoryIds.length === 0} role="status">{t().historySelectionCount(selectedHistoryIds.length)}</span>
			{#if historyManagerView === 'active'}
				<Tooltip placement="bottom-right" text={t().tooltipHistoryMoveToTrash}>
				<button
					class="ghost-btn bulk-trash"
					type="button"
					onclick={() => onAskTrash(selectedHistoryIds)}
					disabled={selectedHistoryIds.length === 0}
					aria-label={t().historyMoveToTrash}
				>
					<InkuIcon name="btn-delete-all" />
				</button>
				</Tooltip>
			{:else}
				<Tooltip placement="bottom-right" text={t().tooltipHistoryRestoreSelected}>
					<button class="ghost-btn" onclick={() => onRestore(selectedHistoryIds)} disabled={selectedHistoryIds.length === 0}>{t().historyRestoreSelected}</button>
				</Tooltip>
				<Tooltip placement="bottom-right" text={t().tooltipHistoryPermanentDelete}>
					<button class="danger-btn has-icon" aria-label={t().historyPermanentDelete} onclick={() => onAskPermanentDelete(selectedHistoryIds)} disabled={selectedHistoryIds.length === 0}><InkuIcon name="btn-delete-all" /><span class="bar-word">{t().historyPermanentDelete}</span></button>
				</Tooltip>
			{/if}
			{#if historyManagerView === 'active'}
				<SavedWorkExportMenu
					scope={checkedExportScope}
					animationSettings={animationExportSettings}
					{pngTemplates}
					onDownloadSVG={onDownloadSavedWorkSVG}
					onDownloadPNG={onDownloadSavedWorkPNG}
					onDownloadCard={onDownloadSavedWorkCard}
					onDownloadDdl={onDownloadSavedWorkDdl}
					onDownloadAnimation={onDownloadSavedWorkAnimation}
					onDownloadContactSheet={onDownloadSavedWorkContactSheet}
					onValidateSnapshot={onValidateSavedWorkExport}
				/>
			{/if}
			<Tooltip placement="bottom-right" text={t().tooltipHistoryTrashView}>
				<button
					class="ghost-btn"
					class:ghost-active={historyManagerView === 'trash'}
					onclick={() => onSetView(historyManagerView === 'trash' ? 'active' : 'trash')}
				>{t().historyTrashButton(trashTotal)}</button>
			</Tooltip>
		</div>
	</div>
	</div>
	{#if selectionResetReason}
		<div class="history-selection-reset" role="status">{t().historySelectionCleared(selectionResetReason)}</div>
	{/if}
	<div class="history-content" class:has-preview={!!previewItem || previewLoading}>
	{#if previewItem || previewLoading}
		<aside class="history-preview" aria-label={t().historyPreviewTitle}>
			<div class="history-preview-head"><strong>{t().historyPreviewTitle}</strong><button class="ghost-btn has-icon" type="button" onclick={() => clearPreview(true)}><InkuIcon name="btn-close" />{t().closeLabel}</button></div>
			{#if previewLoading}<p>{t().historyPreviewLoading}</p>{/if}
			{#if previewError}<p>{t().historyPreviewUnavailable}</p>{/if}
			{#if previewItem && !previewLoading && !previewError}
				<button
					class="history-preview-art"
					type="button"
					aria-label={t().historyPreviewOpenArtwork}
					onclick={activatePreviewArtwork}
					ondblclick={previewArtwork}
				>
					<HistoryThumbnail item={previewItem} size="manager" />
				</button>
				<p class="history-preview-description">{previewItem.image_provenance ?? previewItem.source_text ?? previewItem.input}</p>
				{@render shareStatus(previewItem)}
				<div class="history-preview-actions">
					{#if previewReady}
						<button class="ghost-btn" type="button" onclick={previewRefine}>{t().historyPreviewRefine}</button>
						<SavedWorkExportMenu
							scope={previewExportScope}
							floating
							animationSettings={animationExportSettings}
							{pngTemplates}
							onDownloadSVG={onDownloadSavedWorkSVG}
							onDownloadPNG={onDownloadSavedWorkPNG}
							onDownloadCard={onDownloadSavedWorkCard}
							onDownloadDdl={onDownloadSavedWorkDdl}
							onDownloadAnimation={onDownloadSavedWorkAnimation}
							onDownloadContactSheet={onDownloadSavedWorkContactSheet}
							onValidateSnapshot={onValidateSavedWorkExport}
						/>
						<button class="ghost-btn" type="button" onclick={previewArtwork}>{t().historyPreviewOpenArtwork}</button>
						<button class="ghost-btn" type="button" onclick={previewLineage}>{t().historyPreviewOpenLineage}</button>
						{#if onShareItem && previewItem && !previewItem.shared}<button class="ghost-btn" type="button" onclick={() => previewItem && onShareItem?.(previewItem)}>{isJapanese ? '共有設定' : 'Share settings'}</button>{/if}
					{/if}
				</div>
				<section class="history-preview-details" aria-label={t().historyPreviewDetails}>
					<h3>{t().historyPreviewDetails}</h3>
					<dl>
						<div><dt>{t().historyCreatedAtHeader}</dt><dd>{formatHistoryMinute(previewItem.at, isJapanese ? 'ja-JP' : 'en-US')}</dd></div>
						{#each modelLines(previewItem) as model}
							<div><dt>{model.label ?? t().historyModelHeader}</dt><dd>{model.full}</dd></div>
						{/each}
						<div><dt>{t().historyCatalogHeader}</dt><dd>{catalogName(previewItem.catalog_id)}</dd></div>
						{#if previewItem.render_canvas_aspect_id}
							<div><dt>{t().historyCanvasHeader}</dt><dd>{getCanvasAspectOption(previewItem.render_canvas_aspect_id).label}</dd></div>
						{/if}
						{#if previewItem.elapsed_ms != null}
							<div><dt>{t().historySecondsHeader}</dt><dd>{groupDigits(previewItem.elapsed_ms / 1000, 1)} s</dd></div>
						{/if}
						<div><dt>{t().historySvgSizeHeader}</dt><dd>{formatByteSize(previewItem.svg_bytes)}</dd></div>
						<div><dt>{t().historyPreviewRenderVersion}</dt><dd>{previewItem.render_engine_version ?? t().historyVersionNotRecorded}</dd></div>
						{#if previewItem.lineage_generation}
							<div><dt>{t().historyStripFieldGeneration}</dt><dd>{groupDigits(previewItem.lineage_generation)}</dd></div>
						{/if}
						{#if previewItem.id}
							<div>
								<dt>{t().historyIdHeader}</dt>
								<dd class="history-preview-hash">
									<span title={previewItem.id}>{previewItem.id.slice(0, 8)}</span>
									<Tooltip placement="top" text={copiedHistoryId === previewItem.id ? t().historyHashCopied : t().historyIdCopyTitle}>
										<button
											type="button"
											class="history-preview-copy"
											class:marked={copiedHistoryId === previewItem.id}
											aria-label={t().historyIdCopyTitle}
											onclick={(event) => previewItem && copyWorkId(previewItem, event)}
										>
											<svg viewBox="0 0 20 20" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><rect x="7" y="7" width="10" height="10" rx="1.5"/><path d="M13 7V4.5A1.5 1.5 0 0 0 11.5 3h-7A1.5 1.5 0 0 0 3 4.5v7A1.5 1.5 0 0 0 4.5 13H7"/></svg>
										</button>
									</Tooltip>
								</dd>
							</div>
						{/if}
						{#if previewItem.shared && previewItem.note}<div><dt>{t().historyPreviewCommentLabel}</dt><dd>{previewItem.note}</dd></div>{/if}
					</dl>
					{#if !previewItem.shared}
						<div class="history-preview-note">
							<label for="history-preview-note-input">{t().historyPreviewCommentLabel}</label>
							<textarea
								id="history-preview-note-input"
								maxlength="240"
								rows="3"
								value={previewNote}
								disabled={noteSaving}
								oninput={(event) => { if (previewItem?.id) noteDraft = { id: previewItem.id, text: event.currentTarget.value }; noteSaveFailed = false; }}
							></textarea>
							<div class="history-preview-note-actions">
								{#if noteSaveFailed}<span class="error-text">{t().historyPreviewCommentSaveFailed}</span>{/if}
								<button class="ghost-btn" type="button" disabled={noteSaving || !previewNoteChanged} onclick={() => void savePreviewNote()}>{noteSaving ? t().historyPreviewCommentSaving : t().historyPreviewCommentSave}</button>
							</div>
						</div>
					{/if}
				</section>
			{/if}
		</aside>
	{/if}
	{#if historyManagerLoadFailed}
		<div class="history-load-failure" role="alert">
			<p>{t().historyLibraryLoadFailed}</p>
			<button class="ghost-btn" type="button" onclick={onRetryLoad}>{t().historyLibraryRetry}</button>
		</div>
	{:else if groupedDisplayMode(historyDisplayMode)}
		<div class="lineage-history-list" class:list-mode={historyManagerTab === 'list'} class:thumbs-mode={lineageThumbsMode}>
			{#if lineageGroupLoading}
				<div class="lineage-history-message">{t().historyLoading}</div>
			{:else if lineageLoadFailed}
				<div class="history-load-failure" role="alert">
					<p>{t().historyLibraryLoadFailed}</p>
					<button class="ghost-btn" type="button" onclick={() => void fetchLineageGroups()}>{t().historyLibraryRetry}</button>
				</div>
			{:else if lineageGroups.length === 0}
				{#if conditioned || lineageThumbsMode}{@render noMatch(groupsEmptyMessage)}{:else}<div class="lineage-history-message">{groupsEmptyMessage}</div>{/if}
			{:else}
				{#each lineageGroups as group (group.root_node_id)}
					<article class="lineage-history-group" class:current-lineage={isCurrentGroup(group)}>
						<div class="lineage-group-head">
							{#if !lineageThumbsMode}
								<button class="lineage-representative" type="button" title={t().historyPreviewTitle} onclick={() => void openPreview(group.representative)} ondblclick={() => openThumbnail(group.representative)}>
									<HistoryThumbnail item={group.representative} size="mini" />
								</button>
							{/if}
							<div class="lineage-group-summary">
								<!-- A work drawn straight from DDL has no description; its label ('DDL') is what the
								     thumbnail grid shows for it, so the group names it the same way. -->
								<strong>{group.representative.title || thumbnailPromptText(group.representative.image_provenance ?? group.representative.source_text ?? group.representative.input) || group.representative.display_label || ''}</strong>
								<span>{t().historyLineageWorkCount(group.item_count)} · {t().historyLineageStarCount(group.starred_count)} · {t().historyLineageForRevisionCount(group.for_revision_count)} · {formatHistoryDate(group.latest_at)}</span>
								{#if isCurrentGroup(group)}<span class="current-lineage-badge">{byDescription ? t().historyCurrentDescription : t().historyCurrentLineage}</span>{/if}
							</div>
							{#if !lineageThumbsMode}
								<button class="ghost-btn" type="button" title={t().historyLineageExpandTitle} onclick={() => toggleLineageGroup(group.root_node_id)} aria-expanded={expandedRootIds.includes(group.root_node_id)}>
									{expandedRootIds.includes(group.root_node_id) ? t().historyLineageCollapse : t().historyLineageExpand}
								</button>
							{/if}
						</div>
						{#if lineageThumbsMode || expandedRootIds.includes(group.root_node_id)}
							<div class="lineage-group-tools"><button class="ghost-btn" type="button" title={byDescription ? t().historySelectDescriptionTitle : t().historySelectLineageTitle} disabled={!lineageGroupItems[group.root_node_id]} onclick={() => selectLineageGroup(group.root_node_id)}>{byDescription ? t().historySelectDescription : t().historySelectLineage}</button></div>
							{#if lineageMemberLoadingIds.includes(group.root_node_id)}
								<div class="lineage-history-message">{t().historyLoading}</div>
							{:else}
								{#if byDescription && descriptionOrder === 'chronological'}
									<!-- By description, timeline: no columns, newest first, wrapping. -->
									<div class="lineage-member-grid description-timeline">
										{#each descriptionTimeline(lineageGroupItems[group.root_node_id] ?? []) as it (it.id ?? it.at)}{@render memberCard(it)}{/each}
									</div>
								{:else if byDescription && descriptionOrder === 'model'}
									<!-- By description, model: one column per drawing model (stage 2), most works first, then no record. -->
									<div class="description-columns">
										{#each descriptionModelColumns(lineageGroupItems[group.root_node_id] ?? []) as column (column.model ?? '')}
											{@const head = column.model ? modelHeadParts(shortModel(column.model)) : null}
											<section class="description-column">
												<h4 class="description-column-head description-model-head" title={column.model ? historyModelFull(column.model) : undefined}>
													<span class="description-model-name">{head ? head.model : t().historyDescriptionModelNoRecord}</span>
													{#if head?.provider}<span class="description-model-provider">{head.provider}</span>{/if}
												</h4>
												<div class="lineage-member-grid">
													{#each column.items as it (it.id ?? it.at)}{@render memberCard(it)}{/each}
												</div>
											</section>
										{/each}
									</div>
								{:else if byDescription}
									<!-- By description (step 1e): one column per form, in the names table's order, then the works without a record. -->
									<div class="description-columns">
										{#each descriptionColumns(lineageGroupItems[group.root_node_id] ?? []) as column (column.form ?? '')}
											<section class="description-column">
												<h4 class="description-column-head">
													{#if column.form}<CompositionFigure figure={column.form} size={16} />{formName(column.form, isJapanese)}{:else}{t().historyDescriptionNoRecord}{/if}
												</h4>
												<div class="lineage-member-grid">
													{#each column.items as it (it.id ?? it.at)}{@render memberCard(it)}{/each}
												</div>
											</section>
										{/each}
									</div>
								{:else}
								<div class="lineage-member-grid">
									{#each lineageThumbsMode ? visibleLineageItems(group) : membersInGenerationOrder(lineageGroupItems[group.root_node_id]) as it (it.id ?? it.at)}{@render memberCard(it)}{/each}
								</div>
								{/if}
								{#snippet memberCard(it: HistoryItem)}
										{@const composition = byDescription ? workComposition(it) : null}
										<div class="lineage-member" class:current-work={currentHistoryId === it.id} class:selected={!!it.id && selectedHistoryIds.includes(it.id)}>
										<button type="button" class="selection-checkbox" class:checked={!!it.id && selectedHistoryIds.includes(it.id)} title={t().historySelectItem(!!it.id && selectedHistoryIds.includes(it.id))} aria-label={selectionOrder(selectedHistoryIds, it.id) ? t().historySelectedOrder(selectionOrder(selectedHistoryIds, it.id)) : t().historySelectItem(false)} onclick={() => toggleSelection(it)}><span aria-hidden="true">{selectionOrder(selectedHistoryIds, it.id) || ''}</span></button>
											{#if lineageThumbsMode && it.id && currentHistoryId === it.id}<span class="lineage-current-badge">{t().historyCurrentBadge}</span>{:else if lineageThumbsMode && !byDescription && it.lineage_generation != null}<span class="lineage-generation-badge" title={t().historyGenerationTitle}>{it.lineage_generation}</span>{/if}
											<div class="lineage-member-content">
												<button use:focusWork={it.id} data-library-work-id={it.id} class="lineage-member-main" type="button" title={t().historyPreviewTitle} onclick={() => void openPreview(it)} ondblclick={() => openThumbnail(it)}>
													<HistoryThumbnail item={it} size={historyManagerTab === 'list' ? 'mini' : 'manager'} />
													<span>{thumbnailPromptText(it.image_provenance ?? it.source_text ?? it.input)}</span>
												</button>
												{#if composition?.mainLaw || composition?.inheritedVia}
													<div class="description-member-meta">
														{#if composition.mainLaw}<span class="description-member-law"><CompositionFigure figure={composition.mainLaw} size={12} />{lawName(composition.mainLaw, isJapanese)}</span>{/if}
														{#if composition.inheritedVia}<span class="description-member-child">{t().historyDescriptionChildOf(derivationKindLabel(composition.inheritedVia, isJapanese))}</span>{/if}
													</div>
												{/if}
												{@render shareStatus(it)}
											</div>
											<div class="lineage-member-actions">
												<Tooltip placement="top" text={it.starred ? t().starOn : t().starOff}>
													<button class="hash-row-star" class:starred={!!it.starred} aria-label={it.starred ? t().starOn : t().starOff} onclick={(event) => toggleLineageMemberStar(it, event)}><InkuIcon name={it.starred ? 'btn-star-filled' : 'btn-star'} /></button>
												</Tooltip>
												<Tooltip placement="top" text={it.for_revision ? t().forRevisionOn : t().forRevisionOff}>
													<button class="hash-row-mark" class:marked={!!it.for_revision} aria-label={it.for_revision ? t().forRevisionOn : t().forRevisionOff} onclick={(event) => toggleLineageMemberForRevision(it, event)}>⚑</button>
												</Tooltip>
												{#if historyManagerView === 'active'}
													{#if historyManagerTab === 'list' && onShareItem && !it.shared}<button class="ghost-btn" type="button" onclick={() => onShareItem?.(it)}>{isJapanese ? '共有設定' : 'Share settings'}</button>{/if}
													<button class="ghost-btn icon-trash-btn" title={t().historyTrashItemTitle} onclick={() => it.id && onAskTrash([it.id])} aria-label={t().deleteButton}>⌫</button>
												{:else}
													<button class="ghost-btn" title={t().historyRestoreTitle} onclick={() => it.id && onRestore([it.id])}>{t().historyRestore}</button>
													<button class="danger-btn has-icon" title={t().historyPermanentDeleteTitle} onclick={() => it.id && onAskPermanentDelete([it.id])}><InkuIcon name="btn-delete-all" />{t().historyPermanentDelete}</button>
												{/if}
											</div>
										</div>
								{/snippet}
								{#if !byDescription && lineageThumbsMode && visibleLineageItems(group).length < lineageLaneItems(group).length}
									<button class="ghost-btn" type="button" onclick={() => showMoreLineage(group.root_node_id)}>{t().historyLineageShowMore}</button>
								{/if}
							{/if}
						{/if}
					</article>
				{/each}
			{/if}
		</div>
	{:else if !historyManagerLoading && managedHistoryItems.length === 0}
		<!-- An empty page said nothing at all; an emptied trash looked unloaded. -->
		{#if conditioned}{@render noMatch(t().historyNoMatch)}{:else}<div class="history-empty-message">{historyManagerView === 'trash' ? t().historyTrashEmpty : t().historyLibraryEmpty}</div>{/if}
	{:else if historyManagerTab === 'thumbs'}
		<div class="history-thumb-grid-wrap" bind:this={thumbGridWrapEl}>
			<div class="history-thumb-grid">
				{#each managedHistoryItems as it (it.id ?? it.at)}
					<div class="manager-thumb-wrap" class:current-work={currentHistoryId === it.id} class:selected={!!it.id && selectedHistoryIds.includes(it.id)}>
<button
	type="button"
	class="manager-check selection-checkbox"
	class:checked={!!it.id && selectedHistoryIds.includes(it.id)}
	title={t().historySelectItem(!!it.id && selectedHistoryIds.includes(it.id))}
	role="checkbox"
	aria-checked={!!it.id && selectedHistoryIds.includes(it.id)}
	aria-label={selectionOrder(selectedHistoryIds, it.id) ? t().historySelectedOrder(selectionOrder(selectedHistoryIds, it.id)) : t().historySelectItem(false)}
	onclick={(event) => { event.stopPropagation(); toggleSelection(it); }}
><span aria-hidden="true">{selectionOrder(selectedHistoryIds, it.id) || ''}</span></button>
						{#if it.batch_run_id != null && it.batch_line_number != null}
							<span class="manager-batch-line" title={t().historyBatchLineNumberTitle}>{it.batch_line_number}</span>
						{/if}
						<div
							use:focusWork={it.id}
							data-library-work-id={it.id}
							class="thumb manager-thumb"
							title={t().historyPreviewTitle}
							onclick={() => void openPreview(it)}
							ondblclick={() => openThumbnail(it)}
							onkeydown={(event) => handleThumbKeydown(event, it)}
							role="button"
							tabindex={historyManagerView === 'active' ? 0 : -1}
						>
							<HistoryThumbnail item={it} size="manager" />
							{#if it.id && currentHistoryId === it.id}<span class="thumb-current-badge">{t().historyCurrentBadge}</span>{/if}
						</div>
						<div class="manager-thumb-actions">
							{#if it.display_label && !isBatchLineLabel(it.display_label)}<span class="history-display-label">{it.display_label}</span>{/if}
							{#if it.title}<div class="thumb-title" title={it.title}>{it.title}</div>{/if}
							<HistoryDescription text={it.image_provenance ?? historyListDescription(it.source_text ?? it.input)} className="thumb-description" />
							{@render shareStatus(it)}
							<div class="thumb-action-row">
								<Tooltip placement="top" text={it.starred ? t().starOn : t().starOff}>
									<button
										class="hash-row-star"
										class:starred={!!it.starred}
										onclick={(event) => toggleStarFromThumb(it, event)}
										aria-label={it.starred ? t().starOn : t().starOff}
									>
										<InkuIcon name={it.starred ? 'btn-star-filled' : 'btn-star'} />
									</button>
								</Tooltip>
								<Tooltip placement="top" text={it.for_revision ? t().forRevisionOn : t().forRevisionOff}>
									<button
										class="hash-row-mark"
										class:marked={!!it.for_revision}
										onclick={(event) => onToggleForRevision(it, event)}
										aria-label={it.for_revision ? t().forRevisionOn : t().forRevisionOff}
									>⚑</button>
								</Tooltip>
								{#if it.id}
									<Tooltip placement="top" text={copiedHistoryId === it.id ? t().historyHashCopied : t().historyIdCopyTitle}>
										<button type="button" class="hash-chip hash-icon" class:marked={copiedHistoryId === it.id} onclick={(event) => copyWorkId(it, event)} aria-label={t().historyIdCopyTitle}>#</button>
									</Tooltip>
									{#if (it.lineage_generation ?? 0) >= 2}<span class="hash-generation" title={t().historyGenerationTitle} aria-label={t().historyGenerationTitle}>G{it.lineage_generation}</span>{/if}
								{/if}
								<div class="thumb-model">
									{#each modelLines(it, modelShortName) as model}
										<details class="history-model-detail">
											<summary>{#if model.label}<span class="model-role">{model.label}:</span>{/if}{model.compact}</summary>
											<span>{model.full}</span>
										</details>
									{/each}
								</div>
							</div>
						</div>
					</div>
				{/each}
			</div>
		</div>
	{:else}
		<div class="history-table-wrap">
			<table class="history-table">
				<colgroup>
					<col class="history-table-select" /><col class="history-table-image" /><col class="history-table-description" /><col class="history-table-created" /><col class="history-table-model" /><col class="history-table-catalog" /><col class="history-table-size" /><col class="history-table-hash" /><col class="history-table-actions" />
				</colgroup>
				<thead>
					<tr><th></th><th>{t().historyImageHeader}</th><th>{t().historyDescriptionHeader}</th><th>{t().historyCreatedAtHeader}</th><th>{t().historyModelHeader}</th><th>{t().historyCatalogHeader}</th><th>{t().historySvgSizeHeader}</th><th>{t().historyIdHeader}</th><th>{t().historyActionHeader}</th></tr>
				</thead>
				<tbody>
					{#each managedHistoryItems as it (it.id ?? it.at)}
						<tr class:current-work={currentHistoryId === it.id}>
							<td><button type="button" class="selection-checkbox table-check" class:checked={!!it.id && selectedHistoryIds.includes(it.id)} title={t().historySelectItem(!!it.id && selectedHistoryIds.includes(it.id))} role="checkbox" aria-checked={!!it.id && selectedHistoryIds.includes(it.id)} aria-label={selectionOrder(selectedHistoryIds, it.id) ? t().historySelectedOrder(selectionOrder(selectedHistoryIds, it.id)) : t().historySelectItem(false)} onclick={(event) => { event.stopPropagation(); toggleSelection(it); }}><span aria-hidden="true">{selectionOrder(selectedHistoryIds, it.id) || ''}</span></button></td>
							<td class="table-thumb-cell">
								<button
									use:focusWork={it.id}
									data-library-work-id={it.id}
									class="table-thumb-select"
								onclick={() => void openPreview(it)}
									ondblclick={() => openThumbnail(it)}
									onkeydown={(event) => { handleLibraryArrow(event, it); }}
									disabled={historyManagerView !== 'active'}
									title={t().historyPreviewTitle}
									aria-label={t().historyPreviewTitle}
								>
									<HistoryThumbnail item={it} size="mini" />
								</button>
								<Tooltip placement="right" text={it.starred ? t().starOn : t().starOff}>
									<button
										class="thumb-star mini-star"
										class:starred={!!it.starred}
										onclick={(event) => onToggleStar(it, event)}
										aria-label={it.starred ? t().starOn : t().starOff}
									>
										<InkuIcon name={it.starred ? 'btn-star-filled' : 'btn-star'} />
									</button>
								</Tooltip>
							</td>
							<td class="table-description"><HistoryDescription text={it.image_provenance ?? historyListDescription(it.source_text ?? it.input)} />{@render shareStatus(it)}</td>
							<td>{formatHistoryMinute(it.at, isJapanese ? 'ja-JP' : 'en-US')}</td>
							<td class="table-model">
								{#each modelLines(it) as model}
									<details class="history-model-detail">
										<summary>{#if model.label}<span class="model-role">{model.label}:</span>{/if}{model.compact}</summary>
										<span>{model.full}</span>
									</details>
								{/each}
							</td>
							<td>{catalogName(it.catalog_id)}</td>
							<td class="table-svg-size">{formatByteSize(it.svg_bytes)}</td>
							<td>
								{#if it.id}
									<Tooltip placement="top" text={copiedHistoryId === it.id ? t().historyHashCopied : t().historyIdCopyTitle}>
										<button type="button" class="hash-chip hash-icon table-hash" class:marked={copiedHistoryId === it.id} onclick={(event) => copyWorkId(it, event)} aria-label={t().historyIdCopyTitle}>#</button>
									</Tooltip>
									{#if (it.lineage_generation ?? 0) >= 2}<span class="hash-generation table-hash-generation" title={t().historyGenerationTitle} aria-label={t().historyGenerationTitle}>G{it.lineage_generation}</span>{/if}
								{/if}
							</td>
							<td class="table-actions">
								<Tooltip placement="top" text={it.for_revision ? t().forRevisionOn : t().forRevisionOff}>
									<button
										class="hash-row-mark"
										class:marked={!!it.for_revision}
										onclick={(event) => onToggleForRevision(it, event)}
										aria-label={it.for_revision ? t().forRevisionOn : t().forRevisionOff}
									>⚑</button>
								</Tooltip>
								{#if historyManagerView === 'active' && onShareItem && !it.shared}
									<button class="ghost-btn" onclick={() => onShareItem?.(it)} title={isJapanese ? 'この作品の共有設定' : 'Share settings for this work'}>{isJapanese ? '共有設定' : 'Share settings'}</button>
								{/if}
								{#if historyManagerView === 'active'}
									<button class="ghost-btn icon-trash-btn" onclick={() => it.id && onAskTrash([it.id])} title={t().historyTrashItemTitle} aria-label={t().deleteButton}>
										<svg viewBox="2 2 20 20" aria-hidden="true">
											<path d="M3 6h18" />
											<path d="M8 6V4h8v2" />
											<path d="M6 6l1 15h10l1-15" />
											<path d="M10 10v7" />
											<path d="M14 10v7" />
										</svg>
									</button>
								{:else}
									<button class="ghost-btn" title={t().historyRestoreTitle} onclick={() => it.id && onRestore([it.id])}>{t().historyRestore}</button>
									<button class="danger-btn has-icon" title={t().historyPermanentDeleteTitle} onclick={() => it.id && onAskPermanentDelete([it.id])}><InkuIcon name="btn-delete-all" />{t().historyPermanentDelete}</button>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
	</div>
</section>

<style>
	[data-library-work-id]:focus { outline: 2px solid var(--accent); outline-offset: 1px; }
	.share-statuses { display: flex; flex-wrap: wrap; gap: 3px; margin-top: 3px; }
	.share-status {
		display: inline-block;
		padding: 0 0.35em;
		border: 1px solid var(--accent);
		border-radius: var(--btn-sm-radius);
		color: var(--accent);
		font-size: 0.75em;
		line-height: 1.35;
	}

	.lineage-history-list { min-height: 0; overflow: auto; padding: 10px 12px 16px; display: flex; flex-direction: column; gap: 10px; }
	.lineage-history-message, .history-empty-message { margin: auto; padding: 30px; color: var(--fg3); text-align: center; }
	.history-load-failure { margin: auto; display: grid; justify-items: center; gap: 10px; padding: 30px; color: var(--fg2); text-align: center; }
	.history-load-failure p, .history-no-match p { margin: 0; }
	.history-no-match { order: 1; margin: auto; display: grid; justify-items: center; gap: 10px; padding: 30px; color: var(--fg2); text-align: center; }
	.history-no-match-actions { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; }
	.history-content { min-height: 0; flex: 1; display: grid; grid-template-columns: minmax(0, 1fr); }
	.history-content.has-preview { grid-template-columns: minmax(0, 1fr) minmax(280px, 360px); }
	.lineage-history-list, .history-thumb-grid-wrap, .history-table-wrap, .history-load-failure, .history-empty-message { order: 1; min-width: 0; }
	.lineage-history-group { flex: 0 0 auto; border: 1px solid var(--border); border-radius: var(--r-lg); background: var(--panel); overflow: hidden; }
	.lineage-history-group.current-lineage { border-color: var(--accent); box-shadow: 0 0 0 2px var(--accent-light); }
	.lineage-group-head { display: flex; align-items: center; gap: 10px; padding: 9px 10px; background: var(--panel); }
	.lineage-representative { flex: 0 0 56px; width: 56px; height: 56px; padding: 0; border: 0; border-radius: var(--r); overflow: hidden; background: var(--bg); cursor: pointer; }
	.lineage-representative :global(svg) { width: 100%; height: 100%; }
	.lineage-group-summary { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
	.lineage-group-summary strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--ui-font-size-12); font-weight: 600; }
	.lineage-group-summary > span { color: var(--fg3); font-size: var(--ui-font-size-10); }
	.current-lineage-badge { align-self: flex-start; padding: 2px 6px; border-radius: 999px; background: var(--accent-light); color: var(--accent) !important; }
	.lineage-group-tools { display: flex; justify-content: flex-end; padding: 6px 10px; border-top: 1px solid var(--border); background: var(--bg); }
	/* By description (step 1e): the form columns side by side, each scrolling on its own. */
	.description-columns { display: flex; gap: 10px; overflow-x: auto; padding: 0 10px 12px; border-top: 1px solid var(--border); background: var(--bg); }
	.description-column { flex: 0 0 160px; min-width: 0; }
	.description-column-head { display: flex; align-items: center; gap: 6px; margin: 8px 0 0; color: var(--fg2); font-size: var(--ui-font-size-12); font-weight: 500; white-space: nowrap; }
	.description-model-head { flex-direction: column; align-items: stretch; gap: 0; }
	.description-model-head > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.description-model-provider { color: var(--fg3); font-size: var(--ui-font-size-10); }
	/* A column stacks its works top to bottom, oldest first, in both tabs (the lineage lane's row does not apply). */
	.lineage-history-list .description-column .lineage-member-grid { display: flex; flex-direction: column; gap: 8px; overflow: visible; padding: 6px 0 0; border-top: 0; background: none; }
	.lineage-history-list .description-column .lineage-member { flex: 0 0 auto; }
	.description-member-meta { display: flex; flex-wrap: wrap; gap: 4px 8px; padding: 2px 4px 0; color: var(--fg3); font-size: var(--ui-font-size-11); }
	.description-member-law { display: inline-flex; align-items: center; gap: 3px; }
	.description-member-child { padding: 0 5px; border: 1px solid var(--border2); border-radius: 999px; }
	.lineage-member-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 8px; padding: 8px 10px 12px; border-top: 1px solid var(--border); background: var(--bg); }
	.lineage-member { position: relative; min-width: 0; padding: 5px; border: 1px solid var(--border); border-radius: var(--r); background: var(--panel); }
	.lineage-member.selected, .lineage-member.current-work { border-color: var(--accent); }
	.lineage-member > .selection-checkbox { position: absolute; top: 8px; left: 8px; z-index: 5; }
	.lineage-member-content { min-width: 0; }
	.lineage-member-main { width: 100%; min-width: 0; padding: 0; border: 0; background: transparent; color: var(--fg2); cursor: pointer; text-align: left; }
	.lineage-member-main :global(svg) { width: 100%; max-height: 110px; }
	.lineage-member-main span { display: block; overflow: hidden; margin-top: 4px; text-overflow: ellipsis; white-space: nowrap; font-size: var(--ui-font-size-10); }
	.lineage-member-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-top: 5px; }
	.lineage-member-actions .ghost-btn, .lineage-member-actions .danger-btn { margin-left: 0; }
	.lineage-history-list.list-mode .lineage-member-grid { display: flex; flex-direction: column; }
	.lineage-history-list.list-mode .lineage-member { display: grid; grid-template-columns: 20px minmax(0, 1fr) auto; align-items: center; gap: 8px; }
	.lineage-history-list.list-mode .lineage-member > .selection-checkbox { position: static; }
	.lineage-history-list.list-mode .lineage-member-main { display: grid; grid-template-columns: 48px minmax(0, 1fr); align-items: center; gap: 8px; }
	.lineage-history-list.list-mode .lineage-member-main :global(svg) { width: 48px; height: 48px; }
	.lineage-history-list.list-mode .lineage-member-main span { margin-top: 0; }
	/* Thumbnail tab, lineage mode: the root begins one horizontal lane and its
	   descendants continue to the right in generation order. Horizontal overflow
	   preserves that relationship in narrow windows instead of wrapping a child
	   below an unrelated sibling. */
	.lineage-history-list.thumbs-mode .lineage-history-group { border-left: 3px solid var(--border); }
	.lineage-history-list.thumbs-mode .lineage-history-group.current-lineage { border-left-color: var(--accent); }
	.lineage-history-list.thumbs-mode .lineage-member-grid {
		display: flex;
		overflow-x: auto;
		overscroll-behavior-x: contain;
		scroll-snap-type: x proximity;
		background: color-mix(in srgb, var(--accent) 5%, var(--bg));
	}
	.lineage-history-list.thumbs-mode .lineage-member { flex: 0 0 142px; scroll-snap-align: start; }
	/* By description, timeline: no lane; the works wrap to the width, newest first. */
	.lineage-history-list.thumbs-mode .lineage-member-grid.description-timeline { flex-wrap: wrap; overflow-x: visible; scroll-snap-type: none; background: var(--bg); }
	/* The same badge the history strip puts on the work shown on the canvas;
	   in a lineage lane it takes the generation number's place. */
	.lineage-current-badge {
		position: absolute; top: 8px; right: 8px; z-index: 5;
		background: var(--accent); color: var(--accent-fg);
		font-size: var(--ui-font-size-9);
		padding: 1px 4px;
		border-radius: 2px;
	}
	.manager-thumb .thumb-current-badge {
		position: absolute; bottom: 3px; right: 3px; z-index: 2;
		background: var(--accent); color: var(--accent-fg);
		font-size: var(--ui-font-size-9);
		padding: 1px 4px;
		border-radius: 2px;
	}
	.lineage-generation-badge {
		position: absolute; top: 8px; right: 8px; z-index: 5;
		min-width: 16px; padding: 1px 5px;
		border-radius: 999px;
		background: var(--accent-light); color: var(--accent);
		font-size: var(--ui-font-size-9); line-height: 1.5; text-align: center;
		font-variant-numeric: tabular-nums;
	}
	@media (max-width: 640px) {
		.lineage-history-list.thumbs-mode .lineage-group-head { flex-wrap: wrap; }
	}
	.history-group-tabs { flex-shrink: 0; }
	.history-library.library-hidden { display: none; }
	.history-library {
		position: fixed;
		inset: 0;
		z-index: 401;
		background: var(--panel2);
		display: flex;
		flex-direction: column;
		overflow: hidden;
	}
	/* The two rows of controls. They give up words as the window narrows, so
	   neither breaks a word nor grows a third row; what is hidden stays as the
	   control's name. The font size makes the em below follow the text size. */
	.history-bars { position: relative; z-index: 30; container: library-bars / inline-size; font-size: var(--ui-font-size-12); flex-shrink: 0; }
	.modal-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 9px 12px;
		border-bottom: 1px solid var(--border);
		flex-shrink: 0;
	}
	.history-head-left,
	.history-head-actions,
	.history-tool-group {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
	}
	/* Only the note of a search left on gives way in the first row. */
	.history-head-left { flex: 1 0 auto; }
	.history-head-actions { flex: 0 1 auto; }
	.history-head-actions > :global(.tooltip-wrap), .history-manager-pager > :global(:not(.history-search-active)) { flex: none; }
	.modal-head :global(button), .history-tools :global(button), .history-manager-count, .bar-label, .history-filter-label { white-space: nowrap; }
	.history-control-group { display: flex; align-items: center; gap: 5px; color: var(--fg2); font-size: var(--ui-font-size-12); }
	.catalog-modal-title {
		flex: 0 0 auto;
		font-size: var(--ui-font-size-15);
		font-weight: 300;
		letter-spacing: 0.05em;
	}
	.history-return { white-space: nowrap; }
	/* The three Library switches are drawn as the input panel's 描き方 segments
	   (DrawConditions .route-segments; the author, 2026-12-06): a framed track
	   whose chosen button is filled. */
	.library-segments {
		display: flex;
		gap: 2px;
		min-width: 0;
		padding: 2px;
		border: 1px solid var(--border2);
		border-radius: 7px;
		background: var(--bg);
	}
	.library-segments button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 5px;
		height: 26px;
		padding: 0 8px;
		border: 0;
		border-radius: 5px;
		background: transparent;
		color: var(--fg2);
		font-family: inherit;
		font-size: var(--ui-font-size-12);
		white-space: nowrap;
		cursor: pointer;
	}
	.library-segments button:hover:not(.selected) { color: var(--fg); }
	.library-segments button.selected {
		background: var(--bg3);
		color: var(--fg);
		font-weight: 600;
	}
	.library-segments button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
	.history-tools {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 7px 12px;
		border-bottom: 1px solid var(--border);
	}
	.history-tool-group { margin-left: auto; flex: 0 0 auto; }
	.history-filter-group {
		display: flex;
		align-items: center;
		gap: 4px;
		flex: 0 0 auto;
	}
	.history-filter-group > :global(.tooltip-wrap) { flex: 0 1 auto; }
	.history-filter-label {
		color: var(--fg3);
		font-size: var(--ui-font-size-12);
		font-weight: 400;
	}
	.history-language-filter { display: flex; align-items: center; gap: 4px; flex: 0 0 auto; }
	.library-segments.language-segments button { height: 22px; padding: 0 7px; }
	/* No bolder when chosen: a wider word would move what stands after it. */
	.library-segments.language-segments button.selected { font-weight: 400; }
	.library-segments.language-segments button.narrowing.selected { background: var(--action-bg); color: var(--action-fg); }
	.history-clear-conditions:disabled { visibility: hidden; }
	.history-selection-count { min-width: 5.5em; color: var(--accent); font-size: var(--ui-font-size-12); font-variant-numeric: tabular-nums; white-space: nowrap; }
	.history-selection-count.none { visibility: hidden; }
	.history-filter-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 5px;
		min-width: 32px;
		height: 28px;
		padding: 4px 8px;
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
	.history-mode-tabs { flex-shrink: 0; }
	.history-manager-count {
		font-size: var(--ui-font-size-12);
		color: var(--fg2);
		font-variant-numeric: tabular-nums;
		margin-right: 2px;
	}
	/* The same box as the history strip's search (CanvasWorkSearch). */
	.history-search {
		display: flex;
		align-items: center;
		flex: 1 1 14rem;
		max-width: 22rem;
		min-width: 9rem;
	}
	.history-search-input {
		display: flex;
		align-items: center;
		flex: 1;
		min-width: 0;
		border: 1px solid var(--border2);
		border-radius: var(--btn-sm-radius);
		background: var(--panel);
	}
	.history-search-input:focus-within { outline: 1px solid var(--fg3); }
	.history-search-input.searching { border-color: var(--accent); }
	.history-search-active {
		flex: 0 1 auto;
		min-width: 0;
		max-width: 16rem;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		border: 1px solid var(--accent);
		border-radius: var(--btn-sm-radius);
		padding: var(--btn-sm-padding);
		background: transparent;
		color: var(--accent);
		font: inherit;
		font-size: var(--ui-font-size-12);
		cursor: pointer;
	}
	.history-search-active:hover { background: var(--bg2); }
	.history-search input {
		flex: 1;
		min-width: 0;
		width: 100%;
		border: 0;
		padding: var(--btn-sm-padding);
		background: transparent;
		color: var(--fg);
		font: inherit;
		font-size: var(--btn-sm-font-size);
		outline: none;
	}
	.history-search input::-webkit-search-cancel-button { display: none; }
	.history-search-clear {
		flex: 0 0 auto;
		border: 0;
		border-radius: var(--btn-sm-radius);
		padding: var(--btn-sm-padding);
		background: transparent;
		color: var(--fg2);
		font: inherit;
		font-size: var(--btn-sm-font-size);
		cursor: pointer;
	}
	.history-search-clear:hover:enabled { background: var(--bg2); color: var(--fg); }
	.history-search-clear:disabled { opacity: .35; cursor: default; }
	.history-search-clear:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: -2px;
	}
	.history-selection-reset {
		padding: 5px 12px;
		font-size: var(--ui-font-size-12);
		border-bottom: 1px solid var(--border);
	}
	.history-selection-reset { color: var(--fg2); background: var(--bg); }
	.history-preview {
		order: 2;
		min-width: 0;
		overflow: auto;
		padding: 12px;
		border-left: 1px solid var(--border2);
		background: var(--panel2);
	}
	.history-preview-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 8px; }
	.history-preview-art { display: block; width: 100%; padding: 0; border: 1px solid var(--border2); border-radius: var(--r); background: var(--panel); color: inherit; overflow: hidden; cursor: pointer; }
	.history-preview-art:hover { border-color: var(--accent); }
	.history-preview-art:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
	.history-preview-art :global(svg) { display: block; width: 100%; max-height: 240px; }
	.history-preview-description { white-space: pre-wrap; font-size: var(--ui-font-size-14); line-height: 1.55; }
	.history-preview-actions { display: flex; flex-wrap: wrap; gap: 6px; }
	.history-preview-details { margin-top: 16px; padding-top: 12px; border-top: 1px solid var(--border2); }
	.history-preview-details h3 { margin: 0 0 8px; font-size: var(--ui-font-size-12); font-weight: 600; }
	.history-preview-details dl { margin: 0; }
	.history-preview-details dl > div { display: grid; grid-template-columns: 94px minmax(0, 1fr); gap: 8px; padding: 5px 0; border-top: 1px solid var(--border); font-size: var(--ui-font-size-12); line-height: 1.4; }
	.history-preview-details dt { color: var(--fg3); }
	.history-preview-details dd { min-width: 0; margin: 0; overflow-wrap: anywhere; }
	.history-preview-hash { display: flex; align-items: center; gap: 8px; }
	.history-preview-note { display: grid; gap: 5px; margin-top: 10px; padding-top: 8px; border-top: 1px solid var(--border); }
	.history-preview-note label { color: var(--fg2); font-size: var(--ui-font-size-12); }
	.history-preview-note textarea { box-sizing: border-box; width: 100%; min-height: 4.5em; resize: vertical; border: 1px solid var(--border2); border-radius: 5px; padding: 5px 6px; background: var(--bg); color: var(--fg); font: inherit; line-height: 1.35; }
	.history-preview-note-actions { display: flex; align-items: center; justify-content: flex-end; gap: 8px; }
	/* The same hover and copied colours as the `#` chip (.hash-chip). */
	.history-preview-copy { display: inline-flex; align-items: center; justify-content: center; width: 24px; height: 24px; padding: 0; border: 1px solid var(--border2); border-radius: var(--btn-sm-radius); background: var(--panel); color: var(--fg); cursor: copy; }
	.history-preview-copy:hover { border-color: var(--accent); color: var(--fg); }
	.history-preview-copy.marked { border-color: var(--accent); background: var(--accent-light); color: var(--accent); }
	.history-manager-pager {
		min-width: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 6px;
		color: var(--fg2);
		font-size: var(--ui-font-size-12);
		font-variant-numeric: tabular-nums;
	}
	.history-nav-btn { min-width: 32px; }
	/* A dotted line says there is more to read here; it takes no room. */
	.partial-count { text-decoration: underline dotted var(--fg3); text-underline-offset: 3px; cursor: help; }
	@container library-bars (max-width: 160em) {
		.bar-note { display: none; }
	}
	@container library-bars (max-width: 135em) {
		.bar-label { display: none; }
	}
	@container library-bars (max-width: 124em) {
		.bar-word { display: none; }
	}
	/* The order of a description's works joins this row; the grouping not
	   chosen gives its words up for it. */
	@container library-bars (max-width: 112em) {
		.with-order button:not(.selected) > .bar-mode { display: none; }
	}
	/* Narrower than any window the two rows are made for: whole controls move
	   to another line rather than run into each other. */
	@container library-bars (max-width: 98em) {
		.modal-head, .history-tools, .history-head-left { flex-wrap: wrap; }
		.history-head-left { flex-shrink: 1; }
		/* On its own line whether or not a search is on, so the rows keep their height. */
		.history-head-actions { flex-basis: 100%; justify-content: flex-end; }
	}
	.history-thumb-grid-wrap,
	.history-table-wrap {
		padding: 8px 10px 6px;
		min-height: 0;
	}
	.history-thumb-grid-wrap { overflow: auto; scrollbar-gutter: stable; }
	.history-table-wrap { overflow: auto; }
	@media (max-width: 760px) {
		.history-content.has-preview { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) minmax(220px, 38%); }
		.history-preview { border-left: 0; border-top: 1px solid var(--border2); }
	}
	.history-thumb-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(142px, 1fr));
		gap: 8px;
		align-items: start;
	}
	.manager-thumb-wrap {
		position: relative;
		border: 1px solid var(--border);
		border-radius: var(--r);
		background: var(--panel);
		padding: 5px;
		transition: border-color 0.12s, box-shadow 0.12s;
		/* Layout only; the thumbnail clips its own image (.thumb). */
		contain: layout;
	}
	.manager-thumb-wrap.selected {
		border-color: var(--accent);
		box-shadow: 0 0 0 2px var(--accent-light);
	}
.manager-check {
	position: absolute;
	top: 6px;
	left: 6px;
	z-index: 30;
}
/* The work's number in its batch. It sits directly under the 16px checkbox, over
   the thumbnail, so it needs the same plate treatment the star badge uses to stay
   readable on any image. */
.manager-batch-line {
	position: absolute;
	top: 30px;
	left: 6px;
	z-index: 30;
	box-sizing: border-box;
	min-width: 16px;
	height: 16px;
	padding: 0 3px;
	display: inline-grid;
	place-items: center;
	border: 1px solid var(--thumb-plate-border);
	border-radius: 3px;
	background: var(--thumb-plate-bg);
	color: var(--thumb-plate-fg-read);
	font: 600 var(--ui-font-size-10)/1 system-ui, sans-serif;
}
.selection-checkbox {
	box-sizing: border-box;
	width: 20px;
	height: 20px;
	display: inline-grid;
	place-items: center;
	margin: 0;
	padding: 0;
	border: 1px solid color-mix(in srgb, var(--fg) 32%, var(--border));
	border-radius: 3px;
	background: color-mix(in srgb, var(--panel) 92%, transparent);
	color: var(--accent-fg);
	cursor: pointer;
	font: 700 var(--ui-font-size-12)/1 system-ui, sans-serif;
	font-size: min(var(--ui-font-size-12), 9px);
	box-shadow: 0 1px 3px rgba(0,0,0,.16);
}
.selection-checkbox:hover { border-color: var(--accent); }
.selection-checkbox:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.selection-checkbox.checked { border-color: var(--accent); color: var(--accent); }
.table-check { position: static; box-shadow: none; }
	.thumb-star {
		width: 22px;
		height: 22px;
		border: 1px solid var(--thumb-plate-border);
		border-radius: 50%;
		background: var(--thumb-plate-bg);
		color: var(--thumb-plate-fg);
		padding: 0;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}
	.thumb-star.starred { color: var(--star-fg); background: var(--star-bg); border-color: var(--star-border); }
	.table-thumb-cell { position: relative; width: 66px; }
	.table-thumb-select {
		display: block;
		width: 48px;
		height: 48px;
		padding: 0;
		border: 0;
		background: transparent;
		cursor: pointer;
	}
	.table-thumb-select:disabled { cursor: default; }
	.table-thumb-cell :global(svg) {
		contain: paint;
	}
	/* The star's Tooltip wrapper stands in the corner; the star fills it. */
	.table-thumb-cell > :global(.tooltip-wrap) { position: absolute; top: 2px; right: 2px; z-index: 31; }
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
	.thumb-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fg); font-size: var(--ui-font-size-12); font-weight: 600; line-height: 1.3; }
	.thumb-action-row {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: 4px;
		justify-content: flex-start;
		min-width: 0;
		position: relative;
		z-index: 40;
		margin-top: auto;
	}
	.hash-row-star {
		flex: 0 0 auto;
		position: relative;
		z-index: 41;
		box-sizing: border-box;
		width: 24px;
		height: 24px;
		border: 1px solid var(--border2);
		border-radius: 50%;
		background: var(--panel);
		color: var(--fg3);
		cursor: pointer;
		pointer-events: auto;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		padding: 0;
	}
	/* Keep the revision flag aligned with the other work actions. */
	.hash-row-mark {
		box-sizing: border-box;
		width: 24px;
		height: 24px;
		padding: 0;
		border: 1px solid var(--border);
		border-radius: var(--btn-sm-radius);
		background: var(--panel);
		color: var(--fg3);
		font-size: var(--ui-font-size-18);
		line-height: 1;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}
	.hash-row-mark.marked {
		border-color: color-mix(in srgb, var(--danger) 48%, var(--border2));
		background: color-mix(in srgb, var(--danger) 12%, var(--panel));
		color: var(--danger);
	}
	.hash-row-star.starred {
		color: var(--star-fg);
		background: var(--star-bg);
		border-color: var(--star-border);
	}
	:global(html[data-theme='dark']) .hash-row-star:not(.starred) {
		color: #b8c0cc;
		border-color: rgba(255,255,255,0.22);
		background: rgba(255,255,255,0.06);
	}
	.hash-chip {
		align-self: flex-end;
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg2);
		font-family: inherit;
		font-size: var(--ui-font-size-10);
		line-height: 1;
		padding: 3px 7px;
		cursor: copy;
	}
	.hash-chip:hover {
		border-color: var(--accent);
		color: var(--fg);
	}
	.hash-chip.marked {
		border-color: var(--accent);
		background: var(--accent-light);
		color: var(--accent);
	}
	.hash-icon {
		width: 24px;
		height: 24px;
		padding: 0;
		align-items: center;
		justify-content: center;
		font-size: var(--ui-font-size-13);
		font-weight: 600;
	}
	.table-hash {
		font-size: var(--ui-font-size-11);
		white-space: nowrap;
		word-break: normal;
		overflow-wrap: normal;
	}
	/* The generation right of "#", only from the second generation on. Plain text,
	   not a button; --fg2 keeps 4.5:1 on the light panel (--fg3 does not). */
	.hash-generation {
		align-self: flex-end;
		display: inline-flex;
		align-items: center;
		height: 24px;
		vertical-align: middle;
		margin-left: -2px;
		color: var(--fg2);
		font-size: var(--ui-font-size-13);
		font-weight: 600;
		line-height: 1;
		white-space: nowrap;
	}
	.table-hash-generation {
		margin-left: 3px;
		font-size: var(--ui-font-size-11);
	}
	/* Model roles use the card width; marking controls do not squeeze them. */
	.thumb-model {
		flex: 1 0 100%;
		order: -1;
		min-width: 0;
		color: var(--fg2);
		font-size: var(--ui-font-size-12);
		line-height: 1.5;
	}
	.thumb-model .history-model-detail summary { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.thumb-model .history-model-detail > span { font-size: var(--ui-font-size-12); }
	.manager-thumb {
		width: 100%;
	}
	.manager-thumb-actions {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-height: 64px;
		height: auto;
		overflow: visible;
		margin-top: 5px;
		min-width: 0;
		position: relative;
		z-index: 40;
	}
	.history-table {
		width: 100%;
		table-layout: fixed;
		border-collapse: collapse;
		background: var(--panel);
		font-size: var(--ui-font-size-12);
	}
	.history-table th,
	.history-table td {
		border: 1px solid var(--border);
		padding: 7px 8px;
		text-align: left;
		vertical-align: middle;
	}
	.history-table th { color: var(--fg3); font-weight: 500; background: var(--bg); }
	.history-table-select { width: 32px; }
	.history-table-image { width: 66px; }
	.history-table-description { width: 34%; }
	.history-table-created { width: 116px; }
	.history-table-model { width: 17%; }
	.history-table-catalog { width: 10%; }
	.history-table-size { width: 74px; }
	.history-table-hash { width: 72px; min-width: 72px; }
	.history-table-actions { width: 142px; }
	.table-description { vertical-align: top !important; }
	.table-model { vertical-align: top !important; overflow-wrap: anywhere; }
	.history-model-detail + .history-model-detail { margin-top: 3px; }
	.history-model-detail summary { cursor: pointer; overflow-wrap: anywhere; }
	.history-model-detail > span { display: block; margin-top: 2px; color: var(--fg3); font-size: var(--ui-font-size-12); overflow-wrap: anywhere; }
	.model-role { margin-right: 3px; color: var(--fg2); white-space: nowrap; }
	:global(.history-description) { color: var(--fg2); font-size: var(--ui-font-size-14); line-height: 1.4; }
	.table-svg-size { text-align: right; white-space: nowrap; font-variant-numeric: tabular-nums; }
	.table-actions { white-space: nowrap; }
	/* --action-* is the theme-aware primary pair; var(--fg) with a hardcoded
	   white label collapses to white-on-white in the dark theme. */
	.bulk-trash { min-width: 38px; display: inline-flex; align-items: center; justify-content: center; gap: 4px; }
	.bulk-trash:disabled { opacity: .4; cursor: default; }
	.icon-trash-btn {
		box-sizing: border-box;
		width: 24px;
		height: 24px;
		padding: 0;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		color: var(--fg2);
	}
	.icon-trash-btn svg {
		width: 16px;
		height: 16px;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.7;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	.icon-trash-btn:hover { color: var(--fg); }
	.danger-btn {
		padding: var(--btn-sm-padding);
		border: none;
		border-radius: var(--btn-sm-radius);
		background: var(--danger-bg);
		color: var(--danger-fg);
		font-size: var(--btn-sm-font-size);
		cursor: pointer;
		font-family: inherit;
	}
	.danger-btn.has-icon { display: inline-flex; align-items: center; justify-content: center; gap: 5px; }
	.danger-btn:disabled { opacity: 0.4; cursor: not-allowed; }
	.history-display-label { margin-right: 5px; color: var(--fg3); font-weight: 600; }
</style>
