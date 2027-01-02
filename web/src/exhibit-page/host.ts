// What passes between the exhibition's own page and the shell that shows it.
//
//   page ─▶ shell  {type:'ready'}                  open() may be called
//                  {type:'settings', values}       the whole of them, to keep
//                  {type:'playing', on}            the performance sounds or is
//                                                  on its way, or no longer
//                  {type:'closing'}                the exhibition is leaving
//                  {type:'closed'}                 and its sound has ended
//                  {type:'failed', reason}         see Failure
//   page ─▶ shell  inkuExhibitOnpu {workId}        answered with the Onpu's
//                                                  text, or null for none
//   shell ─▶ page  inkuExhibit.open(input)         once; JSON text or object
//                  inkuExhibit.pause()             headphones taken out
//                  inkuExhibit.close()             taken down from outside
//                  inkuExhibit.sound()             where the performance is
//
// A message goes to `webkit.messageHandlers.inkuExhibit` where there is one,
// and is also an `inku-exhibit` event on the window.
import type { PaintResult } from '../lib/features/run/current-work';

export type ExhibitInput = {
	work: { id: string; title: string; description: string; result: PaintResult };
	/** The app's language, also `<html lang>`. */
	language: 'ja' | 'en';
	/** `--ui-text-scale`. */
	textScale: number;
	/** `html[data-tooltips]`. */
	tooltips: boolean;
	/** What an earlier `settings` message gave; the shell does not read it. */
	settings: Record<string, string>;
};

/** `sound:*` is the player's problem. */
export type Failure = 'input' | 'page' | `sound:${string}`;

export type ExhibitMessage =
	| { type: 'ready' }
	| { type: 'settings'; values: Record<string, string> }
	| { type: 'playing'; on: boolean }
	| { type: 'closing' }
	| { type: 'closed' }
	| { type: 'failed'; reason: Failure };

/** The exhibition's own choices (museumIntro, museumStyle, museumSky, museumView). */
export const SETTINGS_KEYS: readonly string[] = ['intro', 'chamber.v1', 'style', 'background', 'view']
	.map(name => `inku.ddl3d.museum.${name}`);

const record = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

export function readInput(value: unknown): ExhibitInput {
	const given = typeof value === 'string' ? (JSON.parse(value) as unknown) : value;
	if (!record(given) || !record(given.work) || !record(given.work.result)) throw Error('input');
	const { work, language, textScale, tooltips, settings } = given;
	const { id, title, description, result } = work as Record<string, unknown>;
	if (typeof id !== 'string' || !id || !record(result) || !record(result.score) || typeof result.svg !== 'string') throw Error('input');
	return {
		work: { id, title: String(title ?? ''), description: String(description ?? ''), result: result as unknown as PaintResult },
		language: language === 'en' ? 'en' : 'ja',
		textScale: typeof textScale === 'number' && textScale > 0 ? textScale : 1,
		tooltips: tooltips !== false,
		settings: Object.fromEntries(Object.entries(record(settings) ? settings : {}).filter(
			(entry): entry is [string, string] => SETTINGS_KEYS.includes(entry[0]) && typeof entry[1] === 'string'))
	};
}

/** Stands in for `localStorage`, where the exhibition keeps its choices: it holds
 * what the shell gave and tells the shell of every change. */
export function settingsStorage(given: Record<string, string>, changed: (values: Record<string, string>) => void): Storage {
	const values = new Map(Object.entries(given));
	const tell = (...keys: string[]) => {
		if (keys.some(key => SETTINGS_KEYS.includes(key)))
			changed(Object.fromEntries([...values].filter(([name]) => SETTINGS_KEYS.includes(name))));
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
			tell(...keys);
		}
	};
}

type Shell = { webkit?: { messageHandlers?: {
	inkuExhibit?: { postMessage(message: ExhibitMessage): void };
	inkuExhibitOnpu?: { postMessage(message: { workId: string }): Promise<unknown> };
} } };

export function send(message: ExhibitMessage) {
	(window as unknown as Shell).webkit?.messageHandlers?.inkuExhibit?.postMessage(message);
	window.dispatchEvent(new CustomEvent('inku-exhibit', { detail: message }));
}

export async function askShellForOnpu(workId: string): Promise<unknown> {
	const handler = (window as unknown as Shell).webkit?.messageHandlers?.inkuExhibitOnpu;
	if (!handler) throw Error('no shell');
	return handler.postMessage({ workId });
}
