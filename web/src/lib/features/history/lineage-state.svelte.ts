import type { ApiFetch } from '../../transport/api-fetch.ts';
import type { LineageGraph } from './types.ts';

export type LineageOrientation = 'vertical' | 'horizontal';

export type LineageScrollPosition = { left: number; top: number };

function lineageRootId(graph: LineageGraph): string | null {
	const childIds = new Set(graph.edges.map((edge) => edge.child_node_id));
	return graph.nodes.find((node) => !childIds.has(node.id))?.id ?? graph.focus_node_id ?? null;
}

/**
 * Route-lifetime browsing state for one authorized lineage tree.
 *
 * The graph remains owned by LineageQueryState. A response for another root,
 * including a reset after an account or permission change, discards this state
 * rather than attempting to show a remembered branch against unknown data.
 */
export class LineageBrowsingState {
	treeId = $state<string | null>(null);
	expandedNodeIds = $state<string[]>([]);
	overviewOpen = $state(false);
	overviewScale = $state(1);
	orientation = $state<LineageOrientation>('vertical');
	normalScroll = $state<LineageScrollPosition>({ left: 0, top: 0 });
	overviewScroll = $state<LineageScrollPosition>({ left: 0, top: 0 });

	reset(): void {
		this.treeId = null;
		this.expandedNodeIds = [];
		this.overviewOpen = false;
		this.overviewScale = 1;
		this.normalScroll = { left: 0, top: 0 };
		this.overviewScroll = { left: 0, top: 0 };
	}

	reconcileGraph(graph: LineageGraph | null): boolean {
		if (!graph) return false;
		const nextTreeId = lineageRootId(graph);
		if (!nextTreeId || nextTreeId !== this.treeId) {
			this.reset();
			this.treeId = nextTreeId;
			this.expandedNodeIds = graph.focus_node_id ? [graph.focus_node_id] : [];
			return true;
		}
		const available = new Set(graph.nodes.map((node) => node.id));
		const retained = this.expandedNodeIds.filter((id) => available.has(id));
		if (retained.length !== this.expandedNodeIds.length) this.expandedNodeIds = retained;
		return false;
	}

	setScroll(overview: boolean, position: LineageScrollPosition): void {
		if (overview) this.overviewScroll = position;
		else this.normalScroll = position;
	}

	scrollFor(overview: boolean): LineageScrollPosition {
		return overview ? this.overviewScroll : this.normalScroll;
	}
}

import type { HistoryStarProjection, HistoryForRevisionProjection, HistoryForShareProjection } from './projections.ts';

/**
 * Route-instance owner for lineage queries.
 *
 * One request counter covers base, branch, and overview loads because all three
 * write one graph. A newer question or reset invalidates every older answer.
 * The owner deliberately has no HistoryManager, route state, or UI actions.
 */
export class LineageQueryState {
	graph = $state<LineageGraph | null>(null);
	loading = $state(false);
	error = $state<string | null>(null);

	private loadedFocus: string | null = null;
	private requestId = 0;
	private controller: AbortController | null = null;
	private pendingFocus: string | null = null;
	private pendingLoad: Promise<void> | null = null;
	private readonly apiFetch: ApiFetch;
	private readonly browsingState?: LineageBrowsingState;

	constructor(apiFetch: ApiFetch, browsingState?: LineageBrowsingState) {
		this.apiFetch = apiFetch;
		this.browsingState = browsingState;
	}

	/**
	 * Clear the graph and invalidate any graph answer already in flight.
	 */
	reset(): void {
		this.controller?.abort();
		this.controller = null;
		this.pendingFocus = null;
		this.pendingLoad = null;
		this.requestId += 1;
		this.loading = false;
		this.error = null;
		this.graph = null;
		this.loadedFocus = null;
	}

	load = (nodeId: string, force = false, descendantDepth = 3): Promise<void> => {
		if (nodeId && this.pendingFocus === nodeId && this.pendingLoad) return this.pendingLoad;
		if (!nodeId) return Promise.resolve();
		if (!force && this.loadedFocus === nodeId) {
			if (this.pendingLoad) { this.controller?.abort(); this.requestId++; this.pendingLoad = null; this.pendingFocus = null; this.loading = false; }
			return Promise.resolve();
		}
		this.controller?.abort();
		const controller = this.controller = new AbortController();
		this.pendingFocus = nodeId;
		const pending = this.loadFocus(nodeId, descendantDepth, controller);
		this.pendingLoad = pending;
		void pending.finally(() => {
			if (this.pendingLoad === pending) { this.pendingLoad = null; this.pendingFocus = null; }
		});
		return pending;
	};

