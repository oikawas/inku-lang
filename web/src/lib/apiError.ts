import type { LangPack } from '$lib/i18n/types';
import { pipelineAttentionText, type PipelineProviderFailure } from './features/pipeline/attention';

type ProviderFailure = {
	code: 'model_gone' | 'provider_auth' | 'provider_rate_limit' | 'provider_error';
	stage: string;
	provider_status: number;
	message: string;
};

type JsonObject = Record<string, unknown>;

const SCORE_INVALID = 'score is invalid: ';
const SCORE_NOT_RENDERABLE = 'score cannot be rendered: ';

function object(value: unknown): JsonObject | null {
	return value !== null && typeof value === 'object' && !Array.isArray(value)
		? value as JsonObject
		: null;
}

function providerFailure(value: unknown): ProviderFailure | null {
	const failure = object(value);
	if (!failure) return null;
	if (
		failure.code !== 'model_gone'
		&& failure.code !== 'provider_auth'
		&& failure.code !== 'provider_rate_limit'
		&& failure.code !== 'provider_error'
	) return null;
	if (
		typeof failure.stage !== 'string'
		|| typeof failure.provider_status !== 'number'
		|| typeof failure.message !== 'string'
	) return null;
	return failure as ProviderFailure;
}

function pipelineActionMessage(detail: JsonObject, strings: LangPack): string | null {
	if (
		detail.code !== 'pipeline_author_action_required'
		&& detail.code !== 'pipeline_patch_approval_required'
	) return null;
	const view = object(detail.current_view);
	const projection = object(view?.view);
	const reason = typeof projection?.reason === 'string' ? projection.reason : null;
	if (reason) {
		if (projection?.message_key === 'imageDdlFailed') return strings.imageDdlFailed;
		return pipelineAttentionText(reason, object(projection?.display_provider_failure) as PipelineProviderFailure | null, strings);
	}
	if (projection?.proposal || detail.code === 'pipeline_patch_approval_required') {
		return strings.pipelinePatchHint;
	}
	return typeof detail.message === 'string' && detail.message
		? detail.message
		: strings.pipelineRequestFailed;
}

const RENDER_REFUSALS = new Set([
	'resource_authority', 'performance_stopped', 'invalid_score', 'mark_too_large',
	'output_too_large', 'non_finite_value', 'invalid_saved_performance', 'internal_invariant',
]);

/** Turn a Server failure detail into one human-readable line. */
export function describeDrawingApiErrorDetail(detail: unknown, status: number, strings: LangPack, describe = describeApiErrorDetail): string {
	const code = typeof detail === 'string' ? detail : object(detail)?.code;
	return typeof code === 'string' && /^http_\d+$/.test(code)
		? strings.drawingStartFailed
		: describe(detail, status, strings);
}

export function describeApiErrorDetail(detail: unknown, status: number, strings: LangPack): string {
	const imageCode = typeof detail === 'string' ? detail : object(detail)?.code;
	if (imageCode === 'image_missing' || imageCode === 'image_expired') return strings.imageMissing;
	if (imageCode === 'image_invalid') return strings.imageInvalid;
	if (imageCode === 'image_too_large') return strings.imageTooLarge;
	if (imageCode === 'image_model_not_vision') return strings.imageVisionRequired;
	if (imageCode === 'image_ddl_failed' || imageCode === 'image_ddl_undrawable') return strings.imageDdlFailed;
	if (detail === 'render capacity is full') return strings.errorRenderBusy;
	if (detail === 'description is only labels') return strings.errorDescriptionOnlyLabels;
	// The account deletions the server refuses, said in the page's language.
	if (detail === 'user has history') return strings.errorUserHasWorks;
	if (detail === "other accounts' works derive from this user's works") return strings.errorUserIsLineageOrigin;
	if (detail === 'the last administrator cannot be removed') return strings.errorLastAdministrator;
	if (detail === 'current password is invalid') return strings.errorCurrentPasswordInvalid;
	// A model the administrator has not offered: a string from the routes that
	// call one directly, a code from the authoring pipeline.
	if (detail === 'model is not offered on this server') return strings.errorModelNotOffered;
	if (detail === 'db writes are locked') return strings.errorDbWriteLocked;
	// A Score the server will not take or the render core will not draw: the
	// headline in the page's language, the reason as the validator or the core
	// wrote it.
	if (typeof detail === 'string' && detail.startsWith(SCORE_INVALID)) {
		return strings.errorScoreInvalid(detail.slice(SCORE_INVALID.length));
	}
	if (typeof detail === 'string' && detail.startsWith(SCORE_NOT_RENDERABLE)) {
		return strings.errorScoreNotRenderable(detail.slice(SCORE_NOT_RENDERABLE.length));
	}
	if (typeof detail === 'string' && detail) return detail;

	const structured = object(detail);
	if ((structured?.reason === 'svg_output_too_large' || structured?.code === 'svg_too_large')
		&& typeof structured.limit_bytes === 'number' && Number.isFinite(structured.limit_bytes)) {
		return strings.errorGeneratedSvgTooLarge(structured.limit_bytes / 1048576);
	}
	if (structured?.code === 'generated_svg_too_large' && typeof structured.limit_mib === 'number' && Number.isFinite(structured.limit_mib)) {
		return strings.errorGeneratedSvgTooLarge(structured.limit_mib);
	}
	if (structured?.code === 'svg_limit_binding_unavailable') return strings.errorSvgLimitBindingUnavailable;
	if (typeof structured?.code === 'string' && (structured.code.startsWith('chatgpt_') || structured.code.startsWith('subscription_sharing_') || structured.code.startsWith('chatpass_'))) return strings.chatgptStatus(structured.code);
	if (structured?.code === 'model_not_offered') return strings.errorModelNotOffered;
	// A redraw from the description of a work its edited DDL holds.
	if (structured?.code === 'description_locked') return strings.descriptionLockedReason;
	// A work saved in the words of the retired Saijiki (v1), before its migration.
	if (structured?.code === 'saijiki_migration_required') return strings.errorSaijikiMigrationRequired;
	// The render core's reasons for not drawing a Score again; its own words
	// stay in the server log.
	if (typeof structured?.code === 'string' && RENDER_REFUSALS.has(structured.code)) {
		return strings.errorScoreNotRenderable(strings.renderRefusalReason(structured.code));
	}
	if (structured) {
		const pipelineMessage = pipelineActionMessage(structured, strings);
		if (pipelineMessage) return pipelineMessage;
	}

	const failure = providerFailure(detail);
	if (failure) {
		const stage = failure.stage === 'interpret' ? strings.runStatusStage1 : strings.runStatusStage2;
		const headline =
			failure.code === 'model_gone'
				? strings.errorModelGone(stage)
				: failure.code === 'provider_auth'
					? strings.errorProviderAuth(stage)
					: failure.code === 'provider_rate_limit'
						? strings.errorProviderRateLimit(stage)
						: strings.errorProviderOther(stage, failure.provider_status);
		return `${headline}\n${failure.message}`;
	}

	if (typeof structured?.message === 'string' && structured.message) return structured.message;
	return `HTTP ${status}`;
}
