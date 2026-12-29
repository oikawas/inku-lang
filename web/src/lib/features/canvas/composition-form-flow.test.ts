import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';

const libRoot = new URL('../../', import.meta.url);
registerHooks({ resolve(specifier, context, nextResolve) {
	if (specifier.startsWith('$lib/')) {
		const file = new URL(`${specifier.slice(5)}.ts`, libRoot);
		return nextResolve((existsSync(file) ? file : new URL(`${specifier.slice(5)}/index.ts`, libRoot)).href, context);
	}
	return nextResolve(specifier, context);
} });
const identity = <T>(value: T): T => value;
const host = globalThis as unknown as Record<string, unknown>;
host.$state = Object.assign(identity, { raw: identity });
host.$derived = Object.assign(identity, { by: <T>(read: () => T): T => read() });
host.window = globalThis;
const { RefinementSessionState } = await import('./refinement-session.svelte.ts');
const { createRefinementCoordinator } = await import('./refinement-coordinator.svelte.ts');

function refinementFixture(recordedWild = false) {
	const calls: Array<{ path: string; body: Record<string, unknown> }> = [];
	let sequence = 0;
	const state: { arrangement: 'ok' | 'fail' | 'stop' } = { arrangement: 'ok' };
	const view = (id: number, done = false) => ({ execution_id: `e${id}`, variation_id: `v${id}`, authority: { revision: '1' },
		description: 'poem', document: null, phase: { tag: done ? 'completed' : 'score_ready' }, busy: false,
		next: { kind: done ? 'finished' : 'render', render_required_if_not_present: !done, cancel_interrupted_send: false },
		delivery: { score: { instructions: [] } }, rendered: null,
		result: done ? { ddl: 'line', svg: '<svg/>', score: { instructions: [] }, thinking: null } : null });
	const apiFetch = async (path: string, init?: RequestInit) => {
		const body = init?.body ? JSON.parse(String(init.body)) as Record<string, unknown> : {};
		calls.push({ path, body });
		let data: unknown;
		if (path === '/api/color-arrangements/plan') {
			const cursor = body.cursor as number;
			data = { entries: cursor >= 16 ? [] : Array.from({ length: 8 }, (_, index) => ({ index: cursor + index })), next_cursor: cursor + 8 < 16 ? cursor + 8 : null, total: 16 };
		}
		else if (path === '/api/render-color-arrangement') {
			if (state.arrangement === 'fail' && (body.index as number) % 8 === 3) return new Response('{}', { status: 500 });
			if (state.arrangement === 'stop') { session.abort(); init!.signal!.throwIfAborted(); }
			data = { svg: `<svg id="${body.index}"/>`, score: { instructions: [] }, render_color_catalog_id: 'default' };
		}
		else if (path === '/api/pipeline/history/parent') data = { variation_id: 'vp', revision: '1' };
		else if (path === '/api/history/parent/chunk-place') data = { ddl: 'moved line', place: { title: 'line', at: 'center' } };
		else if (path === '/api/composition/theses') data = { theses: ['one', 'two', 'three', 'four'], prompt_digest: 'digest' };
		else if (path === '/api/pipeline/history/parent/fork') data = view(++sequence);
		else if (path.endsWith('/commands')) data = view(Number(path.match(/e(\d+)/)?.[1]), true);
		else if (path.endsWith('/save')) data = { history_id: 'saved', history_at: 1 };
		else throw new Error(path);
		return new Response(JSON.stringify(data), { status: 200, headers: { 'Content-Type': 'application/json' } });
	};
	const session = new RefinementSessionState();
	const work = {
		drawDefaults: { describe: { placement: 'numbers' }, batch_text: { placement: 'words' } },
		result: { history_id: 'parent', ddl: 'parent ddl', svg: '<svg/>', score: { instructions: [] },
			stage1_model: 'm', stage2_model: 'm', render_seed: 123, render_color_catalog_id: 'default' },
		displayedHistoryItem: { id: 'parent', draw_options: { route: 'read_and_draw', placement: 'words' }, input: 'poem', ddl: 'parent ddl', sketch_text: 'reading',
			description_ddl: { composition: { answer: { form: 'one_corner' } } } },
		input: 'poem', ddl: 'parent ddl', thinking: null, instructionLang: 'ja', loading: false,
		paintTokensIn: () => 0, paintTokensOut: () => 0,
	};
	const coordinator = createRefinementCoordinator({
		apiFetch, apiError: async () => new Error('request failed'), work, session,
		history: { syncToItem: async () => {} }, models: { stage1: () => 'm', stage2: () => 'm', label: identity, shortLabel: identity },
		catalog: { defaultId: () => 'default', effectiveId: () => 'default', available: () => [], name: () => 'default' },
		render: { canvasAspectId: () => 'square', wild: () => recordedWild, layoutWild: () => recordedWild, fanoutLimit: () => 4 },
		workOnCanvas: () => work.displayedHistoryItem,
		seeds: { composition: () => 1 }, lineageParentId: () => 'node', ensureVisibleLineageParentId: async () => 'node',
		pushHistory: async () => { throw new Error('must save execution'); }, resetTargetScopedState: () => {},
	} as unknown as Parameters<typeof createRefinementCoordinator>[0]);
	return { coordinator, session, calls, work, state };
}

