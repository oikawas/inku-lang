// Run with: npm run test:unit  (node:test, no test dependency)
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';

import { captionParts, withHighlight } from './captionText.ts';
import { captionArtworkArea, captionArtworkFit, captionWidth } from './captionLayout.ts';

const notes = (text: string) => captionParts(text).filter((part) => part.kind === 'note').map((part) => part.text);
const here = path.dirname(new URL(import.meta.url).pathname);
const read = (relative: string) => fs.readFileSync(path.join(here, relative), 'utf8');

test('square-bracket comments are notes including their brackets', () => {
	const text = '霧[季節の補足]と［作者のメモ］';
	const parts = captionParts(text);
	assert.equal(parts.map((part) => part.text).join(''), text);
	assert.deepEqual(notes(text), ['[季節の補足]', '［作者のメモ］']);
});

test('an unclosed bracket remains ordinary text', () => {
	assert.deepEqual(captionParts('霧[未完'), [{ text: '霧[未完', kind: 'text' }]);
});

test('the complete refinement-direction line is a note in both languages', () => {
	const text = '霧[補足]\n推敲方針: 青を強く\nRefinement direction: quieter';
	const parts = captionParts(text);
	assert.equal(parts.map((part) => part.text).join(''), text);
	assert.deepEqual(notes(text), ['[補足]', '推敲方針: 青を強く', 'Refinement direction: quieter']);
});

test('only an initial batch number is separated, without changing highlight offsets', () => {
	const text = '#50 霧の[補足]と#5';
	const parts = captionParts(text);
	assert.deepEqual(parts, [
		{ kind: 'batch', text: '#50' }, { kind: 'text', text: ' 霧の' },
		{ kind: 'note', text: '[補足]' }, { kind: 'text', text: 'と#5' }
	]);
	assert.deepEqual(captionParts('霧と#5'), [{ kind: 'text', text: '霧と#5' }]);
	const highlighted = withHighlight(parts, { start: 4, end: 8 });
	assert.equal(highlighted.map(({ text }) => text).join(''), text);
	assert.equal(highlighted.filter(({ lit }) => lit).map(({ text }) => text).join(''), '霧の[補');
});

test('a short caption fits within three quarters of the available width', () => {
	assert.equal(captionWidth(800, 300), 300);
	assert.equal(captionWidth(800, 600), 600);
	assert.equal(captionWidth(800, 601), 800);
	assert.equal(captionWidth(800, 1100), 800);
});

test('fit centers artwork and puts the vertical caption 24px from its edge', () => {
	const stage = { width: 900, height: 600 };
	const art = { width: 400, height: 400 };
	const caption = { x: 68, y: 58, width: 400, height: 80 };
	assert.deepEqual(captionArtworkArea(stage, null), { x: 0, y: 0, ...stage });
	assert.deepEqual(captionArtworkFit(stage, art, null), { zoom: 1.26, x: 0, y: 0, captionShift: 0 });
	for (const y of [440, 100]) {
		const horizontal = { ...caption, y, vertical: false, right: false };
		assert.deepEqual(captionArtworkArea(stage, horizontal), { x: 0, y: 24, width: 900, height: y - 48 });
		const fit = captionArtworkFit(stage, art, horizontal);
		const center = stage.height / 2 + fit.y;
		const half = art.height * fit.zoom / 2;
		assert.equal(center - half, y - (center + half));
		assert.ok(center - half >= 24);
	}
	for (const { width, work } of [{ width: 1500, work: art }, { width: 390, work: { width: 200, height: 400 } }]) {
		const canvas = { ...stage, width };
		const edge = 68;
		const plateWidth = 40;
		for (const right of [false, true]) {
			const vertical = { ...caption, width: plateWidth, x: right ? width - edge - plateWidth : edge, vertical: true, right };
			const area = captionArtworkArea(canvas, vertical);
			assert.deepEqual(area, { x: 132, y: 0, width: width - 264, height: 600 });
			const fit = captionArtworkFit(canvas, work, vertical);
			assert.equal(fit.zoom, Math.min(area.width / work.width, 504 / work.height));
			const center = width / 2 + fit.x;
			const half = work.width * fit.zoom / 2;
			const plateLeft = vertical.x + fit.captionShift;
			assert.equal(center, width / 2);
			assert.equal(right ? plateLeft - (center + half) : center - half - (plateLeft + plateWidth), 24);
			assert.ok(plateLeft >= edge && plateLeft + plateWidth <= width - edge);
			assert.equal(fit.y, 0);
		}
	}
});

test('the normal canvas and presentation render headnotes through the same formatter', () => {
	// The canvas also lights the words of the thing pointed at (step 1c); the presentation does not.
	for (const scene of ['CanvasArtworkWorkspace', 'CanvasPresentationOverlay']) {
		const component = read(`./features/canvas/${scene}.svelte`);
		assert.match(component, /<CaptionText text=\{displayInstructionText\} vertical=\{instructionCaptionVertical\}/);
		assert.match(component, /use:measureCaption/);
		assert.match(component, /class:caption-right=\{instructionCaptionVertical && instructionCaptionPosition === 'right'\}/);
		assert.match(component, /-caption:not\(\.vertical\) \{ inset-inline: [^;]+; margin-inline: auto; \}/);
		assert.doesNotMatch(component, /text-align: right/);
		assert.match(component, /\}\}><CaptionText[^\n]*\/><\/div>/);
	}
	const formatter = read('./components/CaptionText.svelte');
	assert.match(formatter, /data-caption-measure aria-hidden="true">\{@render formattedText\(\)\}<\/span>\{\/if\}<span data-caption-text>\{@render formattedText\(\)\}<\/span>/);
	assert.match(formatter, /class:upright=\{vertical && part.kind === 'batch'\}/);
	assert.match(formatter, /text-orientation: upright/);
	assert.match(formatter, /\.note \{ color: rgba\(255,253,248,0\.62\); \}/);
	assert.doesNotMatch(formatter, /font-style:\s*italic/);
});
