import type { VariationCandidate } from './refinement-session.svelte.ts';

type Seeds = Pick<VariationCandidate['result'], 'render_seed' | 'composition_seed' | 'interpretation_seed'>;

/** The seeds that tell these options apart: one all of them share says nothing on their cards. */
export function candidateSeedLine(result: Seeds, all: readonly { result: Seeds }[], base: string): string {
	const differs = (read: (seeds: Seeds) => unknown) => all.some((other) => read(other.result) !== read(all[0].result));
	return [
		differs((seeds) => seeds.render_seed ?? null) ? `r ${result.render_seed ?? '-'}` : '',
		differs((seeds) => seeds.composition_seed ?? null) ? `v ${result.composition_seed ?? base}` : '',
		differs((seeds) => seeds.interpretation_seed || null) && result.interpretation_seed ? `i ${result.interpretation_seed.slice(0, 8)}` : '',
	].filter(Boolean).join(' / ');
}
