/** A system prompt as one work sent it, kept by the server on its execution. */
export type SentSystemPrompt = {
	system: string;
	prompt_id: string;
	prompt_digest: string;
	instruction_language: string;
	attempt: number;
	/** What the stage was given; Stage 1, Stage 2 and read and draw's writing and review keep none. */
	message?: string;
};

/** The stages whose prompts the tab shows, in the order a work calls them.
 *  The catalog is chosen first when the description chooses it. A work from a
 *  picture calls its own three (SPEC 12.6.6), and read and draw (SPEC 12.6.7)
 *  calls the reading, the writing and the review in place of Stage 1 and the
 *  stages after it, with the composition and laws between the reading and
 *  the writing when they are on (2026-10-26). */
export const PROMPT_STAGES = [
	'catalog_reading',
	'catalog',
	'title',
	'image_catalog',
	'image_ddl',
	'image_review',
	'sketch',
	'reading',
	'description_composition',
	'description_ddl',
	'description_review',
	'stage1',
	'composition',
	'laws',
	'colors',
	'stage2',
	'placement'
] as const;
export type PromptStage = (typeof PROMPT_STAGES)[number];

/** The stages an execution saved before 2026-10-13 kept. */
const EARLIER_STAGES: PromptStage[] = ['stage1', 'stage2'];

/**
 * What the prompt tab can say about a work's system prompts.
 *
 * `recorded` carries each stage that called a model; a stage that did not is
 * null. `stages` names the stages the execution kept, so a stage outside it
 * was drawn before its record began. `not_recorded` is a work with no
 * shared-pipeline execution or one drawn before the record existed, and
 * `unavailable` a read that failed -- including someone else's work, whose
 * record only its owner may read.
 */
export type SystemPromptsState =
	| { state: 'loading' }
	| ({ state: 'recorded'; stages: PromptStage[] } & Record<PromptStage, SentSystemPrompt | null>)
	| { state: 'not_recorded' }
	| { state: 'unavailable' };

type Fetch = (path: string, init?: RequestInit) => Promise<Response>;

function sentPrompt(value: unknown): SentSystemPrompt | null {
	if (!value || typeof value !== 'object') return null;
	return typeof (value as { system?: unknown }).system === 'string' ? (value as SentSystemPrompt) : null;
}

export async function loadSystemPrompts(
	variationId: string | null | undefined,
	fetchRequest: Fetch = (path, init) => globalThis.fetch(path, init)
): Promise<SystemPromptsState> {
	if (!variationId) return { state: 'not_recorded' };
	try {
		const response = await fetchRequest(`/api/pipeline/variations/${encodeURIComponent(variationId)}/system-prompts`, {
			credentials: 'same-origin',
			cache: 'no-store'
		});
		if (!response.ok) return { state: 'unavailable' };
		const body = (await response.json()) as { recorded?: unknown; stages?: unknown } & Partial<Record<PromptStage, unknown>>;
		if (body?.recorded !== true) return { state: 'not_recorded' };
		// A server from before 2026-10-13 names no stages: it kept Stage 1 and Stage 2.
		const kept = Array.isArray(body.stages) ? body.stages : EARLIER_STAGES;
		return {
			state: 'recorded',
			stages: PROMPT_STAGES.filter((stage) => kept.includes(stage)),
			catalog_reading: sentPrompt(body.catalog_reading),
			catalog: sentPrompt(body.catalog),
			title: sentPrompt(body.title),
			image_catalog: sentPrompt(body.image_catalog),
			image_ddl: sentPrompt(body.image_ddl),
			image_review: sentPrompt(body.image_review),
			sketch: sentPrompt(body.sketch),
			reading: sentPrompt(body.reading),
			description_composition: sentPrompt(body.description_composition),
			description_ddl: sentPrompt(body.description_ddl),
			description_review: sentPrompt(body.description_review),
			stage1: sentPrompt(body.stage1),
			composition: sentPrompt(body.composition),
			laws: sentPrompt(body.laws),
			colors: sentPrompt(body.colors),
			stage2: sentPrompt(body.stage2),
			placement: sentPrompt(body.placement)
		};
	} catch {
		return { state: 'unavailable' };
	}
}
