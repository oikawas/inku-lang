import { StateEffect, StateField, type EditorState, type Range } from '@codemirror/state';
import { Decoration, EditorView, WidgetType } from '@codemirror/view';
import { placementLabels, type Placement } from './placement-states';
import type { LangPack } from '../../i18n/types';
import { rangeEditorState } from './codemirror-ranges';
export type PlacementTags = { source: string; rows: Placement[]; strings: LangPack; active: number };
export const placementChanged = StateEffect.define<PlacementTags>();
class Tag extends WidgetType {
	label: string;
	constructor(label: string) {
		super();
		this.label = label;
	}
	eq(other: Tag) {
		return other.label === this.label;
	}
	toDOM() {
		const el = document.createElement('span');
		el.className = 'cm-ddl-completion-tag';
		el.textContent = this.label;
		return el;
	}
}
function tags(state: EditorState, data?: PlacementTags) {
	const ranges: Range<Decoration>[] = [];
	const rows = data?.source === state.doc.toString() ? data.rows : [];
	for (const p of rows) {
		const { utf16_start: a, utf16_end: b } = p.words_span;
		const end = p.span.utf16_end;
		if (a >= b || end > state.doc.length || !p.quoted) continue;
		ranges.push(
			Decoration.mark({
				class: 'cm-placement' + (data?.active === p.index ? ' cm-placement-active' : ''),
				attributes: { 'data-placement': String(p.index) }
			}).range(a, b)
		);
		const editing =
			state.field(rangeEditorState).focused &&
			state.selection.ranges.some((r) => r.to > p.span.utf16_start && r.from < end);
		if (!editing && p.fold_from < end) ranges.push(Decoration.replace({}).range(p.fold_from, end));
		if (data)
			for (const label of placementLabels(p, data.strings)) {
				ranges.push(Decoration.widget({ widget: new Tag(label), side: 1 }).range(end));
			}
	}
	return { data, rows, decorations: Decoration.set(ranges, true) };
}
export const placementField = StateField.define<ReturnType<typeof tags>>({
	create: (s) => tags(s),
	update(prev, tr) {
		for (const effect of tr.effects) if (effect.is(placementChanged)) return tags(tr.state, effect.value);
		if (tr.docChanged) return tags(tr.state);
		if (tr.selection || tr.startState.field(rangeEditorState).focused !== tr.state.field(rangeEditorState).focused)
			return tags(tr.state, prev.data);
		return prev;
	},
	provide: (field) => EditorView.decorations.from(field, (v) => v.decorations)
});
