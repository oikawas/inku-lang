<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import NumberStepper from '$lib/components/NumberStepper.svelte';
	import { batchSettings, BATCH_RETRY_MAX, BATCH_RETRY_MIN } from '$lib/features/batch/settings.svelte';
	import './export-settings.css';
</script>

<div class="settings-subgroup export-pane" data-setting="batch_retry">
	<div class="settings-radio-title">{t().settingsBatchRetryLabel}</div>
	<div class="db-test-result">{t().settingsBatchRetryDescription}</div>
	<div class="export-scope-note">{t().settingsExportBrowserScope}</div>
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
