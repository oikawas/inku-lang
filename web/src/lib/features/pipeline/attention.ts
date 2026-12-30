// The line that tells the author a run stopped and why.
//
// The phase names the stage that failed; the model's own failure, which the
// running view keeps as `provider_failure`, says what happened to it. A run
// whose every Stage 1 attempt timed out used to end with only "the
// description could not be interpreted".
import type { LangPack } from '../../i18n/types';

/** The shared view has already chosen whether a reason should be shown. */
export function pipelineAttentionReason(view: { reason?: unknown } | null | undefined): string | null {
	return typeof view?.reason === 'string' && view.reason ? view.reason : null;
}

export type PipelineProviderFailure = {
	failure?: unknown;
	stage?: unknown;
	attempt?: unknown;
	detail?: unknown;
	chatgpt?: { code?: string; action?: string; request_id?: string; param?: string };
};

export function imageFailureText(failure: PipelineProviderFailure | null | undefined, strings: LangPack): string {
	return failure?.failure === 'provider_rejected' && failure.chatgpt == null && failure.detail == null
		? strings.imageDdlFailed + (strings.code === 'ja' ? '' : ' ') + strings.imageProviderRejected
		: strings.imageDdlFailed;
}

export function pipelineAttentionText(
	reason: string,
	failure: PipelineProviderFailure | null | undefined,
	strings: LangPack
): string {
	const base = `${strings.pipelineNeedsAttention} ${strings.pipelineAttentionReason(reason)}`;
	// Only a failure of the stage that stopped explains it; an earlier stage's
	// retry that later succeeded does not.
	if (!failure || typeof failure.failure !== 'string') return base;
	if (failure.chatgpt?.code) return base + ' ' + strings.chatgptStatus(failure.chatgpt.code);
	const attempts = typeof failure.attempt === 'number' ? failure.attempt : 1;
	const detail = typeof failure.detail === 'string' ? failure.detail : null;
	return base + strings.pipelineFailureCause(failure.failure, attempts, detail);
}
