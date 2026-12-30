import {placementChanged,placementField} from './placement-tags.ts';
import {ja} from '../../i18n/ja.ts';
import type {Placement} from './placement-states.ts';
import assert from 'node:assert/strict';
import test from 'node:test';
import { Compartment, EditorSelection, EditorState, type TransactionSpec } from '@codemirror/state';
import { history, redo, undo, undoDepth } from '@codemirror/commands';
import { CompletionContext } from '@codemirror/autocomplete';
import { readFileSync } from 'node:fs';
import { type CoreRange } from '../../composition-ranges.ts';
import { ddlPartClass, highlightDDL } from '../../highlight.ts';
import { ddlCompletions, ddlEditorModel, ddlSyntax, insertDdlWord, pluginHoverContent, pluginHoverElement, rangeFocusHandlers, replaceDdlValue } from './codemirror.ts';
import * as ddlControls from './codemirror.ts';
import { rangesChanged, compositionChanged, openRangeAt, rangeEditorState, rangeFocusChanged } from './codemirror-ranges.ts';

const source = '  紙。\r\n［構図］右下（横2/3〜1、縦2/3〜1）に、赤い円。\n青い線。  ';
function fixture(doc: string, marker: string, name: string, body: string): CoreRange {
	const span = (offset: number, end: number) => ({utf16_start: offset, utf16_end: end});
	const start = doc.indexOf(marker || name), end = doc.indexOf(body);
	return {index: 0, span: span(start, end + body.length + 1), marker_span: marker ? span(start, start + marker.length) : null,
		name_span: span(doc.indexOf(name), doc.indexOf(name) + name.length), body_span: span(end, end + body.length),
		valid: true, matches_name: true, overlay: {shape:'frame', x:2/3,y:2/3,x2:1,y2:1,cx:5/6,cy:5/6,width:1/3,height:1/3} };
}
const openedPhrase = source.slice(source.indexOf('［'), source.indexOf('）') + 1);
const row = fixture(source, '［構図］', '右下', '横2/3〜1、縦2/3〜1');
function editor(doc = source, disabled = false, table = doc === source ? [row] : []) {
	return EditorState.create({ doc, selection: { anchor: doc.length }, extensions: [ddlEditorModel(table, disabled), history()] });
}
function hidden(state: EditorState): [number, number][] {
	const replacements: [number, number][] = [];
	state.field(rangeEditorState).atomic.between(0, state.doc.length, (from, to) => replacements.push([from, to]));
	return replacements;
}
function displayed(state: EditorState): string {
	return hidden(state).reverse().reduce((text, [from, to]) => text.slice(0, from) + text.slice(to), state.doc.toString());
}
function open(state: EditorState): EditorState {
	return openRangeAt(state, state.field(rangeEditorState).ranges[0].start)!.state;
}
function changeBody(state: EditorState, body: string): EditorState {
	const range = state.field(rangeEditorState).active!;
	return state.update({ changes: { from: range.bodyStart, to: range.bodyEnd, insert: body },
		selection: { anchor: range.bodyStart + body.length }, userEvent: 'input' }).state;
}

test('the real replacement decorations fold exact named ranges and retain complete copy/save source', () => {
	const state = editor();
	assert.equal(displayed(state), '  紙。\r\n右下に、赤い円。\n青い線。  ');
	assert.equal(state.doc.toString(), source);
	const all = state.update({ selection: EditorSelection.range(0, state.doc.length) }).state;
	assert.equal(all.sliceDoc(all.selection.main.from, all.selection.main.to), source);
	assert.equal(hidden(all).length, 0, 'selecting the source unfolds it without deleting it');
	const english = 'A circle at the [composition] bottom right (horizontal 2/3-1, vertical 2/3-1).';
	const en = fixture(english, '[composition] ', 'bottom right', 'horizontal 2/3-1, vertical 2/3-1');
	assert.equal(displayed(editor(english,false,[en])), 'A circle at the bottom right.');
	assert.equal(displayed(editor(english,false,[{...en,matches_name:false}])), english);
	assert.equal(displayed(editor(source,false,[])),source);
});

