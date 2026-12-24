import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import { scoreVersionDisplay } from './score-version.ts';

const HERE = dirname(fileURLToPath(import.meta.url));
const read = (path: string): string => {
	try { return readFileSync(join(HERE, path), 'utf8'); }
	catch { return ''; }
};

test('Score version distinguishes the current core from the actual saved work', () => {
	assert.equal(scoreVersionDisplay({ version: '0.9.0' }, 'not recorded'), '0.9.0');
	assert.equal(scoreVersionDisplay({}, 'not recorded'), 'not recorded');
	assert.equal(scoreVersionDisplay(null, 'not recorded'), '-');
	const view = read('./CanvasGenerationInfo.svelte');
	assert.match(view, /statusHistoryItem \? statusHistoryItem\.score : result\?\.score/);
	assert.match(view, /provenanceLabelDdlSpec[\s\S]*provenanceLabelTransformLayer[\s\S]*provenanceLabelScoreVersion[\s\S]*provenanceLabelRenderEngine/);
	const page = read('../../../routes/+page.svelte');
	assert.match(page, /data\.score_version/);
	assert.match(page, /provenanceLabelDdlSpec[\s\S]*provenanceLabelTransformLayer[\s\S]*provenanceLabelScoreVersion[\s\S]*provenanceLabelRenderEngine[\s\S]*provenanceLabelBindingProtocol/);
	assert.match(page, /currentScoreVersion \?\? t\(\)\.historyVersionNotRecorded/);
});

test('T-334: generation information has one feature-local focused view', () => {
	const view = read('./CanvasGenerationInfo.svelte');
	const panel = read('../../components/CanvasPanel.svelte');

	assert.match(view, /<aside[\s\S]*class="generation-info"/);
	assert.match(view, /<OutputTabsContent/);
	assert.match(view, /detailSketchState/);
	assert.match(view, /class="generation-details"/);
	assert.match(view, /\.generation-info \{/);

	assert.match(panel, /import CanvasGenerationInfo from '\$lib\/features\/canvas\/CanvasGenerationInfo\.svelte'/);
	assert.match(panel, /<CanvasGenerationInfo/);
	assert.doesNotMatch(panel, /<aside[\s\S]{0,300}class="generation-info"/);
	assert.doesNotMatch(panel, /const detailSketchState/);
	assert.doesNotMatch(panel, /\.generation-details \{/);
});

test('T-335/T-337: CanvasPanel keeps coordination and lends shared derivations', () => {
	const view = read('./CanvasGenerationInfo.svelte');
	const panel = read('../../components/CanvasPanel.svelte');

	for (const owner of [
		'generationInfoOpen',
		'generationInfoTab',
		'closeGenerationInfo',
		'openGenerationInfo',
		'drawerScrollMemory',
		'drawerScroller'
	]) {
		assert.match(panel, new RegExp(`\\b${owner}\\b`), `${owner} left CanvasPanel`);
	}
	assert.match(panel, /const detailSvgWeight = \$derived/);
	assert.match(panel, /detailSvgWeight=\{detailSvgWeight\}/);
	assert.match(panel, /bind:drawerEl=\{generationInfoEl\}/);
	assert.match(panel, /bind:detailsScrollEl/);
	assert.match(panel, /bind:tabsScrollEl/);
	assert.match(view, /bind:this=\{drawerEl\}/);
	assert.match(view, /bind:this=\{detailsScrollEl\}/);
	assert.match(view, /bind:scrollEl=\{tabsScrollEl\}/);
	assert.equal((view.match(/<OutputTabsContent/g) ?? []).length, 1);
	assert.doesNotMatch(panel, /<OutputTabsContent/);
});

test('the prompt tab shows the catalog choice for a description and a picture its own three', () => {
	const view = read('./CanvasGenerationInfo.svelte');
	const tabs = read('../../components/OutputTabsContent.svelte');

	// A work from a picture chose its catalog from the picture, never from a description.
	assert.match(view, /imageWork=\{!!detailImageRecord\}/);
	assert.match(view, /catalogChosen=\{!detailImageRecord && \(statusHistoryItem\?\.catalog_mode \?\? result\?\.catalog_mode\) === 'auto'\}/);
	assert.match(tabs, /\{#if catalogChosen \|\| catalogSystem\}/);
	assert.match(tabs, /imageSent = \$derived\(imageWork \|\| /);
});

test('generation info no longer shows the interpretation seed', () => {
	// It named a reinterpretation removed 2026-10-14 and never reached Stage 1;
	// the author stopped showing it (2026-10-26). The API still returns older works' values.
	const view = read('./CanvasGenerationInfo.svelte');
	assert.doesNotMatch(view, /interpretation_seed|Interpretation seed|解釈 seed/);
});

test('T-338: the focused view is typed and owns no route or session state', () => {
	const view = read('./CanvasGenerationInfo.svelte');

	assert.match(view, /type Props = \{/);
	assert.doesNotMatch(view, /\bany\b/);
	assert.doesNotMatch(view, /\$state\(/);
	assert.doesNotMatch(view, /apiFetch|createContext|setContext|getContext/);
	assert.doesNotMatch(view, /CanvasPanel|\+page/);
});
