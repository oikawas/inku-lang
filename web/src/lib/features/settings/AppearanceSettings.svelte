<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import { getMascot, setMascot } from '$lib/mascot.svelte';
	import NumberStepper from '$lib/components/NumberStepper.svelte';
	import { batchSettings, BATCH_RETRY_MAX, BATCH_RETRY_MIN } from '$lib/features/batch/settings.svelte';
	import { captionSettings } from '$lib/features/canvas/caption-settings.svelte';
	import { generationInfoSettings } from '$lib/features/canvas/generation-info-settings.svelte';
	import { scoreJsonSettings } from '$lib/features/canvas/score-json-settings.svelte';
	import {
		SCORE_JSON_LINE_LIMIT_MAX,
		SCORE_JSON_LINE_LIMIT_MIN,
		SCORE_JSON_LINE_LIMIT_STEP
	} from '$lib/features/canvas/score-json';
	import { textSizeSettings } from '$lib/features/appearance/text-size.svelte';
	import { UI_VISIBILITY_KEYS, resolveUiVisibility, type UiCustomVisibility, type UiMode, type UiVisibilityKey } from '$lib/uiMode';
	import { canAddHistoryStripField, HISTORY_STRIP_FIELDS, type HistoryStripField } from '$lib/historyStripFields';
	import './appearance-settings.css';

	type Props = {
		section?: 'display' | 'making';
		uiMode: UiMode;
		uiCustom: UiCustomVisibility;
		uiModeSaving: boolean;
		uiModeSaveError: boolean;
		historyStripFields: HistoryStripField[];
		historyStripFieldsSaving: boolean;
		historyStripFieldsSaveError: boolean;
		onToggleHistoryStripField: (field: HistoryStripField) => void;
		onSetUiMode: (mode: UiMode) => void | Promise<void>;
		onSetUiCustomItem: (key: UiVisibilityKey, visible: boolean) => void;
	};

	let {
		section = 'display',
		uiMode, uiCustom, uiModeSaving, uiModeSaveError,
		historyStripFields, historyStripFieldsSaving, historyStripFieldsSaveError,
		onToggleHistoryStripField,
		onSetUiMode, onSetUiCustomItem
	}: Props = $props();

	function textSizeLevel(): string {
		const labels = [
			t().settingsTextSizeVerySmall,
			t().settingsTextSizeStandard,
			t().settingsTextSizeLarge,
			t().settingsTextSizeVeryLarge,
			t().settingsTextSizeLargest
		];
		return labels[textSizeSettings.step] ?? t().settingsTextSizeStandard;
	}
