// How a description is drawn (2026-10-25, SPEC 12.6.7). Single source for the
// values and labels.
//
// 'stages' fills a fixed plan (Stage 1), then passes the composition reading,
// the laws and the colors. 'read_and_draw' reads the description from the
// speaker's eye, writes what that eye sees as DDL, and corrects it once beside
// its drawing. Chosen per draw, like the sketch, and never kept as a setting: a
// work opened from the history sets it to the way that work was drawn.
//
// The sketch keeps its two choices on both routes. On read_and_draw, 'on' is
// the reading and 'off' writes from the description alone; choosing
// read_and_draw starts the sketch on (the author's answer, 2026-10-25), and the
// stages keep their default, off.
//
// The names (the author's choice, 2026-10-27): 型で描く and 言葉で描く, by what
// the AI writes -- the fields of a plan, or the instructions themselves. They
// replaced 今の流れ and 読んで描く, which named a time and a thing both routes do.
//
// The Web starts on read_and_draw, listed first (the author, 2026-10-27). The
// Server's and CLI's default stays 'stages', and a work with no record of a
// route was drawn by the stages (`SAVED_WORK_ROUTE`).
import type { SketchMode } from './sketch';
import { DRAW_FLOW } from './draw-flow.generated.ts';
import { formName, kindName, roleName } from './features/composition-record/composition-names';

export type DrawRoute = 'stages' | 'read_and_draw';
export const DRAW_ROUTES: DrawRoute[] = ['read_and_draw', 'stages'];
export const DEFAULT_DRAW_ROUTE: DrawRoute = 'read_and_draw';
/** The route of a saved work or run that names none: the stages, which drew
 *  every work before read and draw and every one that keeps no record. */
export const SAVED_WORK_ROUTE: DrawRoute = 'stages';

export function drawRouteLabel(route: DrawRoute, isJapanese: boolean): string {
	if (route === 'read_and_draw') return isJapanese ? '言葉で描く' : 'In words';
	return isJapanese ? '型で描く' : 'With a plan';
}

/** The two steps a run can leave out, named the same on both routes. The
 *  composition's switch names the colors too (the author, 2026-10-27): they
 *  come and go with it, and no switch leaves them out alone. */
export type DrawSwitch = 'sketch' | 'composition';

export function drawSwitchLabel(name: DrawSwitch, isJapanese: boolean): string {
	if (name === 'composition') return isJapanese ? '構図・法則・配色' : 'Composition, laws, colors';
	return isJapanese ? '写生' : 'Sketch from life';
}

/** Whether a route passes the composition and laws: the stages always do. */
export function compositionPassed(route: DrawRoute, mode: CompositionMode): boolean {
	return route === 'stages' || mode === 'on';
}

export type DrawFlowStep = { label: string; kind: 'end' | 'switch' | 'fixed' };

/** The steps a run passes, in the order it passes them (2026-10-27), for the
 *  line under the switches. The stages fill the plan, then pass the
 *  composition reading, the laws and the colors; read and draw decides its
 *  composition and laws before it writes, and chooses their colors after the
 *  review, only when they are on. 'switch' marks a step a switch put there. */
export function drawFlow(route: DrawRoute, sketch: SketchMode, composition: CompositionMode, isJapanese: boolean): DrawFlowStep[] {
	const labels: Record<string, [string, string]> = {
		description: ['記述', 'Description'], sketch: ['写生', 'Sketch from life'],
		fill: ['型を埋める', 'Fill the plan'], composition: ['構図と法則', 'Composition and laws'],
		colors: ['配色', 'Colors'], write: ['書く', 'Writing'], review: ['見比べ', 'Review'], picture: ['画', 'Picture'],
	};
	const flow = DRAW_FLOW.find((item) => item.route === route && item.sketch === (sketch === 'on') && item.composition === (composition === 'on'))!;
	return flow.steps.map(([id, kind]) => ({ label: labels[id][isJapanese ? 0 : 1], kind }));
}

/** The sketch a route starts from when the author chooses it. */
export function sketchModeForRoute(route: DrawRoute, current: SketchMode): SketchMode {
	return route === 'read_and_draw' ? 'on' : current;
}

