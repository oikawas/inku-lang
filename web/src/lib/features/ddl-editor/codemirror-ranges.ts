import { Annotation, EditorSelection, EditorState, Facet, StateEffect, StateField, type Extension, type SelectionRange, type Transaction } from '@codemirror/state';
import { Decoration, EditorView, type DecorationSet } from '@codemirror/view';
import { editorRange, type CoreRange, type NumericRange, type RangePreview } from '../../composition-ranges';

export type RangeAnswer = { source: string; rows: CoreRange[] };
export const rangesChanged = StateEffect.define<RangeAnswer>();
export type RangeEdit = { source: string; openedPhrase: string; index: number; start: number; end: number };
export const compositionGuard = Facet.define<() => boolean, () => boolean>({ combine: (values) => values[0] ?? (() => false) });
export const compositionChanged = StateEffect.define<boolean>();
export const rangeFocusChanged = StateEffect.define<boolean>();
export const hoveredRange = StateEffect.define<number | null>();
export const externalDdlValue = Annotation.define<boolean>();

export type RangeEditorStatus = { preview: RangePreview | null; invalid: boolean; composing: boolean };
export type RangeEditorState = RangeEditorStatus & {
	ranges: NumericRange[];
	active: NumericRange | null;
	pendingName: boolean;
	openedPhrase: string;
	follow?: RangeEdit;
	deferred?: RangeAnswer;
	hover: number | null;
	focused: boolean;
	decorations: DecorationSet;
	atomic: DecorationSet;
};

function contains(range: NumericRange, selection: SelectionRange): boolean {
	return selection.empty
		? selection.head > range.start && selection.head < range.end
		: selection.from < range.end && selection.to > range.start;
}

function mappedRange(range: NumericRange, tr: Transaction): NumericRange {
	const map = (position: number, side = 1) => tr.changes.mapPos(position, side);
	return { ...range, start: map(range.start, -1), end: map(range.end), nameStart: map(range.nameStart, -1), nameEnd: map(range.nameEnd),
		marker: range.marker && { utf16_start: map(range.marker.utf16_start, -1), utf16_end: map(range.marker.utf16_end) },
		bodyStart: map(range.bodyStart, -1), bodyEnd: map(range.bodyEnd) };
}

function isComposing(tr: Transaction, previous: RangeEditorState): boolean {
	let composing = previous.composing;
	for (const effect of tr.effects) if (effect.is(compositionChanged)) composing = effect.value;
	return composing || tr.startState.facet(compositionGuard)();
}

function pendingNameAfter(previous: RangeEditorState, tr: Transaction): boolean {
	if (!previous.active || tr.annotation(externalDdlValue) || tr.isUserEvent('input.discard') || tr.isUserEvent('undo') || tr.isUserEvent('redo')) return false;
	if (!tr.docChanged || tr.startState.doc.eq(tr.newDoc)) return previous.pendingName;
	const range = previous.active;
	let wordsEdited = false;
	let numbersEdited = false;
	tr.changes.iterChangedRanges((from, to) => {
		const touches = (start: number, end: number, includeEnd = false) => from === to
			? from >= start && (from < end || (includeEnd && from === end))
			: from < end && to > start;
		wordsEdited ||= touches(range.nameStart, range.nameEnd);
		numbersEdited ||= touches(range.bodyStart, range.bodyEnd, true);
	});
	return wordsEdited ? false : previous.pendingName || numbersEdited;
}

function decorationsFor(ranges: NumericRange[], state: EditorState, focused: boolean, pending: NumericRange | null): { decorations: DecorationSet; atomic: DecorationSet } {
	const visible = [];
	const hidden = [];
	for (const range of ranges) {
		// Keep the name clickable until leaving the edited numbers triggers the rename.
		if (!range.named || range.nameEnd <= range.nameStart || (!range.matches && range !== pending)) continue;
		visible.push(Decoration.mark({ class: 'cm-ddl-range-name', attributes: { 'data-ddl-range': String(range.start) } }).range(range.nameStart, range.nameEnd));
		if (focused && state.selection.ranges.some((selection) => contains(range, selection))) continue;
		hidden.push(Decoration.replace({}).range(range.nameEnd, range.end));
		if (range.marker) hidden.push(Decoration.replace({}).range(range.marker.utf16_start, range.marker.utf16_end));
	}
	return { decorations: Decoration.set([...visible, ...hidden], true), atomic: Decoration.set(hidden, true) };
}