</script>

			{#if section === 'making'}
			<div class="popover-group">
				<div class="popover-group-label">{t().settingsBatchRetryLabel}</div>
				<div class="db-test-result">{t().settingsBatchRetryDescription}</div>
				<div class="batch-retry-field">
					<span>{t().settingsBatchRetryCount}</span>
					<NumberStepper
						label={t().settingsBatchRetryCount}
						min={BATCH_RETRY_MIN}
						max={BATCH_RETRY_MAX}
						value={batchSettings.maxRetries}
						onChange={(value) => batchSettings.setMaxRetries(value)}
					/>
				</div>
			</div>
			{:else}
			<div class="popover-group text-size-settings">
				<div class="popover-group-label">{t().settingsTextSizeLabel}</div>
				<div id="text-size-description" class="db-test-result">{t().settingsTextSizeDescription}</div>
				<div class="text-size-control">
					<span>{t().settingsTextSizeSmallEnd}</span>
					<input
						id="text-size"
						type="range"
						min="0"
						max="4"
						step="1"
						aria-label={t().settingsTextSizeLabel}
						aria-describedby="text-size-description"
						aria-valuetext={t().settingsTextSizeValue(Math.round(textSizeSettings.scale * 100), textSizeLevel())}
						value={textSizeSettings.step}
						oninput={(event) => textSizeSettings.preview(Number(event.currentTarget.value))}
						onchange={() => textSizeSettings.save()}
					/>
					<span>{t().settingsTextSizeLargeEnd}</span>
				</div>
				<output for="text-size" class="text-size-value">
					{t().settingsTextSizeValue(Math.round(textSizeSettings.scale * 100), textSizeLevel())}
				</output>
				<div class="settings-inline-actions">
					<button class="ghost-btn" onclick={() => textSizeSettings.reset()}>{t().settingsTextSizeReset}</button>
				</div>
				{#if textSizeSettings.saving}<div class="inline-message">{t().settingsTextSizeSaving}</div>{/if}
				{#if textSizeSettings.saveError}<div class="inline-message error-text">{t().settingsTextSizeSaveFailed} <button class="inline-action" onclick={() => textSizeSettings.save()}>{t().settingsTextSizeRetry}</button></div>{/if}
			</div>
			<div class="popover-group">
				<div class="popover-group-label">{t().settingsCaptionPosition}</div>
				<div class="db-test-result">{t().settingsCaptionPositionDescription}</div>
				<div class="settings-radio-set" role="group" aria-label={t().settingsCaptionPosition}>
					<label class="setting-toggle">
						<input type="radio" name="caption-position" value="left" checked={captionSettings.position === 'left'} onchange={() => captionSettings.setPosition('left')} />
						<span>{t().settingsCaptionPositionLeft}</span>
					</label>
					<label class="setting-toggle">
						<input type="radio" name="caption-position" value="right" checked={captionSettings.position === 'right'} onchange={() => captionSettings.setPosition('right')} />
						<span>{t().settingsCaptionPositionRight}</span>
					</label>
				</div>
			</div>
			<div class="popover-group ui-mode-settings">
				<div class="popover-group-label">{t().uiModeLabel}</div>
				<div class="db-test-result">{t().uiModeDescription}</div>
				<div class="settings-radio-set ui-mode-options">
					<label class="setting-toggle">
						<input type="radio" name="ui-mode" value="simple" checked={uiMode === 'simple'} disabled={uiModeSaving} onchange={() => onSetUiMode('simple')} />
						<span><strong>{t().uiModeSimple}</strong><small>{t().uiModeSimpleDescription}</small></span>
					</label>
					<label class="setting-toggle">
						<input type="radio" name="ui-mode" value="custom" checked={uiMode === 'custom'} disabled={uiModeSaving} onchange={() => onSetUiMode('custom')} />
						<span><strong>{t().uiModeCustom}</strong><small>{t().uiModeCustomDescription}</small></span>
					</label>
					<label class="setting-toggle">
						<input type="radio" name="ui-mode" value="full" checked={uiMode === 'full'} disabled={uiModeSaving} onchange={() => onSetUiMode('full')} />
						<span><strong>{t().uiModeFull}</strong><small>{t().uiModeFullDescription}</small></span>
					</label>
				</div>
				{#if uiMode === 'custom'}
					<div class="settings-radio-title">{t().uiModeCustomItems}</div>
					<div class="ui-custom-grid">
						{#each UI_VISIBILITY_KEYS as key (key)}
							<label class="setting-toggle">
								<input type="checkbox" checked={resolveUiVisibility('custom', uiCustom)[key]} disabled={uiModeSaving} onchange={(event) => onSetUiCustomItem(key, event.currentTarget.checked)} />
								<span>{key === 'input_modes' ? t().uiModeInputModes : key === 'drawing_settings' ? t().uiModeDrawingSettings : key === 'ddl_tools' ? t().uiModeDdlTools : key === 'detail_status' ? t().uiModeDetailStatus : key === 'work_tools' ? t().uiModeWorkTools : key === 'history' ? t().uiModeHistory : t().uiModeAuxiliary}</span>
							</label>
						{/each}
					</div>
					<div class="settings-inline-actions"><button class="ghost-btn" disabled={uiModeSaving} onclick={() => onSetUiMode('simple')}>{t().uiModeResetSimple}</button></div>
				{/if}
				<div class="db-test-result">{t().uiModeAlwaysVisible}</div>
				{#if uiModeSaving}<div class="inline-message">{t().uiModeSaving}</div>{/if}
				{#if uiModeSaveError}<div class="inline-message error-text">{t().uiModeSaveFailed}</div>{/if}
			</div>
			<!-- Two at most, and the unticked boxes go disabled at that point
			     rather than the third click evicting an earlier choice. -->
			<div class="popover-group history-strip-fields">
				<div class="popover-group-label">{t().historyStripFieldsLabel}</div>
				<div class="db-test-result">{t().historyStripFieldsDescription}</div>
				<div class="ui-custom-grid">
					{#each HISTORY_STRIP_FIELDS as field (field)}
						{@const checked = historyStripFields.includes(field)}
						<label class="setting-toggle" class:unavailable={!checked && !canAddHistoryStripField(historyStripFields)}>
							<input
								type="checkbox"
								{checked}
								disabled={historyStripFieldsSaving || (!checked && !canAddHistoryStripField(historyStripFields))}
								onchange={() => onToggleHistoryStripField(field)}
							/>
							<span>{field === 'generation' ? t().historyStripFieldGeneration : field === 'model' ? t().historyStripFieldModel : field === 'engine_version' ? t().historyStripFieldEngineVersion : t().historyStripFieldBytes}</span>
						</label>
					{/each}
				</div>
				{#if historyStripFieldsSaving}<div class="inline-message">{t().uiModeSaving}</div>{/if}
				{#if historyStripFieldsSaveError}<div class="inline-message error-text">{t().historyStripFieldsSaveFailed}</div>{/if}
			</div>
			<div class="popover-group">
				<div class="popover-group-label">{t().generationInfoFollowLabel}</div>
				<div class="db-test-result">{t().generationInfoFollowDescription}</div>
				<label class="setting-toggle">
					<input
						type="checkbox"
						checked={generationInfoSettings.followsSelection}
						onchange={(event) => generationInfoSettings.setFollowsSelection(event.currentTarget.checked)}
					/>
					<span>{t().generationInfoFollowToggle}</span>
				</label>
			</div>
			<div class="popover-group">
				<div class="popover-group-label">{t().generationInfoTokensLabel}</div>
				<div class="db-test-result">{t().generationInfoTokensDescription}</div>
				<div class="settings-radio-set">
					<label class="setting-toggle">
						<input
							type="radio"
							name="generation-info-tokens"
							value="total"
							checked={!generationInfoSettings.tokenDetail}
							onchange={() => generationInfoSettings.setTokenDetail(false)}
						/>
						<span>{t().generationInfoTokensTotal}</span>
					</label>
					<label class="setting-toggle">
						<input
							type="radio"
							name="generation-info-tokens"
							value="detail"
							checked={generationInfoSettings.tokenDetail}
							onchange={() => generationInfoSettings.setTokenDetail(true)}
						/>
						<span>{t().generationInfoTokensDetail}</span>
					</label>
				</div>
			</div>
			<div class="popover-group">
				<div class="popover-group-label">{t().scoreJsonLimitLabel}</div>
				<div class="db-test-result">{t().scoreJsonLimitDescription}</div>
				<NumberStepper
					label={t().scoreJsonLimitLabel}
					min={SCORE_JSON_LINE_LIMIT_MIN}
					max={SCORE_JSON_LINE_LIMIT_MAX}
					step={SCORE_JSON_LINE_LIMIT_STEP}
					value={scoreJsonSettings.lineLimit}
					onChange={(value) => scoreJsonSettings.setLineLimit(value)}
				/>
			</div>
			<div class="popover-group">
				<div class="popover-group-label">{t().settingsMascotLabel}</div>
				<div class="settings-radio-set">
					<label class="setting-toggle">
						<input
							type="radio"
							name="mascot-kind"
							value="incu"
							checked={getMascot() === 'incu'}
							onchange={() => setMascot('incu')}
						/>
						<span>{t().settingsMascotIncu}</span>
					</label>
					<label class="setting-toggle">
						<input
							type="radio"
							name="mascot-kind"
							value="yuragi"
							checked={getMascot() === 'yuragi'}
							onchange={() => setMascot('yuragi')}
						/>
						<span>{t().settingsMascotYuragi}</span>
					</label>
				</div>
			</div>
			{/if}
