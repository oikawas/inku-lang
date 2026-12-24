/**
 * The picture batch: every picture in a folder the author picks, painted one
 * after another the way the picture tab paints one.
 *
 * A browser cannot open a folder from a typed path. It reads one only when the
 * author picks it in the browser's own dialog (`<input webkitdirectory>`), and
 * it cannot open that folder again by itself later. So the history keeps what a
 * folder was -- its name, its pictures and which of them are done -- and a
 * resume asks the author to pick the folder again, then skips the done ones.
 *
 * showDirectoryPicker() could keep a handle, but only on https or localhost;
 * 5173 is served over plain http (author's choice, 2026-10-25).
 *
 * The history lives in this browser's localStorage: the folder is on this
 * computer, so another computer could not resume it anyway. It names folders and
 * files, so each account has its own.
 */

/** The formats the picture tab takes (its file input's accept list). */
const PICTURE_FILE = /\.(jpe?g|png|gif|tiff?)$/i;

export const IMAGE_FOLDER_HISTORY_LIMIT = 10;
/** Up to v2.15.659 every account on the browser shared this one key. */
const UNOWNED_HISTORY_KEY = 'inku.batch.imageFolders.v1';
const historyKeyOf = (owner: string) => `${UNOWNED_HISTORY_KEY}:${encodeURIComponent(owner)}`;
const SOURCE_STORAGE_KEY = 'inku.batch.source.v1';

export type BatchSource = 'text' | 'image';

/** The part of a File the batch reads; tests build these without a browser. */
export type FolderFile = {
	name: string;
	size: number;
	lastModified: number;
	webkitRelativePath?: string;
};

export type ImageFolderFailure = { key: string; path: string; message: string };

export type ImageFolderRecord = {
	/** The folder's own name, the first part of every relative path. */
	name: string;
	total: number;
	/** Keys of the pictures painted and saved. */
	done: string[];
	/** Pictures that failed in the last run; they are painted again on resume. */
	failures: ImageFolderFailure[];
	updatedAt: number;
	batchRunId?: string;
	batchKeys?: string[];
};

export function relativePathOf(file: FolderFile): string {
	return file.webkitRelativePath || file.name;
}

/**
 * Which picture this is, across two picks of the same folder. The path inside
 * the folder alone would call a replaced file done; size and time tell it apart.
 */
export function pictureKey(file: FolderFile): string {
	return `${relativePathOf(file)}|${file.size}|${file.lastModified}`;
}

/** The folder's name: the first part of the relative paths. */
export function folderNameOf(files: readonly FolderFile[]): string {
	const path = files.map(relativePathOf).find((item) => item.includes('/'));
	return path ? path.split('/')[0] : '';
}

/**
 * The pictures of a picked folder, in the order they are painted: by the path
 * inside the folder, with numbers compared as numbers (2 before 10), so the
 * order matches what Finder shows. Hidden files (".DS_Store", "._x.jpg") and
 * files of other kinds are left out.
 */
export function picturesOfFolder<T extends FolderFile>(files: readonly T[]): T[] {
	return files
		.filter((file) => PICTURE_FILE.test(file.name) && !relativePathOf(file).split('/').some((part) => part.startsWith('.')))
		.sort((a, b) => relativePathOf(a).localeCompare(relativePathOf(b), undefined, { numeric: true, sensitivity: 'base' }));
}

/** The pictures still to paint: everything not done, failures included. */
export function picturesToPaint<T extends FolderFile>(pictures: readonly T[], record: ImageFolderRecord | null): T[] {
	if (!record) return [...pictures];
	const done = new Set(record.done);
	return pictures.filter((file) => !done.has(pictureKey(file)));
}

/** The newest first, one entry per folder name, at most ten. */
export function rememberFolder(history: readonly ImageFolderRecord[], record: ImageFolderRecord): ImageFolderRecord[] {
	return [record, ...history.filter((item) => item.name !== record.name)].slice(0, IMAGE_FOLDER_HISTORY_LIMIT);
}