export function normalizeDrawRoute(value: unknown): DrawRoute | null {
	return value === 'stages' || value === 'read_and_draw' ? value : null;
}

/** The route a work or a run was drawn by: a read-and-draw work keeps its record. */
export function drawRouteOf(work: { route?: unknown; draw_options?: { route?: unknown } | null; description_ddl?: unknown } | null | undefined): DrawRoute {
	return normalizeDrawRoute(work?.route) ?? normalizeDrawRoute(work?.draw_options?.route) ?? SAVED_WORK_ROUTE;
}

/** How the work on screen was drawn, as the strip above the canvas names it:
 *  a work written from a picture went through neither route. */
export function workRouteLabel(
	work: { route?: unknown; draw_options?: { route?: unknown } | null; description_ddl?: unknown; image_ddl?: unknown } | null | undefined,
	isJapanese: boolean
): string {
	if (work?.image_ddl && typeof work.image_ddl === 'object') return isJapanese ? '画像から書く' : 'Written from a picture';
	return drawRouteLabel(drawRouteOf(work), isJapanese);
}

// The composition and laws (2026-10-26, SPEC 12.6.7): a switch inside read and
// draw. 'on' decides a composition and laws from the description (and its
// reading) before the DDL is written; 'off', the default, writes without them.
// The stages always pass theirs, so the switch shows on and locked there.
// Chosen per draw like the route and never kept as a setting; a work opened
// from the history sets it to the way that work was drawn.
export type CompositionMode = 'off' | 'on';
export const DEFAULT_COMPOSITION_MODE: CompositionMode = 'off';

/** Whether a work was drawn with the composition and laws: its record says so,
 *  a fallback included (it was asked for and could not be used). */
export function compositionModeOf(work: { description_ddl?: unknown } | null | undefined): CompositionMode {
	const record = work?.description_ddl;
	return record && typeof record === 'object' && (record as DescriptionDdlRecord).composition ? 'on' : DEFAULT_COMPOSITION_MODE;
}

/** The run option the switch adds: only read and draw sends it. */
export function compositionOption(route: DrawRoute, mode: CompositionMode): { composition?: CompositionMode } {
	return route === 'read_and_draw' ? { composition: mode } : {};
}

export function cardMotif(motif: string | { thing: number; text: string }[] | undefined): string {
	return Array.isArray(motif) ? motif.map(line => line.text).join(' ') : motif ?? '';
}

export function cardReason(reason: string, isJapanese: boolean, unitRemoved = false): string {
	if (unitRemoved) return isJapanese ? reason + '、敷けなかった文様の単位を外した' : reason + ', removed the unused pattern unit';
	if (reason === 'crowded_marks') return isJapanese ? '粒が大きく重なる' : 'marks overlap too much';
	return reason === 'rewritten_in_review' ? (isJapanese ? '見直しで描き手が書き直した' : 'rewritten in review') : reason;
}

/** The composition and laws as the core records them (SPEC 12.6.7). */
export type CompositionRecord = {
	state?: 'pending' | 'used' | 'fallback';
	fallback?: string | null;
	answer?: {
		thesis?: string;
		form?: string;
		things?: { thing?: number; what?: string; role?: string; kind?: string; quote?: string }[];
		main_law?: string;
		laws?: Record<string, unknown>;
		reason?: string;
	} | null;
	targets?: string[];
	rounds?: { prompt_id?: string; prompt_digest?: string; asked_again?: boolean; problems?: { where?: string; reason?: string }[] }[];
	measures?: {
		stage?: string;
		fit_kept?: boolean;
		after?: { law?: string; thing?: number | number[] | null; deviation?: number | null; unit?: string; state?: string; detail?: string }[];
		[key: string]: unknown;
	}[];
	cards?: { law?: string; things?: number[]; motif?: string | { thing: number; text: string }[]; built?: boolean; unit_removed?: boolean; reason?: string | null }[];
	things?: number[];
	colors?: CompositionColorsRecord | null;
	[key: string]: unknown;
};

