import { placementChanged, placementField, placementOpen, type PlacementTags } from './placement-tags';
import { Compartment, EditorSelection, EditorState, Facet, StateField, Transaction, type Extension, type TransactionSpec } from '@codemirror/state';
import { Decoration, EditorView, drawSelection, hoverTooltip, keymap, lineNumbers, placeholder, type DecorationSet } from '@codemirror/view';
import { defaultKeymap, history, historyKeymap, isolateHistory } from '@codemirror/commands';
import { autocompletion, completeFromList, startCompletion, type Completion, type CompletionSource } from '@codemirror/autocomplete';
import { annotate, ddlPartClass, type Part } from '../../highlight';
import { pluginDisplayName } from '../../plugin-names';
import { resolveInstructionLang } from '../../instructionLang';
import { ddlTitleName } from '../../ddl-titles';
import { SAIJIKI, saijikiWordsFor } from '../../saijiki';
import { loadSaijikiPreviews } from '../../saijiki-preview-loader';
import type { CoreRange } from '../../composition-ranges';
import type { PluginEntry, PreviewForPlugin, PreviewForWord, SaijikiPreview } from './types';
import { rangesChanged, type RangeAnswer, type RangeEdit, compositionChanged, externalDdlValue, hoveredRange, numericRangeEditing, openRangeAt, rangeEditorState, rangeFocusChanged, type RangeEditorStatus } from './codemirror-ranges';
import { chunkLineState, chunkLinesChanged, lineOf } from './codemirror-chunks';
import type { PluginCall } from './plugin-calls';

const pluginCalls = Facet.define<{ source: string; calls: readonly PluginCall[] }, { source: string; calls: readonly PluginCall[] }>({ combine: values => values[0] ?? { source: '', calls: [] } });
type Token = { from: number; to: number; part: Part };

export function samePluginCalls(a: readonly PluginCall[] | undefined, b: readonly PluginCall[] | undefined): boolean {
	return a === b || JSON.stringify(a ?? []) === JSON.stringify(b ?? []);
}

function syntaxFor(state: EditorState): { tokens: Token[]; decorations: DecorationSet } {
	let from = 0;
	const source = state.doc.toString(), answer = state.facet(pluginCalls);
	const quoted = state.field(placementField, false)?.rows.filter(p => p.quoted).map(p => p.words_span);
	const places = state.field(rangeEditorState).ranges.filter(r => r.named)
		.map(r => ({ utf16_start: r.nameStart, utf16_end: r.nameEnd }));
	const tokens = annotate(source, answer.source === source ? answer.calls : [], true, quoted, places).map((part) => {
		const token = { from, to: from + part.text.length, part };
		from = token.to;
		return token;
	});
	const decorations = tokens.flatMap(({ from, to, part }) => {
		const cls = ddlPartClass(part);
		return cls ? [Decoration.mark({ class: cls }).range(from, to)] : [];
	});
	return { tokens, decorations: Decoration.set(decorations, true) };
}

/** No second text layer: decorate the actual editable document. */
export const ddlSyntax = StateField.define<{ tokens: Token[]; decorations: DecorationSet }>({
	create: syntaxFor,
	update(previous, tr) {
		if (tr.state.field(rangeEditorState).composing) {
			return { decorations: previous.decorations.map(tr.changes),
				tokens: previous.tokens.map((token) => ({ ...token, from: tr.changes.mapPos(token.from, -1), to: tr.changes.mapPos(token.to) })) };
		}
		return tr.docChanged || tr.effects.some(e => e.is(placementChanged) || e.is(rangesChanged)) || tr.reconfigured || tr.startState.field(rangeEditorState).composing ? syntaxFor(tr.state) : previous;
	},
	provide: (field) => EditorView.decorations.from(field, (value) => value.decorations)
});

const protectReadOnly = EditorState.transactionFilter.of((tr) => tr.startState.readOnly && tr.docChanged && !tr.annotation(externalDdlValue) ? [] : tr);

