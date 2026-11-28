import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { LangPack } from '../../i18n/types.ts';
import { runCurrentWork, type PaintOptions } from '../run/current-work.ts';
import { MAX_WORK_TITLE_CHARS, titleError } from './title.ts';

test('a title is one line of at most 100 characters once trimmed', () => {
	assert.equal(titleError('  灯台の夜　'), null);
	assert.equal(titleError(''), null, 'an empty title removes the title');
	assert.equal(titleError('字'.repeat(MAX_WORK_TITLE_CHARS)), null);
	assert.equal(titleError('字'.repeat(MAX_WORK_TITLE_CHARS + 1)), 'too_long');
	assert.equal(titleError('灯台\n夜'), 'control_character');
	assert.equal(titleError('灯台 夜'), 'control_character');
});

async function sentBody(options: PaintOptions, autoTitle: boolean): Promise<Record<string, unknown>> {
	let body: Record<string, unknown> = {};
	await runCurrentWork(
		'a red circle',
		options,
		{
			uiLang: 'en',
			strings: { stageSketching: 's', stageInterpreting: 'i', stageStructuring: () => 's', stagePerforming: 'p' } as LangPack,
			stage1Model: 'default/stage-1',
			stage2Model: 'default/stage-2',
			instructionLang: 'auto',
			canvasAspectId: 'square',
			sketchMode: 'off',
			route: 'read_and_draw',
			compositionMode: 'off',
			autoTitle,
			renderPayload: {}
		},
		{
			apiFetch: async (_path, init) => {
				body = JSON.parse(String(init?.body)) as Record<string, unknown>;
				return new Response(`${JSON.stringify({ event: 'done', ddl: 'circle', svg: '<svg/>', score: {} })}\n`, {
					status: 200,
					headers: { 'Content-Type': 'application/x-ndjson' }
				});
			},
			describeApiError: () => 'request failed',
			setStage1UserPrompt: () => undefined,
			setStageLabel: () => undefined,
			setActiveRunTokens: () => undefined,
			attachSavedLineage: () => undefined,
			updateGenerationCount: () => undefined
		}
	);
	return body;
}

test('only a new saved work asks for an automatic title, and only when the author turned it on', async () => {
	assert.equal((await sentBody({}, true)).auto_title, true);
	assert.equal('auto_title' in (await sentBody({}, false)), false);
	assert.equal('auto_title' in (await sentBody({ lineageParentNodeId: 'parent-1' }, true)), false,
		'a child takes its parent title');
	assert.equal('auto_title' in (await sentBody({ saveHistory: false }, true)), false,
		'a drawing that is not saved needs no title');
});
