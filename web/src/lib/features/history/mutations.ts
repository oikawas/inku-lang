import type { ApiFetch } from '../../transport/api-fetch.ts';
import type { HistoryItem } from '../../historyManagerState.svelte.ts';
import type {
	FetchHistoryOptions,
	FetchHistoryResult,
	HistoryForRevisionProjection,
	HistoryForShareProjection,
	HistoryStarProjection,
	HistoryTitleProjection
} from './browsing-state.svelte.ts';

/** What a mark route answers with: the work's marks, not the work (2026-11-28). */
export type HistoryMarks = Pick<HistoryItem, 'id' | 'starred' | 'note' | 'for_revision' | 'for_share' | 'share_group_id'>;

export type HistoryBulkMutationPath =
	| '/api/history/trash'
	| '/api/history/restore'
	| '/api/history/permanent-delete';

/** A bulk request the server refused. Nothing was projected locally. */
export class HistoryMutationError extends Error {
	readonly status: number;
	readonly detail: unknown;

	constructor(status: number, detail: unknown) {
		super(`HTTP ${status}`);
		this.name = 'HistoryMutationError';
		this.status = status;
		this.detail = detail;
	}
}

type HistoryMutationManager = {
	/** Whether the library is showing; a closed one reads again when it opens. */
	open: boolean;
	starredOnly: boolean;
	forRevisionOnly: boolean;
	forShareOnly: boolean;
	selectedIds: string[];
	fetch: () => Promise<unknown>;
};

export type HistoryMutationBrowsing = {
	items: HistoryItem[];
	offset: number;
	cursor: number;
	windowSize: number;
	starredOnly: boolean;
	forRevisionOnly: boolean;
	forShareOnly: boolean;
	manager: HistoryMutationManager;
	applyStarState: (item: HistoryStarProjection) => void;
	applyForRevisionState: (item: HistoryForRevisionProjection) => void;
	applyForShareState: (item: HistoryForShareProjection) => void;
	applyTitleState: (item: HistoryTitleProjection) => void;
	clearStarredFilter: () => void;
	clearForRevisionFilter: () => void;
	clearForShareFilter: () => void;
	clearSelection: () => void;
	syncToItem: (item: Pick<HistoryItem, 'id' | 'trashed'>) => Promise<void>;
	fetchOffset: (offset: number, options?: FetchHistoryOptions) => Promise<FetchHistoryResult>;
	fetchTrashPage: () => Promise<void>;
};

export type HistoryMutationDependencies = {
	apiFetch: ApiFetch;
	signedIn: () => boolean;
	browsing: HistoryMutationBrowsing;
	currentItem: () => HistoryItem | null;
	setCurrentItem: (item: HistoryItem | null) => void;
	applyCurrentResultStarState: (item: HistoryStarProjection) => void;
	applyLineageStarState: (item: HistoryStarProjection) => void;
	applyLineageForRevisionState: (item: HistoryForRevisionProjection) => void;
	applyLineageForShareState: (item: HistoryForShareProjection) => void;
	focusedLineageNodeId: () => string | null;
	reloadLineage: (nodeId: string) => Promise<void>;
	displayCurrentItem: (item: HistoryItem) => void;
	clearCurrentWork: () => void;
	/** A mark the author pressed was put back, because it could not be saved. */
	markFailed?: (mark: 'star' | 'revision' | 'share', cause: unknown) => void;
	warn?: (message: string, error: unknown) => void;
};

async function refusal(response: Response): Promise<HistoryMutationError> {
	const body = await response.json().catch(() => ({})) as { detail?: unknown };
	return new HistoryMutationError(response.status, body.detail);
}

/**
 * Coordinate history mutations across the existing browsing and lineage owners.
 *
 * This route-instance object owns requests and ordering, but no duplicate state.
 * The page supplies only the current canvas projection because Stage 6 still
 * owns the fields needed to adopt a work as the current drawing.
 */
export class HistoryMutations {
	private readonly deps: HistoryMutationDependencies;
	// The latest press per mark and work. A quick second press sends a second
	// request; the answer or failure of the first must not undo it (11-28 review B3).
	private readonly presses = new Map<string, number>();

	constructor(deps: HistoryMutationDependencies) {
		this.deps = deps;
	}

	private press(key: string): () => boolean {
		const ticket = (this.presses.get(key) ?? 0) + 1;
		this.presses.set(key, ticket);
		return () => this.presses.get(key) === ticket;
	}

