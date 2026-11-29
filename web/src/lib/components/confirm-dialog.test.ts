import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import ts from 'typescript';

test('the second confirmation button closes and runs only its own action', async () => {
	const dialog = readFileSync(new URL('./ConfirmDialog.svelte', import.meta.url), 'utf8');
	const page = readFileSync(new URL('../../routes/+page.svelte', import.meta.url), 'utf8');
	assert.match(dialog, /<button class="paint-action" onclick=\{onSecondary\}/);
	assert.match(page, /onSecondary=\{runSecondaryConfirmation\}/);
	assert.match(dialog, /<button class="ghost-btn" onclick=\{onCancel\}/);
	assert.match(dialog, /onclick=\{onRun\}/);

	const start = page.indexOf('<script lang="ts">') + 18;
	const script = page.slice(start, page.indexOf('</script>', start));
	const ast = ts.createSourceFile('page.ts', script, ts.ScriptTarget.Latest, true);
	const fn = ast.statements.find((node) =>
		ts.isFunctionDeclaration(node) && node.name?.text === 'runSecondaryConfirmation');
	assert.ok(fn);
	const source = `export function setup(initial) {
		let confirmAction = initial;
		${fn.getText(ast)}
		return { click: runSecondaryConfirmation, action: () => confirmAction };
	}`;
	const code = ts.transpileModule(source, { compilerOptions: {
		target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext,
	} }).outputText;
	const { setup } = await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
	const calls: string[] = [];
	let resolved: string | null = null;
	const confirmation = setup({
		run: () => calls.push('primary'),
		cancelRun: () => { calls.push('cancel'); resolved = null; },
		secondaryRun: () => {
			calls.push('secondary');
			assert.equal(confirmation.action(), null, 'the window closes before the action');
			resolved = 'stretch';
		},
	});
	confirmation.click();
	assert.deepEqual(calls, ['secondary']);
	assert.equal(resolved, 'stretch');
	assert.equal(confirmation.action(), null);
});