test('leaving the marked English name passes the complete source to core', () => {
	const original = 'place one red circle at the [composition] bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).';
	const bounds = 'horizontal 2/3 to 1, vertical 2/3 to 1';
	const en = fixture(original, '[composition] ', 'bottom right', bounds);
	const state = open(editor(original, false, [en]));
	for (const body of ['horizontal 0 to 1/3, vertical 0 to 1/3', 'horizontal 0.2 to 0.4, vertical 0.2 to 0.4']) {
		const edit = changeBody(state, body).update({ effects: rangeFocusChanged.of(false) }).state;
		assert.deepEqual(edit.field(rangeEditorState).follow, {
			index: 0, openedPhrase: original.slice(original.indexOf('[composition]'), original.indexOf(')') + 1), source: original.replace(bounds, body),
			start: original.indexOf('[composition]'), end: original.replace(bounds, body).indexOf(')') + 1
		});
	}
});

test('a named range keeps its place colour even when its bounds disagree', () => {
	const p = {index:0, quoted:false, kind:'range', words:'右下', span:row.span, words_span:row.name_span,
		state:'unrecorded', flags:[], fold_from:null} as unknown as Placement;
	for (const matches_name of [true, false]) {
		const state = editor(source, false, []).update({
			effects: placementChanged.of({source, rows:[p], strings:ja, active:-1})
		}).state.update({effects:rangesChanged.of({source, rows:[{...row, matches_name}]})}).state;
		const place = state.field(ddlSyntax).tokens.find(t => t.part.text === '右下');
		assert.equal(place?.part.categoryKey, 'basho');
		assert.equal(hidden(state).length, matches_name ? 2 : 0);
	}
});

test('a delayed name change keeps focus outside and preserves subsequent typing and undo', () => {
	const typed = changeBody(open(editor()), '横0〜1/3、縦0〜1/3');
	let state = typed.update({effects:rangeFocusChanged.of(false)}).state;
	const edit = state.field(rangeEditorState).follow!;
	const suffix = '追加の文。';
	state = state.update({changes:{from:state.doc.length,insert:suffix}, selection:{anchor:state.doc.length + suffix.length}}).state;
	const text = state.doc.toString();
	const result = text.replace('右下','指定の範囲');
	const view = {get state(){return state;}, composing:false, dispatch(tr: import('@codemirror/state').Transaction){ state = tr.state; },
		focus(){assert.fail('must not refocus the editor');}};
	ddlControls.applyRangeName(view as never, edit, text, result);
	assert.equal(state.doc.toString(),result);
	assert.equal(state.selection.main.head,result.length);
	assert.equal(state.field(rangeEditorState).focused,false);
	assert.ok(undo({state,dispatch: tr => state = tr.state}));
	assert.equal(state.doc.toString(),text);
});

test('a delayed rename keeps the caret inside a reopened numeric range', () => {
	const body = '横0.1〜0.4、縦0.1〜0.4';
	const typed = changeBody(open(editor()), body);
	let state = typed.update({effects: rangeFocusChanged.of(false)}).state;
	const edit = state.field(rangeEditorState).follow!;
	const text = state.doc.toString();
	const result = text.replace('右下', '指定の範囲');
	const caret = (doc: string) => doc.indexOf('横0.1') + '横0.1'.length;
	state = state.update({
		effects: [rangesChanged.of({source:text, rows:[{...fixture(text, '［構図］', '右下', body), matches_name:false}]}),
			rangeFocusChanged.of(true)],
		selection: {anchor:caret(text)}
	}).state;
	assert.equal(state.field(rangeEditorState).active?.index, 0);
	const view = {get state(){return state;}, composing:false,
		dispatch(tr: import('@codemirror/state').Transaction){state = tr.state;}};
	ddlControls.applyRangeName(view as never, edit, text, result);
	assert.equal(state.selection.main.head, caret(result));
	assert.equal(state.field(rangeEditorState).active?.index, 0);
	state = state.update(state.replaceSelection('5')).state;
	assert.equal(state.doc.toString(), result.replace('横0.1', '横0.15'));
});

