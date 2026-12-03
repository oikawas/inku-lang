import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { ja } from './ja.ts';
import { en } from './en.ts';
import { RENDER_REFUSAL_CODES, SERVER_REFUSAL_CODES } from '../apiError.ts';

const sharedCodes: string[] = JSON.parse(readFileSync(new URL('../../../../fixtures/render-refusal-codes.json', import.meta.url), 'utf8'));

test('the page classifies every render refusal code the core can answer', () => {
	assert.deepEqual([...RENDER_REFUSAL_CODES].sort(), [...sharedCodes].sort());
});

test('every shared render refusal code has Japanese and English copy', () => {
	for (const language of [ja, en]) {
		for (const code of sharedCodes) {
			assert.notEqual(language.renderRefusalReason(code), code.replace(/_/g, ' '), code);
		}
	}
});

test('every Server refusal code the page classifies is a plain machine code', () => {
	for (const code of SERVER_REFUSAL_CODES) assert.match(code, /^[a-z]+(_[a-z]+)*$/, code);
});
