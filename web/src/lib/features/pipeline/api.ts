import type { CanvasAspectId } from '$lib/plugins/system/canvas-aspect';
import type { PaintResult, Seed } from '$lib/features/run/current-work';
import type { ApiFetch } from '$lib/transport/api-fetch';
import { groupLeftOutSentences, type PipelineDiagnostic, type PipelineHistoryDiagnostics, type PluginDiagnostic } from './diagnostics';
import type { ImportedPlugin } from '../ddl-editor/ddl-import';
import type { CompositionMode, DescriptionDdlRecord, DrawRoute } from '$lib/draw-route';

export type PipelineAuthority = {
	revision: string;
	origin: string;
	authority: 'description_authoritative' | 'ddl_authoritative';
};

export type PipelinePhase = {
	tag: string;
	reason?: string;
	candidate?: { source: string };
	proposal_digest?: string;
	unread_words_not_kept?: { hole_id: string; words: string[] }[];
};

export type PipelineResult = PaintResult & {
	ddl?: string | null;
	thinking?: string | null;
	render_diagnostics?: Record<string, unknown> | null;
	resource_execution?: Record<string, unknown> | null;
	pipeline_diagnostics?: { plugin_diagnostics?: PluginDiagnostic[]; render_warnings?: unknown[] } | null;
};

/**
 * The model call a running execution is waiting on. The shared core numbers
 * the attempt and sets its budget; the server adds the deadline once it has
 * begun the attempt.
 */
export type PipelineProviderAttempt = {
	action: string;
	/** One-based. */
	attempt: number;
	max_attempts: number;
	/** The completion check refused the previous proposal, so this call asks again with its reasons. */
	asked_again?: boolean;
	delay_ms?: string;
	timeout_ms?: string;
	/** Epoch ms when the attempt gives up. */
	deadline_at?: number;
};

export type PipelineHoleCompletionCheck = {
	results: { hole_id: string; status: 'validated' | 'rejected' | 'unresolved'; reason: string | null; source?: string }[];
};

export type PipelineView = {
	view?: { reason: string | null; message_key: string | null; reason_stage: string | null;
		provider_failure?: PipelineView['provider_failure'] | null;
		show_provider_cause: boolean | null; display_provider_failure: PipelineView['provider_failure'] | null;
		proposal: PipelinePhase | null; hole_completion_issues: { hole_id: string; source: string; reason: string }[] | null;
		can_cancel: boolean | null; running: boolean | null };
	next?: { kind: string; cancel_interrupted_send: boolean | null; render_required_if_not_present: boolean | null };
	plugin_offers?: import('../canvas/plugin-offers').PluginOfferRecord[];
	image_ddl?: Record<string, unknown> | null;
	/** How the description is drawn; absent on a view from before the route. */
	route?: DrawRoute;
	/** Read and draw's record, as the core keeps it (SPEC 12.6.7). */
	description_ddl?: DescriptionDdlRecord | null;
	image_provenance?: string | null;
	image_failure?: PipelineErrorDetail | null;
	execution_id: string;
	variation_id: string;
	sequence?: string;
	authority: PipelineAuthority;
	description: string;
	catalog_diagnostics?: unknown[];
	document: { source: string; language: string } | null;
	phase: PipelinePhase;
	delivery: {
		score: unknown;
		upstream_diagnostics: unknown[];
		downstream_diagnostics: unknown[];
		resource_omissions: unknown[];
		relation_omissions: unknown[];
	} | null;
	busy: boolean;
	provider_attempt?: PipelineProviderAttempt;
	progress?: Omit<import('../../paintStream.ts').PaintProgressEvent, 'event'> | null;
	hole_completion_check?: PipelineHoleCompletionCheck;
	/** The last model-call failure, kept so a failed stage can say what happened. */
	provider_failure?: { failure: string; stage: string; attempt: number; elapsed_ms?: number; detail?: string; chatgpt?: { code: string; action: string; request_id?: string; param?: string } };
	rendered: { svg: string } | null;
	current_render_refusal?: PipelineErrorDetail | null;
	result: PipelineResult | null;
};

