import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { compileModule } from 'svelte/compiler';
import ts from 'typescript';

// The real modules, compiled, over a browser's storage held in memory.
const libRoot = new URL('../../', import.meta.url);
const client = import.meta.resolve('svelte/internal/client');
registerHooks({
	resolve(specifier, context, nextResolve) {
		if (!specifier.startsWith('$lib/')) return nextResolve(specifier, context);
		const file = new URL(`${specifier.slice(5)}.ts`, libRoot);
		return nextResolve((existsSync(file) ? file : new URL(`${specifier.slice(5)}/index.ts`, libRoot)).href, context);
	},
	load(url, context, nextLoad) {
		if (!url.endsWith('.svelte.ts')) return nextLoad(url, context);
		const javascript = ts.transpileModule(readFileSync(fileURLToPath(url), 'utf8'),
			{ compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext } }).outputText;
		const source = compileModule(javascript, { filename: 'module.svelte.js', generate: 'client' }).js.code
			.replace(/(['"])svelte\/internal\/client\1/g, JSON.stringify(client));
		return { format: 'module', source, shortCircuit: true };
	},
});

const entries = new Map<string, string>();
const everything = () => JSON.stringify([...entries]);
Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: {
	getItem: (key: string) => entries.get(key) ?? null,
	setItem: (key: string, value: string) => { entries.set(key, value); },
	removeItem: (key: string) => { entries.delete(key); },
} });
const handles = new Map<string, unknown>();
/** As much of IndexedDB as one store of handles needs. */
Object.defineProperty(globalThis, 'indexedDB', { configurable: true, value: { open: () => {
	const request: Record<string, unknown> = { result: { close() {}, transaction: () => {
		const transaction: Record<string, unknown> = {};
		const answer = (result: unknown) => {
			const done: Record<string, unknown> = { result };
			queueMicrotask(() => { (done.onsuccess as () => void)?.(); queueMicrotask(() => (transaction.oncomplete as () => void)?.()); });
			return done;
		};
		transaction.objectStore = () => ({ get: (key: string) => answer(handles.get(key)), put: (value: unknown, key: string) => answer(handles.set(key, value)),
			delete: (key: string) => answer(handles.delete(key)) });
		return transaction;
	} } };
	queueMicrotask(() => (request.onsuccess as () => void)());
	return request;
} } });

const { batchFailureReportStore: reports } = await import('../batch/failure-report.svelte.ts');
const { BatchState } = await import('../batch/state.svelte.ts');
const { ImageFolderBatch } = await import('../batch/image-folder.svelte.ts');
const { downloadFolderSettings: folder } = await import('../export/download-folder.svelte.ts');
const { exportSettings } = await import('../export/settings.svelte.ts');

const conditions = { stage1Model: null, stage2Model: null, catalogId: null, catalogMode: null, sketchGrain: null, canvasAspectId: null, wild: null };
const report = (text: string) => ({ success: 0, total: 1, failures: [{ line: 1, input: text, message: '失敗' }],
	retry: { prompt: text, runId: `run-${text}`, conditions, failedLines: [1], pendingLines: [1] } });

test('a batch failure report is read by its own account only, and the shared one by nobody', () => {
	entries.clear();
	entries.set('inku-batch-failure-report', JSON.stringify(report('誰かの秘密')));
	reports.load();
	assert.equal(reports.report, null);
	assert.doesNotMatch(everything(), /誰かの秘密/);

	reports.setOwner('alice');
	assert.equal(reports.report, null);
	reports.set(report('月の夜') as never);
	reports.setOwner(null);
	assert.equal(reports.report, null, 'gone from the page with its author');
	reports.set(report('持ち主なし') as never);
	assert.equal(reports.report, null);
	assert.doesNotMatch(everything(), /持ち主なし/);
	reports.setOwner('bob');
	assert.equal(reports.report, null);
	reports.set(null);
	reports.setOwner('alice');
	assert.deepEqual(JSON.parse(JSON.stringify(reports.report)), report('月の夜'), 'whole, so that the failed lines can be painted again');
});