export function recordOf(history: readonly ImageFolderRecord[], name: string): ImageFolderRecord | null {
	return history.find((item) => item.name === name) ?? null;
}

function isRecord(value: unknown): value is ImageFolderRecord {
	if (!value || typeof value !== 'object') return false;
	const item = value as Partial<ImageFolderRecord>;
	return typeof item.name === 'string' && typeof item.total === 'number' && typeof item.updatedAt === 'number'
		&& Array.isArray(item.done) && item.done.every((key) => typeof key === 'string')
		&& Array.isArray(item.failures);
}

type StorageLike = Pick<Storage, 'getItem' | 'setItem'> & Partial<Pick<Storage, 'removeItem'>>;

function storage(): StorageLike | null {
	try {
		return typeof localStorage === 'undefined' ? null : localStorage;
	} catch {
		return null;
	}
}

function readHistory(key: string, store: StorageLike | null): ImageFolderRecord[] {
	try {
		const parsed: unknown = JSON.parse(store?.getItem(key) ?? '[]');
		return Array.isArray(parsed) ? parsed.filter(isRecord).slice(0, IMAGE_FOLDER_HISTORY_LIMIT) : [];
	} catch {
		return [];
	}
}

export function loadFolderHistory(owner: string, store: StorageLike | null = storage()): ImageFolderRecord[] {
	return readHistory(historyKeyOf(owner), store);
}

/** Whether folders of the shared history still wait for the account they belong to. */
export function hasUnownedFolders(store: StorageLike | null = storage()): boolean {
	return readHistory(UNOWNED_HISTORY_KEY, store).some((record) => record.batchRunId);
}

/**
 * The folders of the shared history whose runs the Server lists as this
 * account's, moved to the account. Which pictures of a folder are done is kept
 * nowhere else, so a folder that nobody can be shown to own stays where it is,
 * unread, rather than being thrown away.
 */
export function takeUnownedFolders(owner: string, runIds: ReadonlySet<string>, store: StorageLike | null = storage()): ImageFolderRecord[] {
	const unowned = readHistory(UNOWNED_HISTORY_KEY, store);
	const own = unowned.filter((record) => record.batchRunId && runIds.has(record.batchRunId));
	const history = loadFolderHistory(owner, store);
	if (own.length === 0) return history;
	const known = new Set(history.map((record) => record.name));
	const next = [...history, ...own.filter((record) => !known.has(record.name))]
		.sort((a, b) => b.updatedAt - a.updatedAt).slice(0, IMAGE_FOLDER_HISTORY_LIMIT);
	if (!saveFolderHistory(owner, next, store)) return next;
	const rest = unowned.filter((record) => !own.includes(record));
	try {
		if (rest.length > 0) store?.setItem(UNOWNED_HISTORY_KEY, JSON.stringify(rest));
		else store?.removeItem?.(UNOWNED_HISTORY_KEY);
	} catch {
		// It is taken again at the next sign-in, to the same result.
	}
	return next;
}

export function saveFolderHistory(owner: string, history: readonly ImageFolderRecord[], store: StorageLike | null = storage()): boolean {
	try {
		store?.setItem(historyKeyOf(owner), JSON.stringify(history));
		return true;
	} catch {
		// Private mode or a full store: the run goes on, only its resume is lost.
		return false;
	}
}

export function loadBatchSource(store: StorageLike | null = storage()): BatchSource {
	try {
		return store?.getItem(SOURCE_STORAGE_KEY) === 'image' ? 'image' : 'text';
	} catch {
		return 'text';
	}
}

export function saveBatchSource(source: BatchSource, store: StorageLike | null = storage()): void {
	try {
		store?.setItem(SOURCE_STORAGE_KEY, source);
	} catch {
		// The switch still works for this page; it only starts at "text" next time.
	}
}
