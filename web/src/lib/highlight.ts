import { SAIJIKI, SAIJIKI_EN, type SaijikiCategory } from './saijiki';
import { scanNumericRanges } from './composition-ranges';
import { ddlTitleLineSpans, withoutDdlTitleLines } from './ddl-titles';
import type { PluginCall } from './features/ddl-editor/plugin-calls';

export type Part = {
	text: string;
	// 'plugin-name' is a namespaced reference (`Nature.下草`) and only appears
	// when the caller hands over the list of names the server holds; without
	// it the reference is scanned as ordinary text, exactly as before.
	// 'title' is a whole title line of a DDL (DDL 27): it draws nothing, so no
	// word in it is coloured.
	kind: 'saijiki' | 'emotion' | 'plain' | 'plugin-name' | 'title';
	category?: string;
	categoryKey?: string;
	/** For 'plugin-name': whether the server holds this qualified name. */
	known?: boolean;
};

// SAIJIKI / SAIJIKI_EN are hydratable stores (reassigned on GET /api/saijiki).
// Rebuild the greedy-match entry list whenever either store reference changes,
// so annotate stays synchronous while picking up hydrated vocabulary. Both
// languages are matched at once: the DDL language follows instruction_lang and
// need not agree with the UI language.
type SaijikiEntry = { word: string; lower: string; category: string; categoryKey: string; ascii: boolean };
let entriesJaRef: SaijikiCategory[] | null = null;
let entriesEnRef: SaijikiCategory[] | null = null;
let entriesCache: SaijikiEntry[] = [];
let entriesByFirstCharacter = new Map<string, SaijikiEntry[]>();

// ASCII surfaces ("line", "pen", "dash-dot") must not match inside a longer
// word ("outline", "open"). Japanese surfaces have no such boundary.
const WORD_CHAR = /[A-Za-z0-9-]/;

function categoryEntries(categories: SaijikiCategory[], label: (cat: SaijikiCategory) => string): SaijikiEntry[] {
	return categories.flatMap((cat) =>
		cat.words.map((word) => ({
			word,
			lower: word.toLowerCase(),
			category: label(cat),
			categoryKey: cat.key,
			ascii: /^[\x20-\x7e]+$/.test(word)
		}))
	);
}

function saijikiEntriesAt(text: string, index: number): SaijikiEntry[] {
	if (entriesJaRef !== SAIJIKI || entriesEnRef !== SAIJIKI_EN) {
		entriesJaRef = SAIJIKI;
		entriesEnRef = SAIJIKI_EN;
		entriesCache = [
			...categoryEntries(SAIJIKI, (cat) => cat.label),
			...categoryEntries(SAIJIKI_EN, (cat) => cat.en)
		].sort((a, b) => b.word.length - a.word.length);
		// Preserve global longest-first order inside each bucket. annotate() then
		// tests only words that can start at this character instead of scanning the
		// complete hydrated vocabulary at every text position.
		entriesByFirstCharacter = new Map();
		for (const entry of entriesCache) {
			const key = (entry.ascii ? entry.lower : entry.word)[0];
			if (!key) continue;
			const bucket = entriesByFirstCharacter.get(key);
			if (bucket) bucket.push(entry);
			else entriesByFirstCharacter.set(key, [entry]);
		}
	}
	return entriesByFirstCharacter.get(text[index]?.toLowerCase() ?? '') ?? [];
}

function matchesAt(text: string, index: number, entry: SaijikiEntry): boolean {
	if (!entry.ascii) return text.startsWith(entry.word, index);
	const end = index + entry.word.length;
	if (text.slice(index, end).toLowerCase() !== entry.lower) return false;
	if (index > 0 && WORD_CHAR.test(text[index - 1])) return false;
	if (end < text.length && WORD_CHAR.test(text[end])) return false;
	return true;
}

const EMOTION_WORDS = [
	'美しい',
	'美しく',
	'激しい',
	'激しく',
	'静かな',
	'静かに',
	'素敵',
	'きれい',
	'やさしい',
	'切ない',
	'哀しい',
	'儚い',
	'神秘的',
	'幻想的',
	'寂しい',
	'爽やか'
].sort((a, b) => b.length - a.length);

