/**
 * The tokens a work's sends used, as the generation information shows them:
 * the total alone, or with a row for each stage that sent (2026-10-26). Which
 * one is the account's choice, stored in `model_settings` beside the drawer's
 * follow choice (./generation-info-follow.ts).
 *
 * Plain .ts (no runes), so the parsing and the rows are testable without the
 * compiler.
 */

/** Key as the server stores it inside `model_settings`. */
export const TOKEN_DETAIL_FIELD = 'generation_info_token_detail';

/** The total alone for an account that never chose: it is how the row read before. */
export const TOKEN_DETAIL_DEFAULT = false;

export function tokenDetailFromSettings(settings: Record<string, unknown> | null | undefined): boolean {
	const stored = settings?.[TOKEN_DETAIL_FIELD];
	return typeof stored === 'boolean' ? stored : TOKEN_DETAIL_DEFAULT;
}

/** One stage's sends, as the server saves them with the work (`provider_usage`). */
export type ProviderStageUsage = {
	sends: number;
	unreported_sends: number;
	input_tokens: number | null;
	output_tokens: number | null;
	cached_input_tokens: number | null;
	/** Sends whose answer was cut at the output limit; absent when none (2026-11-27). */
	output_limit_cuts?: number;
	/** Sends the core marked for reduced thinking after a cut; absent when none. */
	reduced_sends?: number;
	thinking_sent?: string[];
};

export type ProviderUsage = Record<string, ProviderStageUsage>;

/** The stages in the order a work calls them, by the name the server times them under. */
export const TOKEN_STAGES = ['read_and_draw', 'image', 'stage1', 'composition', 'laws', 'colors', 'stage2'] as const;

export type TokenStage = (typeof TOKEN_STAGES)[number];

/** The message that names each stage's row; a stage the server adds later shows its own name. */
export const TOKEN_STAGE_LABELS = {
	read_and_draw: 'provenanceTokenStageReadAndDraw',
	image: 'provenanceTokenStagePicture',
	stage1: 'provenanceTokenStageStage1',
	composition: 'provenanceTokenStageComposition',
	laws: 'provenanceTokenStageLaws',
	colors: 'provenanceTokenStageColors',
	stage2: 'provenanceTokenStageStage2'
} as const satisfies Record<TokenStage, string>;

export function tokenStageLabel(stage: string, messages: Record<(typeof TOKEN_STAGE_LABELS)[TokenStage], string>): string {
	return stage in TOKEN_STAGE_LABELS ? messages[TOKEN_STAGE_LABELS[stage as TokenStage]] : stage;
}

export type TokenStageRow = { stage: string; usage: ProviderStageUsage };

/** A stage whose answer was cut at the output limit, and the retries sent with reduced thinking. */
export type OutputLimitRow = { stage: string; cuts: number; reduced: number };

/**
 * The stages with an answer cut at the output limit, in the rows' order. The
 * generation information shows them whatever the token detail choice: a
 * retry that then answered leaves no other mark on screen (2026-11-27).
 */
export function outputLimitRows(record: ProviderUsage | null | undefined): OutputLimitRow[] {
	return tokenStageRows(record)
		.filter((row) => (row.usage.output_limit_cuts ?? 0) > 0)
		.map((row) => ({ stage: row.stage, cuts: row.usage.output_limit_cuts ?? 0, reduced: row.usage.reduced_sends ?? 0 }));
}

/** The rows of the stages that sent, known stages first in call order, then any other. */
export function tokenStageRows(record: ProviderUsage | null | undefined): TokenStageRow[] {
	if (!record) return [];
	const combined = ['stage1', 'sketch', 'catalog'].map((stage) => record[stage]).filter((entry) => entry != null);
	const sumNullable = (key: 'input_tokens' | 'output_tokens' | 'cached_input_tokens'): number | null => {
		const values = combined.map((entry) => entry[key]).filter((value): value is number => value != null);
		return values.length ? values.reduce((sum, value) => sum + value, 0) : null;
	};
	const stage1: ProviderStageUsage | undefined = combined.length === 1 ? combined[0] : combined.length ? {
		sends: combined.reduce((sum, entry) => sum + entry.sends, 0),
		unreported_sends: combined.reduce((sum, entry) => sum + entry.unreported_sends, 0),
		input_tokens: sumNullable('input_tokens'), output_tokens: sumNullable('output_tokens'),
		cached_input_tokens: sumNullable('cached_input_tokens'),
		...(combined.some((entry) => entry.output_limit_cuts != null) ? {
			output_limit_cuts: combined.reduce((sum, entry) => sum + (entry.output_limit_cuts ?? 0), 0)
		} : {}),
		...(combined.some((entry) => entry.reduced_sends != null) ? {
			reduced_sends: combined.reduce((sum, entry) => sum + (entry.reduced_sends ?? 0), 0)
		} : {}),
		...(combined.some((entry) => entry.thinking_sent != null) ? {
			thinking_sent: [...new Set(combined.flatMap((entry) => entry.thinking_sent ?? []))]
		} : {})
	} : undefined;
	const display: Record<string, ProviderStageUsage | undefined> = { ...record, stage1 };
	delete display.sketch;
	delete display.catalog;
	const known: readonly string[] = TOKEN_STAGES;
	const names = [
		...TOKEN_STAGES.filter((stage) => display[stage]),
		...Object.keys(display).filter((stage) => !known.includes(stage)).sort()
	];
	return names.filter((stage) => (display[stage]?.sends ?? 0) > 0).map((stage) => ({ stage, usage: display[stage]! }));
}
