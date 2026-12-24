// The DDL editor's draft: what the author saved with the dialog's Save, kept
// in this browser only (2026-12-09, the author). It is not a work and reaches
// no history; the Server holds no unsaved DDL. A new DDL has one draft per
// account, an edit one per work. A draw that went through and a discard of
// the edits remove it. Storage can be full or refused (a private window): a
// draft is then not kept, and nothing else is stopped.
const PREFIX = 'inku.ddlEditor.draft.v1';

export type DdlDraftTarget = {
	/** The signed-in account: a shared browser keeps each person's drafts apart. */
	owner: string | null | undefined;
	mode: 'new' | 'edit';
	/** The edited work, for `edit`. */
	historyId?: string | null;
};

/** An edit in the open window, held in the page over a sign-in by its author. */
export type DdlEditorEdit = {
	value: string;
	/** The text the window opened with. */
	opened: string;
	plugins: import('./ddl-import.ts').ImportedPlugin[];
	names: string[];
	edits: number | null;
};

type DraftStorage = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

function browserStorage(): DraftStorage | null {
	try { return globalThis.localStorage ?? null; } catch { return null; }
}

/** The key of a target's draft, or null when it has none (no account, or an edit without a work). */
export function ddlDraftKey(target: DdlDraftTarget): string | null {
	if (!target.owner) return null;
	const owner = encodeURIComponent(target.owner);
	if (target.mode === 'new') return `${PREFIX}:${owner}:new`;
	return target.historyId ? `${PREFIX}:${owner}:edit:${encodeURIComponent(target.historyId)}` : null;
}

export function readDdlDraft(key: string | null, storage: DraftStorage | null = browserStorage()): string | null {
	if (!key || !storage) return null;
	try {
		const value: unknown = JSON.parse(storage.getItem(key) ?? 'null');
		const ddl = value && typeof value === 'object' ? (value as { ddl?: unknown }).ddl : null;
		return typeof ddl === 'string' && ddl.trim() ? ddl : null;
	} catch { return null; }
}

/** Keep the draft. False when the browser would not keep it. */
export function writeDdlDraft(key: string | null, ddl: string, storage: DraftStorage | null = browserStorage()): boolean {
	if (!key || !storage) return false;
	try {
		if (!ddl.trim()) storage.removeItem(key);
		else storage.setItem(key, JSON.stringify({ ddl, saved_at: new Date().toISOString() }));
		return true;
	} catch { return false; }
}

export function clearDdlDraft(key: string | null, storage: DraftStorage | null = browserStorage()): void {
	if (!key || !storage) return;
	try { storage.removeItem(key); } catch { /* Nothing kept, nothing to remove. */ }
}

/** What the dialog opens with: the draft when there is one and it differs from the work's DDL. */
export function openingDdl(initial: string, draft: string | null): { ddl: string; fromDraft: boolean } {
	return draft !== null && draft !== initial ? { ddl: draft, fromDraft: true } : { ddl: initial, fromDraft: false };
}