/**
 * Split text into Saijiki, emotion, and plain-text parts using greedy
 * longest-first matching.
 *
 * With a plugin name index, namespaced references are cut out first: they are
 * one word to the server, and letting the greedy saijiki match run inside them
 * splits `Nature.青葉` into a color word and two loose characters.
 *
 * `ddl` marks the text as a DDL, whose title lines are cut out whole; a
 * description's quoted line stays ordinary text.
 */
export function annotate(text: string, calls: readonly PluginCall[] = [], ddl = false, excluded: readonly {utf16_start:number;utf16_end:number}[] = []): Part[] {
	const skip=new Map(excluded.map(span=>[span.utf16_start,span.utf16_end]));
	const overlaps = (from: number, to: number) => excluded.some(span => span.utf16_start < to && span.utf16_end > from);
	const parts: Part[] = [];
	const titleAt = new Map(ddl ? ddlTitleLineSpans(text).map((span) => [span.start, span.end]) : []);
	const references = calls.map((call) => ({ start: call.start_utf16, end: call.end_utf16, text: text.slice(call.start_utf16, call.end_utf16), known: call.status === 'resolved' }));
	const referenceAt = new Map(references.map((reference) => [reference.start, reference]));
	const placeAt = new Map(scanNumericRanges(text).map((range) => [
		range.nameStart + text.slice(range.nameStart, range.nameEnd).lastIndexOf(range.name),
		range.name
	]));
	let i = 0;

	const pushPlain = (ch: string) => {
		const last = parts[parts.length - 1];
		if (last && last.kind === 'plain') {
			last.text += ch;
		} else {
			parts.push({ text: ch, kind: 'plain' });
		}
	};

	while (i < text.length) {
		let matched = false;

		const end=skip.get(i);
		if(end!==undefined && end>i){pushPlain(text.slice(i,end)); i=end; continue;}
		const titleEnd = titleAt.get(i);
		if (titleEnd !== undefined && titleEnd > i) {
			parts.push({ text: text.slice(i, titleEnd), kind: 'title' });
			i = titleEnd;
			continue;
		}
		const reference = referenceAt.get(i);
		if (reference && !overlaps(i, reference.end)) {
			parts.push({ text: reference.text, kind: 'plugin-name', known: reference.known });
			i = reference.end;
			continue;
		}
		const place = placeAt.get(i);
		if (place && !overlaps(i, i + place.length)) {
			parts.push({ text: place, kind: 'saijiki', categoryKey: 'basho' });
			i += place.length;
			continue;
		}

		for (const entry of saijikiEntriesAt(text, i)) {
			if (!overlaps(i, i + entry.word.length) && matchesAt(text, i, entry)) {
				parts.push({
					text: text.slice(i, i + entry.word.length),
					kind: 'saijiki',
					category: entry.category,
					categoryKey: entry.categoryKey
				});
				i += entry.word.length;
				matched = true;
				break;
			}
		}
		if (matched) continue;

		for (const word of EMOTION_WORDS) {
			if (text.startsWith(word, i)) {
				parts.push({ text: word, kind: 'emotion' });
				i += word.length;
				matched = true;
				break;
			}
		}
		if (matched) continue;

		pushPlain(text[i]);
		i += 1;
	}

	return parts;
}

function escapeHtml(value: string): string {
	return value
		.replaceAll('&', '&amp;')
		.replaceAll('<', '&lt;')
		.replaceAll('>', '&gt;');
}

// Color class per category. The key is language-neutral, so English surfaces
// get the same color as their Japanese counterparts; the label switch stays as
// the fallback for callers that only carry a label.
function saijikiCategoryClassByKey(key: string): string {
	switch (key) {
		case 'katachi': return 'shape';
		case 'tezawari': return 'touch';
		case 'tsuranari': return 'line';
		case 'iro': return 'color';
		case 'yuragi': return 'motion';
		case 'basho': return 'place';
		case 'ugoki': return 'action';
		case 'katamuki': return 'angle';
		case 'wariai': return 'ratio';
		default: return 'word';
	}
}