export function ddlEditorModel(ranges: readonly CoreRange[], disabled = false, composing: () => boolean = () => false, answer: { source: string; calls: readonly PluginCall[] } = { source: '', calls: [] }): Extension {
	return [EditorState.lineSeparator.of('\n'), EditorState.readOnly.of(disabled), numericRangeEditing(ranges, composing),
		pluginCalls.of(answer), placementField, ddlSyntax, protectReadOnly];
}

export function replaceDdlValue(state: EditorState, value: string): Transaction | null {
	if (state.doc.toString() === value) return null;
	return state.update({ changes: { from: 0, to: state.doc.length, insert: value },
		selection: EditorSelection.cursor(Math.min(state.selection.main.head, value.length)),
		annotations: [externalDdlValue.of(true), Transaction.addToHistory.of(false)] });
}

// A malformed range drops out of the phrase list. Its index alone can
// then point at the next phrase. Require the original span as well.
export function rangeMoveInput(edit: RangeEdit, source: string, answer?: RangeAnswer) {
	if (answer?.source !== source || !source.startsWith(edit.source.slice(0, edit.end))) return;
	if (!answer.rows.some(r => r.valid && r.index === edit.index &&
		r.span?.utf16_start === edit.start && r.span.utf16_end === edit.end)) return;
	// Another range may have been renamed since focus entered this one.
	// Restore just the original phrase in the current document.
	const opened_source = source.slice(0, edit.start) + edit.openedPhrase + source.slice(edit.end);
	return { source, opened_source, index: edit.index, operation: 'move' };
}

// Leave shared text, especially the numeric body, outside the replacement.
// CodeMirror can then map a caret that re-entered the range while we waited.
export function applyRangeName(view: Pick<EditorView, 'state' | 'dispatch' | 'composing'>,
	edit: RangeEdit, source: string, result: string) {
	const { state } = view;
	if (view.composing || state.field(rangeEditorState).composing) return 'composing' as const;
	if (state.readOnly || state.doc.toString() !== source || source === result) return;
	const suffix = source.slice(edit.end);
	if (!result.startsWith(source.slice(0, edit.start)) || !result.endsWith(suffix)) return;
	let from = edit.start, to = edit.end, resultEnd = result.length - suffix.length;
	while (from < to && from < resultEnd && source[from] === result[from]) from++;
	while (from < to && from < resultEnd && source[to - 1] === result[resultEnd - 1]) {
		to--;
		resultEnd--;
	}
	view.dispatch(state.update({
		changes: { from, to, insert: result.slice(from, resultEnd) },
		annotations: isolateHistory.of('full'), userEvent: 'input.rangeName'
	}));
}

/** A user-requested return is one undo step, unlike external synchronization. */
export function replaceDdlWithHistory(state: EditorState, value: string): Transaction | null {
	if (state.readOnly || state.field(rangeEditorState).composing || state.doc.toString() === value) return null;
	return state.update({ changes: { from: 0, to: state.doc.length, insert: value },
		selection: EditorSelection.cursor(Math.min(state.selection.main.head, value.length)),
		annotations: isolateHistory.of('full'), userEvent: 'input.discard' });
}

export function insertDdlWord(state: EditorState, word: string, append = false): Transaction | null {
	if (state.readOnly || state.field(rangeEditorState).composing) return null;
	const selection = append ? EditorSelection.cursor(state.doc.length) : state.selection.main;
	const before = selection.from > 0 ? state.doc.sliceString(selection.from - 1, selection.from) : '';
	const after = selection.to < state.doc.length ? state.doc.sliceString(selection.to, selection.to + 1) : '';
	const prefix = /^[A-Za-z0-9]/.test(word) && /^[A-Za-z0-9,.;:)]$/.test(before) ? ' ' : '';
	const suffix = /[A-Za-z0-9]$/.test(word) && /^[A-Za-z0-9]$/.test(after) ? ' ' : '';
	return state.update({ changes: { from: selection.from, to: selection.to, insert: prefix + word + suffix },
		selection: EditorSelection.cursor(selection.from + prefix.length + word.length),
		annotations: isolateHistory.of('full'), scrollIntoView: true, userEvent: 'input.complete' });
}

