import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { ja } from './ja.ts';
import { en } from './en.ts';
import { RENDER_NOTICE_KINDS, renderNotices } from '../features/pipeline/diagnostics.ts';

const shared: string[] = JSON.parse(readFileSync(new URL('../../../../fixtures/render-notice-kinds.json', import.meta.url), 'utf8'));

test('notice kinds match core and have copy in both languages', () => {
	assert.deepEqual([...RENDER_NOTICE_KINDS].sort(), [...shared].sort());
	for (const language of [ja, en]) {
		for (const kind of shared) assert.notEqual(language.pipelineRenderNotice(kind, '0.27.0'), '');
		assert.equal(language.pipelineRenderNotice('unknown', null), '');
		for (const kind of [...shared, 'score_version_mismatch']) {
			assert.notEqual(language.pipelineRenderWarning(kind, '0.27.0'), language.pipelineRenderWarning('unknown', '0.27.0'));
		}
	}
});

test('only warning-channel notice kinds are selected', () => {
	const diagnostics = [
		...shared.map((kind) => ({ channel: 'warning' as const, value: { kind, name: '0.27.0' } })),
		{ channel: 'warning' as const, value: { kind: 'score_version_mismatch' } },
		{ channel: 'warning' as const, value: { kind: 'invalid_color' } },
		{ channel: 'render' as const, value: { kind: 'newer_score_version' } },
		{ channel: 'warning' as const, value: null },
	];
	assert.deepEqual(renderNotices(diagnostics), shared.map((kind) => ({ kind, name: '0.27.0' })));
});
