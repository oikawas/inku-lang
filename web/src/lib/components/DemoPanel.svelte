<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import { pickerSelection, qualifiedModelRef, type Provider, type ProviderGroup } from '$lib/models';
	import { demoInstructionModelGroups, type DemoSettings } from '$lib/demo';
	import PaintButton from './PaintButton.svelte';
	import RunStatus from './RunStatus.svelte';
	import ModelCardPicker from './ModelCardPicker.svelte';
	import type { Snippet } from 'svelte';
	import type { ProviderAttemptCount } from '$lib/paintStream';

	type Props = {
		settings: DemoSettings;
		/* The shared button row and settings readout, rendered by the parent.
		   Named apart from `settings`, which is this tab's own run settings. */
		inputSettings?: Snippet;
		providerGroups: ProviderGroup[];
		running: boolean;
		timedOut: boolean;
		liveMs: number;
		runTokensIn: number | null;
		runTokensOut: number | null;
		runAttempt?: ProviderAttemptCount | null;
		runProgress?: import('$lib/paintStream').PaintProgressEvent | null;
		waitingSeconds: number | null;
		currentLiveMs: number | null;
		currentElapsedMs: number | null;
		currentTokensIn: number | null;
		currentTokensOut: number | null;
		totalElapsedMs: number;
		totalTokensIn: number;
		totalTokensOut: number;
		demoRenderCount: number;
		generatedPrompt: string;
		generatedDdlHighlighted: string;
		canSaveCurrent: boolean;
		savingCurrent: boolean;
		actionDisabled: boolean;
		drawingStage1ModelLabel: string;
		drawingStage2ModelLabel: string;
		saveStatus: string | null;
		error: string | null;
		onSettingsChange: (settings: DemoSettings) => void | Promise<void>;
		onSaveCurrent: () => void | Promise<void>;
		onStart: () => void | Promise<void>;
		onStop: () => void;
	};

	let {
		settings = $bindable(),
		inputSettings,
		providerGroups,
		running,
		timedOut,
		liveMs,
		runTokensIn,
		runTokensOut,
		runAttempt = null,
		runProgress = null,
		waitingSeconds,
		currentLiveMs,
		currentElapsedMs,
		currentTokensIn,
		currentTokensOut,
		totalElapsedMs,
		totalTokensIn,
		totalTokensOut,
		demoRenderCount,
		generatedPrompt,
		generatedDdlHighlighted,
		canSaveCurrent,
		savingCurrent,
		actionDisabled,
		drawingStage1ModelLabel,
		drawingStage2ModelLabel,
		saveStatus,
		error,
		onSettingsChange,
		onSaveCurrent,
		onStart,
		onStop,
	}: Props = $props();

	const promptProviderGroups = $derived(demoInstructionModelGroups(providerGroups));
	const promptSelection = $derived(pickerSelection(promptProviderGroups, qualifiedModelRef(settings.prompt_provider, settings.prompt_model)));

	function updateSettings(patch: Partial<DemoSettings>) {
		settings = { ...settings, ...patch };
		void onSettingsChange(settings);
	}

	function stepInterval(delta: number) {
		const next = Math.max(1, Math.min(999, Math.round(settings.interval_seconds + delta)));
		updateSettings({ interval_seconds: next });
	}

	function stepTimeoutMinutes(delta: number) {
		const currentMinutes = Math.round(settings.timeout_seconds / 60);
		const nextMinutes = Math.max(1, Math.min(1440, currentMinutes + delta));
		updateSettings({ timeout_seconds: nextMinutes * 60 });
	}

	function formatMs(ms: number | null) {
		if (ms === null) return t().demoStatsPending;
		return `${(ms / 1000).toFixed(1)}s`;
	}

	function formatTokens(input: number | null, output: number | null) {
		if (input === null || output === null) return t().demoStatsPending;
		return `${input}->${output}tok`;
	}

	function formatDuration(seconds: number) {
		const hours = Math.floor(seconds / 3600);
		const minutes = Math.floor((seconds % 3600) / 60);
		const remainingSeconds = seconds % 60;
		return [hours, minutes, remainingSeconds].map((value) => String(value).padStart(2, '0')).join(':');
	}

	const displayedCurrentMs = $derived(currentElapsedMs ?? currentLiveMs);
	const timeoutRemainingSeconds = $derived(Math.max(0, settings.timeout_seconds - Math.floor(liveMs / 1000)));
	const runStatusLabel = $derived([
		t().demoRunning,
		t().demoTimeoutRemaining(formatDuration(timeoutRemainingSeconds)),
		...(waitingSeconds !== null ? [t().demoWaiting(waitingSeconds)] : []),
	].join(' · '));
