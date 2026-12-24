import { composeFallbackValue } from '../../composeFallback.ts';
import { demoInstructionModelGroups, type DemoSettings } from '../../demo.ts';
import { loadedSettingsDefaults } from '../../settings-defaults';
import { qualifiedModelRef, type ProviderGroup } from '../../models.ts';
import { loadModelReferences } from '../../modelReferences';
import type { CanvasAspectId } from '../../plugins/system/canvas-aspect/index.ts';
import type { ApiFetch } from '../../transport/api-fetch.ts';
import type {
	CurrentWorkResult,
	InstructionLang,
	PaintOptions,
} from '../run/current-work.ts';

class DemoInstructionAdmissionError extends Error {}

/** The longest wait before the demo tries a failed cycle again. */
export const DEMO_RETRY_MAX_MS = 30_000;

/** How a save of the settings ended: `failed` holds why it did not go through.
 *  Null when nothing was decided: not sent, or a later save took its place. */
export type DemoSettingsSave = { failed: unknown } | 'saved' | null;

type DemoSavedWork = {
	id: string;
	at: number;
	render_hash?: string | null;
	render_hash_short?: string | null;
};

export type DemoStateDependencies = {
	apiFetch: ApiFetch;
	signedIn: () => boolean;
	instructionLang: () => InstructionLang;
	uiLang: () => string;
	describeApiError: (detail: unknown, status: number) => string;
	now?: () => number;
	sleep?: (ms: number) => Promise<void>;
	warn?: (message: string, cause: unknown) => void;
};

export type DemoRunOptions<TResult extends CurrentWorkResult> = {
	canvasAspectId: () => CanvasAspectId;
	renderOverrides: () => PaintOptions['renderOverrides'];
	paintInstruction: (prompt: string, options: PaintOptions) => Promise<TResult>;
	onLatestResult: (result: TResult, prompt: string) => void;
	onRunFinished: () => void;
	refreshAfterServerSave: () => Promise<void>;
	refreshAfterRun: () => Promise<void>;
};

export type DemoSaveOptions<TResult extends CurrentWorkResult> = {
	stage1Model: string;
	stage2Model: string;
	effectiveCatalogId: string;
	canvasAspectId: CanvasAspectId;
	instructionLang: InstructionLang;
	uiLang: string;
	savedStatus: string;
	onSaved: (result: TResult) => void;
	refreshHistory: () => Promise<void>;
};

/**
 * Route-instance owner for Demo settings, repetition, and the current result.
 *
 * The route lends it one-work painting and focused projection callbacks. A
 * private identity guards every write after awaited instruction or paint work,
 * so a stopped request cannot replace the next run or its Canvas projection.
 */
export class DemoState<TResult extends CurrentWorkResult = CurrentWorkResult> {
	settings = $state<DemoSettings>({ ...(loadedSettingsDefaults()?.demo_settings ?? {
		save_db: false, save_files: false, prompt_provider: '', prompt_model: '', seed_phrase: '',
		interval_seconds: 0, timeout_seconds: 0,
	}) });
	settingsLoaded = $state(false);
	generatedPrompt = $state('');
	generatedDdl = $state<string | null>(null);
	running = $state(false);
	timedOut = $state(false);
	error = $state<string | null>(null);
	saveStatus = $state<string | null>(null);
	savingCurrent = $state(false);
	currentSaved = $state(false);
	waitingSeconds = $state<number | null>(null);
	currentStartedAt: number | null = null;
	currentLiveMs = $state<number | null>(null);
	currentElapsedMs = $state<number | null>(null);
	currentTokensIn = $state<number | null>(null);
	currentTokensOut = $state<number | null>(null);
	totalElapsedMs = $state(0);
	totalTokensIn = $state(0);
	totalTokensOut = $state(0);
	renderCount = $state(0);
	// Raw, like the canvas's picture it is compared with.
	latestResult = $state.raw<TResult | null>(null);