	toggleStar = async (
		item: HistoryStarProjection | null | undefined,
		event?: Event
	): Promise<void> => {
		event?.stopPropagation();
		if (!item?.id) return;
		const nextStarred = !item.starred;
		const latest = this.press(`star:${item.id}`);
		this.applyStarState({ ...item, starred: nextStarred });
		try {
			const response = await this.deps.apiFetch(`/api/history/${item.id}/star`, {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ starred: nextStarred })
			});
			if (!response.ok) throw await refusal(response);
			const updated = await response.json() as HistoryMarks;
			if (!latest()) return;
			this.applyStarState(updated);
			const refreshes: Promise<unknown>[] = [];
			if (this.deps.browsing.starredOnly) {
				if (!updated.starred) this.deps.browsing.clearStarredFilter();
				refreshes.push(this.deps.browsing.fetchOffset(0, { anchorId: updated.id }));
			}
			if (this.deps.browsing.manager.open && this.deps.browsing.manager.starredOnly) {
				refreshes.push(this.deps.browsing.manager.fetch());
			}
			if (refreshes.length > 0) await Promise.all(refreshes);
		} catch (error) {
			if (latest()) {
				this.applyStarState(item);
				this.deps.markFailed?.('star', error);
			}
			this.warn('failed to update history star', error);
		}
	};

	/**
	 * Save a work's comment (its `note`), keeping its star as it is. Every view
	 * that shows the work takes the saved value; a failure throws, so the
	 * editor can keep what was typed and say so.
	 */
	saveNote = async (item: HistoryStarProjection, note: string): Promise<HistoryMarks> => {
		if (!item.id) throw new Error('history item has no id');
		const response = await this.deps.apiFetch(`/api/history/${item.id}/star`, {
			method: 'PATCH',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ starred: !!item.starred, note: note.trim().slice(0, 240) })
		});
		if (!response.ok) throw new Error(`HTTP ${response.status}`);
		const updated = await response.json() as HistoryMarks;
		this.applyStarState(updated);
		return updated;
	};

	/**
	 * Save a work's title (2026-11-28); an empty one removes it. Every view
	 * that shows the work takes the saved value. A refused title throws a
	 * HistoryMutationError whose detail is the server's code
	 * (`title_too_long`, `title_control_character`).
	 */
	saveTitle = async (itemId: string, title: string): Promise<string | null> => {
		const response = await this.deps.apiFetch(`/api/history/${encodeURIComponent(itemId)}/title`, {
			method: 'PATCH',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ title })
		});
		if (!response.ok) throw await refusal(response);
		const updated = await response.json() as HistoryTitleProjection;
		const saved = updated.title ?? null;
		this.deps.browsing.applyTitleState({ id: itemId, title: saved });
		const current = this.deps.currentItem();
		if (current?.id === itemId) this.deps.setCurrentItem({ ...current, title: saved });
		return saved;
	};

	toggleForRevision = async (
		item: HistoryForRevisionProjection | null | undefined,
		event?: Event
	): Promise<void> => {
		event?.stopPropagation();
		if (!item?.id) return;
		const nextForRevision = !item.for_revision;
		const latest = this.press(`for_revision:${item.id}`);
		this.projectForRevision({ ...item, for_revision: nextForRevision });
		try {
			const response = await this.deps.apiFetch(`/api/history/${item.id}/for-revision`, {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ for_revision: nextForRevision })
			});
			if (!response.ok) throw await refusal(response);
			const updated = await response.json() as HistoryMarks;
			if (!latest()) return;
			this.projectForRevision(updated);
			const refreshes: Promise<unknown>[] = [];
			if (this.deps.browsing.forRevisionOnly) {
				// Removing a work from the active filter must not leave the strip
				// pointing at an item it no longer contains.
				if (!updated.for_revision) this.deps.browsing.clearForRevisionFilter();
				refreshes.push(this.deps.browsing.fetchOffset(0, { anchorId: updated.id }));
			}
			if (this.deps.browsing.manager.open && this.deps.browsing.manager.forRevisionOnly) {
				refreshes.push(this.deps.browsing.manager.fetch());
			}
			if (refreshes.length > 0) await Promise.all(refreshes);
		} catch (error) {
			if (latest()) {
				this.projectForRevision(item);
				this.deps.markFailed?.('revision', error);
			}
			this.warn('failed to update the revision mark', error);
		}
	};

	toggleForShare = async (
		item: HistoryForShareProjection | null | undefined,
		event?: Event
	): Promise<HistoryMarks | null> => {
		event?.stopPropagation();
		if (!item?.id) return null;
		const nextForShare = !item.for_share;
		const latest = this.press(`for_share:${item.id}`);
		// The server alone resolves a bare share bit to a destination. Optimism
		// changes only the bit and keeps the last known destination until reply.
		this.projectForShare({ ...item, for_share: nextForShare });
		try {
			const response = await this.deps.apiFetch(`/api/history/${item.id}/for-share`, {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ for_share: nextForShare })
			});
			if (!response.ok) throw await refusal(response);
			const updated = await response.json() as HistoryMarks;
			if (!latest()) return updated;
			this.projectForShare(updated);
			const refreshes: Promise<unknown>[] = [];
			if (this.deps.browsing.forShareOnly) {
				if (!updated.for_share) this.deps.browsing.clearForShareFilter();
				refreshes.push(this.deps.browsing.fetchOffset(0, { anchorId: updated.id }));
			}
			if (this.deps.browsing.manager.open && this.deps.browsing.manager.forShareOnly) {
				refreshes.push(this.deps.browsing.manager.fetch());
			}
			if (refreshes.length > 0) await Promise.all(refreshes);
			return updated;
		} catch (error) {
			if (latest()) {
				this.projectForShare(item);
				this.deps.markFailed?.('share', error);
			}
			this.warn('failed to update the share mark', error);
			return null;
		}
	};

	postIds = async (path: HistoryBulkMutationPath, ids: string[]): Promise<void> => {
		if (!this.deps.signedIn()) return;
		const response = await this.deps.apiFetch(path, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ ids })
		});
		// A refusal changed nothing on the server, so nothing changes here: the
		// status used to go unread, and a failed permanent delete cleared the
		// canvas and the selection as if the works were gone. The caller says so.
		if (!response.ok) throw await refusal(response);

		const current = this.deps.currentItem();
		// Capture this before changing the flag: it decides whether the refreshed
		// strip must also reseat the canvas on a work that still belongs to it.
		const displayedLeavesTheListing = !!current?.id
			&& ids.includes(current.id)
			&& (path === '/api/history/trash' || path === '/api/history/permanent-delete');
		if (current?.id && ids.includes(current.id)) {
			if (path === '/api/history/trash') {
				this.deps.setCurrentItem({ ...current, trashed: true });
				this.deps.browsing.clearSelection();
			} else if (path === '/api/history/restore') {
				const restored = { ...current, trashed: false };
				this.deps.setCurrentItem(restored);
				void this.deps.browsing.syncToItem(restored);
			} else {
				this.deps.setCurrentItem(null);
				this.deps.browsing.clearSelection();
			}
		}

		this.deps.browsing.manager.selectedIds = [];
		// A closed library is read again when it opens (`openWith`); reading it
		// here too was thrown away (11-28 review E6).
		await Promise.all([
			this.deps.browsing.fetchOffset(this.deps.browsing.offset),
			this.deps.browsing.fetchTrashPage(),
			...(this.deps.browsing.manager.open ? [this.deps.browsing.manager.fetch()] : [])
		]);
		const focusedNodeId = this.deps.focusedLineageNodeId();
		if (focusedNodeId) await this.deps.reloadLineage(focusedNodeId);
		if (this.deps.browsing.items.length === 0 && this.deps.browsing.offset > 0) {
			await this.deps.browsing.fetchOffset(Math.max(
				0,
				this.deps.browsing.offset - this.deps.browsing.windowSize
			));
		}

		if (!displayedLeavesTheListing) return;
		// The work that left is in no listing, so nothing is marked: the page in hand gives the next.
		const next = this.deps.browsing.items[0];
		if (next) this.deps.displayCurrentItem(next);
		else this.deps.clearCurrentWork();
	};

	applyStarState(item: HistoryStarProjection): void {
		if (!item.id) return;
		const hasNote = Object.prototype.hasOwnProperty.call(item, 'note');
		this.deps.browsing.applyStarState(item);
		const current = this.deps.currentItem();
		if (current?.id === item.id) {
			this.deps.setCurrentItem({
				...current,
				starred: item.starred,
				note: hasNote ? item.note : current.note
			});
		}
		this.deps.applyCurrentResultStarState(item);
		this.deps.applyLineageStarState(item);
	}

	private projectForRevision(item: HistoryForRevisionProjection): void {
		if (!item.id) return;
		this.deps.browsing.applyForRevisionState(item);
		const current = this.deps.currentItem();
		if (current?.id === item.id) {
			this.deps.setCurrentItem({ ...current, for_revision: item.for_revision });
		}
		this.deps.applyLineageForRevisionState(item);
	}

	private projectForShare(item: HistoryForShareProjection): void {
		if (!item.id) return;
		const next = { for_share: item.for_share, share_group_id: item.share_group_id };
		this.deps.browsing.applyForShareState(item);
		const current = this.deps.currentItem();
		if (current?.id === item.id) this.deps.setCurrentItem({ ...current, ...next });
		this.deps.applyLineageForShareState(item);
	}

	private warn(message: string, error: unknown): void {
		if (this.deps.warn) this.deps.warn(message, error);
		else console.warn(message, error);
	}
}