test('model comparisons send the Describe preference only for In words', async () => {
	const { coordinator, calls, work } = refinementFixture();
	await coordinator.generateModelCandidates(['model-a', 'model-b']);
	work.drawDefaults.describe.placement = 'words';
	await coordinator.generateModelCandidates(['model-c']);
	work.displayedHistoryItem.draw_options.route = 'stages';
	await coordinator.generateModelCandidates(['model-d']);
	const forks = calls.filter(({ path }) => path.endsWith('/fork')).map(({ body }) => body.options as Record<string, unknown>);
	assert.deepEqual(forks.map((options) => options.placement), ['numbers', 'numbers', 'words', undefined]);
	assert.equal('placement' in forks[3], false);
});

test('composition changes use the Describe preference across all candidates and proposals', async () => {
	const { coordinator, calls, work } = refinementFixture();
	await coordinator.generateCompositionCandidates({ kind: 'form', form: 'bands' }, 4, 'selected:model');
	work.drawDefaults.describe.placement = 'words';
	await coordinator.generateCompositionCandidates({ kind: 'proposed_theses' }, 4, 'selected:theses');
	const forks = calls.filter(({ path }) => path.endsWith('/fork'));
	assert.deepEqual(forks.map(({ body }) => (body.options as Record<string, unknown>).placement),
		['numbers', 'numbers', 'numbers', 'numbers', 'words', 'words', 'words', 'words']);
});

test('four composition-form forks retain the parent settings and only selected execution is saved', async () => {
	const { coordinator, calls, session } = refinementFixture();
	await coordinator.generateCompositionCandidates({ kind: 'form', form: 'bands' }, 4, 'selected:model');
	assert.equal(session.candidates.length, 4);
	const forks = calls.filter((call) => call.path.endsWith('/fork'));
	assert.equal(forks.length, 4);
	for (const fork of forks) {
		const options = fork.body.options as Record<string, unknown>;
		assert.equal(options.stage1_model, 'selected:model');
		assert.equal(options.stage2_model, 'selected:model');
		assert.equal(options.composition_form, 'bands');
		assert.equal('composition_main_law' in options, false);
		assert.deepEqual(options.derivation_metadata, { form_from: 'one_corner', form_to: 'bands' });
		assert.equal(options.sketch_text, 'reading');
		assert.equal(options.render_seed, 123);
		assert.equal(options.catalog_mode, 'fixed');
		assert.equal(options.save_history, false);
	}
	session.toggleCandidate(session.candidates[1].id);
	assert.equal(await coordinator.saveSelectedVariationCandidates(), true);
	assert.deepEqual(calls.filter((call) => call.path.endsWith('/save')).map((call) => call.path), ['/api/pipeline/executions/e2/save']);
	await coordinator.generateCompositionCandidates({ kind: 'proposed_theses' }, 4, 'selected:theses');
	assert.equal(calls.find((call) => call.path === '/api/composition/theses')?.body.model, 'selected:theses');
	for (const fork of calls.filter((call) => call.path.endsWith('/fork')).slice(4)) {
		const options = fork.body.options as Record<string, unknown>;
		assert.equal(options.stage1_model, 'selected:theses');
		assert.equal(options.stage2_model, 'selected:theses');
	}
	assert.equal(calls.filter((call) => call.path.endsWith('/fork')).length, 8);
});

