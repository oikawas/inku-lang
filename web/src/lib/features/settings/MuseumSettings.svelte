<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import { readMuseumIntro, setMuseumIntro, readMusic, setMusic } from '$lib/features/experimental-3d/museumIntro';
	import { readStyle, setStyle } from '$lib/features/experimental-3d/museumStyle';
	import './export-settings.css';

	const music = $derived([['off', t().settingsMuseumStandard], ['on', t().settingsMuseumChamber], ['painting', t().settingsMuseumPainting]] as const);
	const styles = $derived([['quiet', t().settingsMuseumQuiet], ['beat', t().settingsMuseumBeat], ['festival', t().settingsMuseumFestival]] as const);
</script>

<div class="popover-group export-pane">
	<div class="export-scope-note">{t().settingsExportBrowserScope}</div>
	<label class="setting-toggle">
		<input type="checkbox" checked={readMuseumIntro()} onchange={(event) => setMuseumIntro(event.currentTarget.checked)} />
		<span>{t().settingsMuseumIntro}</span>
	</label>
	<div class="settings-field">
		<span id="museum-music-label">{t().settingsMuseumMusic}</span>
		<div class="settings-radio-set" role="radiogroup" aria-labelledby="museum-music-label">
			{#each music as [value, word] (value)}
				<label class="setting-toggle"><input type="radio" name="museum-music" {value} checked={readMusic() === value} onchange={() => setMusic(value)} /><span>{word}</span></label>
			{/each}
		</div>
	</div>
	<div class="settings-field">
		<span id="museum-style-label">{t().settingsMuseumStyle}</span>
		<div class="settings-radio-set" role="radiogroup" aria-labelledby="museum-style-label">
			{#each styles as [value, word] (value)}
				<label class="setting-toggle"><input type="radio" name="museum-style" {value} checked={readStyle() === value} onchange={() => setStyle(value)} /><span>{word}</span></label>
			{/each}
		</div>
	</div>
</div>