export type PipelineOptions = {
    placement_draft?:string;
	imported_plugins?: ImportedPlugin[];
	/** How a description is drawn; left out, a fork takes its parent's. */
	route?: DrawRoute;
	/** The composition and laws inside read and draw; left out, a fork takes its parent's. */
	composition?: CompositionMode;
	placement?: 'words' | 'numbers';
	/** The process words inside read and draw (P9, 2026-12-06): only a new
	 *  work without a parent sends them; left out, a fork takes its parent's. */
	kotei?: 'on' | 'off';
	composition_form?: string;
	/** The main law the author names for this run (any law but B21); not inherited. */
	composition_main_law?: string;
	/** The thesis the author fixes for this run (1 to 400 characters, no form or main law with it); not inherited. */
	composition_thesis?: string;
	/** Who wrote the fixed thesis; a proposed one names the request that proposed it. */
	composition_thesis_source?: 'author' | 'proposed';
	composition_thesis_prompt_digest?: string;
	save_history?: boolean;
	save_artifacts?: boolean;
	sketch?: 'off' | 'on';
	sketch_text?: string;
	stage1_model?: string;
	stage2_model?: string;
	instruction_lang?: string;
	ui_lang?: string;
	catalog_id?: string;
	catalog_mode?: string;
	canvas_aspect?: CanvasAspectId;
	/** Fit into the paper, clear a parent's fit, or inherit it when omitted. */
	canvas_fit?: 'contain' | 'none';
	render_seed?: Seed;
	composition_seed?: Seed;
	wild?: boolean;
	history_display_label?: string;
	batch_line_number?: number;
	batch_run_id?: string;
	batch_lease?: string;
	lineage_parent_node_id?: string;
	derivation_kind?: string;
	derivation_metadata?: Record<string, unknown>;
	/** Name a new work from its description first (the author's setting, 2026-11-28). */
	auto_title?: boolean;
	count_generation?: boolean;
};

export type PipelineErrorDetail = {
	code?: string;
	reason?: string;
	measured?: 'final' | 'intermediate';
	limit_mib?: number;
	limit_bytes?: number;
	message?: string;
	current_revision?: string;
	current_view?: PipelineView;
};

export function pipelineViewFromErrorDetail(detail: unknown): PipelineView | null {
	if (!detail || typeof detail !== 'object' || !('current_view' in detail)) return null;
	const view = (detail as { current_view?: unknown }).current_view;
	if (!view || typeof view !== 'object') return null;
	return view as PipelineView;
}

export class PipelineApiError extends Error {
	readonly status: number;
	readonly detail: PipelineErrorDetail;

	constructor(status: number, detail: PipelineErrorDetail) {
		super(detail.message ?? detail.code ?? detail.reason);
		this.name = 'PipelineApiError';
		this.status = status;
		this.detail = detail;
	}
}

type VariationKind = 'description' | 'direct_ddl';

export type UploadedPipelineImage = {
	image_id: string;
	thumbnail: string;
	original_width: number;
	original_height: number;
	width: number;
	height: number;
	nearest_format_id: string;
};

export class PipelineApi {
	private readonly apiFetch: ApiFetch;
	private readonly base: string;

	constructor(apiFetch: ApiFetch, base = '/api/pipeline') {
		this.apiFetch = apiFetch;
		this.base = base;
	}

	private async request<T>(path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
		const response = await this.apiFetch(this.base + path, {
			method: body === undefined ? 'GET' : 'POST',
			signal,
			headers: body === undefined ? {} : { 'Content-Type': 'application/json' },
			body: body === undefined ? undefined : JSON.stringify(body),
		});
		if (!response.ok) {
			const payload = await response.json().catch(() => ({})) as { detail?: string | PipelineErrorDetail };
			const detail = typeof payload.detail === 'string'
				? { code: payload.detail }
				: payload.detail ?? { code: `http_${response.status}` };
			throw new PipelineApiError(response.status, detail);
		}
		return response.json() as Promise<T>;
	}

	start(kind: VariationKind, text: string, options: PipelineOptions, signal?: AbortSignal) {
		return this.request<PipelineView>('/variations', {
			kind,
			text,
			canvas_format_id: options.canvas_aspect,
			options,
		}, signal);
	}

	async uploadImage(file: File, signal?: AbortSignal): Promise<UploadedPipelineImage> {
		const response = await this.apiFetch(this.base + '/images', {
			method: 'POST', signal,
			headers: { 'Content-Type': 'application/octet-stream' },
			body: file,
		});
		if (!response.ok) {
			const payload = await response.json().catch(() => ({})) as { detail?: string | PipelineErrorDetail };
			throw new PipelineApiError(response.status, typeof payload.detail === 'string'
				? { code: payload.detail } : payload.detail ?? { code: `http_${response.status}` });
		}
		return response.json() as Promise<UploadedPipelineImage>;
	}

	startImage(imageId: string, provenance: string, canvasFormatId: string, options: PipelineOptions, signal?: AbortSignal) {
		return this.request<PipelineView>('/variations', {
			kind: 'image', text: provenance, image_id: imageId,
			canvas_format_id: canvasFormatId, options,
		}, signal);
	}

	load(variationId: string, signal?: AbortSignal) {
		return this.request<PipelineView>(`/variations/${encodeURIComponent(variationId)}`, undefined, signal);
	}

