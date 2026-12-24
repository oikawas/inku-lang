import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import ts from 'typescript';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const DIALOG = read('./ConfirmDialog.svelte');
const PAGE = read('../../routes/+page.svelte');

function scriptFunction(component: string, name: string): string {
	const start = component.indexOf('<script lang="ts">') + 18;
	const ast = ts.createSourceFile('component.ts', component.slice(start, component.indexOf('</script>', start)), ts.ScriptTarget.Latest, true);
	const fn = ast.statements.find((node) => ts.isFunctionDeclaration(node) && node.name?.text === name);
	assert.ok(fn, `no ${name}`);
	return fn.getText(ast);
}
async function load(source: string) {
	const code = ts.transpileModule(source, { compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext } }).outputText;
	return import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
}

test('Escape on a confirmation leaves what lies behind it open and keeps the question for its own answer', async () => {
	const { setup } = await load(`export function setup(initial, moving = false) {
		globalThis.Element ??= class Element {};
		let confirmAction = initial, saijikiOpen = true, userMenuOpen = true, catalogOpen = true;
		const document = { querySelector: () => null };
		const calls = [];
		const session = { profileOpen: true, closeProfile: () => calls.push('profile') };
		const settings = { opened: true, close: () => calls.push('settings') };
		const historyManager = { open: true }, grab = { open: moving };
		const cancelCatalogSelection = () => calls.push('catalog');
		const shouldIgnoreCanvasShortcut = () => false, handleCanvasKeydown = () => calls.push('canvas');
		${scriptFunction(PAGE, 'handleKeydown')}
		return { press: () => handleKeydown({ key: 'Escape', target: null, preventDefault: () => calls.push('taken') }), calls,
			state: () => ({ confirmAction, saijikiOpen, userMenuOpen, library: historyManager.open }) };
	}`);
	const question = { run() {}, cancelRun() {} };
	const asked = setup(question);
	asked.press();
	assert.deepEqual(asked.calls, []);
	assert.deepEqual(asked.state(), { confirmAction: question, saijikiOpen: true, userMenuOpen: true, library: true },
		'a question dropped without its cancelRun leaves a drawing waiting for good');
	const none = setup(null);
	none.press();
	assert.deepEqual(none.calls, ['profile', 'settings', 'catalog', 'canvas'], 'with nothing asked, Escape closes them as before');
	const moving = setup(null, true);
	moving.press();
	assert.equal(moving.calls[0], 'taken', 'a press that closed something here does not end the moving of things too');
});

test('a question that takes the place of another answers the first with a cancel', async () => {
	const { setup } = await load(`export function setup() {
		let confirmAction = null;
		${scriptFunction(PAGE, 'requestConfirmation')}
		${scriptFunction(PAGE, 'cancelConfirmation')}
		${scriptFunction(PAGE, 'runConfirmation')}
		return { requestConfirmation, cancelConfirmation, runConfirmation, action: () => confirmAction };
	}`);
	const page = setup();
	const calls: string[] = [];
	const ask = (name: string) => ({ heading: name, message: name, run: () => calls.push(`run ${name}`), cancelRun: () => calls.push(`cancel ${name}`) });
	page.requestConfirmation(ask('first'));
	page.requestConfirmation(ask('second'));
	assert.deepEqual(calls, ['cancel first']);
	assert.equal(page.action().heading, 'second');
	page.cancelConfirmation();
	page.cancelConfirmation();
	assert.deepEqual(calls, ['cancel first', 'cancel second']);
	page.requestConfirmation(ask('third'));
	page.runConfirmation();
	assert.deepEqual(calls.at(-1), 'run third');
	// Nothing in the page drops a question by itself: only the three answers do.
	assert.equal((PAGE.match(/confirmAction = null/g) ?? []).length, 3);
});

test('one question takes one answer, given after the window has closed', async () => {
	const { setup } = await load(`export function setup(action, calls) {
		const dialog = { open: true, close() { this.open = false; calls.push('close'); } };
		let answered = false;
		const onCancel = () => { calls.push('cancel'); action = null; }, onRun = () => { calls.push('run'); action = null; };
		${scriptFunction(DIALOG, 'answer')}
		${scriptFunction(DIALOG, 'dismiss')}
		return { answer, dismiss, onRun };
	}`);
	const cancelled: string[] = [];
	const first = setup({}, cancelled);
	first.dismiss();
	first.dismiss(); // the browser's close event, once the question is gone
	assert.deepEqual(cancelled, ['close', 'cancel']);
	const ran: string[] = [];
	const second = setup({}, ran);
	second.answer(second.onRun);
	second.dismiss();
	assert.deepEqual(ran, ['close', 'run']);
	const notice: string[] = [];
	setup({ hideCancel: true }, notice).dismiss();
	assert.deepEqual(notice, ['close', 'run'], 'a notice with one button has nothing to cancel');
});

test('the confirmation is a modal <dialog> over every other one, with a heading and the focus on Cancel', () => {
	assert.match(DIALOG, /<dialog/);
	assert.match(DIALOG, /dialog\.showModal\(\)/);
	assert.match(DIALOG, /oncancel=\{\(event\) => \{ event\.preventDefault\(\); dismiss\(\); \}\}/);
	assert.match(DIALOG, /<svelte:window onkeydowncapture=\{\(event\) => event\.stopPropagation\(\)\} \/>/);
	assert.match(DIALOG, /<h2 id="confirm-heading">\{action\.heading\}<\/h2>/);
	assert.match(DIALOG, /<button class="ghost-btn" bind:this=\{firstButton\}/);
	assert.match(DIALOG, /firstButton\?\.focus\(\)/);
});

test('no part of the page asks through the browser\'s own confirm window', () => {
	for (const path of ['./LineagePanel.svelte', './HistoryManager.svelte', '../features/settings/DatabaseAdministrationSettings.svelte', '../../routes/+page.svelte']) {
		assert.doesNotMatch(read(path), /(?<![\w.])(?:window\.)?confirm\(/, path);
	}
});

test('a drawing refused at the confirmation leaves the description window and its text', async () => {
	const { setup } = await load(`export function setup(answer) {
		let drawing = false, error = null, controller = null, closed = false;
		const mode = 'description', draft = 'text', node = {}, wildOverride = null, selectedModel = '', sketchMode = '';
		const trimBatchWhitespace = (value) => value, close = () => { closed = true; };
		const onDrawDescription = async () => answer, onDrawSketchGrain = onDrawDescription;
		${scriptFunction(read('./WorkEditDialog.svelte'), 'draw')}
		return { draw, state: () => ({ closed, drawing }) };
	}`);
	for (const answer of [false, true]) {
		const edit = setup(answer);
		await edit.draw();
		assert.deepEqual(edit.state(), { closed: answer, drawing: false });
	}
});

test('the second confirmation button closes and runs only its own action', async () => {
	assert.match(DIALOG, /<button class=\{action\.secondaryPlain \? 'confirm-btn' : 'paint-action'\} onclick=\{\(\) => answer\(onSecondary\)\}/);
	assert.match(PAGE, /onSecondary=\{runSecondaryConfirmation\}/);
	assert.match(DIALOG, /onclick=\{\(\) => answer\(onCancel\)\}/);
	assert.match(DIALOG, /onclick=\{\(\) => answer\(onRun\)\}/);

	const { setup } = await load(`export function setup(initial) {
		let confirmAction = initial;
		${scriptFunction(PAGE, 'runSecondaryConfirmation')}
		return { click: runSecondaryConfirmation, action: () => confirmAction };
	}`);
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