test('a delayed first rename keeps the second range open and rebases its move on the new name', () => {
	const original = '右下（横2/3〜1、縦2/3〜1）に赤い円を1個置く。\n左上（横0〜1/3、縦0〜1/3）に青い円を1個置く。';
	const left = '横0〜1/3、縦0〜1/3';
	const right = '横2/3〜1、縦0〜1/3';
	const custom = '横0.1〜0.4、縦0.1〜0.4';
	const rows = [fixture(original, '', '右下', '横2/3〜1、縦2/3〜1'), {...fixture(original, '', '左上', left), index:1}];
	let state = changeBody(open(editor(original, false, rows)), custom);
	state = openRangeAt(state, state.field(rangeEditorState).ranges[1].start)!.state;
	const first = state.field(rangeEditorState).follow!;
	const renamed = first.source.replace('右下', '指定の範囲');
	const view = {get state(){return state;}, composing:false,
		dispatch(tr: import('@codemirror/state').Transaction){state = tr.state;}};
	ddlControls.applyRangeName(view as never, first, first.source, renamed);
	assert.equal(state.field(rangeEditorState).active?.index, 1);
	state = changeBody(state, right).update({effects:rangeFocusChanged.of(false)}).state;
	const second = state.field(rangeEditorState).follow!;
	const text = renamed.replace(left, right);
	const answer = {source:text, rows:[fixture(text, '', '指定の範囲', custom),
		{...fixture(text, '', '左上', right), index:1, matches_name:false}]};
	const input = ddlControls.rangeMoveInput(second, text, answer);
	assert.deepEqual(input, {source:text, opened_source:renamed, index:1, operation:'move'});
	ddlControls.applyRangeName(view as never, second, text, text.replace('左上', '右上'));
	assert.equal(state.doc.toString(), renamed.replace('左上','右上').replace(left, right));
});

test('only a numeric edit asks core for a move on leaving the range', () => {
	const original = open(editor());
	const leave = (state:EditorState) => state.update({effects:rangeFocusChanged.of(false)}).state.field(rangeEditorState);
	const changed = changeBody(original, '横0〜1/3、縦0〜1/3');
	assert.deepEqual(leave(changed).follow,{source:changed.doc.toString(),openedPhrase,index:0,start:source.indexOf("［"),end:changed.doc.toString().indexOf("）")+1});
	const words = original.update({changes:{from:source.indexOf('右下'),to:source.indexOf('右下')+2,insert:'川辺'}}).state;
	assert.equal(leave(words).follow,undefined);
	assert.equal(leave(original).follow,undefined);
	assert.equal(leave(changeBody(open(editor(source,true)), '横0〜')).follow,undefined);
});

test('incomplete edits retain the last frame and reject stale replies', () => {
	const broken = changeBody(open(editor()), '横0〜');
	const state = broken.update({effects:rangesChanged.of({source, rows:[row]})}).state.field(rangeEditorState);
	assert.equal(state.invalid,true);
	assert.deepEqual(state.preview,{bounds:[2/3,2/3,1,1],invalid:true});
});

test('repairing a half-entered number keeps the original source and phrase index', () => {
	const broken = changeBody(open(editor()), '横0〜');
	const {bodyStart, bodyEnd} = broken.field(rangeEditorState).active!;
	const partial = {body_span:{utf16_start:bodyStart,utf16_end:bodyEnd},index:null,valid:false,matches_name:false,overlay:null};
	const reply = broken.update({effects:rangesChanged.of({source:broken.doc.toString(),rows:[partial]})}).state;
	assert.equal(reply.field(rangeEditorState).active?.index,0);
	const repaired = changeBody(reply, '横0〜1/3、縦0〜1/3');
	const leave = repaired.update({effects:rangeFocusChanged.of(false)}).state;
	assert.deepEqual(leave.field(rangeEditorState).follow,{source:repaired.doc.toString(),openedPhrase,index:0,start:source.indexOf("［"),end:repaired.doc.toString().indexOf("）")+1});
});

test('composition delays the core answer and move until preedit ends', () => {
	const typing = open(editor()).update({effects:compositionChanged.of(true)}).state;
	const changed = changeBody(typing, '横0〜1/3、縦0〜1/3');
	const blurred = changed.update({effects:rangeFocusChanged.of(false)}).state;
	assert.equal(blurred.field(rangeEditorState).follow,undefined);
	const done = blurred.update({effects:compositionChanged.of(false)}).state;
	assert.equal(done.field(rangeEditorState).follow?.openedPhrase,openedPhrase);
});

test('word insertion, read-only changes and external value synchronization use the actual document', () => {
	let state = editor('赤い円。');
	state = state.update({ selection: EditorSelection.range(0, 2) }).state;
	state = insertDdlWord(state, '青い')!.state;
	assert.equal(state.doc.toString(), '青い円。');
	assert.equal(state.selection.main.head, 2);
	const readonly = editor('保存した本文。', true);
	assert.equal(insertDdlWord(readonly, '削除'), null);
	assert.equal(readonly.update({ changes: { from: 0, to: readonly.doc.length, insert: '' } }).docChanged, false);
	const incoming = '別の本文。\r\n右下（横2/3〜1、縦2/3〜1）に、円。';
	const changed = replaceDdlValue(readonly, incoming)!.state;
	assert.equal(changed.doc.toString(), incoming);
	assert.equal(changed.readOnly, true);
	assert.equal(replaceDdlValue(changed, incoming), null, 'bind:value echo must not replace the document');
});