	private readonly deps: DemoStateDependencies;
	private runIdentity = 0;
	private settingsRevision = 0;
	private settingsSave = 0;
	// The settings the server last answered or was last sent. A run saves the
	// settings at the head of every cycle; an unchanged set is not sent again
	// (11-28 review E6: a PUT every 30 s, every second at the shortest).
	private savedSettingsJson: string | null = null;
	/** Why the settings could not be read. Until they are, no change of them is sent. */
	private loadFailure: { failed: unknown } | null = null;
	private activeRefreshAfterRun: (() => Promise<void>) | null = null;

	constructor(deps: DemoStateDependencies) {
		this.deps = deps;
	}

	setDefaults(defaults: DemoSettings): void {
		if (!this.settingsLoaded) this.settings = { ...defaults };
	}

	get canSaveCurrent(): boolean {
		return this.latestResult !== null
			&& this.generatedPrompt.length > 0
			&& this.generatedDdl !== null
			&& !this.currentSaved;
	}

	normalizeSettings(settings: DemoSettings): DemoSettings {
		const defaults = loadedSettingsDefaults();
		const fallback = defaults?.demo_settings ?? this.settings;
		const bounds = defaults?.limits.demo_settings;
		const interval = Math.round(settings.interval_seconds || fallback.interval_seconds);
		const timeout = Math.round(settings.timeout_seconds || fallback.timeout_seconds);
		return {
			save_db: !!settings.save_db,
			save_files: !!settings.save_files,
			prompt_provider: settings.prompt_provider || fallback.prompt_provider,
			prompt_model: settings.prompt_model || fallback.prompt_model,
			seed_phrase: settings.seed_phrase.trim() || fallback.seed_phrase,
			interval_seconds: bounds ? Math.max(bounds.interval_seconds.min, Math.min(bounds.interval_seconds.max, interval)) : interval,
			timeout_seconds: bounds ? Math.max(bounds.timeout_seconds.min, Math.min(bounds.timeout_seconds.max, timeout)) : timeout,
		};
	}

	async loadSettings(): Promise<void> {
		if (!this.deps.signedIn()) {
			this.resetForSignedOut();
			return;
		}
		const revision = this.settingsRevision;
		try {
			const response = await this.deps.apiFetch('/api/auth/me/demo-settings', { cache: 'no-store' });
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			const saved = await response.json() as DemoSettings;
			await loadModelReferences([{action: 'split_ref', ref: saved.prompt_model}]);
			if (revision !== this.settingsRevision || !this.deps.signedIn()) return;
			this.settings = saved;
			this.savedSettingsJson = JSON.stringify(this.settings);
			this.settingsLoaded = true;
			this.loadFailure = null;
		} catch (cause) {
			if (revision !== this.settingsRevision) return;
			this.resetForSignedOut();
			this.loadFailure = { failed: cause };
			this.warn('failed to load demo settings', cause);
		}
	}

