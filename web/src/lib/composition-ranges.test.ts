import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { compile, compileModule } from 'svelte/compiler';
import { render } from 'svelte/server';
import ts from 'typescript';
import { highlightDDL } from './highlight.ts';

test('core name spans restore the place colour outside quotes', () => {
	const names = [{ utf16_start: 0, utf16_end: '上の3分の2'.length }];
	assert.match(highlightDDL('上の3分の2（横0〜1、縦0〜2/3）に、円。', null, [], [], names), /ddl-token-place">上の3分の2<\/span>/);
});

function dataModule(code: string): string { return 'data:text/javascript;base64,' + Buffer.from(code).toString('base64'); }
function runeModule(path: string, mode: 'client' | 'server'): string {
	const source = ts.transpileModule(readFileSync(new URL(path, import.meta.url), 'utf8'), { compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext } }).outputText;
	return dataModule(compileModule(source, { filename: path.replace(/\.ts$/, '.js'), generate: mode }).js.code
		.replace(/(['"])(svelte\/internal\/(?:client|server))\1/g, (_, _quote, name) => JSON.stringify(import.meta.resolve(name)))
		.replaceAll("'./composition-ranges'", JSON.stringify(new URL('./composition-ranges.ts', import.meta.url).href))
		.replaceAll("'./ja'", JSON.stringify(new URL('./i18n/ja.ts', import.meta.url).href))
		.replaceAll("'./en'", JSON.stringify(new URL('./i18n/en.ts', import.meta.url).href)));
}

test('the actual viewer SSR uses the common editor and keeps its full-source draw guards', async () => {
	const aliases: Record<string, string> = {
		'$lib/features/ddl-editor/placements.svelte': runeModule('./features/ddl-editor/placements.svelte.ts','server'),
		'$lib/features/ddl-editor/placement-states':new URL('./features/ddl-editor/placement-states.ts',import.meta.url).href,
		'$lib/composition-ranges': new URL('./composition-ranges.ts', import.meta.url).href,
		'$lib/ddl-source': new URL('./ddl-source.ts', import.meta.url).href,
		'$lib/instructionLang': new URL('./instructionLang.ts', import.meta.url).href,
		'$lib/plugin-names': new URL('./plugin-names.ts', import.meta.url).href,
		'$lib/saijiki': new URL('./saijiki.ts', import.meta.url).href,
		'$lib/saijiki-preview-loader': new URL('./saijiki-preview-loader.ts', import.meta.url).href,
		'$lib/features/ddl-editor/codemirror': new URL('./features/ddl-editor/codemirror.ts', import.meta.url).href,
		'$lib/features/ddl-editor/completion-range-states': new URL('./features/ddl-editor/completion-range-states.ts', import.meta.url).href,
		'$lib/features/ddl-editor/plugin-calls': new URL('./features/ddl-editor/plugin-calls.ts', import.meta.url).href,
		'$lib/i18n/index.svelte': runeModule('./i18n/index.svelte.ts', 'server')
	};
	function component(path: string): string {
		let code = compile(readFileSync(new URL(path, import.meta.url), 'utf8'), { generate: 'server', filename: path }).js.code;
		code = code.replace(/(['"])(svelte(?:\/[^'"]*)?)\1/g, (_, _quote, name) => JSON.stringify(import.meta.resolve(name)));
		for (const [name, target] of Object.entries(aliases)) code = code.replaceAll(`'${name}'`, JSON.stringify(target));
		return dataModule(code);
	}
	aliases['$lib/actions/snapToDevicePixel'] = new URL('./actions/snapToDevicePixel.ts', import.meta.url).href;
	aliases['$lib/icons/inkuIconShapes'] = new URL('./icons/inkuIconShapes.ts', import.meta.url).href;
	aliases['$lib/icons/saijikiCategoryIcons'] = new URL('./icons/saijikiCategoryIcons.ts', import.meta.url).href;
	aliases['$lib/tooltipLayer'] = new URL('./tooltipLayer.ts', import.meta.url).href;
	aliases['./InkuIcon.svelte'] = component('./components/InkuIcon.svelte');
	aliases['./Tooltip.svelte'] = component('./components/Tooltip.svelte');
	aliases['./SaijikiInline.svelte'] = component('./components/SaijikiInline.svelte');
	aliases['./RunStatus.svelte'] = dataModule('export default function RunStatus() {}');
	for(const name of ['features/pipeline/api','features/pipeline/controller','features/pipeline/stop-notice','apiError']) aliases['$lib/'+name]=new URL('./'+name+'.ts',import.meta.url).href;
	aliases['./DdlEditor.svelte'] = component('./components/DdlEditor.svelte');
	const Viewer = (await import(component('./components/DdlViewer.svelte'))).default;
	const ddl = '  紙。\r\n右下（横2/3〜1、縦2/3〜1）に、赤い円。  ';
	const props = { ddl, label: 'DDL', onPaint() {}, onEdit() {}, previewForWord() {}, previewForPlugin() {} };
	const box = render(Viewer, { props }).body;
	assert.match(box, /class="ddl-editor[^"]*\bcompact\b/);
	assert.match(box, /class="ddl-editor-frame[^"]*\breadonly\b/);
	assert.doesNotMatch(box, /ddl-editor-toolbar|ddl-editor-vocabulary|ddl-editor-guide/);
	assert.match(box, /指示書エディタ/);
	assert.match(box, /指示書から描画/);
	assert.doesNotMatch(box, /↺/);
	// The icons beside the words are decorative, and the words stay.
	assert.match(box, /<svg class="inku-icon[^"]*"[^>]*viewBox="0 0 16 16"[^>]*aria-hidden="true" focusable="false"/);
	const source = readFileSync(new URL('./components/DdlViewer.svelte', import.meta.url), 'utf8');
	assert.match(source, /value=\{ddl\}/, 'CodeMirror gets the complete source, even with an empty range table');
	assert.doesNotMatch(source, /RangeDdlBody|highlightDDL/);
	const editable = render(Viewer, { props: { ...props, onDdlChange() {} } }).body;
	assert.doesNotMatch(editable, /ddl-editor-frame[^"]*\breadonly\b/);
	assert.equal(ddl, '  紙。\r\n右下（横2/3〜1、縦2/3〜1）に、赤い円。  ');
	// Range validity arrives asynchronously from the placement API.
	assert.match(source, /readyToDraw/);
	assert.doesNotMatch(source, /scanNumericRanges/);
	const empty = render(Viewer, { props: { ...props, ddl: ' \r\n' } }).body;
	assert.match(empty, /<button[^>]*disabled[^>]*>(?:<svg[\s\S]*?<\/svg>(?:<!---->)*)?[^<]*指示書から描画/);
});

test('the existing replay action reserves one drawing before awaiting its saved parent', async () => {
	const source = readFileSync(new URL('./features/work/state.svelte.ts', import.meta.url), 'utf8');
	const ast = ts.createSourceFile('state.svelte.ts', source, ts.ScriptTarget.Latest, true);
	const functions: string[] = [];
	function visit(node: ts.Node) {
		if (ts.isFunctionDeclaration(node) && ['replay', 'replayOnce'].includes(node.name?.text ?? '')) functions.push(node.getText(ast));
		ts.forEachChild(node, visit);
	}
	visit(ast);
	assert.equal(functions.length, 2);
	// Execute the real action functions with the parent lookup held pending.
	const harness = `export function setup(ensureVisibleLineageParentId, authorDdl) {
		let replayStarting = false, ddl = 'edited numeric DDL', ddlGeneratedBaseline = 'saved DDL', reloading = false;
		let reloadError, pendingCanvasAspectDerivation = null, lineageDetached = false;
		let displayedHistoryItem = { lineage_node_id: 'parent' }, result = null, pipelineView = null, input = 'source';
		let replayAbortController, replayStopRequested, elapsedStage1Ms, elapsedStage2Ms, elapsedTotalMs;
		let unsavedDdl = null;
		const imageBeforeReviewDdl = () => null, keepPicturedWork = () => () => {};
		let tokensInStage1, tokensOutStage1, tokensInStage2, tokensOutStage2, stageLabel;
		const hasDdlBody = () => true, submitWouldRefine = () => false, resetTargetScopedState = () => {};
		const currentRefineParent = () => null, confirmFallbackRefine = async () => true;
		const effectiveCanvasAspectId = () => 'square', startTimer = () => {}, stopTimer = () => {};
		const currentOptions = () => ({ wild: 'off' }), wildOverride = (enabled) => ({ wild: enabled });
		// A DDL without a ratio to go by is drawn without the fit question (DDL 26).
		const readDeclaredCanvasRatio = async () => null, canvasRatioOfAspect = () => null;
		const apiFetch = async () => ({}), getLang = () => 'en', describeApiError = () => '';
		const instructionLangOf = (lang) => lang, resolveInstructionLang = (_ddl, lang) => lang;
		const chooseCanvasFit = async () => 'stretch', drawFittedSavedWork = async () => {};
		const deps = { history: () => ({ clearSelection() {} }) }, t = () => ({ stageStructuring: () => '' });
		${functions.join('\n')}
		return replay;
	}`;
	const code = ts.transpileModule(harness, { compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext } }).outputText;
	const { setup } = await import(dataModule(code));
	let release!: () => void;
	const parent = new Promise<void>((resolve) => release = resolve);
	const drawings: { ddl: string; kind: string }[] = [];
	const replay = setup(() => parent, async (ddl: string, options: { derivationKind: string }) => { drawings.push({ ddl, kind: options.derivationKind }); return {}; });
	const first = replay();
	await replay();
	assert.equal(drawings.length, 0);
	release();
	await first;
	assert.deepEqual(drawings, [{ ddl: 'edited numeric DDL', kind: 'ddl_edit' }]);
});