type CompletionOptions = {
	isJapanese: boolean;
	pluginEntries: PluginEntry[];
	previewForWord: PreviewForWord;
	previewForPlugin: PreviewForPlugin;
	onPreview: (preview: SaijikiPreview) => void;
};

/** Use the same live vocabulary and language rule as the editor's word panel. */
export function ddlCompletions(options: () => CompletionOptions): CompletionSource {
	let previewVersion = 0;
	return (context) => {
		if (context.state.readOnly || context.state.field(rangeEditorState).composing) return null;
		const active = context.state.field(rangeEditorState).active;
		if (active && context.pos >= active.bodyStart && context.pos <= active.bodyEnd) return null;
		// A title line names a chunk and draws nothing, so it offers no word (DDL 27).
		if (ddlTitleName(context.state.doc.lineAt(context.pos).text) !== null) return null;
		const settings = options();
		const prefix = context.matchBefore(/[｛{][^{}｛｝\n]*$/);
		const documentText = context.state.doc.toString();
		const lang = resolveInstructionLang(prefix ? documentText.slice(0, prefix.from) + documentText.slice(context.pos) : documentText, settings.isJapanese ? 'ja' : 'en');
		const info = (read: () => SaijikiPreview, builtIn = false) => () => {
			const version = ++previewVersion;
			const preview = read();
			settings.onPreview(preview);
			const dom = document.createElement('div');
			dom.style.whiteSpace = 'pre-line';
			dom.textContent = preview.effect + '\n' + preview.example;
			if (builtIn) void loadSaijikiPreviews().then(() => {
				if (version !== previewVersion) return;
				const loaded = read();
				settings.onPreview(loaded);
				dom.textContent = loaded.effect + '\n' + loaded.example;
			});
			return dom;
		};
		if (prefix) {
			const needle = prefix.text.slice(1).normalize('NFKC').toLowerCase();
			const candidates: Completion[] = settings.pluginEntries.filter(entry => [...(entry.surface_ja ?? []), ...(entry.surface_en ?? [])].some(name => name.normalize('NFKC').toLowerCase().includes(needle))).map(entry => ({
				label: pluginDisplayName(entry, lang), type: 'variable', apply: (view, _completion, from, to) => {
					const inserted = pluginDisplayName(entry, lang);
					const following = view.state.sliceDoc(to, to + 1);
					view.dispatch({ changes: { from, to: to + (following === '}' || following === '｝' ? 1 : 0), insert: inserted }, selection: EditorSelection.cursor(from + inserted.length), userEvent: 'input.complete' });
				},
				detail: `${entry.word_kind === 'object' ? (settings.isJapanese ? '物の語' : 'Object') : (settings.isJapanese ? '情景の語' : 'Scene')} · ${lang === 'ja' ? entry.note_ja : entry.note_en}`,
				info: info(() => settings.previewForPlugin(entry, lang))
			}));
			return { from: prefix.from, options: candidates, filter: false };
		}
		const words: Completion[] = SAIJIKI.flatMap((category) => saijikiWordsFor(category.key, lang === 'ja').map((word, index) => ({
			label: word, type: 'keyword', info: info(() => settings.previewForWord(category.key, category.words[index] ?? word, word, lang), true)
		})));
		return completeFromList(words)(context);
	};
}

export type DdlEditorOptions = CompletionOptions & {
	placement?: PlacementTags;
	onPlacement?: (index:number,select:boolean)=>void;
	rangeAnswer?: RangeAnswer;
	onRangeEdit?: (edit: RangeEdit) => void;
	disabled: boolean;
	lineNumbers?: boolean;
	cursorAtEnd?: boolean;
	pluginCallSource?: string;
	pluginCalls?: readonly PluginCall[];
	pluginReason?: (call: PluginCall) => string;
	label: string;
	placeholder: string;
	onChange: (value: string) => void;
	onRanges: (status: RangeEditorStatus) => void;
	/** The line (from 0) the pointer is over, or null when it leaves (step 1c). */
	onLineHover?: (line: number | null) => void;
};

export type DdlEditorControl = {
	configure: (options: DdlEditorOptions) => void;
	setValue: (value: string) => void;
	replaceValueWithHistory: (value: string) => void;
	followName: (edit: RangeEdit, source: string, result: string) => 'composing' | undefined;
	insertWord: (word: string) => void;
	focus: () => void;
	/** Lights the lines (from 0) of the chunk pointed at; an empty list clears them. */
	highlightLines: (lines: readonly number[]) => void;
	/** Scrolls a line (from 0) into view, at the top. */
	revealLine: (line: number) => void;
	destroy: () => void;
};

export function pluginHoverContent(call: PluginCall, entries: PluginEntry[], language: 'ja' | 'en', previewForPlugin: PreviewForPlugin, reason: (call: PluginCall) => string): { text: string; image?: string } {
	const entry = entries.find(item => item.qualified_name === call.qualified_name);
	if (entry && call.status === 'resolved') {
		const preview = previewForPlugin(entry, language);
		return { text: `${preview.word}\n${preview.effect}\n${preview.example}`, image: preview.image || (preview.svg ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(preview.svg)}` : undefined) };
	}
	return { text: reason(call) };
}

export function pluginHoverElement(content: { text: string; image?: string }, doc: Document = document): HTMLElement {
	const dom = doc.createElement('div');
	dom.className = 'cm-ddl-plugin-hover';
	const text = doc.createElement('div');
	text.className = 'cm-ddl-plugin-hover-text';
	text.textContent = content.text;
	dom.appendChild(text);
	if (content.image) {
		const img = doc.createElement('img');
		img.src = content.image;
		img.alt = '';
		dom.appendChild(img);
	}
	return dom;
}

/**
 * Focus reaches the range state at once; blur one microtask later. A focused
 * editor removed from the page (its dialog closing) receives the browser's
 * blur inside the removal, which a Svelte block runs, and the listeners would
 * then write the host's state there (state_unsafe_mutation). By the microtask
 * the removal is over: a destroyed editor, or one focused again, takes no blur.
 */
export function rangeFocusHandlers(live: () => boolean, onFocus: () => void = () => {}) {
	let focusCount = 0;
	return {
		focus(_event: FocusEvent, editor: { dispatch(spec: TransactionSpec): void }) {
			focusCount++;
			onFocus();
			editor.dispatch({ effects: rangeFocusChanged.of(true) });
		},
		blur(_event: FocusEvent, editor: { dispatch(spec: TransactionSpec): void }) {
			const seen = focusCount;
			queueMicrotask(() => { if (live() && seen === focusCount) editor.dispatch({ effects: rangeFocusChanged.of(false) }); });
		}
	};
}

export function phraseMouseHandlers(selectPlacement: (index: number) => void) {
	// CodeMirror moves the caret on mousedown. Remember only the press that
	// started inside an already open quote, leaving word selection to the editor.
	let press: { x: number; y: number; index: number; end: number } | undefined;
	let pending: ReturnType<typeof setTimeout> | undefined;
	const plain = (event: MouseEvent) => event.button === 0 && event.detail === 1 &&
		!event.shiftKey && !event.ctrlKey && !event.metaKey && !event.altKey;
	const moved = (event: MouseEvent) => press && (event.clientX !== press.x || event.clientY !== press.y);
	const composing = (view: EditorView) => view.composing || view.state.field(rangeEditorState).composing;
	return {
		mousedown(event: MouseEvent, editor: EditorView) {
			clearTimeout(pending);
			press = undefined;
			const target = event.target as Element | null;
			const hit = target?.closest<HTMLElement>('[data-placement]');
			const label = target?.closest<HTMLElement>('[data-ddl-range]');
			const index = Number(hit?.dataset.placement);
			if (hit) selectPlacement(index);
			if (composing(editor)) return false;
			const { state } = editor;
			if (label) {
				const start = Number(label.dataset.ddlRange);
				const { active } = state.field(rangeEditorState);
				const close = editor.hasFocus && active?.start === start && plain(event);
				if (!close && state.readOnly) return false;
				const tr = close
					? state.update({ selection: EditorSelection.cursor(active.end) })
					: openRangeAt(state, start);
				if (!tr) return false;
				event.preventDefault();
				editor.dispatch(tr);
				editor.focus();
				return true;
			}
			if (hit && editor.hasFocus && plain(event)) {
				const row = state.field(placementField).rows.find(p => p.index === index);
				if (row?.quoted && row.fold_from != null && row.fold_from < row.span.utf16_end && placementOpen(state, row)) {
					press = { x: event.clientX, y: event.clientY, index, end: row.span.utf16_end };
				}
			}
			return false;
		},
		mousemove(event: MouseEvent) {
			if (moved(event)) press = undefined;
		},
		click(event: MouseEvent, editor: EditorView) {
			const down = press;
			if (!down || moved(event) || !plain(event) || composing(editor)) return;
			press = undefined;
			const { doc, selection } = editor.state;
			if (!selection.main.empty) return;
			// A second press cancels this before the words can move under a double click.
			pending = setTimeout(() => {
				const { state } = editor;
				if (!editor.hasFocus || composing(editor) || state.doc !== doc || state.selection !== selection) return;
				const row = state.field(placementField).rows.find(p => p.index === down.index);
				if (row?.span.utf16_end === down.end && placementOpen(state, row)) {
					editor.dispatch(state.update({ selection: EditorSelection.cursor(down.end) }));
				}
			}, 300);
		}
	};
}

export function createDdlEditor(parent: HTMLElement, value: string, initial: DdlEditorOptions): DdlEditorControl {
	let options = initial;
	let previewVersion = 0;
	let view: EditorView | null = null;
	let destroyed = false;
	let pendingValue: string | null = null;
	let compositionTimer: ReturnType<typeof setTimeout> | null = null;
	let nativeCompositionTarget: EventTarget | null = null;
	let cursorPlaced = false;
	let hoverLine: number | null = null;
	const configuration = new Compartment();
	const composing = () => view?.composing ?? false;
	const configurable = () => [ddlEditorModel([], options.disabled, composing, { source: options.pluginCallSource ?? '', calls: options.pluginCalls ?? [] }),
		EditorView.editable.of(!options.disabled), EditorView.contentAttributes.of({ 'aria-label': options.label, spellcheck: 'false', tabindex: options.disabled ? '-1' : '0' }),
		placeholder(options.placeholder), options.lineNumbers === false ? [] : lineNumbers()];
	const reportRanges = () => {
		if (!view) return;
		const { preview, invalid, composing } = view.state.field(rangeEditorState);
		options.onRanges({ preview, invalid, composing: composing || view.composing });
	};
	const beginComposition = () => {
		if (compositionTimer !== null) clearTimeout(compositionTimer);
		compositionTimer = null;
		view?.dispatch({ effects: compositionChanged.of(true) });
	};
	const finishComposition = () => {
		compositionTimer = null;
		if (!view || destroyed) return;
		// Native CodeMirror input can finish after the DOM's end event. Wait for
		// its public composing flag; never change the preedit document or DOM.
		if (view.composing) { compositionTimer = setTimeout(finishComposition, 20); return; }
		view.dispatch({ effects: compositionChanged.of(false) });
		if (pendingValue !== null) {
			const next = pendingValue;
			pendingValue = null;
			const tr = replaceDdlValue(view.state, next);
			if (tr) view.dispatch(tr);
		}
		const head = view.state.selection.main.head;
		if (!view.state.readOnly && /^[{｛]$/.test(view.state.sliceDoc(Math.max(0, head - 1), head))) startCompletion(view);
	};
	const endComposition = () => { if (compositionTimer !== null) clearTimeout(compositionTimer); compositionTimer = setTimeout(finishComposition, 0); };
	function watchNativeComposition(): void {
		// Chromium may send composition events to EditContext instead of DOM.
		const next = (view?.contentDOM as (HTMLElement & { editContext?: EventTarget | null }) | undefined)?.editContext ?? null;
		if (next === nativeCompositionTarget) return;
		nativeCompositionTarget?.removeEventListener('compositionstart', beginComposition);
		nativeCompositionTarget?.removeEventListener('compositionend', endComposition);
		nativeCompositionTarget = next;
		next?.addEventListener('compositionstart', beginComposition);
		next?.addEventListener('compositionend', endComposition);
	}
	const phrases = phraseMouseHandlers(index => options.onPlacement?.(index, true));
	view = new EditorView({ parent, state: EditorState.create({ doc: value,
		selection: initial.cursorAtEnd ? EditorSelection.cursor(value.length) : undefined,
		extensions: [
		chunkLineState,
		configuration.of(configurable()), history(), keymap.of([...defaultKeymap, ...historyKeymap]),
		drawSelection(), EditorView.lineWrapping,
		hoverTooltip((view, pos) => {
			if (options.pluginCallSource !== view.state.doc.toString()) return null;
			const call = options.pluginCalls?.find(item => item.start_utf16 <= pos && pos < item.end_utf16);
			if (!call) return null;
			return { pos: call.start_utf16, end: call.end_utf16, above: true, create() {
				const lang = resolveInstructionLang(view.state.doc.toString(), options.isJapanese ? 'ja' : 'en');
				const content = pluginHoverContent(call, options.pluginEntries, lang, options.previewForPlugin, options.pluginReason ?? (() => ''));
				return { dom: pluginHoverElement(content) };
			} };
		}),
		autocompletion({ override: [ddlCompletions(() => options)] }),
		EditorView.domEventHandlers({
			...phrases,
			mousemove(event, editor) {
				phrases.mousemove(event);
				const hit=event.target instanceof Element?event.target.closest<HTMLElement>('[data-placement]'):null;
				options.onPlacement?.(hit?Number(hit.dataset.placement):-1,false);
				const label = event.target instanceof Element ? event.target.closest<HTMLElement>('[data-ddl-range]') : null;
				const start = label ? Number(label.dataset.ddlRange) : null;
				if (editor.state.field(rangeEditorState).hover !== start) editor.dispatch({ effects: hoveredRange.of(start) });
				if (options.onLineHover) {
					const position = editor.posAtCoords({ x: event.clientX, y: event.clientY });
					const line = position === null ? null : lineOf(editor.state, position);
					if (line !== hoverLine) { hoverLine = line; options.onLineHover(line); }
				}
			},
			mouseleave(_event, editor) {
                options.onPlacement?.(-1,false);
				if (editor.state.field(rangeEditorState).hover !== null) editor.dispatch({ effects: hoveredRange.of(null) });
				if (hoverLine !== null) { hoverLine = null; options.onLineHover?.(null); }
			},
			...rangeFocusHandlers(() => !destroyed, () => { cursorPlaced = true; })
		}),
		EditorView.updateListener.of((update) => {
			watchNativeComposition();
			if (update.docChanged && !update.state.field(rangeEditorState).composing && !update.state.readOnly) {
				let opened = false;
				update.changes.iterChanges((_fromA, _toA, _fromB, _toB, inserted) => { if (/^[{｛]$/.test(inserted.toString())) opened = true; });
				if (opened) queueMicrotask(() => { if (view) startCompletion(view); });
			}
			if (update.docChanged && !update.transactions.every((tr) => tr.annotation(externalDdlValue))) options.onChange(update.state.doc.toString());
			const edit = update.state.field(rangeEditorState).follow;
			if (edit && update.transactions.length) options.onRangeEdit?.(edit);
			reportRanges();
			if ((update.docChanged || update.selectionSet) && !update.state.field(rangeEditorState).composing) {
				const position = update.state.selection.main.head;
				const token = update.state.field(ddlSyntax).tokens.find(({ from, to, part }) => from <= position && position <= to && part.kind !== 'plain');
				const lang = resolveInstructionLang(update.state.doc.toString(), options.isJapanese ? 'ja' : 'en');
				if (token?.part.kind === 'plugin-name' && token.part.known) {
					previewVersion++;
					const call = options.pluginCalls?.find(item => item.start_utf16 === token.from && item.end_utf16 === token.to);
					const entry = options.pluginEntries.find((entry) => entry.qualified_name === call?.qualified_name);
					if (entry) options.onPreview(options.previewForPlugin(entry, lang));
				} else if (token?.part.kind === 'saijiki' && token.part.categoryKey) {
					const category = SAIJIKI.find((entry) => entry.key === token.part.categoryKey);
					const index = saijikiWordsFor(token.part.categoryKey, lang === 'ja').findIndex((word) => word.toLowerCase() === token.part.text.toLowerCase());
					const categoryKey = token.part.categoryKey, canonical = category?.words[index] ?? token.part.text, word = token.part.text;
					const version = ++previewVersion;
					options.onPreview(options.previewForWord(categoryKey, canonical, word, lang));
					void loadSaijikiPreviews().then(() => { if (!destroyed && version === previewVersion) options.onPreview(options.previewForWord(categoryKey, canonical, word, lang)); });
				}
			}
		})
	] }) });
	view.contentDOM.addEventListener('compositionstart', beginComposition);
	view.contentDOM.addEventListener('compositionend', endComposition);
	watchNativeComposition();
	view.dispatch({ effects: rangeFocusChanged.of(view.hasFocus) });
	reportRanges();
	return {
		configure(next) {
			const previous = options;
			options = next;
			if (view && (previous.disabled !== next.disabled || !samePluginCalls(previous.pluginCalls, next.pluginCalls) || ((previous.pluginCalls?.length || next.pluginCalls?.length) && previous.pluginCallSource !== next.pluginCallSource)
				|| previous.label !== next.label || previous.placeholder !== next.placeholder || previous.lineNumbers !== next.lineNumbers)) view.dispatch({ effects: configuration.reconfigure(configurable()) });
			if(view && next.placement && previous.placement!==next.placement)
				view.dispatch({effects:placementChanged.of(next.placement)});
			if (view && next.rangeAnswer && previous.rangeAnswer !== next.rangeAnswer)
				view.dispatch({ effects: rangesChanged.of(next.rangeAnswer) });
		},
		setValue(next) {
			if (!view || view.state.doc.toString() === next) return;
			if (view.composing || view.state.field(rangeEditorState).composing) { pendingValue = next; return; }
			const tr = replaceDdlValue(view.state, next);
			if (tr) view.dispatch(tr);
		},
		followName(edit, source, result) {
			if (view) return applyRangeName(view, edit, source, result);
		},
		replaceValueWithHistory(next) {
			if (!view || view.composing) return;
			const tr = replaceDdlWithHistory(view.state, next);
			if (tr) { view.dispatch(tr); view.focus(); }
		},
		insertWord(word) {
			if (!view) return;
			const tr = insertDdlWord(view.state, word, options.cursorAtEnd === true && !cursorPlaced);
			if (tr) { view.dispatch(tr); view.focus(); }
		},
		focus() { view?.focus(); },
		highlightLines(lines) {
			if (!view) return;
			const shown = view.state.field(chunkLineState).lines;
			if (shown.length === lines.length && shown.every((line, index) => line === lines[index])) return;
			view.dispatch({ effects: chunkLinesChanged.of([...lines]) });
		},
		revealLine(line) {
			if (!view || line < 0 || line >= view.state.doc.lines) return;
			view.dispatch({ effects: EditorView.scrollIntoView(view.state.doc.line(line + 1).from, { y: 'start' }) });
		},
		destroy() {
			destroyed = true;
			if (compositionTimer !== null) clearTimeout(compositionTimer);
			nativeCompositionTarget?.removeEventListener('compositionstart', beginComposition);
			nativeCompositionTarget?.removeEventListener('compositionend', endComposition);
			view?.contentDOM.removeEventListener('compositionstart', beginComposition);
			view?.contentDOM.removeEventListener('compositionend', endComposition);
			view?.destroy(); view = null;
		}
	};
}
