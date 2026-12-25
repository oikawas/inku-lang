<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import MuseumOptions from '$lib/features/experimental-3d/MuseumOptions.svelte';
	import { readBackdrop, setBackdrop } from '$lib/features/experimental-3d/museumSky';
	import { readStyle, setStyle } from '$lib/features/experimental-3d/museumStyle';
	import './export-settings.css';

	let backdrop = $state(readBackdrop());
	let style = $state(readStyle());
</script>

<div class="popover-group export-pane">
	<div class="export-scope-note">{t().settingsExportBrowserScope}</div>
	<MuseumOptions page {backdrop} {style}
		onBackdrop={(value) => setBackdrop(backdrop = value)}
		onStyle={(value) => setStyle(style = value)} />
</div>