/** The colors chosen after the review, before the commit (2026-10-26). */
export type CompositionColorsRecord = {
	state?: 'used' | 'fallback';
	fallback?: string | null;
	main_law?: string | null;
	laws?: string[];
	ground?: string | null;
	changes?: { line?: number | null; how?: string; before?: string; after?: string[] }[];
};

const COLORS_CHANGE_LABELS: Record<string, [string, string]> = {
	color_word: ['色の語を書き換えた', 'color word rewritten'],
	printed: ['数つきで印字し直した', 'printed again with numbers'],
	ground: ['背景の文を替えた', 'background sentence changed'],
	ground_added: ['背景の文を足した', 'background sentence added'],
};

export const compositionColorsChangeLabel = (how: unknown, isJapanese: boolean) => labelOf(COLORS_CHANGE_LABELS, how, isJapanese);

/** Why a request brought no answer, in words. */
const STOP_REASONS: Record<string, [string, string]> = {
	input_over_budget: ['入力が長く、モデル設定の TPM の枠に収まらないので単独で送ったが、提供元に断られた。少し待って描き直すか、契約の枠を確かめるか、ほかのモデルを選ぶ', "the input is too long for the TPM set for the model service, so it was sent by itself, and the provider refused it; paint again a little later, check your plan's limit or choose another model"],
	rate_limited: ['提供元の制限か、モデル設定の RPM・TPM・RPD の枠で送れなかった', "the provider's limit, or the RPM, TPM or RPD set for the model service, stopped it"],
	transport_timeout: ['モデルの答えが時間内に返らなかった', 'the model did not answer in time'],
	transport_unavailable: ['モデルに接続できなかった', 'the model could not be reached'],
	provider_rejected: ['提供元が要求を断った', 'the provider refused the request'],
	malformed_payload: ['モデルの答えを読めなかった', "the model's answer could not be read"],
	schema_violation: ['モデルの答えが決まった形でなかった', "the model's answer was not in the expected form"],
	semantic_violation: ['モデルの答えを描画に使えなかった', "the model's answer could not be used"],
	undrawable: ['モデルの答えを描けなかった', "the model's answer could not be drawn"],
	undrawn: ['見比べる画を描けなかった', 'its drawing could not be made'],
	prompt: ['頼む文を作れなかった', 'the request could not be made'],
};

/** A fallback's reason in words where it has some: the core names an answer
 * cut at the output limit (2026-11-27), and colors with nothing to choose
 * because the description states every layer's color (2026-12-07). */
function fallbackReason(reason: string | null | undefined, isJapanese: boolean): string {
	if (reason === 'output_limit_reached') return isJapanese ? 'モデルの出力が上限の長さに達した' : "the model's output reached its length limit";
	if (reason === 'nothing_to_choose') return isJapanese ? '記述が全ての色を言うので、塗り替えない' : 'the description names every color, so nothing is recolored';
	return labelOf(STOP_REASONS, reason, isJapanese);
}

export function compositionColorsStateNote(record: CompositionColorsRecord, isJapanese: boolean): string {
	if (record.state === 'used') return isJapanese ? '配色を選び、当てて確定した' : 'Colors were chosen and applied before the commit';
	const reason = fallbackReason(record.fallback, isJapanese);
	return isJapanese
		? `配色を当てられず、配色の前の指示書で確定した（${reason}）`
		: `No colors could be applied, so the DDL before them was committed (${reason})`;
}

/** How many lines the colors wrote, by how, in the order they first appear. */
export function compositionColorsChanges(record: CompositionColorsRecord | null | undefined): [string, number][] {
	const counts = new Map<string, number>();
	for (const change of record?.changes ?? []) counts.set(change.how ?? '', (counts.get(change.how ?? '') ?? 0) + 1);
	return [...counts.entries()];
}

const MEASURE_LABELS: Record<string, [string, string]> = {
	ok: ['合う', 'fits'], off: ['少しずれ', 'a little off'], far: ['大きくずれ', 'far off'],
	fitted: ['合わせた', 'fitted'], clamped: ['範囲の端に合わせた', 'clamped'], off_canvas: ['画の外', 'off the canvas'],
	held: ['元のまま残した', 'left as written'],
	unmeasurable: ['測れない', 'unmeasurable'], not_measured: ['測っていない', 'not measured'],
};