	private async loadFocus(nodeId: string, descendantDepth: number, controller: AbortController): Promise<void> {
		const requestId = ++this.requestId;
		this.loading = true;
		this.error = null;
		try {
			const readGraph = async (id: string, depth: number): Promise<LineageGraph> => {
				const response = await this.apiFetch(`/api/lineage/${encodeURIComponent(id)}?descendant_depth=${depth}&node_limit=200&include_svg=false`, { cache: 'no-store', signal: controller.signal });
				if (!response.ok) throw new Error(`HTTP ${response.status}`);
				return await response.json() as LineageGraph;
			};
			const rootId = this.browsingState?.treeId;
			let graph = await readGraph(rootId ?? nodeId, rootId ? 200 : descendantDepth);
			if (rootId && !graph.nodes.some((node) => node.id === nodeId)) {
				// A bounded overview may omit the focus. Both sets must come from
				// fresh authorized responses; never merge remembered artwork here.
				const focus = await readGraph(nodeId, descendantDepth);
				if (lineageRootId(focus) === lineageRootId(graph)) {
					graph = { ...focus,
						nodes: [...new Map([...graph.nodes, ...focus.nodes].map((node) => [node.id, node])).values()],
						edges: [...new Map([...graph.edges, ...focus.edges].map((edge) => [edge.id, edge])).values()]
					};
				} else graph = focus;
			}
			if (requestId !== this.requestId) return;
			this.graph = { ...graph, focus_node_id: nodeId };
			this.loadedFocus = nodeId;
		} catch (cause) {
			if (requestId === this.requestId && !controller.signal.aborted) {
				this.error = cause instanceof Error ? cause.message : String(cause);
				this.graph = null;
				this.loadedFocus = null;
				this.browsingState?.reset();
			}
		} finally {
			if (requestId === this.requestId) this.loading = false;
		}
	}

	loadBranch = async (nodeId: string): Promise<void> => {
		if (!this.graph) return;
		// A branch or overview is aborted by the next read like a focus read
		// (11-28 review B4); the answer was dropped but the Server built it all.
		this.controller?.abort(); this.pendingLoad = null; this.pendingFocus = null;
		const controller = this.controller = new AbortController();
		const focusNodeId = this.graph.focus_node_id;
		const requestId = ++this.requestId;
		this.loading = true;
		this.error = null;
		try {
			const response = await this.apiFetch(
				`/api/lineage/${encodeURIComponent(nodeId)}?descendant_depth=1&node_limit=200&include_svg=false`,
				{ cache: 'no-store', signal: controller.signal }
			);
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			const branch = await response.json() as LineageGraph;
			if (requestId !== this.requestId || this.graph?.focus_node_id !== focusNodeId) return;
			const nodes = new Map(this.graph.nodes.map((node) => [node.id, node]));
			const edges = new Map(this.graph.edges.map((edge) => [edge.id, edge]));
			for (const node of branch.nodes) nodes.set(node.id, node);
			for (const edge of branch.edges) edges.set(edge.id, edge);
			this.graph = { ...this.graph, nodes: [...nodes.values()], edges: [...edges.values()] };
		} catch (cause) {
			if (requestId === this.requestId && !controller.signal.aborted) {
				this.error = cause instanceof Error ? cause.message : String(cause);
			}
		} finally {
			if (requestId === this.requestId) this.loading = false;
		}
	};

	loadOverview = async (fallbackFocusNodeId: string | null | undefined): Promise<void> => {
		const focusNodeId = this.graph?.focus_node_id ?? fallbackFocusNodeId ?? null;
		if (!focusNodeId || !this.graph) return;
		this.controller?.abort(); this.pendingLoad = null; this.pendingFocus = null;
		const controller = this.controller = new AbortController();
		const childIds = new Set(this.graph.edges.map((edge) => edge.child_node_id));
		const rootNodeId = this.graph.nodes.find((node) => !childIds.has(node.id))?.id ?? focusNodeId;
		const requestId = ++this.requestId;
		this.loading = true;
		this.error = null;
		try {
			const url = `/api/lineage/${encodeURIComponent(rootNodeId)}?descendant_depth=200&node_limit=200&include_svg=false`;
			const response = await this.apiFetch(url, { cache: 'no-store', signal: controller.signal });
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			const overview = await response.json() as LineageGraph;
			if (requestId !== this.requestId) return;
			this.graph = { ...overview, focus_node_id: focusNodeId };
			this.loadedFocus = focusNodeId;
		} catch (cause) {
			if (requestId === this.requestId && !controller.signal.aborted) {
				this.error = cause instanceof Error ? cause.message : String(cause);
			}
		} finally {
			if (requestId === this.requestId) this.loading = false;
		}
	};

	applyStarState(item: HistoryStarProjection): void {
		if (!item.id) return;
		const hasNote = Object.prototype.hasOwnProperty.call(item, 'note');
		this.updateHistory(item.id, (history) => ({
			...history,
			starred: item.starred,
			note: hasNote ? item.note : history.note
		}));
	}

	applyForRevisionState(item: HistoryForRevisionProjection): void {
		if (!item.id) return;
		this.updateHistory(item.id, (history) => ({ ...history, for_revision: item.for_revision }));
	}

	applyForShareState(item: HistoryForShareProjection): void {
		if (!item.id) return;
		this.updateHistory(item.id, (history) => ({
			...history,
			for_share: item.for_share,
			share_group_id: item.share_group_id
		}));
	}

	private updateHistory(
		historyId: string,
		update: (history: NonNullable<LineageGraph['nodes'][number]['history']>) => NonNullable<LineageGraph['nodes'][number]['history']>
	): void {
		if (!this.graph) return;
		this.graph = {
			...this.graph,
			nodes: this.graph.nodes.map((node) => node.history?.id === historyId
				? { ...node, history: update(node.history) }
				: node)
		};
	}
}