function derive(state: EditorState, ranges: NumericRange[], previous: RangeEditorState | null, focused: boolean, hover: number | null): RangeEditorState {
	const active = focused ? ranges.find((range) => contains(range, state.selection.main)) ?? null : null;
	const pendingName = !!active && !!previous && previous.active?.start === active.start && previous.pendingName;
	const shown = active ?? ranges.find((range) => range.start === hover) ?? null;
	let preview: RangePreview | null = null;
	if (shown?.bounds) preview = { bounds: shown.bounds, invalid: false };
	else if (shown && previous?.active?.start === shown.start && previous.preview) preview = { ...previous.preview, invalid: true };
	const openedPhrase = !active ? '' : previous?.active?.start === active.start
		? previous.openedPhrase : state.sliceDoc(active.start, active.end);
	return { ranges, active, openedPhrase, pendingName, hover, focused, preview, invalid: ranges.some((range) => range.bounds === null), composing: false,
		...decorationsFor(ranges, state, focused, pendingName ? active : null) };
}

/** Document ranges are cached; cursor movement only changes their decorations. */
export const rangeEditorState = StateField.define<RangeEditorState>({
	create(state) { return derive(state, [], null, true, null); },
	update(previous, tr) {
		let focused = previous.focused;
		let hover = previous.hover === null ? null : tr.changes.mapPos(previous.hover, -1);
		for (const effect of tr.effects) {
			if (effect.is(rangeFocusChanged)) focused = effect.value;
			if (effect.is(hoveredRange)) hover = effect.value;
		}
		const reset = tr.annotation(externalDdlValue) || tr.isUserEvent('input.discard') || tr.isUserEvent('undo') || tr.isUserEvent('redo');
		const pendingName = pendingNameAfter(previous, tr);
		const active = previous.active ? mappedRange(previous.active, tr) : null;
		let answer = previous.deferred;
		for (const effect of tr.effects) if (effect.is(rangesChanged)) answer = effect.value;
		if (answer && answer.source !== tr.newDoc.toString()) answer = undefined;
		const mapped = reset ? [] : previous.ranges.flatMap((range) => {
			const next = mappedRange(range, tr);
			if (next.end <= next.start) return [];
			if (!tr.docChanged || !tr.changes.touchesRange(range.start, range.end)) return [next];
			return range.start === previous.active?.start ? [{ ...next, matches: false, bounds: null }] : [];
		});
		if (isComposing(tr, previous) && !reset) {
			return { ...previous, focused, hover, pendingName, composing: true, deferred: answer,
				ranges: mapped, active, follow: undefined,
				decorations: previous.decorations.map(tr.changes), atomic: previous.atomic.map(tr.changes) };
		}
		const ranges = answer ? answer.rows.map(editorRange) : mapped;
		// A partial answer may contain only a body span. Keep the original
		// phrase identity while editing it so the final move uses the source
		// from before the first keystroke.
		if (active && !reset && focused && contains(active, tr.newSelection.main) &&
			!ranges.some(r => r.start === active.start && r.index === active.index)) {
			const partial = ranges.findIndex(r => r.index === null && !r.bounds &&
				r.bodyStart >= active.start && r.bodyStart < active.end);
			const incomplete = { ...active, matches: false, bounds: null };
			if (partial < 0) ranges.push(incomplete);
			else ranges[partial] = incomplete;
		}
		const next = derive(tr.state, ranges, reset ? null : { ...previous, active, pendingName }, focused, reset ? null : hover);
		if (active && pendingName && active.index !== null && !tr.startState.readOnly && next.active?.start !== active.start) {
			next.follow = { source: tr.newDoc.toString(), openedPhrase: previous.openedPhrase, index: active.index, start: active.start, end: active.end };
		}
		return next;
	},
	provide: (field) => [EditorView.decorations.from(field, (value) => value.decorations),
		EditorView.atomicRanges.of((view) => view.state.field(field).atomic)]
});

export function numericRangeEditing(initial: readonly CoreRange[], composing: () => boolean = () => false): Extension {
	// A fresh .init() resets the field when the editor reconfigures its plugins.
	// Live editors start empty and receive their ranges through rangesChanged.
	const field = initial.length
		? rangeEditorState.init(state => derive(state, initial.map(editorRange), null, true, null))
		: rangeEditorState;
	return [compositionGuard.of(composing), field];
}

/** Clicking the place opens its ordinary source text, not another input. */
export function openRangeAt(state: EditorState, start: number): ReturnType<EditorState['update']> | null {
	const range = state.field(rangeEditorState).ranges.find((range) => range.start === start);
	return range ? state.update({ selection: EditorSelection.cursor(range.bodyStart), effects: rangeFocusChanged.of(true), scrollIntoView: true }) : null;
}
