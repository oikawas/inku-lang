import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import ts from 'typescript';
import { normalizeBatchLineBreaks } from '../features/batch/batch-lines.ts';

const panel = readFileSync(new URL('./BatchPanel.svelte', import.meta.url), 'utf8');
const start = panel.indexOf('<script lang="ts">') + 18;
const script = panel.slice(start, panel.indexOf('</script>', start));
const ast = ts.createSourceFile('BatchPanel.ts', script, ts.ScriptTarget.Latest, true);

function actualFunction(name: string): string {
	const fn = ast.statements.find((node) => ts.isFunctionDeclaration(node) && node.name?.text === name);
	assert.ok(fn, `BatchPanel has no ${name}`);
	return fn.getText(ast);
}

async function setup(replaces = true) {
	const source = `export function make(normalizeBatchLineBreaks) {
		let batchInput = '', selectedHistoryPrompt = '', historyMenuOpen = true;
		let batchRunning = false, batchResuming = false;
		const onReplaceBatchText = async (text) => { if (${replaces}) batchInput = text; return ${replaces}; };
		${actualFunction('handleBatchInput')}
		${actualFunction('restoreHistoryPrompt')}
		return { handleBatchInput, restoreHistoryPrompt, input: () => batchInput,
			selection: () => selectedHistoryPrompt, menuOpen: () => historyMenuOpen };
	}`;
	const code = ts.transpileModule(source, { compilerOptions: {
		target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext,
	} }).outputText;
	const module = await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
	return module.make(normalizeBatchLineBreaks);
}

test('typing or pasting converts separators and keeps the selection', async () => {
	assert.match(panel, /<textarea\s+class="batch-ta"[\s\S]*?oninput=\{handleBatchInput\}/);
	const state = await setup();
	let selection: unknown[] = [];
	const textarea = { value: '雪\u0085海\u2028山\u2029空', selectionStart: 2, selectionEnd: 6,
		selectionDirection: 'backward',
		setSelectionRange: (...args: unknown[]) => { selection = args; } };
	state.handleBatchInput({ currentTarget: textarea });
	assert.equal(textarea.value, '雪\n海\n山\n空');
	assert.equal(state.input(), textarea.value);
	assert.deepEqual(selection, [2, 6, 'backward']);

	textarea.value = 'a\r\nb';
	textarea.selectionStart = 3;
	textarea.selectionEnd = 4;
	state.handleBatchInput({ currentTarget: textarea });
	assert.equal(state.input(), 'a\nb');
	assert.deepEqual(selection, [2, 3, 'backward']);
});

test('restoring history normalizes breaks without changing the selected entry', async () => {
	const state = await setup();
	await state.restoreHistoryPrompt('雪\u0085海\u2028山\u2029空\r\n雲');
	assert.equal(state.input(), '雪\n海\n山\n空\n雲');
	assert.equal(state.selection(), '雪\u0085海\u2028山\u2029空\r\n雲');
	assert.equal(state.menuOpen(), false);
	// Declined, to keep what is being written: neither the box nor the choice moves.
	const kept = await setup(false);
	await kept.restoreHistoryPrompt('雪');
	assert.equal(kept.input(), '');
	assert.equal(kept.selection(), '');
});
