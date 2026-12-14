import {placementChanged,placementField} from './placement-tags.ts';
import {ja} from '../../i18n/ja.ts';
import type {Placement} from './placement-states.ts';
import assert from 'node:assert/strict';
import test from 'node:test';
import { EditorSelection, EditorState, type TransactionSpec } from '@codemirror/state';
import { history, redo, undo } from '@codemirror/commands';
import { CompletionContext } from '@codemirror/autocomplete';
import { readFileSync } from 'node:fs';
import { readCompositionRanges, scanNumericRanges } from '../../composition-ranges.ts';
import { ddlPartClass, highlightDDL } from '../../highlight.ts';
import { ddlCompletions, ddlEditorModel, ddlSyntax, insertDdlWord, pluginHoverContent, pluginHoverElement, rangeFocusHandlers, replaceDdlValue } from './codemirror.ts';
import * as ddlControls from './codemirror.ts';
import { compositionChanged, openRangeAt, rangeEditorState, rangeFocusChanged } from './codemirror-ranges.ts';

const ranges = readCompositionRanges({ schema: 'inku.composition-ranges.v1', ranges: [
	{ key: 'left', words: { ja: '左上', en: 'top left' }, bounds: [[0, 1], [0, 1], [1, 3], [1, 3]], corner: false },
	{ key: 'right', words: { ja: '右下', en: 'bottom right' }, bounds: [[2, 3], [2, 3], [1, 1], [1, 1]], corner: false }
] });
const source = '  紙。\r\n［構図］右下（横2/3〜1、縦2/3〜1）に、赤い円。\n青い線。  ';
function editor(doc = source, disabled = false, table = ranges) {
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
	return openRangeAt(state, scanNumericRanges(state.doc.toString())[0].start)!.state;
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
	const english = 'A circle at [composition] the top left (horizontal 0-1/3, vertical 0–1/3).';
	assert.equal(displayed(editor(english)), 'A circle at the top left.');
	for (const doc of [
		'左上（横2/3〜1、縦2/3〜1）に、円。',
		'左上（横0.1〜0.4、縦0.2〜0.5）に、円。',
		'画面の横0.2〜0.5、縦0〜0.3の範囲に、円。'
	]) assert.equal(displayed(editor(doc)), doc);
	assert.equal(displayed(editor(source, false, [])), source, 'no invented core range table');
});

test('entering opens ordinary text; name follows on leaving, with source and undo preserved', () => {
	let state = open(editor());
	assert.equal(hidden(state).length, 0);
	state = changeBody(state, '横０-１／３、縦０－１／３');
	assert.match(state.doc.toString(), /右下（横０-１／３/);
	assert.deepEqual(state.field(rangeEditorState).preview?.bounds, [0, 0, 1 / 3, 1 / 3]);
	state = state.update({ selection: { anchor: state.doc.length } }).state;
	assert.equal(state.doc.toString(), '  紙。\r\n［構図］左上（横０-１／３、縦０－１／３）に、赤い円。\n青い線。  ');
	assert.equal(displayed(state), '  紙。\r\n左上に、赤い円。\n青い線。  ');
	assert.equal(undo({ state, dispatch: (tr) => state = tr.state }), true);
	assert.match(state.doc.toString(), /右下（横０-１／３/, 'undo restores the old name without immediately renaming it');
	assert.equal(undo({ state, dispatch: (tr) => state = tr.state }), true);
	assert.equal(state.doc.toString(), source, 'undo does not immediately rename the restored source');
	state = changeBody(open(state), '横0.1〜0.4、縦0.2〜0.5');
	state = state.update({ effects: rangeFocusChanged.of(false) }).state;
	assert.match(state.doc.toString(), /指定の範囲（横0.1/);
	assert.equal(hidden(state).length, 0, 'custom bounds remain visible after blur');
	const en = changeBody(open(editor('A circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).')), 'horizontal 0 to 1/3, vertical 0 to 1/3');
	assert.match(en.doc.toString(), /bottom right/);
	assert.match(en.update({ effects: rangeFocusChanged.of(false) }).newDoc.toString(), /top left/);
});