test('saijiki insertion separates ASCII words at the selection and is one undo step', () => {
	const cases: Array<[string, number, number, string, string, number]> = [
		['circle', 6, 6, 'watercolor', 'circle watercolor', 17],
		['a red circle', 6, 6, 'small', 'a red small circle', 11],
		['a circle', 2, 2, 'red', 'a red circle', 5],
		['circle, ', 8, 8, 'pen', 'circle, pen', 11],
		['円', 1, 1, '水彩', '円水彩', 3],
		['a,b', 1, 2, 'pen', 'a pen b', 5],
		['😀circle', 2, 2, 'red', '😀red circle', 5],
		['circle,', 7, 7, 'pen', 'circle, pen', 11],
		['a\ncircle', 2, 2, 'red', 'a\nred circle', 5]
	];
	for (const [source, from, to, word, expected, caret] of cases) {
		let state = editor(source).update({ selection: EditorSelection.range(from, to) }).state;
		state = insertDdlWord(state, word)!.state;
		assert.equal(state.doc.toString(), expected);
		assert.equal(state.selection.main.head, caret);
		assert.equal(undo({state, dispatch: tr => { state = tr.state; }}), true);
		assert.equal(state.doc.toString(), source);
	}
	let state = editor('circle');
	state = insertDdlWord(state, 'watercolor')!.state;
	state = insertDdlWord(state, 'pen')!.state;
	assert.equal(state.doc.toString(), 'circle watercolor pen');
	assert.equal(undo({state, dispatch: tr => { state = tr.state; }}), true);
	assert.equal(state.doc.toString(), 'circle watercolor');
});

test('editor decorations follow the core ranges and keep the palette', () => {
	const doc = '｛下草｝と、｛青葉｝、赤い円。';
	const calls = [{ start_byte: 0, end_byte: 12, start_utf16: 0, end_utf16: 4, text: '｛下草｝', spelling: 'braced' as const, status: 'resolved' }, { start_byte: 18, end_byte: 30, start_utf16: 6, end_utf16: 10, text: '｛青葉｝', spelling: 'braced' as const, status: 'plugin_not_installed' }];
	const state = EditorState.create({ doc, extensions: [ddlEditorModel([], false, () => false, { source: doc, calls })] });
	const syntax = state.field(ddlSyntax);
	assert.equal(syntax.tokens.map((token) => token.part.text).join(''), doc);
	const marks: string[] = [];
	syntax.decorations.between(0, state.doc.length, (_from, _to, decoration) => marks.push(decoration.spec.class));
	for (const token of syntax.tokens) {
		const cls = ddlPartClass(token.part);
		if (cls) { assert.ok(marks.includes(cls)); assert.ok(highlightDDL(doc, null, calls).includes(cls)); }
	}
	assert.ok(marks.includes('ddl-token ddl-token-unknown'));
});

test('hover shows the resolved preview or the diagnostic reason', () => {
	const entry = { qualified_name: 'Sky.Stars', surface_ja: ['星'], surface_en: ['stars'], note_ja: '星の note', note_en: 'star note' };
	const call = { start_byte: 0, end_byte: 9, start_utf16: 0, end_utf16: 3, text: '｛星｝', spelling: 'braced' as const, status: 'resolved', qualified_name: 'Sky.Stars' };
	const preview = () => ({ categoryKey: 'plugin', word: '｛星｝', canonicalWord: 'Sky.Stars', effect: '星の note', example: '｛星｝。', svg: '', image: '/preview.png' });
	assert.deepEqual(pluginHoverContent(call, [entry], 'ja', preview, () => 'disabled'), { text: '｛星｝\n星の note\n｛星｝。', image: '/preview.png' });
	assert.deepEqual(pluginHoverContent({ ...call, status: 'plugin_disabled' }, [entry], 'ja', preview, () => '有効にすると描けます。'), { text: '有効にすると描けます。' });
});