test('a batch cut by its session leaves the report of its own account, and touches no other', async () => {
	entries.clear();
	reports.setOwner('alice');
	let user: string | null = 'alice', reached = () => {};
	const second = new Promise<void>((resolve) => { reached = resolve; });
	const batch = new BatchState({ apiFetch: async () => new Response('', { status: 404 }), signedIn: () => user !== null, paintable: Boolean,
		setFailureReport: reports.set, getFailureReport: () => reports.report, warn: () => {} } as never);
	batch.input = '一行目\n二行目';
	const run = batch.run({ canvasAspectId: 'square', maxRetries: 0, onLatestResult() {}, refreshAfterServerSave: async () => {}, refreshAfterRun: async () => {},
		paintLine: (_text: string, options: { batchLineNumber: number; signal: AbortSignal }) => options.batchLineNumber === 1 ? Promise.reject(new Error('失敗'))
			: new Promise((_resolve, reject) => { options.signal.addEventListener('abort', () => reject(new Error('stopped'))); reached(); }) } as never);
	await second;
	user = null;
	batch.forget();
	reports.setOwner(null);
	user = 'bob';
	reports.setOwner('bob');
	reports.set(report('ボブの行') as never);
	await run;
	assert.equal(reports.report?.failures[0].input, 'ボブの行');
	assert.equal(batch.interrupted, false);
	reports.setOwner('alice');
	assert.equal(reports.report?.retry?.prompt, undefined);
	assert.equal(reports.report?.failures[0].input, '一行目');
	assert.deepEqual(reports.report?.retry?.pendingLines, [1, 2]);
	reports.setOwner(null);
});

test('picture folders are per account; an older one goes to the account whose run it was', async () => {
	entries.clear();
	const old = (name: string, batchRunId?: string) => ({ name, total: 2, done: [`${name}/1.jpg|1|1`], failures: [], updatedAt: 1, batchRunId });
	entries.set('inku.batch.imageFolders.v1', JSON.stringify([old('家族', 'run-a'), old('旅', 'run-b'), old('不明')]));
	const batch = new ImageFolderBatch();
	assert.deepEqual(batch.visibleHistory, []);
	batch.setOwner('alice');
	assert.deepEqual(batch.visibleHistory, []);
	await batch.takeUnowned(async () => new Set(['run-a']));
	assert.deepEqual(batch.visibleHistory.map((item) => item.name), ['家族']);
	batch.setOwner(null);
	assert.deepEqual(batch.visibleHistory, []);
	batch.setOwner('bob');
	await batch.takeUnowned(async () => new Set(['run-b']));
	assert.deepEqual(batch.visibleHistory.map((item) => item.name), ['旅']);
	assert.deepEqual(JSON.parse(entries.get('inku.batch.imageFolders.v1')!).map((item: { name: string }) => item.name), ['不明'],
		'what nobody can be shown to own is neither shown nor thrown away');
	batch.setOwner('alice');
	assert.deepEqual(batch.visibleHistory[0].done, ['家族/1.jpg|1|1']);
});

test('the export folder is per account, also when the session ends before the choice is saved', async () => {
	const named = (name: string) => ({ name }) as FileSystemDirectoryHandle;
	let pick = async () => named('A');
	Object.defineProperty(globalThis, 'window', { configurable: true, value: { showDirectoryPicker: () => pick() } });
	try {
		handles.set('download-directory', named('誰かの'));
		const user = (id: string) => ({ id, download_folder_enabled: true, download_folder_name: null });
		const held = async () => (await folder.currentHandle())?.handle?.name ?? null;
		folder.applyUser(user('alice'));
		assert.equal(await held(), null, 'the shared folder is nobody\'s');
		await folder.choose();
		folder.applyUser(null);
		await folder.refresh();
		assert.deepEqual([folder.hasHandle, await held()], [false, null]);
		folder.applyUser(user('bob'));
		assert.equal(await held(), null);

		folder.applyUser(user('alice'));
		const before = await folder.currentHandle();
		pick = async () => { folder.applyUser(null); folder.applyUser(user('bob')); return named('B'); };
		await folder.choose();
		assert.equal(await held(), null, 'not the folder of the one who signed in meanwhile');
		await folder.putHandleBack(before);
		folder.applyUser(user('alice'));
		assert.equal(await held(), 'A');
		assert.equal(handles.has('download-directory'), false);
	} finally {
		folder.applyUser(null);
		Reflect.deleteProperty(globalThis, 'window');
	}
});

test('the name written into exports is per account, and the switches beside it are the browser\'s', () => {
	entries.clear();
	entries.set('inku-watermark-export-settings', JSON.stringify({ enabled: true, visible: true, author: '誰か' }));
	exportSettings.load();
	exportSettings.markLoaded();
	exportSettings.setOwner('alice');
	assert.equal(exportSettings.watermark.author, '');
	exportSettings.watermark = { ...exportSettings.watermark, author: 'アリス' };
	exportSettings.persist();
	exportSettings.setOwner('bob');
	exportSettings.persist();
	assert.deepEqual([exportSettings.watermark.author, exportSettings.watermark.visible], ['', true]);
	exportSettings.setOwner(null);
	exportSettings.persist();
	assert.equal(exportSettings.watermark.author, '');
	exportSettings.setOwner('alice');
	assert.equal(exportSettings.watermark.author, 'アリス');
	exportSettings.setOwner(null);
});