</script>

<div class="demo-panel">
	<div class="demo-grid">
		<label class="wide seed-field">
			<span class="seed-label"><strong>{t().demoSectionLabel}</strong>{t().demoSectionHint}</span>
			<textarea
				value={settings.seed_phrase}
				rows="3"
				disabled={running}
				spellcheck="false"
				oninput={(event) => updateSettings({ seed_phrase: (event.currentTarget as HTMLTextAreaElement).value })}
			></textarea>
		</label>
		<div class="wide"><ModelCardPicker label={t().demoPromptModel} selectedModel={qualifiedModelRef(settings.prompt_provider, settings.prompt_model)} providerGroups={promptProviderGroups} disabled={running} onSelect={(provider: Provider, model: string) => updateSettings({ prompt_provider: provider, prompt_model: model })} /></div>
		<!-- The shared button row and the settings readout follow the model that
		     reads the seed phrase, so the tab is read top to bottom in the order
		     it is filled in. -->
		<div class="wide demo-shared-settings">{@render inputSettings?.()}</div>
		<label class="check-row">
			<input
				type="checkbox"
				checked={settings.save_db}
				disabled={running}
				onchange={(event) => updateSettings({ save_db: (event.currentTarget as HTMLInputElement).checked })}
			/>
			<span>{t().demoSaveDb}</span>
		</label>
		<label class="check-row">
			<input
				type="checkbox"
				checked={settings.save_files}
				disabled={running}
				onchange={(event) => updateSettings({ save_files: (event.currentTarget as HTMLInputElement).checked })}
			/>
			<span>{t().demoSaveFiles}</span>
		</label>
		<label for="demo-interval">
			<span>{t().demoInterval}</span>
			<div class="interval-control">
				<button type="button" class="step-btn" disabled={running || settings.interval_seconds <= 1} aria-label={t().stepDown(t().demoInterval)} onclick={() => stepInterval(-1)}>−</button>
				<input
					id="demo-interval"
					class="interval-input"
					type="number"
					min="1"
					max="999"
					value={settings.interval_seconds}
					disabled={running}
					oninput={(event) => updateSettings({ interval_seconds: Math.max(1, Math.min(999, Number((event.currentTarget as HTMLInputElement).value) || 1)) })}
				/>
				<button type="button" class="step-btn" disabled={running || settings.interval_seconds >= 999} aria-label={t().stepUp(t().demoInterval)} onclick={() => stepInterval(1)}>+</button>
			</div>
		</label>
		<label for="demo-timeout">
			<span>{t().demoTimeout}</span>
			<div class="interval-control">
				<button type="button" class="step-btn" disabled={running || settings.timeout_seconds <= 60} aria-label={t().stepDown(t().demoTimeout)} onclick={() => stepTimeoutMinutes(-1)}>−</button>
				<input
					id="demo-timeout"
					class="interval-input"
					type="number"
					min="1"
					max="1440"
					value={Math.round(settings.timeout_seconds / 60)}
					disabled={running}
					oninput={(event) => updateSettings({ timeout_seconds: Math.max(1, Math.min(1440, Number((event.currentTarget as HTMLInputElement).value) || 1)) * 60 })}
				/>
				<button type="button" class="step-btn" disabled={running || settings.timeout_seconds >= 86400} aria-label={t().stepUp(t().demoTimeout)} onclick={() => stepTimeoutMinutes(1)}>+</button>
			</div>
		</label>
	</div>

	<div class="demo-actions">
		{#if running}
			<RunStatus
				label={runStatusLabel}
				stage1Model={drawingStage1ModelLabel}
				stage2Model={drawingStage2ModelLabel}
				elapsedMs={liveMs}
				tokensIn={totalTokensIn || runTokensIn}
				tokensOut={totalTokensOut || runTokensOut}
				attempt={runAttempt}
				progress={waitingSeconds === null ? runProgress : null}
				onStop={onStop}
			/>
		{:else}
			<PaintButton onclick={onStart} disabled={!settings.seed_phrase.trim() || !promptSelection.selected || actionDisabled}>{t().demoStart}</PaintButton>
		{/if}
	</div>

	{#if running || demoRenderCount > 0}
		<div class="demo-stats">
			<div class="stats-row">
				<span class="stats-label">{t().demoTotalStats}</span>
				<span>{formatMs(totalElapsedMs)} / {formatTokens(totalTokensIn, totalTokensOut)}</span>
				{#if demoRenderCount > 0}<span class="stats-count">{t().demoRenderCount(demoRenderCount)}</span>{/if}
			</div>
			{#if running}
				<div class="stats-row">
					<span class="stats-label">{t().demoCurrentStats}</span>
					<span>{formatMs(displayedCurrentMs)} / {formatTokens(currentTokensIn, currentTokensOut)}</span>
				</div>
			{/if}
		</div>
	{/if}

	<div class="demo-save-row">
		<button class="ghost-btn" onclick={onSaveCurrent} disabled={!canSaveCurrent || savingCurrent}>
			{savingCurrent ? t().historyLoading : t().demoSaveCurrent}
		</button>
		{#if saveStatus}<span>{saveStatus}</span>{/if}
	</div>

	{#if timedOut}<p class="status-text">{t().demoTimedOut}</p>{/if}
	{#if error}<p class="error-text">{error}</p>{/if}

	<div class="demo-observe">
		<div class="observe-block">
			<div class="observe-title">{t().demoGeneratedPrompt}</div>
			<div class="observe-body text">{generatedPrompt || '—'}</div>
		</div>
		<div class="observe-block">
			<div class="observe-title">{t().demoGeneratedDdl}</div>
			<div class="observe-body ddl">{@html generatedDdlHighlighted || '—'}</div>
		</div>
	</div>
</div>

<style>
	.demo-panel { display: flex; flex-direction: column; gap: 16px; font-size: var(--ui-font-size-14); }
	/* The seed phrase leads the panel, so its label carries the section heading
	   and matches the label over the description box in InputPanel. */
	.seed-label {
		font-size: var(--ui-font-size-14);
		line-height: 1.5;
		color: var(--fg2);
	}
	.seed-label strong { font-weight: 600; color: var(--fg); }
	.demo-grid {

		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 14px;
	}
	label {
		display: flex;
		flex-direction: column;
		gap: 6px;
		color: var(--fg2);
		font-size: var(--ui-font-size-14);
	}
	.check-row {
		flex-direction: row;
		align-items: center;
		min-height: 34px;
	}
	.wide { grid-column: 1 / -1; }
	/* The parent lays these two out with a 6px column gap; the grid gap is 8px. */
	.demo-shared-settings { display: flex; flex-direction: column; gap: 6px; }
	input,
	textarea {
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg);
		font: inherit;
		font-size: var(--ui-font-size-14);
		padding: 8px 10px;
	}
	textarea { resize: vertical; line-height: 1.5; }
	.interval-control {
		display: inline-grid;
		grid-template-columns: 26px 4.5em 26px;
		align-items: stretch;
		gap: 6px;
		width: max-content;
	}
	.interval-input {
		width: 4.5em;
		text-align: right;
		font-variant-numeric: tabular-nums;
	}
	.step-btn {
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg2);
		font: inherit;
		font-size: var(--ui-font-size-14);
		line-height: 1;
		cursor: pointer;
	}
	.step-btn:disabled { opacity: 0.42; cursor: not-allowed; }
	.demo-actions {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.demo-stats {
		display: grid;
		gap: 6px;
		padding: 10px 12px;
		border: 1px solid var(--border);
		border-radius: var(--r);
		background: var(--bg2);
		color: var(--fg2);
		font-size: var(--ui-font-size-13);
		font-variant-numeric: tabular-nums;
	}
	.stats-row {
		display: flex;
		align-items: center;
		gap: 12px;
		min-width: 0;
	}
	.stats-label {
		color: var(--fg3);
		min-width: 4.5em;
	}
	.stats-count {
		color: var(--fg3);
		margin-left: auto;
	}
	.demo-save-row {
		display: flex;
		align-items: center;
		gap: 8px;
		color: var(--fg3);
		font-size: var(--ui-font-size-13);
		min-height: 32px;
	}
	.status-text {
		margin: 0;
		color: var(--fg2);
		font-size: var(--ui-font-size-14);
	}
	.error-text {
		margin: 0;
		color: var(--danger);
		font-size: var(--ui-font-size-14);
	}
	.demo-observe { display: flex; flex-direction: column; gap: 12px; }
	.observe-block {
		border: 1px solid var(--border);
		border-radius: var(--r);
		background: var(--bg2);
		overflow: hidden;
	}
	.observe-title {
		padding: 8px 10px;
		border-bottom: 1px solid var(--border);
		color: var(--fg3);
		font-size: var(--ui-font-size-12);
		text-transform: uppercase;
		letter-spacing: 0.08em;
	}
	.observe-body {
		min-height: 72px;
		max-height: 200px;
		overflow: auto;
		padding: 10px;
		color: var(--fg);
		font-size: var(--ui-font-size-14);
		line-height: 1.55;
		white-space: pre-wrap;
	}
</style>
