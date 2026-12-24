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

test('T-312/T-313: page and panel share one typed refinement session owner', () => {
	const owner = read('./refinement-session.svelte.ts');
	const actions = read('./refinement-actions.ts');
	const coordinator = read('./refinement-coordinator.svelte.ts');
	const view = read('./CanvasRefinementWorkspace.svelte');
	const page = read('../../../routes/+page.svelte');
	const panel = read('../../components/CanvasPanel.svelte');

	assert.match(owner, /export class RefinementSessionState/);
	assert.match(owner, /export type VariationCandidate/);
	assert.match(page, /new RefinementSessionState\(/);
	assert.doesNotMatch(page, /let variationGridBusy\s*=\s*\$state/);
	assert.doesNotMatch(page, /let variationCandidates\s*=\s*\$state/);
	assert.doesNotMatch(page, /variationGridAbortController/);
	assert.match(coordinator, /async function generateVariationCandidates/);
	assert.match(coordinator, /async function saveSelectedVariationCandidates/);
	assert.match(actions, /export async function saveRefinementCandidates/);
	assert.match(coordinator, /saveRefinementCandidates\(/);
	const saveStart = coordinator.indexOf('async function saveSelectedVariationCandidates');
	const returnStart = coordinator.indexOf('\n\treturn {', saveStart);
	assert.ok(saveStart >= 0 && returnStart > saveStart);
	assert.doesNotMatch(coordinator.slice(saveStart, returnStart), /pushHistory\(\{/);
	// The saved child on the canvas keeps the parent's composition the save answers (step 3).
	assert.match(coordinator.slice(saveStart, returnStart), /work\.result = \{[^;]*composition_inherited: saved\.composition_inherited/);
	// The child "save and close" opens comes from the lineage graph, whose rows have no
	// composition; the listing's joins it once synced (step 3, seen on 5173 Build 1414).
	// Once the listing holds the work, it joins the composition and (2026-12-10) the result log's numbers.
	assert.match(page, /history\.syncToItem\(it, signal\)\.then\(\(\) => \{\s*adoptListedComposition\(it, signal\);\s*adoptListedNumbers\(it, signal\);\s*\}\)/);
	assert.match(page, /canvasWork\.replace\(\{ \.\.\.canvasWork\.shown, description_ddl: listed\.description_ddl, composition_inherited: listed\.composition_inherited \}\)/);

	assert.match(panel, /refinementSession:\s*RefinementSession/);
	assert.match(panel, /<CanvasRefinementWorkspace[\s\S]*\{refinementSession\}/);
	assert.match(view, /refinementSession:\s*RefinementSession/);
	assert.doesNotMatch(view, /\$state\(/);
	assert.doesNotMatch(panel, /type VariationCandidate\s*=/);
	assert.doesNotMatch(panel, /variationGridBusy:/);
	assert.doesNotMatch(panel, /onAbortVariationCandidates:/);
	assert.doesNotMatch(panel, /onToggleVariationCandidate:/);
});
