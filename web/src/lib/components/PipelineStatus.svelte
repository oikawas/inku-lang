<script lang="ts">
	import { getLang, t } from '$lib/i18n/index.svelte';
	import type { PipelinePhase } from '$lib/features/pipeline/api';
	import { formatPipelineDiagnostic, renderNotices, type PipelineDiagnostic } from '$lib/features/pipeline/diagnostics';
	import { imageFailureText, pipelineAttentionText, type PipelineProviderFailure } from '$lib/features/pipeline/attention';
	import type { HoleCompletionIssue } from '$lib/features/pipeline/hole-completion';
	import type { PluginNameEntry } from '$lib/plugin-names';

	type Props = {
		patch: PipelinePhase | null;
		committedDdl: string;
		diagnostics: PipelineDiagnostic[];
		pluginEntries?: PluginNameEntry[];
		diagnosticsUnavailable: boolean;
		busy: boolean;
		/** Why the last press of a button here did not go through. */
		actionError?: string | null;
		reason: string | null;
		messageKey?: string | null;
		providerFailure?: PipelineProviderFailure | null;
		// The subscriber's usage page, from the Server's sign-in services.
		usageUrl?: string | null;
		completionIssues?: HoleCompletionIssue[];
		interruptedSend?: boolean;
		onCancelInterrupted: () => void;
		onApprove: () => void | Promise<void>;
		onDecline: () => void | Promise<void>;
	};

	let {
		patch,
		committedDdl,
		diagnostics,
		pluginEntries = [],
		diagnosticsUnavailable,
		busy,
		actionError = null,
		reason,
		messageKey = null,
		providerFailure = null,
		usageUrl = null,
		completionIssues = [],
		interruptedSend = false,
		onCancelInterrupted,
		onApprove,
		onDecline,
	}: Props = $props();
</script>

{#if interruptedSend}
	<section class="pipeline-notice" role="status">
		<p>{t().pipelineInterruptedSend}</p>
		<button type="button" onclick={onCancelInterrupted}>{t().pipelineCancelInterruptedSend}</button>
	</section>
{/if}

{#if actionError && (interruptedSend || !patch)}
	<p class="pipeline-attention pipeline-action-error" role="alert">{actionError}</p>
{/if}

{#if patch}
	<section class="pipeline-notice" aria-labelledby="pipeline-patch-title">
		<h3 id="pipeline-patch-title">{t().pipelinePatchTitle}</h3>
		<p>{t().pipelinePatchHint}</p>
		<div class="pipeline-comparison">
			<div><strong>{t().pipelineCommittedDdl}</strong><pre>{committedDdl}</pre></div>
			<div><strong>{t().pipelineProposedDdl}</strong><pre>{patch.candidate?.source ?? ''}</pre></div>
		</div>
		{#if patch.unread_words_not_kept?.some((entry) => entry.words.length > 0)}
			<div class="pipeline-unread-not-kept">
				<h4>{t().pipelineUnreadNotKeptTitle}</h4>
				<p>{t().pipelineUnreadNotKeptHint}</p>
				<code>{patch.unread_words_not_kept.flatMap((entry) => entry.words).join(getLang() === 'ja' ? '、' : ', ')}</code>
			</div>
		{/if}
		<div class="pipeline-actions">
			<button type="button" disabled={busy} onclick={onApprove}>{t().pipelineApprove}</button>
			<button type="button" disabled={busy} onclick={onDecline}>{t().pipelineDecline}</button>
		</div>
		{#if actionError && !interruptedSend}<p class="pipeline-attention pipeline-action-error" role="alert">{actionError}</p>{/if}
	</section>
{/if}

{#if completionIssues.length > 0}
	<section class="pipeline-notice" aria-labelledby="pipeline-completion-title">
		<h3 id="pipeline-completion-title">{t().pipelineCompletionIssuesTitle}</h3>
		<ul class="pipeline-completion-issues">
			{#each completionIssues as issue (issue.holeId)}
				<li>
					{#if issue.source}<pre>{issue.source}</pre>{/if}
					<p>{issue.reason}</p>
				</li>
			{/each}
		</ul>
	</section>
{/if}

{#each renderNotices(diagnostics) as notice}
	<p class="pipeline-attention" role="status">{t().pipelineRenderNotice(notice.kind, notice.name)}</p>
{/each}

{#if diagnostics.length > 0}
	<details class="pipeline-notice">
		<summary>{t().pipelineDiagnostics}</summary>
		<ul class="pipeline-diagnostic-list">
			{#each diagnostics as diagnostic}
				<li>
					<p>{formatPipelineDiagnostic(diagnostic, t(), pluginEntries)}</p>
					<details>
						<summary>{t().pipelineDiagnosticDetails}</summary>
						<pre>{JSON.stringify(diagnostic.value, null, 2)}</pre>
					</details>
				</li>
			{/each}
		</ul>
	</details>
{/if}

{#if diagnosticsUnavailable}
	<p class="pipeline-attention" role="status">{t().pipelineDiagnosticsUnavailable}</p>
{/if}

{#if reason}
	<p class="pipeline-attention" role="status">{messageKey === 'imageDdlFailed' ? imageFailureText(providerFailure, t()) : pipelineAttentionText(reason, providerFailure, t())}</p>
	{#if messageKey !== 'imageDdlFailed' && providerFailure?.chatgpt?.action === 'usage' && usageUrl}
		<a href={usageUrl} target="_blank" rel="noopener noreferrer">{t().chatgptManageUsage}</a>
	{/if}
{/if}

<style>
	.pipeline-notice { margin-top: .75rem; padding: .75rem; border: 1px solid var(--border, #bbb); border-radius: .5rem; }
	.pipeline-notice h3 { margin: 0 0 .4rem; font-size: .95rem; }
	.pipeline-notice p { margin: .3rem 0 .7rem; }
	.pipeline-diagnostic-list { margin: .55rem 0 0; padding-left: 1.25rem; }
	.pipeline-diagnostic-list li + li { margin-top: .7rem; }
	.pipeline-diagnostic-list p { margin: 0 0 .25rem; }
	.pipeline-completion-issues { margin: .55rem 0 0; padding-left: 1.25rem; }
	.pipeline-completion-issues li + li { margin-top: .7rem; }
	.pipeline-completion-issues pre { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; font: inherit; }
	.pipeline-comparison { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: .6rem; }
	.pipeline-comparison pre, .pipeline-diagnostic-list pre { max-height: 15rem; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; margin: .3rem 0; padding: .55rem; background: color-mix(in srgb, currentColor 6%, transparent); }
	.pipeline-unread-not-kept { margin-top: .75rem; }
	.pipeline-unread-not-kept h4 { margin: 0; font-size: .9rem; }
	.pipeline-unread-not-kept code { white-space: pre-wrap; overflow-wrap: anywhere; }
	.pipeline-actions { display: flex; gap: .5rem; margin-top: .6rem; }
	.pipeline-actions button { padding: .45rem .7rem; }
	.pipeline-attention { margin: .65rem 0 0; color: var(--danger, #a12d27); }
	.pipeline-action-error { white-space: pre-line; }
	@media (max-width: 40rem) { .pipeline-comparison { grid-template-columns: 1fr; } }
</style>