test('untouched ranges keep saved words and edited custom ranges follow names only on leaving', () => {
	for (const lang of ['ja', 'en'] as const) {
		const tableName = ranges[1].words[lang];
		const chosen = lang === 'ja' ? '指定の範囲' : 'chosen place';
		const customName = lang === 'ja' ? '月のあたり' : 'near the moon';
		const tableBody = lang === 'ja' ? '横0〜1/3、縦0〜1/3' : 'horizontal 0 to 1/3, vertical 0 to 1/3';
		const customBody = lang === 'ja' ? '横0〜0.5、縦0〜2/3' : 'horizontal 0 to 0.5, vertical 0 to 2/3';
		const text = (name: string, body: string) => lang === 'ja'
			? `［構図］${name}（${body}）に、赤い円。`
			: `A red circle at [composition] the ${name} (${body}).`;
		for (const body of [tableBody, customBody]) {
			const doc = text(tableName, body);
			const untouched = open(editor(doc)).update({ effects: rangeFocusChanged.of(false) }).state;
			assert.equal(untouched.doc.toString(), doc, 'opening and leaving alone must not rename a saved mismatch');
		}
		for (const openedName of [tableName, chosen, customName]) {
			let state = open(editor(text(openedName, customBody)));
			state = changeBody(state, tableBody);
			state = changeBody(state, customBody.replace('0.5', '0.4'));
			assert.equal(scanNumericRanges(state.doc.toString())[0].name, openedName, 'typing does not rename');
			state = state.update({ effects: rangeFocusChanged.of(false) }).state;
			const expected = openedName === customName ? customName : chosen;
			assert.equal(state.doc.toString(), text(expected, customBody.replace('0.5', '0.4')));
			assert.equal(hidden(state).length, 0, 'chosen and custom ranges stay unfolded');
			state = changeBody(open(state), tableBody);
			state = state.update({ effects: rangeFocusChanged.of(false) }).state;
			assert.equal(state.doc.toString(), text(ranges[0].words[lang], tableBody));
			assert.ok(hidden(state).length > 0, 'table names fold again after leaving');
		}
	}
});

test('numeric name following is cancelled by word edits and scheduled again by numeric edits', () => {
	for (const lang of ['ja', 'en'] as const) {
		const customName = lang === 'ja' ? '月のあたり' : 'near the moon';
		const leftBody = lang === 'ja' ? '横0〜1/3、縦0〜1/3' : 'horizontal 0 to 1/3, vertical 0 to 1/3';
		const rightBody = lang === 'ja' ? '横2/3〜1、縦2/3〜1' : 'horizontal 2/3 to 1, vertical 2/3 to 1';
		const text = (name: string, body: string) => lang === 'ja'
			? `［構図］${name}（${body}）に、赤い円。`
			: `A red circle at [composition] the ${name} (${body}).`;
		for (const leaveWithWordEdit of [false, true]) {
			let state = changeBody(open(editor(text(ranges[1].words[lang], rightBody))), leftBody);
			const range = state.field(rangeEditorState).active!;
			const start = range.nameStart + state.doc.sliceString(range.nameStart, range.nameEnd).lastIndexOf(range.name);
			state = state.update({ changes: { from: start, to: start + range.name.length, insert: customName },
				selection: { anchor: leaveWithWordEdit ? state.doc.length + customName.length - range.name.length : start + customName.length },
				userEvent: 'input' }).state;
			if (!leaveWithWordEdit) state = state.update({ effects: rangeFocusChanged.of(false) }).state;
			assert.equal(state.doc.toString(), text(customName, leftBody), 'user words cancel the queued table name');
			assert.equal(hidden(state).length, 0, 'custom words stay visible even when the numbers match the table');
			state = changeBody(open(state), rightBody);
			state = state.update({ effects: rangeFocusChanged.of(false) }).state;
			assert.equal(state.doc.toString(), text(ranges[1].words[lang], rightBody), 'later numeric edits schedule name following again');
			assert.ok(hidden(state).length > 0);
		}
	}
});

test('invalid and temporarily incomplete numbers keep the last valid frame until the edit is left', () => {
	let state = changeBody(open(editor()), '横0〜1/3、縦0〜1/3');
	const frame = state.field(rangeEditorState).preview!.bounds;
	for (const body of ['横1〜0、縦0〜1', 'typing']) {
		state = changeBody(state, body);
		assert.equal(state.field(rangeEditorState).invalid, true);
		assert.deepEqual(state.field(rangeEditorState).preview, { bounds: frame, invalid: true });
		assert.match(state.doc.toString(), new RegExp(body));
	}
	state = state.update({ selection: { anchor: state.doc.length } }).state;
	assert.equal(state.field(rangeEditorState).preview, null);
});

test('composition transactions defer folding and name changes through preedit and follow on leaving', () => {
	let state = open(editor());
	state = state.update({ effects: compositionChanged.of(true) }).state;
	const frame = state.field(rangeEditorState).preview;
	state = changeBody(state, '横0〜1/3、縦0〜1/3');
	state = state.update({ selection: { anchor: state.doc.length } }).state;
	assert.match(state.doc.toString(), /右下/);
	assert.equal(hidden(state).length, 0);
	assert.deepEqual(state.field(rangeEditorState).preview, frame);
	assert.equal(insertDdlWord(state, '青'), null, 'word insertion must not interrupt IME');
	state = state.update({ effects: compositionChanged.of(false) }).state;
	assert.match(state.doc.toString(), /左上/);
	assert.equal(state.field(rangeEditorState).composing, false);
	assert.ok(hidden(state).length > 0);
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
	assert.deepEqual(range.field(rangeEditorState).ranges[0].bounds, [[2n, 3n], [2n, 3n], [1n, 1n], [1n, 1n]]);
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