test('plugin hover places its multiline text above the picture in the tooltip frame', () => {
	class Element {
		className = ''; textContent: string | null = null; src = ''; alt = '';
		children: Element[] = [];
		readonly tag: string;
		constructor(tag: string) { this.tag = tag; }
		appendChild(child: Element) { this.children.push(child); }
	}
	const doc = { createElement: (tag: string) => new Element(tag) } as unknown as Document;
	const resolved = pluginHoverElement({ text: '｛若葉｝\nわかば\n情景の語\nnote\n｛若葉｝。', image: '/leaves.png' }, doc) as unknown as Element;
	assert.equal(resolved.className, 'cm-ddl-plugin-hover');
	assert.deepEqual(resolved.children.map(child => child.tag), ['div', 'img']);
	assert.equal(resolved.children[0].textContent, '｛若葉｝\nわかば\n情景の語\nnote\n｛若葉｝。');
	assert.equal(resolved.children[1].src, '/leaves.png');
	const reason = pluginHoverElement({ text: 'この Server にない名前です。' }, doc) as unknown as Element;
	assert.equal(reason.className, resolved.className);
	assert.deepEqual(reason.children.map(child => child.tag), ['div']);
	const css = readFileSync(new URL('../../components/DdlEditor.svelte', import.meta.url), 'utf8');
	assert.match(css, /\.cm-tooltip:has\(\.cm-ddl-plugin-hover\)[\s\S]*?var\(--tooltip-bg\)/);
	assert.match(css, /\.cm-ddl-plugin-hover-text\)[^{]*\{[^}]*white-space: pre-line/);
	assert.match(css, /\.cm-ddl-plugin-hover img\)[^{]*\{[^}]*display: block/);
});

test('cursor completions use the DDL language and canonical Macro names, and yield to numeric edits', async () => {
	let previews = 0;
	const source = ddlCompletions(() => ({ isJapanese: true,
		pluginEntries: [{ qualified_name: 'Nature.Grass', surface_ja: ['下草', '草'], surface_en: ['grass'], note_ja: '', note_en: '', word_kind: 'object' }],
		previewForWord: () => { previews++; throw new Error('previews must be lazy'); },
		previewForPlugin: () => { previews++; throw new Error('previews must be lazy'); }, onPreview() {} }));
	const en = editor('Draw a red circle.\n{草');
	const completions = await source(new CompletionContext(en, en.doc.length, true));
	assert.ok(completions?.options.some((word) => word.label === '{grass}'));
	const ja = editor('赤い円。\n{grass');
	const japanese = await source(new CompletionContext(ja, ja.doc.length, true));
	assert.ok(japanese?.options.some((word) => word.label === '｛下草｝'));
	const fullWidth = editor('Draw a red circle.\n｛草');
	const fullWidthOptions = await source(new CompletionContext(fullWidth, fullWidth.doc.length, true));
	assert.ok(fullWidthOptions?.options.some((word) => word.label === '{grass}'));
	const folded = editor('赤い円。\n｛ＧＲＡＳＳ');
	const foldedOptions = await source(new CompletionContext(folded, folded.doc.length, true));
	assert.ok(foldedOptions?.options.some((word) => word.label === '｛下草｝'));
	const existing = editor('赤い円。\n{grass}');
	const beforeClose = existing.doc.length - 1;
	const choices = await source(new CompletionContext(existing, beforeClose, true));
	const chosen = choices?.options.find(word => word.label === '｛下草｝');
	assert.equal(typeof chosen?.apply, 'function');
	let applied = existing;
	if (typeof chosen?.apply === 'function') chosen.apply({ state: existing, dispatch: tr => { applied = existing.update(tr).state; } } as never, chosen, choices!.from, beforeClose);
	assert.equal(applied.doc.toString(), '赤い円。\n｛下草｝');
	assert.equal(applied.selection.main.head, applied.doc.length);
	const numeric = open(editor());
	assert.equal(await source(new CompletionContext(numeric, numeric.selection.main.head, true)), null);
	assert.equal(await source(new CompletionContext(editor('', true), 0, true)), null);
	assert.equal(previews, 0);
});

