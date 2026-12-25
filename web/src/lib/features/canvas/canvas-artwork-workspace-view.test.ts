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

test('placement toggle is conditional, labelled by state, and outside zoom controls', () => {
	const artwork = read('./CanvasArtworkWorkspace.svelte');
	const left = artwork.slice(artwork.indexOf('class="canvas-corner-controls canvas-corner-left"'), artwork.indexOf('class="canvas-corner-controls canvas-corner-right"'));
	assert.match(left, /placements && placements\.rows\.some\(p => placementWord\(p\) \|\| p\.overlay\?\.shape === 'turn'\)/);
	assert.match(left, /class:active=\{placements\.show\}/);
	assert.match(left, /aria-pressed=\{placements\.show\}/);
	assert.match(left, /aria-label=\{placements\.show \? t\(\)\.placementHide : t\(\)\.placementShow\}/);
	assert.match(left, /text=\{blockedByGrab \?\? \(placements\.show \? t\(\)\.placementHide : t\(\)\.placementShow\)\}/);
	assert.match(left, /placements\.show = !placements\.show/);
	assert.doesNotMatch(artwork.slice(artwork.indexOf('<div class="zoom-controls">'), artwork.indexOf('<style>')), /placement-toggle|canvas-placement-btn/);
});

test('active canvas controls keep their accent when hovered and exclude disabled buttons', () => {
	const artwork = read('./CanvasArtworkWorkspace.svelte');
	assert.match(artwork, /\.canvas-icon-btn:hover:not\(:disabled\):not\(\.active\)\s*\{/);
	assert.match(artwork, /\.canvas-icon-btn\.active:not\(:disabled\)\s*\{\s*background: color-mix\(in srgb, var\(--accent\) 22%, var\(--floating-control-bg\)\);\s*border-color: var\(--accent\);\s*color: var\(--accent\);/);
});

test('caption controls expose the same three icon states in both views', () => {
	for (const file of ['./CanvasArtworkWorkspace.svelte', './CanvasPresentationOverlay.svelte']) {
		const view = read(file);
		assert.match(view, /instructionCaptionVisible && instructionCaptionVertical \? 'btn-caption-vertical' : 'btn-caption-horizontal'/);
		assert.match(view, /aria-pressed=\{instructionCaptionVisible\}/);
		assert.match(view, /canvasCaptionShowHorizontal.*canvasCaptionSwitchVertical.*canvasCaptionHide/);
		assert.doesNotMatch(view, /<select[^>]*instructionCaptionWritingMode/);
	}
});

test('T-1001/T-1002: CanvasPanel delegates the current-artwork workspace once', () => {
	const panel = read('../../components/CanvasPanel.svelte');
	const artwork = read('./CanvasArtworkWorkspace.svelte');
	const types = read('./view-types.ts');

	assert.match(panel, /import CanvasArtworkWorkspace from '\$lib\/features\/canvas\/CanvasArtworkWorkspace\.svelte'/);
	assert.equal((panel.match(/<CanvasArtworkWorkspace/g) ?? []).length, 1);
	assert.match(artwork, /class="canvas-content"/);
	assert.match(artwork, /class="canvas-corner-controls canvas-corner-left"/);
	assert.match(artwork, /class="canvas-corner-controls canvas-corner-right"/);
	assert.match(artwork, /class="zoom-controls"/);
	assert.match(panel, /The drawing goes on the canvas as an image/);
	assert.match(artwork, /<img class="canvas-art" src=\{artworkUrl\}/);
	assert.doesNotMatch(panel, /class="canvas-corner-controls|class="zoom-controls/);
});

test('T-1002/T-1005: artwork view has a typed capability-local boundary and no owner state', () => {
	const artwork = read('./CanvasArtworkWorkspace.svelte');
	const types = read('./view-types.ts');

	assert.match(artwork, /type Props = \{/);
	assert.match(artwork, /viewport: CanvasViewport/);
	assert.match(artwork, /result: PaintResult \| null/);
	assert.match(artwork, /import type \{ PaintResult \} from '\$lib\/features\/run\/current-work'/);
	assert.match(types, /export type CanvasStatusHistoryItem = Partial<HistoryItem>/);
	assert.match(types, /from '\$lib\/historyManagerState\.svelte'/);
	const localLayout = artwork.replace(/let (?:left|right)ControlsHeight = \$state\(0\);/g, '');
	assert.doesNotMatch(localLayout, /\$state\(|modelInspection|refinementSession|LineagePanel|CanvasGenerationInfo|CanvasPresentationOverlay|apiFetch|createContext|setContext|getContext/);
	assert.doesNotMatch((artwork + types).replace(/^\s*\/\/.*$/gm, ''), /\bany\b/);
});