function labelOf(table: Record<string, [string, string]>, value: unknown, isJapanese: boolean): string {
	const pair = typeof value === 'string' ? table[value] : undefined;
	return pair ? pair[isJapanese ? 0 : 1] : typeof value === 'string' ? value : '';
}

// The form, role and kind names come from the composition names table
// (2026-11-13: one table, the forms by their short names).
const nameOf = (lookup: (id: string, isJapanese: boolean) => string) =>
	(value: unknown, isJapanese: boolean) => typeof value === 'string' ? lookup(value, isJapanese) : '';
export const compositionFormLabel = nameOf(formName);
export const compositionRoleLabel = nameOf(roleName);
export const compositionKindLabel = nameOf(kindName);
export const compositionMeasureLabel = (state: unknown, isJapanese: boolean) => labelOf(MEASURE_LABELS, state, isJapanese);

export function compositionStateNote(record: CompositionRecord | null | undefined, isJapanese: boolean): string {
	if (record?.state === 'used') return isJapanese ? '構図と法則を決め、それに沿って書いた' : 'A composition and laws were decided, and the DDL was written toward them';
	if (record?.state === 'fallback') {
		const reason = record.fallback === 'refused'
			? (isJapanese ? '答えが決まりに合わなかった' : 'the answers broke the rules')
			: fallbackReason(record.fallback, isJapanese);
		return isJapanese
			? `構図と法則を決められず、構図と法則なしで書いた（${reason}）`
			: `No composition and laws could be decided, so it was written without them (${reason})`;
	}
	return isJapanese ? '構図と法則を決めている途中' : 'Deciding the composition and laws';
}

/** The last measure's states, counted, and the pairs that did not fit. A pair
 * the tool does not measure (the hand of B21, drawn by the writer) is counted
 * but did not miss. */
export function compositionMeasureSummary(record: CompositionRecord | null | undefined, isJapanese: boolean): {
	counts: [string, number][];
	misses: { law: string; thing: string; state: string }[];
} {
	const last = record?.measures?.at(-1)?.after ?? [];
	const counts = new Map<string, number>();
	const misses: { law: string; thing: string; state: string }[] = [];
	for (const measure of last) {
		const state = measure.state ?? '';
		counts.set(state, (counts.get(state) ?? 0) + 1);
		if (state !== 'ok' && state !== 'fitted' && state !== 'clamped' && state !== 'not_measured') {
			const thing = Array.isArray(measure.thing) ? measure.thing.join(isJapanese ? '・' : ', ') : measure.thing == null ? '' : String(measure.thing);
			misses.push({ law: measure.law ?? '', thing, state });
		}
	}
	return { counts: [...counts.entries()], misses };
}

/** The record the core keeps for a read-and-draw run (SPEC 12.6.7). */
export type DescriptionDdlRecord = {
	description?: string;
	source_labels?: string[];
	reading_state?: 'off' | 'pending' | 'read' | 'supplied' | 'fallback';
	reading?: Record<string, unknown> | null;
	reading_text?: string | null;
	/** Items whose quote neither the description nor a label holds. */
	dropped_items?: { kind?: string; quote?: string; image?: string }[];
	/** The viewpoint's quotes emptied for the same reason, by name. */
	dropped_quotes?: Record<string, string>;
	rounds?: DescriptionDdlRound[];
	before_review?: string | null;
	drawing?: Record<string, unknown> | null;
	/** Lines left out because each alone stopped the whole work. */
	dropped?: string[];
	stops?: WrittenDdlStop[];
	/** The composition and laws, when the run was drawn with them. */
	composition?: CompositionRecord | null;
	[key: string]: unknown;
};

export type DescriptionDdlRound = {
	/** write_description_ddl or review_description_ddl. */
	stage?: string;
	prompt_id?: string;
	prompt_digest?: string;
	asked_again?: boolean;
	problems?: number;
	instructions?: number;
	figures?: { who?: string; what?: string }[];
	[key: string]: unknown;
};

/** A request the work went on without, as the core keeps it (I-797). */
export type WrittenDdlStop = { stage?: string; asked_again?: boolean; reason?: string };