test('discard edits restores exact source and range state as one undoable replacement', () => {
	const replace = Reflect.get(ddlControls, 'replaceDdlWithHistory') as (state: EditorState, value: string) => ReturnType<EditorState['update']> | null;
	assert.equal(typeof replace, 'function', 'discard needs a replacement that enters undo history');
	let state = editor('赤い円。');
	state = insertDdlWord(state, '青い線。')!.state;
	const draft = state.doc.toString();
	const saved = '  紙。\r\n右下（横2/3〜1、縦2/3〜1）に、円。  ';
	state = replace(state, saved)!.state;
	assert.equal(state.doc.toString(), saved);
	assert.equal(undo({ state, dispatch: (tr) => state = tr.state }), true);
	assert.equal(state.doc.toString(), draft, 'one undo restores the complete draft, including the latest typing');
	assert.equal(redo({ state, dispatch: (tr) => state = tr.state }), true);
	assert.equal(state.doc.toString(), saved);
	state = insertDdlWord(state, '線。')!.state;
	assert.equal(undo({ state, dispatch: (tr) => state = tr.state }), true);
	assert.equal(state.doc.toString(), saved, 'later typing does not merge with the discard');
	assert.equal(undo({ state, dispatch: (tr) => state = tr.state }), true);
	assert.equal(state.doc.toString(), draft);
	const broken = changeBody(open(editor()), '横0〜');
	assert.equal(broken.field(rangeEditorState).invalid, true);
	const restored = replace(broken, '保存した円。')!.state;
	assert.equal(restored.field(rangeEditorState).invalid, false, 'discard clears the old incomplete range');
	assert.equal(restored.field(rangeEditorState).preview, null);
	const range = replace(broken, saved)!.state;
	assert.equal(range.field(rangeEditorState).invalid, false);
	assert.deepEqual(range.field(rangeEditorState).ranges, []);
	assert.equal(replace(editor(saved), saved), null);
	assert.equal(replace(editor('下書き。', true), saved), null);
	assert.equal(replace(editor().update({ effects: compositionChanged.of(true) }).state, saved), null);
	const synced = replaceDdlValue(editor('元の本文。'), saved)!.state;
	assert.equal(undo({ state: synced, dispatch() {} }), false, 'external synchronization still creates no undo entry');
});

test('blur reaches the range state after the removal that caused it, and never a destroyed or refocused editor', async () => {
	// A focused editor removed with its closing dialog gets the blur inside the
	// Svelte block that removes it; the host's state must not be written there.
	let state = open(editor());
	const reported: boolean[] = [];
	const view = { dispatch(spec: TransactionSpec) {
		state = state.update(spec).state;
		reported.push(state.field(rangeEditorState).focused);
	} };
	let live = true, focuses = 0;
	const handlers = rangeFocusHandlers(() => live, () => focuses++);
	const event = {} as FocusEvent;
	handlers.focus(event, view);
	assert.deepEqual(reported, [true], 'focus reaches the range state at once');
	assert.equal(focuses, 1);
	handlers.blur(event, view);
	assert.deepEqual(reported, [true], 'no synchronous report from blur');
	await Promise.resolve();
	assert.deepEqual(reported, [true, false], 'the blur arrives one microtask later');
	assert.equal(state.field(rangeEditorState).active, null, 'leaving closes the open range as before');

	handlers.focus(event, view);
	handlers.blur(event, view);
	handlers.focus(event, view);
	await Promise.resolve();
	assert.deepEqual(reported, [true, false, true, true], 'a blur overtaken by focus does not unfocus the editor');

	handlers.blur(event, view);
	live = false;
	await Promise.resolve();
	assert.deepEqual(reported, [true, false, true, true], 'a destroyed editor takes no blur');
});

test('placement spans fold points and segments and keep quoted vocabulary plain', () => {
	for (const body of ['横0.1〜0.4、縦0.2〜0.5', '横0.3、縦0.5', '横0.2、縦0.3から横0.7、縦0.8まで']) {
		const doc = '「円の左」（' + body + '）に、赤い円を置く。';
		const end = doc.indexOf('）') + 1;
		const row = {
			index: 0,
			quoted: true,
			span: { utf16_start: 0, utf16_end: end },
			words_span: { utf16_start: 1, utf16_end: 4 },
			fold_from: 5,
			state: 'numbers_changed',
			flags: ['off_law']
		} as Placement;
		let state = editor(doc);
		state = state.update({
			effects: placementChanged.of({ source: doc, rows: [row], strings: ja, active: 0 })
		}).state;
		const field = state.field(placementField);
		assert.equal(field.decorations.size, 4);
		const typed = state.update({changes:{from:0,insert:'題。'}}).state.field(placementField);
		assert.equal(typed.decorations.size,4);
		assert.equal(typed.rows[0].fold_from,7);
		assert(!state.field(ddlSyntax).tokens.some((t) => t.from < 4 && t.to > 1 && t.part.kind === 'saijiki'));
		assert.equal(state.doc.toString(), doc);
		state = state.update({ effects: rangeFocusChanged.of(true), selection: { anchor: 2 } }).state;
		assert.equal(state.field(placementField).decorations.size, 3);
		state = state.update({ changes: { from: 0, insert: '\n' } }).state;
		assert.equal(state.field(placementField).decorations.size, 3);
		state = state.update({changes:{from:3,insert:'星'}}).state;
		assert.equal(state.field(placementField).decorations.size,0);
	}
});

