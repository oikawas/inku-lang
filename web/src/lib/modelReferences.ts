import { SvelteMap } from 'svelte/reactivity';

export type ReferenceQuery = { action: 'split_ref' | 'qualify_ref' | 'resolve_ref' | 'resolve_display'; ref: string; provider?: string; default_provider?: string };
export type ReferenceResult = { outcome: string; ref?: string; provider?: string | null; model?: string; provider_label?: string; provider_abbreviation?: string; model_label?: string; display_name?: string; strip_label?: string };
type Transport = (path: string, init?: RequestInit) => Promise<Response>;
const answers = new SvelteMap<string, ReferenceResult>();
const waiting = new Map<string, ReferenceQuery>();
let transport: Transport | undefined;
// The core names a sign-in service ("Sign in with ChatGPT") in the screen's language, so an
// answer is kept per language and the request says which one.
let language: () => string = () => 'en';
let scheduled = false;
let generation = 0;
// How often a name the screen shows was asked for in vain, and how often it is asked at most.
const failures = new Map<string, number>();
const MAX_TRIES = 4;
let retryDelay = 2000;
/** For tests: how long to wait before a lost answer is asked for again. */
export function setModelReferenceRetryDelay(milliseconds: number): void { retryDelay = milliseconds; }
const screenLanguage = () => language() === 'ja' ? 'ja' : 'en';
// Only the names shown on screen differ by language; a split or qualified reference does not.
const keyOf = (query: ReferenceQuery, lang = screenLanguage()) => JSON.stringify([query.action, query.ref, query.provider ?? '', query.default_provider ?? '',
	query.action === 'split_ref' || query.action === 'qualify_ref' ? '' : lang]);

export function configureModelReferences(fetcher: Transport, lang?: () => string): void {
	transport = fetcher;
	if (lang) language = lang;
}
export function clearModelReferences(): void { generation++; answers.clear(); waiting.clear(); failures.clear(); }
export function disableModelReferences(): void { clearModelReferences(); transport = undefined; }
export function clearChatGPTReferences(): void {
	generation++;
	for (const [key, answer] of answers) {
		const [, ref, provider] = JSON.parse(key) as string[];
		if (ref.startsWith('chatgpt:') || provider === 'chatgpt' || answer.provider === 'chatgpt') answers.delete(key);
	}
	for (const [key, query] of waiting) {
		if (query.ref.startsWith('chatgpt:') || query.provider === 'chatgpt') waiting.delete(key);
	}
}

async function requestBatch(queries: ReferenceQuery[], version: number): Promise<void> {
	if (!transport) throw new Error('model reference transport unavailable');
	const lang = screenLanguage();
	for (let index = 0; index < queries.length; index += 256) {
		const batch = queries.slice(index, index + 256);
		const response = await transport('/api/model-references', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ queries: batch, language: lang }) });
		if (!response.ok) throw new Error(`HTTP ${response.status}`);
		const data = await response.json() as { results: ReferenceResult[] };
		if (!Array.isArray(data.results) || data.results.length !== batch.length || data.results.some((result) => result.outcome !== 'ok')) throw new Error('invalid model reference response');
		if (version !== generation) return;
		for (let i = 0; i < batch.length; i++) answers.set(keyOf(batch[i], lang), data.results[i]);
	}
}

// Replace a refresh's answers only after every new answer has arrived, keeping
// the displayed names intact during network requests.
export async function refreshModelReferences(queries: ReferenceQuery[], current: () => boolean): Promise<void> {
	if (!transport) throw new Error('model reference transport unavailable');
	const version = generation;
	const lang = screenLanguage();
	const unique = new Map(queries.map(query => [keyOf(query, lang), query]));
	for (const key of answers.keys()) {
		const [action, ref, provider, default_provider, answerLang] = JSON.parse(key) as string[];
		if (action === 'resolve_display' && answerLang === lang) unique.set(key, {action: 'resolve_display', ref, provider: provider || undefined, default_provider: default_provider || undefined});
	}
	const all = [...unique.values()];
	const next = new Map<string, ReferenceResult>();
	for (let index = 0; index < all.length; index += 256) {
		const batch = all.slice(index, index + 256);
		const response = await transport('/api/model-references', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({queries: batch, language: lang})});
		if (!response.ok) throw new Error(`HTTP ${response.status}`);
		const data = await response.json() as {results: ReferenceResult[]};
		if (!Array.isArray(data.results) || data.results.length !== batch.length || data.results.some(result => result.outcome !== 'ok')) throw new Error('invalid model reference response');
		batch.forEach((query, i) => next.set(keyOf(query, lang), data.results[i]));
	}
	if (version !== generation || !current()) return;
	for (const [key, value] of next) answers.set(key, value);
}

export async function loadModelReferences(queries: ReferenceQuery[]): Promise<void> {
	const unique = new Map(queries.map((query) => [keyOf(query), query]));
	let version: number;
	do {
		version = generation;
		await requestBatch([...unique.values()].filter((query) => !answers.has(keyOf(query))), version);
	} while (version !== generation);
}

/** Ask for the names the screen is showing without one. A name that is not answered for would stay
 * on screen as the bare reference ("chatgpt:gpt-…"), so an answer that is lost is asked for again,
 * and one reference the Server refuses does not take the others' names with it. */
async function answerScreen(batch: [string, ReferenceQuery][], lang: 'ja' | 'en'): Promise<void> {
	const version = generation;
	let results: ReferenceResult[] | null = null;
	try {
		const response = await transport?.('/api/model-references', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ queries: batch.map(([, query]) => query), language: lang }) });
		const data = response?.ok ? await response.json() as { results: ReferenceResult[] } : null;
		if (Array.isArray(data?.results) && data.results.length === batch.length) results = data.results;
	} catch { /* asked again below */ }
	if (!transport) return;
	// The registration changed while the answer was on its way: that answer may be stale.
	if (version !== generation) {
		for (const [key, query] of batch) if (!answers.has(key)) waiting.set(key, query);
		schedule();
		return;
	}
	if (results) {
		batch.forEach(([key], i) => {
			failures.delete(key);
			if (results[i].outcome === 'ok') answers.set(key, results[i]);
		});
		return;
	}
	const tries = (failures.get(batch[0][0]) ?? 0) + 1;
	for (const [key] of batch) failures.set(key, tries);
	if (tries >= MAX_TRIES) return;
	const timer = setTimeout(() => {
		if (!transport || version !== generation) return;
		for (const [key, query] of batch) if (!answers.has(key)) waiting.set(key, query);
		schedule();
	}, retryDelay * tries);
	(timer as { unref?: () => void }).unref?.();
}

function schedule(): void {
	if (scheduled || waiting.size === 0) return;
	scheduled = true;
	queueMicrotask(() => {
		scheduled = false;
		const lang = screenLanguage();
		const all = [...waiting.entries()]; waiting.clear();
		// A name asked for in the other language is no longer on screen.
		const current = all.filter(([key, query]) => key === keyOf(query, lang));
		for (let index = 0; index < current.length; index += 256) void answerScreen(current.slice(index, index + 256), lang);
	});
}

export function modelReference(query: ReferenceQuery): ReferenceResult | undefined {
	const key = keyOf(query);
	const result = answers.get(key);
	if (result || !transport) return result;
	waiting.set(key, query);
	schedule();
	return undefined;
}
