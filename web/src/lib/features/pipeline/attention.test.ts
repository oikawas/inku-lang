// Run with: npm run test:unit  (node:test, no test dependency)
//
// "Check the result" is for a run that stopped. A Stage 1 result waiting to be
// saved also carries a reason (`stage1_generated`), and showing it put the
// line on screen for the moment every drawing was being saved.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';

import { pipelineAttentionReason } from './attention.ts';

test('a shared view without a stopped reason shows nothing', () => {
	assert.equal(pipelineAttentionReason({ reason: null }), null);
});

test('a run that needs the author or failed still says why', () => {
	assert.equal(pipelineAttentionReason({ reason: 'stage1_failed' }), 'stage1_failed');
	assert.equal(pipelineAttentionReason({ reason: 'compiler_boundary_failed' }), 'compiler_boundary_failed');
});

test('no phase, or a phase without a reason, shows nothing', () => {
	assert.equal(pipelineAttentionReason(null), null);
	assert.equal(pipelineAttentionReason(undefined), null);
	assert.equal(pipelineAttentionReason({}), null);
});

test('stopped reasons come directly from the shared cases', () => {
	const fixture = JSON.parse(readFileSync(new URL('../../../../../core/crates/inku-pipeline/tests/fixtures/pipeline-view-cases.json', import.meta.url), 'utf8'));
	for (const entry of fixture.cases) {
		assert.equal(pipelineAttentionReason({ reason: entry.phase.reason }), entry.phase.reason, entry.id);
	}
});