export function stopNote(stop: WrittenDdlStop, isJapanese: boolean): string {
	if (stop.reason === 'more_problems') {
		return isJapanese
			? '聞き直しの答えの方が直す所が多いので、前の答えを使った'
			: 'Used the first answer because the second had more problems to fix';
	}
	if (stop.reason === 'over_limit') {
		return isJapanese
			? '直した指示書は上限で落ちる文が多いので、前の指示書を使った'
			: 'Used the earlier instructions because the limit would leave out more of the corrected ones';
	}
	const reason = fallbackReason(stop.reason, isJapanese);
	const again = stop.asked_again ? (isJapanese ? '（聞き直し）' : ' (asked again)') : '';
	return isJapanese ? `${again} · 使える答えなし（${reason}）` : `${again} · no answer to use (${reason})`;
}

/** Whether the written DDL was corrected beside its drawing, and why not when
 * the review was asked for and brought no answer that draws. */
export function reviewStateNote(record: { rounds?: { stage?: string }[]; stops?: WrittenDdlStop[] } | null | undefined, isJapanese: boolean): string {
	const reviews = (item: { stage?: string }) => item.stage === 'review_description_ddl' || item.stage === 'review_image_ddl';
	const answers = record?.rounds?.filter(reviews).length ?? 0;
	const stops = record?.stops?.filter(reviews) ?? [];
	const unused = stops.filter((stop) => stop.reason === 'undrawable' || stop.reason === 'over_limit').length;
	if (answers > unused) return isJapanese ? '描いた画を見て一度直した' : 'Corrected once beside its drawing';
	const stop = stops.at(-1);
	if (!stop) return isJapanese ? '見比べなし' : 'Not reviewed';
	if (stop.reason === 'over_limit') return isJapanese ? '直した指示書は上限で落ちる文が多いので、使わなかった' : 'Not used: the limit would leave out more of the corrected instructions';
	const reason = stop.reason === 'provider_rejected'
		? (isJapanese ? '提供元が要求を断った。画像を読めないモデルの場合もある' : 'the provider refused the request; the model may not read images')
		: fallbackReason(stop.reason, isJapanese);
	return isJapanese ? `見比べて直せなかった（${reason}）` : `Could not be corrected beside its drawing (${reason})`;
}

export function readingStateNote(state: unknown, isJapanese: boolean): string {
	if (state === 'read') return isJapanese ? '記述を読み、その読みで書いた' : 'The description was read, and written from the reading';
	if (state === 'supplied') return isJapanese ? '作者が直した読みで書いた' : "Written from the author's edited reading";
	if (state === 'fallback') return isJapanese ? '読みが届かず、記述だけから書いた' : 'The reading did not answer, so it was written from the description alone';
	if (state === 'pending') return isJapanese ? '読んでいる途中' : 'Reading';
	return isJapanese ? '読まずに記述だけから書いた' : 'Written from the description alone, without a reading';
}

/** The lines the anchor check dropped: each item, then each viewpoint quote. */
export function droppedReadingLines(record: DescriptionDdlRecord | null | undefined, isJapanese: boolean): string[] {
	const quoted = (text: string) => isJapanese ? `「${text}」` : `“${text}”`;
	const items = (record?.dropped_items ?? []).map((item) =>
		[item.kind, item.quote ? quoted(item.quote) : null, item.image].filter(Boolean).join(' '));
	const quotes = Object.entries(record?.dropped_quotes ?? {}).map(([name, quote]) => `${name} ${quoted(quote)}`);
	return [...items, ...quotes];
}

/** Who a drawn figure is, as the round records it. */
export function figureWhoLabel(who: unknown, isJapanese: boolean): string {
	if (who === 'speaker') return isJapanese ? '語り手' : 'speaker';
	if (who === 'speaker_part') return isJapanese ? '語り手の体の一部' : "part of the speaker's body";
	if (who === 'addressee') return isJapanese ? '語りかける相手' : 'addressee';
	if (who === 'third') return isJapanese ? 'ほかの人' : 'someone else';
	return typeof who === 'string' ? who : '';
}
