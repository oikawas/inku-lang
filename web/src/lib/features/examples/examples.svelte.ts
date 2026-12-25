// The example descriptions a new work may start from, and the copy of them being
// edited in the settings. They are the account's: the Server keeps the languages
// the user changed, and answers with the built-in texts for the others. Japanese
// and English are two separate sets, not translations of each other.
import { trimBatchWhitespace } from '../batch/batch-lines.ts';
import { loadedSettingsDefaults } from '../../settings-defaults.ts';

export type ExampleLanguage = 'ja' | 'en';
export type ExampleTexts = Record<ExampleLanguage, string[]>;
/** One text being edited; the id keeps its box when the order changes. */
export type ExampleRow = { id: number; text: string };

const LANGUAGES: readonly ExampleLanguage[] = ['ja', 'en'];
const PATH = '/api/auth/me/example-descriptions';

/** The language of the screen comes first. */
export function exampleLanguages(uiLanguage: string): ExampleLanguage[] {
	return uiLanguage === 'en' ? ['en', 'ja'] : ['ja', 'en'];
}

/** What the Server would keep of a text: line breaks as one character, no space around it. */
const kept = (text: string): string => trimBatchWhitespace(text.replace(/\r\n?/g, '\n'));
const keptList = (rows: readonly ExampleRow[]): string[] => rows.map((row) => kept(row.text)).filter((text) => text !== '');
const sameList = (a: readonly string[], b: readonly string[]): boolean => a.length === b.length && a.every((text, index) => text === b[index]);

export function createExampleTexts(deps: {
	apiFetch: (path: string, init?: RequestInit) => Promise<Response>;
	describeApiError: (detail: unknown, status: number) => string;
}) {
	let saved = $state<ExampleTexts | null>(null);
	let loadFailed = $state(false);
	let draft = $state<Record<ExampleLanguage, ExampleRow[]> | null>(null);
	let saving = $state(false);
	let saveError = $state<string | null>(null);
	let justSaved = $state(false);
	/** Unsaved texts from before the session ended, until the lists they change are read again. */
	let waiting = $state.raw<Partial<ExampleTexts> | null>(null);
	/** Counts what replaces the lists, so that an older answer does not. */
	let turn = 0;
	let nextId = 0;

	const rowsOf = (texts: readonly string[]): ExampleRow[] => texts.map((text) => ({ id: nextId++, text }));
	const limits = () => loadedSettingsDefaults()?.limits.example_descriptions ?? { count: 10, text: 1000 };
	const changed = (language: ExampleLanguage): boolean => !!saved && !!draft && !sameList(keptList(draft[language]), saved[language]);
	const tooLong = (row: ExampleRow): boolean => [...kept(row.text)].length > limits().text;
	const dirty = () => !!waiting || changed('ja') || changed('en');
	const canSave = () => !saving && dirty() && !!draft && ![...draft.ja, ...draft.en].some(tooLong);

	async function load(): Promise<void> {
		if (saving) return;
		const mine = ++turn;
		try {
			const response = await deps.apiFetch(PATH, { cache: 'no-store' });
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			const texts = await response.json() as ExampleTexts;
			if (mine !== turn) return;
			// What is being written here stays; a language left alone follows the Server.
			for (const language of LANGUAGES) {
				if (draft && !changed(language) && !sameList(texts[language], saved?.[language] ?? [])) draft[language] = rowsOf(texts[language]);
			}
			saved = texts;
			loadFailed = justSaved = false;
			if (waiting) {
				const rows = editing();
				for (const language of LANGUAGES) if (rows && waiting[language]) rows[language] = rowsOf(waiting[language]);
				waiting = null;
			}
		} catch (error) {
			if (mine !== turn) return;
			loadFailed = true;
			console.warn('failed to load example descriptions', error);
		}
	}

	/** The rows to change, copied from the saved texts at the first change. */
	function editing(): Record<ExampleLanguage, ExampleRow[]> | null {
		if (!draft && saved) draft = { ja: rowsOf(saved.ja), en: rowsOf(saved.en) };
		return draft;
	}

	return {
		get saved() { return saved; },
		get loadFailed() { return loadFailed; },
		get rows() { return draft; },
		get saving() { return saving; },
		get saveError() { return saveError; },
		get justSaved() { return justSaved; },
		get dirty() { return dirty(); },
		get canSave() { return canSave(); },
		get limits() { return limits(); },
		changed, tooLong, load,
		/** The settings page is open: it shows the rows, edited or not. */
		startEditing(): void { editing(); },
		add(language: ExampleLanguage): number | null {
			const rows = editing()?.[language];
			if (!rows || rows.length >= limits().count) return null;
			const [row] = rowsOf(['']);
			rows.push(row);
			return row.id;
		},
		remove(language: ExampleLanguage, id: number): void {
			const rows = editing();
			if (rows) rows[language] = rows[language].filter((row) => row.id !== id);
		},
		/** One place up (-1) or down (1). */
		move(language: ExampleLanguage, id: number, step: -1 | 1): void {
			const rows = editing()?.[language];
			const from = rows?.findIndex((row) => row.id === id) ?? -1;
			if (!rows || from < 0 || !rows[from + step]) return;
			[rows[from], rows[from + step]] = [rows[from + step], rows[from]];
		},
		/** The first texts of one language, put in the boxes; saved with the rest. */
		putBack(language: ExampleLanguage): void {
			const first = loadedSettingsDefaults()?.example_descriptions[language];
			const rows = editing();
			if (rows && first) rows[language] = rowsOf(first);
		},
		isFirst(language: ExampleLanguage): boolean {
			const first = loadedSettingsDefaults()?.example_descriptions[language];
			const now = draft ? keptList(draft[language]) : saved?.[language];
			return !first || !now || sameList(now, first);
		},
		discard(): void {
			draft = null;
			saveError = null;
			justSaved = false;
			editing();
		},
		async save(): Promise<void> {
			if (!canSave() || !draft) return;
			const mine = ++turn;
			// Only what was changed here: another window may have saved the other language.
			const rows = draft;
			const sent = Object.fromEntries(LANGUAGES.filter(changed).map((language) => [language, keptList(rows[language])]));
			saving = true;
			saveError = null;
			justSaved = false;
			try {
				const response = await deps.apiFetch(PATH, {
					method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(sent)
				});
				if (!response.ok) {
					const data = await response.json().catch(() => ({})) as { detail?: unknown };
					throw new Error(deps.describeApiError(data.detail, response.status));
				}
				const texts = await response.json() as ExampleTexts;
				if (mine !== turn) return;
				saved = texts;
				loadFailed = false;
				draft = null;
				editing();
				justSaved = true;
			} catch (error) {
				if (mine === turn) saveError = error instanceof Error ? error.message : String(error);
			} finally {
				if (mine === turn) saving = false;
			}
		},
		/** The unsaved texts of a session that ended by itself, as they are in the boxes. */
		toKeep(): Partial<ExampleTexts> | null {
			if (!dirty()) return null;
			const rows = draft;
			return waiting ?? Object.fromEntries(LANGUAGES.filter(changed).map((language) => [language, rows![language].map((row) => row.text)]));
		},
		putWritingBack(texts: Partial<ExampleTexts>): void {
			waiting = texts;
			void load();
		},
		/** Nothing of this account is left for the next one. */
		forget(): void {
			turn += 1;
			saved = draft = waiting = null;
			loadFailed = saving = justSaved = false;
			saveError = null;
		}
	};
}

export type ExampleTextsController = ReturnType<typeof createExampleTexts>;