for (const recorded of [true, false]) {
	test(`composition changes and moved things use the work's recorded stroke limit (${recorded})`, async () => {
		const { coordinator, calls } = refinementFixture(recorded);
		await coordinator.generateCompositionCandidates({ kind: 'form', form: 'bands' }, 1, 'selected:model');
		assert.equal(await coordinator.generatePlaceCandidate('line', 'center', 'line → center'), null);
		const forks = calls.filter(({ path }) => path.endsWith('/fork')).map(({ body }) => body.options as Record<string, unknown>);
		assert.deepEqual(forks.map((options) => [options.derivation_kind, options.wild]),
			[['composition_form_change', recorded], ['layout_change', recorded]]);
	});
}

test('step 2: a main-law change names the law and keeps the parent\'s form', async () => {
	const { compositionChangeOptions } = await import('./composition-form.ts');
	assert.deepEqual(compositionChangeOptions({ kind: 'main_law', mainLaw: 'B10', form: 'one_corner' }, { form: 'one_corner', mainLaw: 'B1' }), {
		options: { composition_form: 'one_corner', composition_main_law: 'B10' },
		metadata: { main_law_from: 'B1', main_law_to: 'B10', form: 'one_corner' },
	});
	// A parent without a form (no record yet) fixes no form.
	assert.deepEqual(compositionChangeOptions({ kind: 'main_law', mainLaw: 'C5', form: null }, { form: null, mainLaw: null }), {
		options: { composition_main_law: 'C5' },
		metadata: { main_law_from: null, main_law_to: 'C5', form: null },
	});
	assert.deepEqual(compositionChangeOptions({ kind: 'form', form: 'grid' }, { form: 'bands', mainLaw: 'B1' }), {
		options: { composition_form: 'grid' }, metadata: { form_from: 'bands', form_to: 'grid' },
	});
});

test('a failed or stopped page of color arrangements is drawn again by the next press', async () => {
	const { coordinator, session, calls, state } = refinementFixture();
	const cursors = () => calls.filter(({ path }) => path === '/api/color-arrangements/plan').map(({ body }) => body.cursor);
	const shown = () => session.candidates.map(({ id }) => id.split('-').at(-1));
	state.arrangement = 'fail';
	await coordinator.generateColorArrangementCandidates();
	assert.deepEqual(shown(), []);
	state.arrangement = 'stop';
	await coordinator.generateColorArrangementCandidates();
	assert.deepEqual(shown(), []);
	state.arrangement = 'ok';
	await coordinator.generateColorArrangementCandidates();
	assert.deepEqual(shown(), ['0', '1', '2', '3', '4', '5', '6', '7']);
	assert.deepEqual(cursors(), [0, 0, 0]);
	// The last page: failing on it does not end the choices either.
	state.arrangement = 'fail';
	await coordinator.generateColorArrangementCandidates();
	assert.equal(session.colorArrangementExhausted, false);
	assert.equal(shown()[0], '0', 'the page before stays until the next one is complete');
	state.arrangement = 'ok';
	await coordinator.generateColorArrangementCandidates();
	assert.deepEqual(shown(), ['8', '9', '10', '11', '12', '13', '14', '15'], 'replaced at once, nothing carried over');
	assert.equal(session.colorArrangementExhausted, true);
	assert.deepEqual(cursors(), [0, 0, 0, 8, 8]);
});