function saijikiCategoryClass(category: string | undefined): string {
	switch (category) {
		case 'かたち': return 'shape';
		case 'てざわり': return 'touch';
		case 'つらなり': return 'line';
		case 'いろ': return 'color';
		case 'ゆらぎ': return 'motion';
		case 'ばしょ': return 'place';
		case 'うごき': return 'action';
		case 'かたむき': return 'angle';
		case 'わりあい': return 'ratio';
		default: return 'word';
	}
}

function ddlCaretMarkup(): string {
	return '<span class="ddl-custom-caret"></span>';
}

/** The reading view and the CodeMirror editor share exactly the same palette. */
export function ddlPartClass(part: Part): string | null {
	if (part.kind === 'title') return 'ddl-title';
	if (part.kind === 'plugin-name') return `ddl-token ddl-token-${part.known ? 'plugin' : 'unknown'}`;
	if (part.kind === 'saijiki') return `ddl-token ddl-token-${part.categoryKey ? saijikiCategoryClassByKey(part.categoryKey) : saijikiCategoryClass(part.category)}`;
	if (part.kind === 'emotion') return 'ddl-token-emotion';
	return null;
}

function renderDDLPart(part: Part, caretOffset: number | null): string {
	const { text } = part;
	const before = caretOffset === null ? text : text.slice(0, caretOffset);
	const after = caretOffset === null ? '' : text.slice(caretOffset);
	const content = caretOffset === null ? escapeHtml(text) : `${escapeHtml(before)}${ddlCaretMarkup()}${escapeHtml(after)}`;
	const cls = ddlPartClass(part);
	return cls ? `<span class="${cls}">${content}</span>` : content;
}

/**
 * Return HTML that colors DDL text by Saijiki and emotion terms. When given,
 * caretIndex inserts a custom caret span at that position.
 *
 * `pluginNames` is optional on purpose: the viewers and the batch/demo
 * observers call this without one and must keep the output they had.
 */
export function highlightDDL(text: string, caretIndex: number | null = null, calls: readonly PluginCall[] = [], excluded: Parameters<typeof annotate>[3] = []): string {
	const clampedCaret = caretIndex === null ? null : Math.max(0, Math.min(text.length, caretIndex));
	let offset = 0;
	const html = annotate(text, calls, true, excluded).map((part) => {
		const nextOffset = offset + part.text.length;
		const localCaret = clampedCaret !== null
			&& clampedCaret >= offset
			&& (clampedCaret < nextOffset || (clampedCaret === text.length && clampedCaret === nextOffset))
			? clampedCaret - offset
			: null;
		const rendered = renderDDLPart(part, localCaret);
		offset = nextOffset;
		return rendered;
	}).join('');
	if (clampedCaret === text.length && text.length === 0) return ddlCaretMarkup();
	return html;
}

export type InterpretationFeedbackPart = {
	text: string;
	tone: 'strong' | 'medium' | 'weak';
};

function normalizedIncludes(haystack: string, needle: string): boolean {
	const n = needle.trim().toLowerCase();
	if (!n) return false;
	return haystack.toLowerCase().includes(n);
}

export function interpretationFeedback(text: string, ddl: string | null | undefined): InterpretationFeedbackPart[] {
	const source = text || '';
	// A title line quotes the description's words without drawing them, so a
	// word is read only where a drawing sentence carries it (DDL 27).
	const normalizedDdl = withoutDdlTitleLines(ddl || '');
	if (!source.trim() || !normalizedDdl.trim()) return [];
	return annotate(source).map((part) => {
		if (part.kind === 'saijiki' && (normalizedIncludes(normalizedDdl, part.text) || normalizedIncludes(normalizedDdl, part.category || ''))) {
			return { text: part.text, tone: 'strong' };
		}
		if (part.kind === 'saijiki') return { text: part.text, tone: 'medium' };
		if (part.kind === 'emotion') return { text: part.text, tone: 'medium' };
		if (part.text.trim().length >= 2 && normalizedIncludes(normalizedDdl, part.text)) return { text: part.text, tone: 'medium' };
		return { text: part.text, tone: 'weak' };
	});
}
