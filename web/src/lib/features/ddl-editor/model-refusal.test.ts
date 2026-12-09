// Run with: npm run test:unit  (node:test, no test dependency)
//
// A DDL editor draw refused with model_not_offered (2026-12-09): the refused
// model is the tab's Stage 1 one, which the Server checks; the picker starts at
// the tab's other model when the Server offers it; choosing the refused model
// again does not draw again.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ddlModelRefusal, redrawsAfterChoice } from './model-refusal';

const offered = ['openai:gpt-a', 'anthropic:claude-b'];

test('the refused model is the tab\'s Stage 1 one, as the Server checks', () => {
	assert.deepEqual(ddlModelRefusal({ stage1: 'old:gone', stage2: 'old:gone' }, offered), { stage: 'stage1', refused: 'old:gone', start: 'old:gone' });
	assert.deepEqual(ddlModelRefusal({ stage1: 'old:gone', stage2: 'openai:gpt-a' }, offered), { stage: 'stage1', refused: 'old:gone', start: 'openai:gpt-a' });
	assert.deepEqual(ddlModelRefusal({ stage1: 'old:gone', stage2: 'old:other' }, offered), { stage: 'stage1', refused: 'old:gone', start: 'old:gone' });
	// Stage 1 offered in the Web's list but refused by the Server: still Stage 1's.
	assert.equal(ddlModelRefusal({ stage1: 'openai:gpt-a', stage2: 'old:gone' }, offered).refused, 'openai:gpt-a');
	assert.deepEqual(ddlModelRefusal({ stage1: '', stage2: 'old:gone' }, offered), { stage: 'stage2', refused: 'old:gone', start: 'old:gone' });
});

test('only a changed choice draws again', () => {
	assert.equal(redrawsAfterChoice('openai:gpt-a', 'old:gone'), true);
	assert.equal(redrawsAfterChoice('old:gone', 'old:gone'), false);
	assert.equal(redrawsAfterChoice('', 'old:gone'), false);
});
