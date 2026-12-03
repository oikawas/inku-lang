import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { catalogChangeMetadata, modelComparisonMetadata } from './refinement-metadata.ts';
import { layoutDerivationMetadata } from './recomposition.ts';

type Case = {
	name: string;
	request: Record<string, any>;
	result?: { derivation_metadata: Record<string, unknown> };
	refused?: string;
};
const cases: Case[] = JSON.parse(
	readFileSync(new URL('../../../../../fixtures/refinement-metadata-cases.json', import.meta.url), 'utf8')
).cases;

test('Web refinement metadata equals the core answers in the shared fixture', () => {
	let checked = 0;
	for (const { name, request, result } of cases) {
		if (!result) continue;
		const built =
			request.kind === 'catalog_change'
				? catalogChangeMetadata(request.catalog_id_from, request.catalog_id_to)
				: request.kind === 'layout_change'
					? layoutDerivationMetadata(Number(request.composition_seed), request.recompose_mode)
					: modelComparisonMetadata(request.stage1_model);
		assert.deepEqual(built, result.derivation_metadata, name);
		checked += 1;
	}
	assert.ok(checked >= 5);
});