function phraseEditor(initial: EditorState) {
	let state = initial;
	const view = {
		get state() { return state; }, composing: false, hasFocus: true, focus() {},
		dispatch(tr: import('@codemirror/state').Transaction) { state = tr.state; }
	} as unknown as import('@codemirror/view').EditorView;
	const handlers = ddlControls.phraseMouseHandlers(() => {});
	return (dataset: { ddlRange?: string; placement?: string }, pos: number, modifiers: MouseEventInit = {}, moves: [number, number][] = []) => {
		const target = { dataset, closest(selector: string) {
			return (selector === '[data-ddl-range]' ? dataset.ddlRange : dataset.placement) != null ? this : null;
		} };
		const event = { target, button: 0, detail: 1, clientX: 10, clientY: 10, ...modifiers, preventDefault() {} } as unknown as MouseEvent;
		if (!handlers.mousedown(event, view)) {
			// CodeMirror's default single click places the caret inside the words.
			state = state.update({ selection: { anchor: pos }, effects: rangeFocusChanged.of(true) }).state;
		}
		let release = event;
		for (const [dx, dy] of moves) {
			release = { ...event, clientX: event.clientX + dx, clientY: event.clientY + dy };
			handlers.mousemove(release);
		}
		handlers.click(release, view);
		return state;
	};
}

test('pressing the same range name folds and reopens it without editing', () => {
	const name = { ddlRange: String(row.span.utf16_start) };
	for (const disabled of [false, true]) {
		const click = phraseEditor(editor(source, disabled));
		const pos = row.name_span.utf16_start + 1;
		assert.equal(hidden(click(name, pos)).length, 0);
		const closed = click(name, pos);
		assert.equal(closed.selection.main.head, row.span.utf16_end);
		assert.equal(hidden(closed).length, 2);
		assert.equal(closed.doc.toString(), source);
		assert.equal(undoDepth(closed), 0);
		assert.equal(hidden(click(name, pos)).length, 0);
	}
});

test('pressing a different range opens only the new one', () => {
	const doc = '右下（横2/3〜1、縦2/3〜1）と左上（横0〜1/3、縦0〜1/3）。';
	const rows = [fixture(doc, '', '右下', '横2/3〜1、縦2/3〜1'), { ...fixture(doc, '', '左上', '横0〜1/3、縦0〜1/3'), index: 1 }];
	const click = phraseEditor(editor(doc, false, rows));
	assert.equal(click({ ddlRange: '0' }, 1).field(rangeEditorState).active?.index, 0);
	const next = click({ ddlRange: String(rows[1].span.utf16_start) }, rows[1].name_span.utf16_start + 1);
	assert.equal(next.field(rangeEditorState).active?.index, 1);
	assert.deepEqual(hidden(next), [[rows[0].name_span.utf16_end, rows[0].span.utf16_end]]);
});

function rangeLabel(state: EditorState) {
	let label: { ddlRange: string; pos: number } | undefined;
	state.field(rangeEditorState).decorations.between(0, state.doc.length, (from, to, mark) => {
		if (mark.spec.class === 'cm-ddl-range-name') {
			assert.equal(state.sliceDoc(from, to), '右下');
			label = { ddlRange: mark.spec.attributes['data-ddl-range'], pos: from + 1 };
		}
	});
	return label;
}

test('pressing the decorated name after a numeric edit follows once', () => {
	const body = '横0〜1/3、縦0〜1/3';
	const changed = changeBody(open(editor()), body);
	assert.ok(rangeLabel(changed));
	const doc = changed.doc.toString();
	const mismatch = { ...fixture(doc, '［構図］', '右下', body), matches_name: false };
	const checked = changed.update({ effects: rangesChanged.of({ source: doc, rows: [mismatch] }) }).state;
	const label = rangeLabel(checked);
	assert.ok(label);
	const closed = phraseEditor(checked)(label, label.pos);
	assert.equal(closed.selection.main.head, checked.field(rangeEditorState).active!.end);
	assert.equal(closed.field(rangeEditorState).follow?.openedPhrase, openedPhrase);
	assert.equal(closed.update({ effects: rangeFocusChanged.of(false) }).state.field(rangeEditorState).follow, undefined);
	const renamed = checked.update({ changes: { from: label.pos - 1, to: label.pos + 1, insert: '川辺' } }).state;
	assert.equal(rangeLabel(renamed), undefined);
	assert.equal(renamed.field(rangeEditorState).pendingName, false);
});

