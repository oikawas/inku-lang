// What passes between the exhibition's own page and the shell that shows it.
//
//   page ─▶ shell  {type:'ready'}                  open() may be called
//                  {type:'settings', values}       the whole of them, to keep
//                  {type:'closed'}                 the visitor left
//                  {type:'failed', reason}         see Failure
//   shell ─▶ page  inkuExhibit.open(input)         once; JSON text or object
//                  inkuExhibit.pause()             put away, or sound taken
//
// A message goes to `webkit.messageHandlers.inkuExhibit` where there is one,
// and is also an `inku-exhibit` event on the window.
import type { PaintResult } from '../lib/features/run/current-work';

export type ExhibitInput = {
	work: { id: string; title: string; description: string; result: PaintResult };
	/** The Onpu as text, as the core answered it; null when the work has none. */
	onpu: string | null;
	language: 'ja' | 'en';
	textScale: number;
	/** What an earlier `settings` message gave; the shell does not read it. */
	settings: Record<string, string>;
};

/** `original`: the original is shown because the scene cannot be. `timeout`: the
 * exhibition gave up preparing and closed. `sound:*`: the player's problem. */
export type Failure = 'input' | 'page' | 'original' | 'timeout' | `sound:${string}`;

export type ExhibitMessage =
	| { type: 'ready' }
	| { type: 'settings'; values: Record<string, string> }
	| { type: 'closed' }
	| { type: 'failed'; reason: Failure };

export const SETTINGS_PREFIX = 'inku.ddl3d.museum.';

const record = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

export function readInput(value: unknown): ExhibitInput {
	const given = typeof value === 'string' ? (JSON.parse(value) as unknown) : value;
	if (!record(given) || !record(given.work) || !record(given.work.result)) throw Error('input');
	const { work, onpu, language, textScale, settings } = given;
	const { id, title, description, result } = work as Record<string, unknown>;
	if (typeof id !== 'string' || !id || !record(result) || !record(result.score) || typeof result.svg !== 'string' ||
		!(onpu === null || typeof onpu === 'string')) throw Error('input');
	return {
		work: { id, title: String(title ?? ''), description: String(description ?? ''), result: result as unknown as PaintResult },
		onpu,
		language: language === 'en' ? 'en' : 'ja',
		textScale: typeof textScale === 'number' && textScale > 0 ? textScale : 1,
		settings: Object.fromEntries(Object.entries(record(settings) ? settings : {}).filter(
			(entry): entry is [string, string] => entry[0].startsWith(SETTINGS_PREFIX) && typeof entry[1] === 'string'))
	};
}

/** Stands in for `localStorage`, where the exhibition keeps its choices: it holds
 * what the shell gave and tells the shell of every change. */
export function settingsStorage(given: Record<string, string>, changed: (values: Record<string, string>) => void): Storage {
	const values = new Map(Object.entries(given));
	const tell = (key: string) => {
		if (key.startsWith(SETTINGS_PREFIX))
			changed(Object.fromEntries([...values].filter(([name]) => name.startsWith(SETTINGS_PREFIX))));
	};
	return {
		get length() { return values.size; },
		key: index => [...values.keys()][index] ?? null,
		getItem: key => values.get(key) ?? null,
		setItem(key, value) {
			if (values.get(key) === String(value)) return;
			values.set(key, String(value));
			tell(key);
		},
		removeItem(key) { if (values.delete(key)) tell(key); },
		clear() {
			const keys = [...values.keys()];
			values.clear();
			if (keys.length) tell(keys.find(key => key.startsWith(SETTINGS_PREFIX)) ?? '');
		}
	};
}

type Shell = { webkit?: { messageHandlers?: { inkuExhibit?: { postMessage(message: ExhibitMessage): void } } } };

export function send(message: ExhibitMessage) {
	(window as unknown as Shell).webkit?.messageHandlers?.inkuExhibit?.postMessage(message);
	window.dispatchEvent(new CustomEvent('inku-exhibit', { detail: message }));
}
