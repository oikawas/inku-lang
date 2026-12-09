<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import NumberStepper from '$lib/components/NumberStepper.svelte';
	import type { AnimationExportSettings } from '$lib/animationExport';
	type Mode = 'layer' | 'transition' | 'settings';

	type Props = {
		settings: AnimationExportSettings;
		mode?: Mode;
		disabled?: boolean;
	};

	let { settings = $bindable(), mode = 'settings', disabled = false }: Props = $props();
	// Radio names must not collide when the Settings page and the export dialog are both open.
	const uid = $props.id();
</script>

<div class="animation-settings-grid">
	<div class="field">
		<span>{t().settingsAnimationFormat}</span>
		<div class="settings-radio-set" role="group" aria-label={t().settingsAnimationFormat}>
			<label class="setting-toggle">
				<input type="radio" name={`${uid}-format`} value="apng" checked={settings.format === 'apng'} {disabled} onchange={() => (settings = { ...settings, format: 'apng' })} />
				<span>{t().animationFormatApng}</span>
			</label>
			<label class="setting-toggle">
				<input type="radio" name={`${uid}-format`} value="gif" checked={settings.format === 'gif'} {disabled} onchange={() => (settings = { ...settings, format: 'gif' })} />
				<span>{t().animationFormatGif}</span>
			</label>
		</div>
	</div>
	{#if mode !== 'layer'}
		<label class="field">
			<span>{t().settingsAnimationPattern}</span>
			<select value={settings.pattern} {disabled} onchange={(event) => (settings = { ...settings, pattern: event.currentTarget.value as AnimationExportSettings["pattern"] })}>
				<option value="cut">{t().animationPatternCut}</option>
				<option value="crossfade">{t().animationPatternCrossfade}</option>
				<option value="fade_white">{t().animationPatternFadeWhite}</option>
				<option value="slide">{t().animationPatternSlide}</option>
			</select>
		</label>
		<div class="field">
			<span>{t().settingsAnimationHold}</span>
			<NumberStepper label={t().settingsAnimationHold} min={0.1} max={30} step={0.1} value={settings.holdSeconds} {disabled} onChange={(value) => { settings = { ...settings, holdSeconds: value }; }} />
			<small>{t().settingsAnimationHoldHint}</small>
		</div>
	{/if}
	{#if mode !== 'transition'}
		<label class="setting-toggle">
			<input type="checkbox" checked={settings.showDdl} {disabled} onchange={(event) => (settings = { ...settings, showDdl: event.currentTarget.checked })} />
			<span>{t().settingsAnimationShowDdl}</span>
		</label>
		<div class="field">
			<span>{t().settingsAnimationLayerInterval}</span>
			<NumberStepper label={t().settingsAnimationLayerInterval} min={0.1} max={30} step={0.1} value={settings.layerIntervalSeconds} {disabled} onChange={(value) => { settings = { ...settings, layerIntervalSeconds: value }; }} />
			<small>{t().settingsAnimationLayerIntervalHint}</small>
		</div>
		<div class="field">
			<span>{t().settingsAnimationLayerReplay}</span>
			<div class="settings-radio-set" role="group" aria-label={t().settingsAnimationLayerReplay}>
				{#each [['restart', t().animationLayerReplayRestart], ['reverse', t().animationLayerReplayReverse], ['once', t().animationLayerReplayOnce]] as const as [value, word] (value)}
					<label class="setting-toggle">
						<input type="radio" name={`${uid}-layer-replay`} {value} checked={settings.layerReplay === value} {disabled} onchange={() => (settings = { ...settings, layerReplay: value })} />
						<span>{word}</span>
					</label>
				{/each}
			</div>
		</div>
	{/if}
	<div class="field">
		<span id={`${uid}-resolution`}>{t().settingsAnimationResolution}</span>
		<select value={settings.resolution} {disabled} aria-labelledby={`${uid}-resolution`} onchange={(event) => (settings = { ...settings, resolution: event.currentTarget.value as AnimationExportSettings["resolution"] })}>
			<option value="150">{t().animationResolution150}</option>
			<option value="300">{t().animationResolution300}</option>
			<option value="500">{t().animationResolution500}</option>
			<option value="1k">{t().animationResolution1k}</option>
			<option value="4k">{t().animationResolution4k}</option>
			<option value="8k">{t().animationResolution8k}</option>
			<option value="custom">{t().animationResolutionCustom}</option>
		</select>
		{#if settings.resolution === "custom"}
			<NumberStepper label={t().animationCustomHeight} min={64} max={12000} step={1} value={settings.customHeight} {disabled} onChange={(value) => { settings = { ...settings, customHeight: value }; }} />
			<small>{t().animationCustomHeight}</small>
		{/if}
	</div>
</div>

<style>
	/* One home for these rules (2026-12-09): the Settings page and the
	   animation export dialog both draw this grid, and only the dialog sits
	   outside .settings-feature-root. The field rule reaches the captioned
	   fields alone, so a tick box keeps the Settings .setting-toggle row
	   (box first, words after, left-aligned). .setting-toggle and
	   .settings-radio-set repeat the Settings layout here for the dialog. */
	.animation-settings-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 14px;
		margin-top: 10px;
	}
	.field { display: flex; min-width: 0; flex-direction: column; align-items: flex-start; gap: 6px; color: var(--fg2); font-size: var(--ui-font-size-13); }
	.field select {
		max-width: 100%;
		min-width: 0;
		padding: 5px 7px;
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg);
		font-family: inherit;
		font-size: var(--ui-font-size-12);
	}
	.field small { color: var(--fg2); font-size: var(--ui-font-size-12); }
	.setting-toggle { display: flex; align-items: center; gap: 8px; min-height: 32px; cursor: pointer; }
	.animation-settings-grid > .setting-toggle { align-self: end; }
	.field .settings-radio-set { display: flex; flex-wrap: wrap; gap: 4px 24px; margin: 0; }
	.setting-toggle:has(input:disabled),
	.field:has(:disabled) { color: var(--fg3); cursor: default; }
	@media (max-width: 720px) { .animation-settings-grid { grid-template-columns: 1fr; } }
</style>
