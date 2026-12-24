import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';

const HERE = dirname(fileURLToPath(import.meta.url));
const read = (path: string): string => {
	try { return readFileSync(join(HERE, path), 'utf8'); }
	catch { return ''; }
};

test('T-1001/T-1002: refinement shell composes capability-local views', () => {
	const shell = read('./CanvasRefinementWorkspace.svelte');
	const adjust = read('./RefinementAdjustView.svelte');
	const color = read('./RefinementColorCatalogView.svelte');
	const grid = read('./RefinementCandidateGrid.svelte');
	const models = read('./RefinementModelCompareView.svelte');
	const styles = read('./refinement-workspace.css');
	const panel = read('../../components/CanvasPanel.svelte');

	assert.match(shell, /import RefinementAdjustView/);
	assert.match(shell, /import RefinementModelCompareView/);
	assert.match(shell, /<RefinementAdjustView/);
	assert.match(shell, /<RefinementModelCompareView/);
	assert.match(shell, /<RefinementColorCatalogView/);
	assert.doesNotMatch(shell, /RefinementLanguageCompareView|language/);
	assert.match(adjust, /class="refine-panel columns"/);
	assert.match(adjust, /<RefinementCandidateGrid/);
	assert.match(color, /<RefinementCandidateGrid/);
	assert.match(grid, /class="variation-grid"/);
	assert.match(adjust, /placeholder=\{refinementSession\.status \? null : undefined\}/);
	assert.match(grid, /\{:else if placeholder !== null\}\s*<div class="variation-grid-placeholder"/);
	assert.doesNotMatch(adjust, /ModelCardPicker|WildToggle/);
	// Each picked model draws both stages; there is no mode that fixes one.
	// Its drawings are options kept with "+", as in the color change.
	assert.match(models, /class="model-choice-grid"/);
	assert.match(models, /<RefinementCandidateGrid/);
	assert.doesNotMatch(models, /compare-mode-tabs|stage1_fixed|stage2_fixed/);
	assert.match(styles, /Fit candidates into the remaining height/);
	assert.doesNotMatch(styles, /:global\(/, 'external CSS must use standard selectors');

	assert.match(panel, /import CanvasRefinementWorkspace from '\$lib\/features\/canvas\/CanvasRefinementWorkspace\.svelte'/);
	assert.match(panel, /<CanvasRefinementWorkspace/);
	assert.doesNotMatch(panel, /class="refine-shell"/);
});

test('T-346: CanvasPanel keeps refinement view coordination and local choices', () => {
	const view = read('./CanvasRefinementWorkspace.svelte');
	const panel = read('../../components/CanvasPanel.svelte');

	for (const owner of [
		'refineView',
		'refineModalOpen',
		'openLineageRefinement',
		'closeRefineModal',
		'artworkUrl'
	]) {
		assert.match(panel, new RegExp(`\\b${owner}\\b`), `${owner} left CanvasPanel`);
	}
	// The drawing parameters are gone with the touch and the reading they drew
	// (removed 2026-10-14), so there is no kind left to remember or restore.
	assert.doesNotMatch(panel, /REFINE_KIND_KEY|\brefineKind\b|touchSeedText/);
	assert.match(panel, /if \(refineModalOpen\) requestCloseRefineModal\(\)/);
	assert.match(panel, /view=\{refineView\}/);
	assert.match(panel, /onClose=\{requestCloseRefineModal\}/);
	assert.doesNotMatch(view, /\$state\(|localStorage|onMount|URL\.createObjectURL/);
});

test('T-1002/T-1005: focused refinement views reuse typed owners without cross-view capabilities', () => {
	const shell = read('./CanvasRefinementWorkspace.svelte');
	const adjust = read('./RefinementAdjustView.svelte');
	const models = read('./RefinementModelCompareView.svelte');
	const color = read('./RefinementColorCatalogView.svelte');
	const grid = read('./RefinementCandidateGrid.svelte');
	const session = read('./refinement-session.svelte.ts');

	assert.match(session, /type RefinementView = 'compare' \| 'color' \| 'layout'/);
	assert.match(shell, /view: RefinementView/);
	assert.match(shell, /onClose: \(\) => void/);
	assert.match(adjust, /refinementSession: RefinementSession/);
	assert.doesNotMatch(adjust, /onSetRefineKind|touchSeedText|'touch'/);
	// The view draws layout options only: no reading, no held reading.
	assert.doesNotMatch(adjust, /canvasVaryInterpretation|readingHeld|layoutOnly/);
	assert.doesNotMatch(adjust, /modelInspection/);
	assert.match(models, /modelInspection: ModelInspection/);
	assert.doesNotMatch(models, /onGenerateVariationCandidates|touchSeedText|LANGUAGE_COMBOS/);
	for (const source of [shell, adjust, models, color, grid]) {
		assert.doesNotMatch(source, /\bany\b|apiFetch|CanvasPanel|\+page|createContext|setContext|getContext/);
		assert.doesNotMatch(source, /\$state\(|localStorage|onMount|URL\.createObjectURL/);
	}
});

test('I-528: language comparison has no Canvas or Lineage entry point', () => {
	const shell = read('./CanvasRefinementWorkspace.svelte');
	const panel = read('../../components/CanvasPanel.svelte');
	const lineage = read('../../components/LineagePanel.svelte');

	for (const source of [shell, panel, lineage]) {
		assert.doesNotMatch(source, /RefinementLanguageCompareView|Change languages|使用言語変更/);
	}
	assert.doesNotMatch(shell, /'language'/);
	assert.doesNotMatch(panel, /'language'/);
	assert.doesNotMatch(lineage, /'language'/);
});

test('drawing or unsaved options hide × and all close routes share the guard', () => {
	const shell = read('./CanvasRefinementWorkspace.svelte');
	const header = shell.slice(shell.indexOf('<div class="refine-modal-header">'), shell.indexOf('</div>', shell.indexOf('<div class="refine-modal-header">')));
	// the × is drawn by the btn-close icon (2026-12-07-extra-v4)
	assert.match(header, /\{#if !refinementSession\.closeBlocked\}\s*<button[^>]*onclick=\{onClose\}><InkuIcon name="btn-close" \/><\/button>\s*\{\/if\}/);
	assert.match(shell, /class="refine-modal-backdrop"[^>]*onclick=\{onClose\}/);
	const panel = read('../../components/CanvasPanel.svelte');
	assert.match(panel, /onClose=\{requestCloseRefineModal\}/);
	assert.match(panel, /if \(refineModalOpen\) requestCloseRefineModal\(\)/);
	assert.match(panel, /requestRefinementClose\(refinementSession,[\s\S]*?refineCloseWhileDrawing[\s\S]*?refineCloseNeedsDecision/);
	assert.match(panel, /onbeforeunload=\{[\s\S]*?if \(refinementSession\.closeBlocked\) event\.preventDefault\(\)/);
	assert.match(read('../../i18n/ja.ts'), /描いている間は閉じられません。停止してから閉じてください。/);
	assert.match(read('../../i18n/en.ts'), /The options are still being drawn\. Stop them before closing\./);
	const grid = read('./RefinementCandidateGrid.svelte');
	assert.match(grid, /onclick=\{onDiscardAndClose\}/);
	assert.match(grid, /onclick=\{onSaveAndClose\}/);
});

test('2026-11-13: option cards name their composition and a pressed option sits beside the target', () => {
	const grid = read('./RefinementCandidateGrid.svelte');
	const form = read('./RefinementCompositionView.svelte');
	const panel = read('../../components/CanvasPanel.svelte');
	assert.match(grid, /candidateComposition\(/);
	// The color, ground, touch and placement views pass no composition: their options keep the parent's record.
	assert.match(grid, /const named = \$derived\(!!target\?\.composition\)/);
	for (const view of ['./RefinementColorCatalogView.svelte', './RefinementToolView.svelte', './RefinementGroundView.svelte', './RefinementAdjustView.svelte']) {
		assert.match(read(view), /composition: null/, view);
	}
	assert.match(grid, /<CompositionChips \{summary\} target=/);
	assert.match(grid, /class="cand-thesis"/);
	assert.match(grid, /class="compare-grid"/);
	assert.match(grid, /refinementSession\.previewId/);
	assert.match(form, /class="target-now"/);
	assert.match(form, /<CompositionFigure figure=\{form\.id\}/);
	assert.match(panel, /targetComposition=\{statusComposition\}/);
});

test('step 2: "Change the composition and laws" chooses the form or the main law, and says what stays', () => {
	const view = read('./RefinementCompositionView.svelte');
	// Buttons, not a pull-down, for what to change.
	assert.match(view, /class="segmented what-tabs"/);
	assert.doesNotMatch(view, /<select/);
	assert.match(view, /<CompositionFigure figure=\{law\.code\}/);
	assert.match(view, /mainLawFamilies\(isJapanese\)/);
	// What stays and the draw buttons sit outside the scrolled part.
	assert.ok(view.indexOf('class="refine-target-scroll"') > 0);
	assert.ok(view.indexOf('class="refine-target-draw"') > view.indexOf('class="refine-target-scroll"'));
	assert.ok(view.indexOf('class="keeps"') > view.indexOf('class="refine-target-draw"'));
	assert.ok(view.indexOf('refine-paint-actions') > view.indexOf('class="keeps"'));
	assert.match(read('./CanvasRefinementWorkspace.svelte'), /t\(\)\.workActionComposition :/);
});

test('every refinement keeps its draw buttons outside the part that scrolls (2026-12-24)', () => {
	for (const name of ['Tool', 'Adjust', 'ColorCatalog', 'Ground']) {
		const view = read(`./Refinement${name}View.svelte`);
		assert.match(view, /class="refine-panel columns"/, name);
		// The scrolled part is closed before the buttons: they are its sibling.
		const between = view.slice(view.indexOf('class="refine-target-scroll"'), view.indexOf('class="refine-actions refine-paint-actions"'));
		const opened = (between.match(/<div\b/g) ?? []).length - 1, closed = (between.match(/<\/div>/g) ?? []).length;
		assert.equal(closed - opened, 1, name);
	}
	// The model screen scrolls as a whole; its buttons and its stop stay at the top.
	const models = read('./RefinementModelCompareView.svelte');
	const top = models.slice(models.indexOf('class="compare-top"'), models.indexOf('class="model-choice-grid"'));
	assert.match(top, /class="compare-head"/);
	assert.match(top, /onStop=/);
	const styles = read('./refinement-workspace.css');
	assert.match(styles, /\.compare-top \{[^}]*position: sticky;/);
	assert.match(styles, /\.refine-target-scroll \{[^}]*overflow: auto;/);
});