	historyLink(historyId: string, signal?: AbortSignal) {
		return this.request<{ variation_id: string; revision: string }>(
			`/history/${encodeURIComponent(historyId)}`,
			undefined,
			signal,
		);
	}

	forkLegacy(historyId: string, kind: VariationKind, text: string, options: PipelineOptions, signal?: AbortSignal) {
		return this.request<PipelineView>(`/legacy/${encodeURIComponent(historyId)}/fork`, {
			kind,
			text,
			canvas_format_id: options.canvas_aspect,
			options,
		}, signal);
	}

	reposition(historyId: string, source: string, indices: number[], stage1_model?: string, placement_draft?: string, wild?: boolean) {
		return this.request<PipelineView>(`/history/${encodeURIComponent(historyId)}/reposition`, { interactive:true, source, indices, stage1_model, placement_draft, wild });
	}

	forkHistory(historyId: string, kind: VariationKind, text: string, options: PipelineOptions, signal?: AbortSignal) {
		return this.request<PipelineView>(`/history/${encodeURIComponent(historyId)}/fork`, {
			kind,
			text,
			options,
		}, signal);
	}

	forkDescription(view: PipelineView, description: string, options: PipelineOptions, signal?: AbortSignal) {
		return this.request<PipelineView>(`/variations/${encodeURIComponent(view.variation_id)}/fork-description`, {
			expected_revision: view.authority.revision,
			description,
			options,
		}, signal);
	}

	authorDdl(view: PipelineView, source: string, options: PipelineOptions, signal?: AbortSignal) {
		return this.request<PipelineView>(`/executions/${encodeURIComponent(view.execution_id)}/author-ddl`, {
			source,
			expected_revision: view.authority.revision,
			options,
		}, signal);
	}

	command(view: PipelineView, command: Record<string, unknown>, signal?: AbortSignal) {
		return this.request<PipelineView>(`/executions/${encodeURIComponent(view.execution_id)}/commands`, command, signal);
	}

	discard(executionId: string, revision?: string) {
		return this.request<{ outcome: string; reason?: string }>(
			`/executions/${encodeURIComponent(executionId)}/discard`, revision ? { revision } : {},
		);
	}
}

export function pipelineDiagnostics(
	view: PipelineView | null,
	saved: PipelineHistoryDiagnostics | null | undefined = null,
): PipelineDiagnostic[] {
	const catalog = (view?.catalog_diagnostics ?? []).map((value) => ({ channel: 'catalog' as const, value }));
	const delivery = view ? view.delivery : saved;
	const renderDiagnostics = view ? view.result?.render_diagnostics : saved?.render_diagnostics;
	const resourceExecution = view ? view.result?.resource_execution : saved?.resource_execution;
	const recordArray = (record: Record<string, unknown> | null | undefined, field: string): unknown[] => {
		const value = record?.[field];
		return Array.isArray(value) ? value : [];
	};
	const plugins = (view ? view.result?.pipeline_diagnostics?.plugin_diagnostics : saved?.plugin_diagnostics) ?? [];
	const warnings = (view ? view.result?.pipeline_diagnostics?.render_warnings : saved?.render_warnings) ?? [];
	// A plugin sentence's explanation replaces the compiler's generic entry for the same source range.
	const explained = (value: unknown) => {
		const span = (value as { span?: { start_byte?: unknown; end_byte?: unknown } } | null)?.span;
		return typeof span?.start_byte === 'number' && typeof span.end_byte === 'number' && plugins.some((plugin) => plugin.start_byte < (span.end_byte as number) && plugin.end_byte > (span.start_byte as number));
	};
	return groupLeftOutSentences([
		...plugins.map((value) => ({ channel: 'plugin' as const, value })),
		...catalog,
		...(delivery?.upstream_diagnostics ?? []).filter((value) => !explained(value)).map((value) => ({ channel: 'upstream' as const, value })),
		...(delivery?.downstream_diagnostics ?? []).map((value) => ({ channel: 'downstream' as const, value })),
		...(delivery?.resource_omissions ?? []).map((value) => ({ channel: 'resource' as const, value })),
		...(delivery?.relation_omissions ?? []).map((value) => ({ channel: 'relation' as const, value })),
		...recordArray(renderDiagnostics, 'diagnostics').map((value) => ({ channel: 'render' as const, value })),
		...recordArray(resourceExecution, 'omissions').map((value) => ({ channel: 'resource' as const, value })),
		...recordArray(resourceExecution, 'relation_omissions').map((value) => ({ channel: 'relation' as const, value })),
		...warnings.map((value) => ({ channel: 'warning' as const, value })),
	]);
}

export function pipelinePatch(view: PipelineView | null): PipelinePhase | null {
	return view?.view?.proposal ?? null;
}