	async saveSettings(settings: DemoSettings): Promise<DemoSettingsSave> {
		const revision = this.settingsRevision;
		// Only the latest save applies its answer; an earlier one answering late
		// must not put back what the author changed since (11-28 review B7).
		const save = ++this.settingsSave;
		this.settings = this.normalizeSettings(settings);
		if (!this.deps.signedIn()) return null;
		if (!this.settingsLoaded) return this.loadFailure;
		try {
			await loadModelReferences([{action: 'split_ref', ref: settings.prompt_model || loadedSettingsDefaults()?.demo_settings.prompt_model || this.settings.prompt_model}]);
		} catch (cause) {
			this.warn('failed to resolve demo model', cause);
			return save === this.settingsSave && this.deps.signedIn() ? { failed: cause } : null;
		}
		if (revision !== this.settingsRevision || !this.deps.signedIn()) return null;
		const next = this.normalizeSettings(settings);
		this.settings = next;
		if (!this.deps.signedIn() || !this.settingsLoaded) return null;
		const nextJson = JSON.stringify(next);
		if (nextJson === this.savedSettingsJson) return null;
		this.savedSettingsJson = nextJson;
		try {
			const response = await this.deps.apiFetch('/api/auth/me/demo-settings', {
				method: 'PUT',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify(next),
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			const saved = await response.json() as DemoSettings;
			await loadModelReferences([{action: 'split_ref', ref: saved.prompt_model}]);
			if (revision !== this.settingsRevision || save !== this.settingsSave || !this.deps.signedIn()) return null;
			this.settings = saved;
			this.savedSettingsJson = JSON.stringify(this.settings);
			return 'saved';
		} catch (cause) {
			// Unknown what the server holds now: the next save sends again.
			if (save === this.settingsSave) this.savedSettingsJson = null;
			this.warn('failed to save demo settings', cause);
			return save === this.settingsSave && this.deps.signedIn() ? { failed: cause } : null;
		}
	}

	reconcilePromptModel(groups: ProviderGroup[], catalogLoaded: boolean): void {
		if (!catalogLoaded || !this.settingsLoaded) return;
		// The personal catalog disappears after sign-out. Keep the saved choice
		// so the next run can report that its connection is unavailable.
		if (this.settings.prompt_provider === 'chatgpt') return;
		const promptGroups = demoInstructionModelGroups(groups);
		const configured = promptGroups.some((group) =>
			group.id === this.settings.prompt_provider
			&& group.models.some((model) => model.id === this.settings.prompt_model)
		);
		if (configured) return;
		const fallbackGroup = promptGroups.find((group) => group.models.length > 0);
		const fallbackModel = fallbackGroup?.models[0]?.id;
		if (!fallbackGroup || !fallbackModel) return;
		void this.saveSettings({
			...this.settings,
			prompt_provider: fallbackGroup.id,
			prompt_model: fallbackModel,
		});
	}

	resetForSignedOut(): void {
		this.settingsRevision++;
		this.settings = { ...(loadedSettingsDefaults()?.demo_settings ?? this.settings) };
		this.savedSettingsJson = null;
		this.loadFailure = null;
		this.settingsLoaded = false;
	}

	updateLiveTime(now = this.now()): void {
		if (this.currentStartedAt !== null) this.currentLiveMs = now - this.currentStartedAt;
	}

	clearInput(): void {
		this.generatedPrompt = '';
		this.generatedDdl = null;
		this.error = null;
		this.saveStatus = null;
		this.currentSaved = false;
		this.latestResult = null;
	}

	async start(options: DemoRunOptions<TResult>): Promise<void> {
		const runId = ++this.runIdentity;
		this.activeRefreshAfterRun = options.refreshAfterRun;
		this.resetRunProjection();
		this.running = true;
		const timeoutAt = this.now() + this.normalizeSettings(this.settings).timeout_seconds * 1000;
		// Failures in a row: the retry waits 1, 2, 4 ... up to 30 seconds. It
		// retried every second until the run's time ran out, up to 24 hours
		// (11-28 review E6).
		let failures = 0;

		while (this.isCurrent(runId) && this.now() < timeoutAt) {
			const startedAt = this.now();
			this.currentStartedAt = startedAt;
			this.currentLiveMs = 0;
			this.currentElapsedMs = null;
			this.currentTokensIn = null;
			this.currentTokensOut = null;
			this.waitingSeconds = null;
			try {
				const settings = this.normalizeSettings(this.settings);
				await this.saveSettings(settings);
				if (!this.isCurrent(runId)) break;
				await loadModelReferences([{action: 'qualify_ref', provider: settings.prompt_provider, ref: settings.prompt_model}]);
				if (!this.isCurrent(runId)) break;
				const model = qualifiedModelRef(settings.prompt_provider, settings.prompt_model);
				if (!model) throw new Error('Unable to resolve the demo instruction model');
				const prompt = await this.generateInstruction(settings, model);
				if (!this.isCurrent(runId)) break;
				this.generatedPrompt = prompt;

				const result = await options.paintInstruction(prompt, {
					saveHistory: settings.save_db,
					saveArtifacts: settings.save_files,
					countGeneration: false,
					historyInput: `[demo] ${prompt}`,
					sourceText: prompt,
					displayLabel: '[demo]',
					canvasAspectId: options.canvasAspectId(),
					renderOverrides: options.renderOverrides(),
				});
				if (!this.isCurrent(runId)) break;

				this.adoptResult(result);
				failures = 0;
				options.onLatestResult(result, prompt);
				if (settings.save_db) {
					await options.refreshAfterServerSave();
					if (!this.isCurrent(runId)) break;
				}
				if (this.now() >= timeoutAt) break;

				const intervalRemainingMs = settings.interval_seconds * 1000 - (this.now() - startedAt);
				const timeoutRemainingMs = timeoutAt - this.now();
				const remainingMs = Math.max(0, Math.min(intervalRemainingMs, timeoutRemainingMs));
				const waitingForNextRender = intervalRemainingMs <= timeoutRemainingMs;
				for (let left = Math.ceil(remainingMs / 1000); left > 0 && this.isCurrent(runId); left -= 1) {
					this.waitingSeconds = waitingForNextRender ? left : null;
					await this.sleep(Math.min(1000, remainingMs));
				}
			} catch (cause) {
				if (!this.isCurrent(runId)) break;
				this.currentStartedAt = null;
				this.error = cause instanceof Error ? cause.message : String(cause);
				if (cause instanceof DemoInstructionAdmissionError) break;
				failures += 1;
				const backoffMs = Math.min(DEMO_RETRY_MAX_MS, 1000 * 2 ** Math.min(failures - 1, 5));
				const retryAt = this.now() + Math.min(backoffMs, Math.max(0, timeoutAt - this.now()));
				// One second at a time, so Stop does not wait out the backoff.
				while (this.isCurrent(runId) && this.now() < retryAt) {
					await this.sleep(Math.min(1000, retryAt - this.now()));
				}
			}
		}

		if (!this.isCurrent(runId)) return;
		await options.refreshAfterRun();
		if (!this.isCurrent(runId)) return;
		this.activeRefreshAfterRun = null;
		this.timedOut = this.now() >= timeoutAt;
		this.currentStartedAt = null;
		this.waitingSeconds = null;
		this.running = false;
		options.onRunFinished();
	}

	stop(): void {
		this.runIdentity += 1;
		const refreshAfterRun = this.activeRefreshAfterRun;
		this.activeRefreshAfterRun = null;
		this.running = false;
		this.timedOut = false;
		this.currentStartedAt = null;
		this.currentLiveMs = null;
		this.waitingSeconds = null;
		if (refreshAfterRun) void refreshAfterRun();
	}

	async saveCurrent(options: DemoSaveOptions<TResult>): Promise<void> {
		const current = this.latestResult;
		if (!current || !this.canSaveCurrent || this.savingCurrent) return;
		this.savingCurrent = true;
		this.saveStatus = null;
		try {
			const response = await this.deps.apiFetch('/api/history', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					input: `[demo] ${this.generatedPrompt}`,
					source_text: this.generatedPrompt,
					display_label: '[demo]',
					ddl: this.generatedDdl,
					score: current.score,
					at: this.now(),
					elapsed_ms: current.elapsed_total_ms ?? 0,
					stage1_model: current.stage1_model === undefined ? options.stage1Model : current.stage1_model,
					stage2_model: current.stage2_model === undefined ? options.stage2Model : current.stage2_model,
					tokens_in: (current.tokens_in_stage1 ?? 0) + (current.tokens_in_stage2 ?? 0) || null,
					tokens_out: (current.tokens_out_stage1 ?? 0) + (current.tokens_out_stage2 ?? 0) || null,
					catalog_id: current.render_color_catalog_id
						?? (options.effectiveCatalogId !== 'default' ? options.effectiveCatalogId : null),
					save_artifacts: this.settings.save_files,
					canvas_aspect: options.canvasAspectId,
					instruction_lang_requested: current.instruction_lang_requested ?? options.instructionLang,
					instruction_lang_resolved: current.instruction_lang_resolved ?? null,
					ui_lang: current.ui_lang ?? options.uiLang,
					// This owner is the second /api/history sender. Preserve the prose and
					// layer state so a Demo work does not appear to have skipped sketching.
					sketch_text: current.sketch_text ?? null,
					sketch_grain: current.sketch_grain ?? null,
					...(current.sketch_state ? { sketch_state: current.sketch_state } : {}),
					// The paint response always tells this sender how composition settled.
					// Persist it so the saved row is not mistaken for a pre-field work.
					compose_fallback: composeFallbackValue(current),
				}),
			});
			if (!response.ok) {
				const data = await response.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(this.deps.describeApiError(data.detail, response.status));
			}
			const saved = await response.json() as DemoSavedWork;
			const updated = {
				...current,
				history_id: saved.id,
				history_at: saved.at,
				render_hash: saved.render_hash,
				render_hash_short: saved.render_hash_short,
			} as TResult;
			this.latestResult = updated;
			this.currentSaved = true;
			this.saveStatus = options.savedStatus;
			options.onSaved(updated);
			await options.refreshHistory();
		} catch (cause) {
			this.error = cause instanceof Error ? cause.message : String(cause);
		} finally {
			this.savingCurrent = false;
		}
	}

	private resetRunProjection(): void {
		this.generatedPrompt = '';
		this.generatedDdl = null;
		this.error = null;
		this.timedOut = false;
		this.saveStatus = null;
		this.currentSaved = false;
		this.waitingSeconds = null;
		this.currentStartedAt = null;
		this.currentLiveMs = null;
		this.currentElapsedMs = null;
		this.currentTokensIn = null;
		this.currentTokensOut = null;
		this.totalElapsedMs = 0;
		this.totalTokensIn = 0;
		this.totalTokensOut = 0;
		this.renderCount = 0;
		this.latestResult = null;
	}

	private adoptResult(result: TResult): void {
		const tokensIn = (result.tokens_in_stage1 ?? 0) + (result.tokens_in_stage2 ?? 0);
		const tokensOut = (result.tokens_out_stage1 ?? 0) + (result.tokens_out_stage2 ?? 0);
		this.generatedDdl = result.ddl;
		this.currentSaved = !!result.history_id;
		this.saveStatus = null;
		this.currentElapsedMs = result.elapsed_total_ms;
		this.currentLiveMs = result.elapsed_total_ms;
		this.currentStartedAt = null;
		this.currentTokensIn = tokensIn;
		this.currentTokensOut = tokensOut;
		this.totalElapsedMs += result.elapsed_total_ms;
		this.totalTokensIn += tokensIn;
		this.totalTokensOut += tokensOut;
		this.renderCount += 1;
		this.latestResult = result;
	}

	private async generateInstruction(settings: DemoSettings, model: string): Promise<string> {
		const response = await this.deps.apiFetch('/api/demo/instruction', {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({
				seed_phrase: settings.seed_phrase,
				model,
				instruction_lang: this.deps.instructionLang(),
				ui_lang: this.deps.uiLang(),
			}),
		});
		if (!response.ok) {
			const data = await response.json().catch(() => ({})) as { detail?: unknown };
			const message = this.deps.describeApiError(data.detail, response.status);
			if (settings.prompt_provider === 'chatgpt' && response.status === 403) {
				throw new DemoInstructionAdmissionError(message);
			}
			throw new Error(message);
		}
		const data = await response.json() as { instruction: string };
		return data.instruction;
	}

	private isCurrent(runId: number): boolean {
		return this.runIdentity === runId && this.running;
	}

	private now(): number {
		return this.deps.now?.() ?? Date.now();
	}

	private sleep(ms: number): Promise<void> {
		return this.deps.sleep?.(ms) ?? new Promise((resolve) => setTimeout(resolve, ms));
	}

	private warn(message: string, cause: unknown): void {
		(this.deps.warn ?? console.warn)(message, cause);
	}
}