test('plugin reconfiguration preserves loaded ranges, focus and an unfinished numeric edit', () => {
	const doc = '｛落葉｝' + source;
	const calls = [{ start_byte: 0, end_byte: 12, start_utf16: 0, end_utf16: 4, text: '｛落葉｝', spelling: 'braced' as const, status: 'resolved' }];
	const config = new Compartment();
	const initial = EditorState.create({ doc, extensions: config.of(ddlEditorModel([])) });
	const loaded = initial.update({ effects: [
		rangeFocusChanged.of(false),
		rangesChanged.of({ source: doc, rows: [fixture(doc, '［構図］', '右下', '横2/3〜1、縦2/3〜1')] })
	] }).state;
	const refreshed = loaded.update({ effects: config.reconfigure(ddlEditorModel([], true, undefined, { source: doc, calls })) }).state;
	assert.equal(refreshed.readOnly, true);
	assert.deepEqual(refreshed.field(rangeEditorState).ranges, loaded.field(rangeEditorState).ranges);
	assert.equal(refreshed.field(rangeEditorState).focused, false);
	assert.equal(hidden(refreshed).length, 2);
	const editing = changeBody(open(loaded), '横0〜1/3、縦0〜1/3');
	const next = editing.update({ effects: config.reconfigure(ddlEditorModel([], false, undefined, { source: editing.doc.toString(), calls })) }).state;
	const ranges = next.field(rangeEditorState);
	assert.equal(ranges.focused, true);
	assert.equal(ranges.openedPhrase, openedPhrase);
	assert.equal(ranges.pendingName, true);
	assert.deepEqual(ranges.active, editing.field(rangeEditorState).active);
	assert.deepEqual(ranges.preview, editing.field(rangeEditorState).preview);
	assert.ok(rangeLabel(next));
});

test('quoted phrases open, fold, reopen and switch to another phrase', () => {
	const doc = '「左側」（1）と「右側」（2）。';
	const rows = [0, 8].map((start,index) => ({
		index, quoted: true, span: { utf16_start: start, utf16_end: start + 7 },
		words_span: { utf16_start: start + 1, utf16_end: start + 3 },
		fold_from: start + 4, state: 'placed', flags: []
	} as Placement));
	for (const disabled of [false,true]) {
		const click = phraseEditor(editor(doc, disabled).update({
			effects: [placementChanged.of({source: doc, rows, strings: ja, active: -1}), rangeFocusChanged.of(false)],
			selection: {anchor: 2}
		}).state);
		const first = { placement: '0' };
		assert.equal(click(first, 2).field(placementField).decorations.size, 3);
		const closed = click(first, 2);
		assert.equal(closed.selection.main.head, 7);
		assert.equal(closed.field(placementField).decorations.size, 4);
		assert.equal(closed.doc.toString(), doc);
		assert.equal(undoDepth(closed), 0);
		assert.equal(click(first, 2).field(placementField).decorations.size, 3);
		for (const modifier of [{ shiftKey: true }, { detail: 2 }, { button: 2 }]) {
			assert.equal(click(first, 2, modifier).selection.main.head, 2);
		}
		const next = click({ placement: '1' }, 10);
		assert.equal(next.selection.main.head, 10);
		assert.equal(next.field(placementField).decorations.size, 3);
	}
});

test('an open quote folds immediately within four pixels on each axis, but not after a larger move', () => {
	const doc = '「左側」（1）。';
	const row = {
		index: 0, quoted: true, span: { utf16_start: 0, utf16_end: 7 },
		words_span: { utf16_start: 1, utf16_end: 3 },
		fold_from: 4, state: 'placed', flags: []
	} as Placement;
	const opened = editor(doc).update({
		effects: placementChanged.of({ source: doc, rows: [row], strings: ja, active: -1 }),
		selection: { anchor: 2 }
	}).state;
	const press = (...moves: [number, number][]) =>
		phraseEditor(opened)({ placement: '0' }, 2, {}, moves).selection.main.head;
	assert.equal(press([4, -4]), 7);
	assert.equal(press([-4, 4]), 7);
	assert.equal(press([5, 0]), 2);
	assert.equal(press([0, -5]), 2);
	assert.equal(press([-5, 0], [0, 0]), 2);
});
