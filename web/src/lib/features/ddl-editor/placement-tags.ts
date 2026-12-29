import { StateEffect, StateField, type EditorState, type Range } from '@codemirror/state';
import { Decoration, EditorView, WidgetType } from '@codemirror/view';
import { placementWord, placementLabels, tagAction, type PlacementAction, type Placement } from './placement-states';
import type { LangPack } from '../../i18n/types';
import { rangeEditorState } from './codemirror-ranges';
export type PlacementTags = { source: string; rows: Placement[]; strings: LangPack; active: number; onAction?: (action:PlacementAction,index:number)=>void };
export const placementChanged = StateEffect.define<PlacementTags>();
class Tag extends WidgetType {
	label: string;
	index: number;
	click?:()=>void;
	constructor(label: string,index:number,click?:()=>void) {
		super();
		this.label = label;
		this.click=click;
		this.index=index;
	}
	eq(other: Tag) {
		return other.label === this.label && other.index===this.index && !!this.click===!!other.click;
	}
	toDOM() {
		const el = document.createElement(this.click?'button':'span');
		if(this.click){ el.setAttribute('type','button'); el.onclick=this.click; }
		el.className = 'cm-ddl-completion-tag';
		el.textContent = this.label;
		return el;
	}
}
export function placementOpen(state: EditorState, p: Placement) {
	return state.field(rangeEditorState).focused &&
		state.selection.ranges.some(r => r.to > p.span.utf16_start && r.from < p.span.utf16_end);
}

function tags(state: EditorState, data?: PlacementTags) {
	const ranges: Range<Decoration>[] = [];
	const rows = data?.source === state.doc.toString() ? data.rows : [];
	for (const p of rows) {
		const { utf16_start: a, utf16_end: b } = p.words_span;
		const end = p.span.utf16_end;
		if (a >= b || end > state.doc.length || !placementWord(p)) continue;
		ranges.push(
			Decoration.mark({
				class: (p.quoted ? 'cm-placement' : 'cm-placement-range') + (data?.active === p.index ? ' cm-placement-active' : ''),
				attributes: { 'data-placement': String(p.index) }
			}).range(a, b)
		);
		if (p.quoted && !placementOpen(state, p) && p.fold_from != null && p.fold_from < end) ranges.push(Decoration.replace({}).range(p.fold_from, end));
		if (data)
			for (const label of placementLabels(p, data.strings)) {
				const action=tagAction(label,data.strings);
				ranges.push(Decoration.widget({ widget: new Tag(label,p.index,action && data.onAction?()=>data.onAction?.(action,p.index):undefined), side: 1 }).range(end));
			}
	}
	return { data, rows, decorations: Decoration.set(ranges, true) };
}
export const placementField = StateField.define<ReturnType<typeof tags>>({
	create: (s) => tags(s),
	update(prev, tr) {
		for (const effect of tr.effects) if (effect.is(placementChanged) && effect.value.source === tr.state.doc.toString()) return tags(tr.state, effect.value);
		if(tr.docChanged && prev.data) {
			const rows = prev.rows.filter(p=>!tr.changes.touchesRange(p.span.utf16_start+1,p.span.utf16_end-1)).map(p=>{
				const map = (s:Placement['span'])=>({utf16_start:tr.changes.mapPos(s.utf16_start,1),utf16_end:tr.changes.mapPos(s.utf16_end,-1)});
				return {...p,span:map(p.span),words_span:map(p.words_span),fold_from:p.fold_from == null ? null : tr.changes.mapPos(p.fold_from)};
			});
			return tags(tr.state,{...prev.data,source:tr.state.doc.toString(),rows});
		}
		if (tr.selection || tr.startState.field(rangeEditorState).focused !== tr.state.field(rangeEditorState).focused)
			return tags(tr.state, prev.data);
		return prev;
	},
	provide: (field) => EditorView.decorations.from(field, (v) => v.decorations)
});
