import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { DRAW_FLOW } from './draw-flow.generated.ts';
import { SKETCH_STATES } from './sketch-states.generated.ts';
import { MAX_WORK_TITLE_CHARS, MAX_THESIS_CHARS } from './editor-text-limits.generated.ts';

const fixture = (name: string) => JSON.parse(readFileSync(new URL(`../../../server/tests/data/${name}.json`, import.meta.url), 'utf8'));
test('generated Web tables match the core-checked fixtures', () => {
    assert.deepEqual(DRAW_FLOW, fixture('draw-flow'));
    assert.deepEqual(SKETCH_STATES, fixture('sketch-states'));
    assert.deepEqual({work_title: MAX_WORK_TITLE_CHARS, thesis: MAX_THESIS_CHARS}, fixture('editor-text-limits'));
});
