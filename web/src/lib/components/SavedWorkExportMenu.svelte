<script lang="ts">
	import { getContext, tick } from 'svelte';
	import { base } from '$app/paths';
	import { onDestroy } from 'svelte';
	import { pageApiFetch } from '$lib/transport/page-api-fetch';
	import { ONPU_WEB_BUILD } from '$lib/features/onpu/build.generated';
	import { savedWorkFilename } from '$lib/features/export/saved-work-actions';
	import { saveBlob } from '$lib/features/export/save-target';
	import { downloadFolderSettings } from '$lib/features/export/download-folder.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import AnimationExportModal from '$lib/components/AnimationExportModal.svelte';
	import { pngTemplateDescription, type ExportTemplate } from '$lib/exportTemplates';
	import { animationWarnings, type AnimationExportSettings } from '$lib/animationExport';
	import type { SheetVariant } from '$lib/contactSheet';
	import { svgImage } from '$lib/svgImage';
	import type { SvgProfile } from '$lib/features/export/download';
	import { offeredLastExport, readLastExport, rememberLastExport, type LastExport } from '$lib/features/export/last-export';
	import { exportFallbackReason, exportSaveFailure, type ExportSaveActionResult, type ExportSaveResult } from '$lib/features/export/save-result';
	import {
		snapshotSavedWorkExport,
		type SavedWorkExportScope,
		type SavedWorkExportSnapshot,
	} from '$lib/features/export/saved-work';

	export type SavedWorkExportMenuProps = {
		scope: SavedWorkExportScope | null;
		animationSettings: AnimationExportSettings;
		pngTemplates?: ExportTemplate[];
		variant?: 'canvas' | 'panel';
		/** Open over the page, for a trigger inside a pane that scrolls and so clips. */
		floating?: boolean;
		onDownloadSVG?: (profile: SvgProfile, snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult;
		onDownloadPNG?: (height: number, snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult;
		onDownloadCard?: (historyId: string, snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult;
		onDownloadDdl?: (snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult;
		onDownloadAnimation: (snapshot: SavedWorkExportSnapshot, settings: AnimationExportSettings, directory?: FileSystemDirectoryHandle) => ExportSaveActionResult;
		onDownloadContactSheet: (snapshot: SavedWorkExportSnapshot, variant: SheetVariant) => ExportSaveActionResult;
		onValidateSnapshot: (snapshot: SavedWorkExportSnapshot) => boolean | Promise<boolean>;
	};

	let {
		scope,
		animationSettings,
		pngTemplates = [],
		variant = 'panel',
		floating = false,
		onDownloadSVG,
		onDownloadPNG,
		onDownloadCard,
		onDownloadDdl,
		onDownloadAnimation,
		onDownloadContactSheet,
		onValidateSnapshot,
	}: SavedWorkExportMenuProps = $props();

	let open = $state(false);
	const onDownloadWorkPack = getContext<((snapshot: SavedWorkExportSnapshot) => ExportSaveActionResult) | undefined>('workpack-export');
	let animationOpen = $state(false);
	let snapshot = $state<SavedWorkExportSnapshot | null>(null);
	let busy = $state(false);
	let wavWorker: Worker | null = null;
	let wavRequest: AbortController | null = null;
	let wavScope = '';
	function cancelWav(): void {
		wavRequest?.abort();
		wavRequest = null;
		wavWorker?.terminate();
		wavWorker = null;
	}
	$effect(() => {
		const current = scope?.works.map((work) => work.id).join(',') ?? '';
		if (wavScope && current !== wavScope) cancelWav();
	});
	onDestroy(cancelWav);
	async function exportWav(target: SavedWorkExportSnapshot): Promise<ExportSaveResult> {
		wavScope = scope?.works.map((work) => work.id).join(',') ?? '';
		const controller = new AbortController();
		wavRequest = controller;
		try {
			const response = await pageApiFetch(`/api/history/${encodeURIComponent(target.ids[0])}/onpu`, { signal: controller.signal });
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			const onpu = await response.text();
			const parsed = JSON.parse(onpu);
			if (parsed.schema !== ONPU_WEB_BUILD.schema || parsed.engine_version !== ONPU_WEB_BUILD.engineVersion ||
				parsed.provenance?.voices_asset_sha256 !== ONPU_WEB_BUILD.voicesAssetSha256) {
				throw new Error(t().onpuReloadPage);
			}
			const assets = `${base}/${ONPU_WEB_BUILD.directory}`;
			const worker = new Worker(`${assets}/onpu-worker.js`);
			wavWorker = worker;
			const wav = await new Promise<Uint8Array>((resolve, reject) => {
				controller.signal.addEventListener('abort', () => reject(new DOMException('Cancelled', 'AbortError')), { once: true });
				worker.onerror = () => reject(new Error(t().onpuLoadFailed));
				worker.onmessage = ({ data }) => {
					if (data.type === 'wav') resolve(data.wav);
					if (data.type === 'wav-error') reject(new Error(data.message));
				};
				worker.postMessage({ type: 'export-wav', wasmUrl: `${assets}/inku_onpu.wasm`, onpu });
			});
			if (controller.signal.aborted) throw new DOMException('Cancelled', 'AbortError');
			return await saveBlob(new Blob([Uint8Array.from(wav)], { type: 'audio/wav' }), savedWorkFilename(target.works[0], 'wav'), { enabled: downloadFolderSettings.enabled });
		} finally {
			cancelWav();
			wavScope = '';
		}
	}
	let error = $state<string | null>(null);
	let fallbackReason = $state<'denied' | 'failed' | null>(null);
	let wrapperEl = $state<HTMLDivElement | null>(null);
	let menuEl = $state<HTMLDivElement | null>(null);
	let triggerEl = $state<HTMLButtonElement | null>(null);
	// The one export menu now: what the canvas's own menu said (the SVG
	// profile table, each entry's line under it) is said here.
	let svgHelpOpen = $state(false);
	type ExportSection = 'png' | 'svg' | 'more';
	let openSection = $state<ExportSection | null>(null);
	let lastExport = $state<LastExport | null>(null);
	let cardRunning = $state(false);
	const single = $derived((snapshot?.ids.length ?? 0) === 1);
	const transition = $derived((snapshot?.ids.length ?? 0) > 1);
	let floatingStyle = $state<string | null>(null);

	// The library's preview pane scrolls, so an absolute menu is cut at its
	// edge. A floating menu is placed from the trigger in viewport pixels, the
	// way ModelCardPicker places its card: below when it fits, else above, and
	// kept inside the window.
	function placeFloatingMenu(): void {
		if (!triggerEl || !menuEl) return;
		const b = triggerEl.getBoundingClientRect();
		const margin = 16;
		const gap = 6;
		const left = Math.max(margin, Math.min(b.left, window.innerWidth - menuEl.offsetWidth - margin));
		const below = window.innerHeight - b.bottom - gap - margin;
		const above = b.top - gap - margin;
		const openUp = below < Math.min(menuEl.scrollHeight, 240) && above > below;
		const vertical = openUp
			? `top: auto; bottom: ${window.innerHeight - b.top + gap}px;`
			: `top: ${b.bottom + gap}px; bottom: auto;`;
		floatingStyle = `left: ${left}px; right: auto; ${vertical} max-height: min(520px, ${Math.max(0, openUp ? above : below)}px);`;
	}

	$effect(() => {
		if (!floating || !open || !menuEl) return;
		void svgHelpOpen; // the help table widens the menu
		void openSection; // and an opened form lengthens it
		placeFloatingMenu();
		// The pane scrolls under a fixed menu, so the menu follows its trigger.
		window.addEventListener('resize', placeFloatingMenu);
		window.addEventListener('scroll', placeFloatingMenu, true);
		return () => {
			window.removeEventListener('resize', placeFloatingMenu);
			window.removeEventListener('scroll', placeFloatingMenu, true);
		};
	});

	function scopeLabel(target: SavedWorkExportSnapshot): string {
		if (target.description) return target.description;
		if (target.kind === 'current') return t().savedWorkExportCurrentScope;
		if (target.kind === 'lineage-path') return t().savedWorkExportLineagePathScope(target.ids.length);
		return t().savedWorkExportSelectionScope(target.ids.length);
	}

	function openMenu(event: MouseEvent): void {
		event.stopPropagation();
		if (open) {
			open = false;
			return;
		}
		const next = snapshotSavedWorkExport(scope);
		if (!next) {
			error = t().savedWorkExportUnavailable;
			return;
		}
		error = null;
		fallbackReason = null;
		snapshot = next;
		openSection = null;
		lastExport = readLastExport();
		open = true;
		void tick().then(() => menuEl?.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus());
	}

	function onMenuKeydown(event: KeyboardEvent): void {
		if (event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			if (!busy) { open = false; triggerEl?.focus(); }
			return;
		}
		if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
		const buttons = [...(menuEl?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
		if (!buttons.length) return;
		event.preventDefault();
		event.stopPropagation();
		const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
		const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1
			: (current + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
		buttons[next]?.focus();
	}

	function saved(result: ExportSaveResult): void {
		showFallback(exportFallbackReason(result));
	}

	function showFallback(reason: 'denied' | 'failed' | null): void {
		fallbackReason = reason;
		// A fallback is a completed download, but its changed destination needs
		// to remain visible after the action or animation dialog has finished.
		open = fallbackReason !== null;
		if (fallbackReason) void tick().then(() => {
			if (menuEl) menuEl.scrollTop = 0;
			if (floating) placeFloatingMenu();
		});
	}

	function failed(cause: unknown): void {
		const failure = exportSaveFailure(cause);
		if (failure.fallbackReason) showFallback(failure.fallbackReason);
		error = failure.error;
	}

	async function run(action: (target: SavedWorkExportSnapshot) => ExportSaveActionResult): Promise<boolean> {
		const target = snapshot;
		if (!target || busy) return false;
		busy = true;
		error = null;
		fallbackReason = null;
		try {
			if (!(await onValidateSnapshot(target))) {
				error = t().savedWorkExportUnavailable;
				return false;
			}
			saved(await action(target));
			return true;
		} catch (cause) {
			failed(cause);
			return false;
		} finally {
			busy = false;
		}
	}

	async function saveAnimation(settings: AnimationExportSettings, directory?: FileSystemDirectoryHandle): Promise<string | null> {
		const target = snapshot;
		if (!target || busy) throw new Error(t().savedWorkExportUnavailable);
		busy = true;
		error = null;
		fallbackReason = null;
		try {
			if (!(await onValidateSnapshot(target))) throw new Error(t().savedWorkExportUnavailable);
			const result = await onDownloadAnimation(target, settings, directory);
			saved(result);
			if (single) remember({ form: 'animation' });
			const outcome = result && !Array.isArray(result) ? result as import('$lib/features/export/save-target').SaveOutcome : null;
			const warnings = animationWarnings(outcome);
			const notices = [];
			if (warnings.mismatch) notices.push(t().animationSavedMismatch);
			if (warnings.incomplete) notices.push(t().animationCompileIncomplete);
			return notices.length ? notices.join(' ') : null;
		} catch (cause) {
			failed(cause);
			throw cause;
		} finally {
			busy = false;
		}
	}

	async function runCard(target: SavedWorkExportSnapshot): Promise<ExportSaveResult> {
		cardRunning = true;
		try {
			return await onDownloadCard?.(target.ids[0], target);
		} finally {
			cardRunning = false;
		}
	}

	function remember(last: LastExport): void {
		rememberLastExport(last);
		lastExport = last;
	}

	function lastExportName(last: LastExport): string {
		const labels = t();
		switch (last.form) {
			case 'png': {
				// A size saved without a name of its own is already called "PNG 2160px".
				const name = pngTemplates.find((template) => template.id === last.template)?.name ?? '';
				return name.startsWith('PNG') ? name : `PNG ${name}`;
			}
			case 'svg': return `SVG ${{ display: labels.svgExportDisplayName, editable: labels.svgExportEditableName, compat: labels.svgExportCompatName, live: labels.svgExportLiveName }[last.profile]}`;
			case 'card': return labels.historyCardExport;
			case 'animation': return labels.savedWorkExportLayerAnimation;
			case 'ddl': return labels.savedWorkExportDdl;
			case 'wav': return labels.onpuExportWav;
			case 'workpack': return labels.savedWorkExportWorkPack;
		}
	}

	/** One work in one form, remembered once it has been saved. */
	async function exportAs(form: LastExport): Promise<void> {
		// Its window asks for the settings, and remembers the form when it saves.
		if (form.form === 'animation') { openAnimation(); return; }
		const done = await run((target) => {
			switch (form.form) {
				case 'png': {
					const template = pngTemplates.find((entry) => entry.id === form.template);
					return template && onDownloadPNG?.(template.y_px, target);
				}
				case 'svg': return onDownloadSVG?.(form.profile, target);
				case 'card': return runCard(target);
				case 'ddl': return onDownloadDdl?.(target);
				case 'wav': return exportWav(target);
				case 'workpack': return onDownloadWorkPack?.(target);
			}
		});
		if (done) remember(form);
	}

	function openAnimation(): void {
		if (!snapshot || busy) return;
		animationOpen = true;
	}
</script>

<svelte:window onclick={(event) => {
	if (open && !busy && !animationOpen && event.target instanceof Node && !wrapperEl?.contains(event.target)) open = false;
}} />

<div bind:this={wrapperEl} class:canvas={variant === 'canvas'} class="saved-work-export">
	<Tooltip placement={variant === 'canvas' ? 'top-left' : 'bottom'} text={t().exportLabel} disabled={open}>
		<button
			bind:this={triggerEl}
			type="button"
			class="saved-work-export-trigger"
			disabled={!scope || busy}
			aria-haspopup="menu"
			aria-expanded={open}
			aria-label={t().exportLabel}
			onclick={openMenu}
		>
			<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v11m0 0 4-4m-4 4-4-4M5 18h14" /></svg>
			{#if variant === 'panel'}<span>{t().exportLabel} ▾</span>{/if}
		</button>
	</Tooltip>
	{#if open && snapshot}
		<div bind:this={menuEl} class="saved-work-export-menu" class:wide={openSection === 'svg' && svgHelpOpen} class:floating style={floating ? floatingStyle : null} role="menu" tabindex="-1" onkeydown={onMenuKeydown}>
			<div class="saved-work-export-scope">
				<strong>{scopeLabel(snapshot)}</strong>
				{#if transition && snapshot.kind !== 'lineage-path'}<span>{t().savedWorkExportOldestFirst}</span>{/if}
			</div>
			{#if fallbackReason}
				<p class="saved-work-export-notice" role="status">{fallbackReason === 'denied' ? t().savedWorkExportFolderDenied : t().savedWorkExportFolderFailed}</p>
				{#if error}<p class="saved-work-export-error" role="alert">{error}</p>{/if}
			{/if}
			{#if single}
				{@const target = snapshot.works[0]}
				<div class="saved-work-export-target">
					{#if target.preview}<img use:svgImage={target.preview} alt="" />{/if}
					<code title={target.id}>{target.id.slice(0, 8)}</code>
					<span title={target.description || scopeLabel(snapshot)}>{target.description || scopeLabel(snapshot)}</span>
				</div>
			{/if}
			{#if single && onDownloadSVG && onDownloadPNG}
				{@const svgProfiles = [
					['display', t().svgExportDisplayName, t().svgExportDisplaySub],
					['editable', t().svgExportEditableName, t().svgExportEditableSub],
					['compat', t().svgExportCompatName, t().svgExportCompatSub],
					['live', t().svgExportLiveName, t().svgExportLiveSub],
				] as const}
				{@const last = offeredLastExport(lastExport, { templates: pngTemplates, card: !!onDownloadCard, ddl: !!onDownloadDdl, workpack: !!onDownloadWorkPack })}
				{#if last}
					<div class="saved-work-export-group">
						<button type="button" role="menuitem" disabled={busy} onclick={() => exportAs(last)}>
							<span class="saved-work-export-name">{t().savedWorkExportSameAsLast(lastExportName(last))}</span>
						</button>
					</div>
				{/if}
				<!-- A form whose choices are few opens in place, one at a time, so the
				     menu's first step is five forms and not every size and profile. -->
				{#snippet section(id: ExportSection, name: string, sub: string)}
					<button type="button" role="menuitem" class="saved-work-export-section" disabled={busy} aria-expanded={openSection === id} onclick={() => (openSection = openSection === id ? null : id)}>
						<span class="saved-work-export-name">{name}</span>
						<span class="saved-work-export-sub">{sub}</span>
					</button>
				{/snippet}
				<div class="saved-work-export-group">
					{@render section('png', 'PNG', t().savedWorkExportPngSub)}
					{#if openSection === 'png'}
						<div class="saved-work-export-choices" role="group" aria-label="PNG">
							{#each pngTemplates as template (template.id)}
								<button type="button" role="menuitem" disabled={busy} onclick={() => exportAs({ form: 'png', template: template.id })}>
									<span class="saved-work-export-name">{template.name}</span>
									<span class="saved-work-export-sub">{pngTemplateDescription(template, t().pngYAxisDescription)}</span>
								</button>
							{/each}
						</div>
					{/if}
					{@render section('svg', 'SVG', t().savedWorkExportSvgSub)}
					{#if openSection === 'svg'}
						<div class="saved-work-export-choices" role="group" aria-label="SVG">
							<div class="saved-work-export-heading saved-work-export-svg-head">
								<span>{t().svgExportHelpTitle}</span>
								<button type="button" class="saved-work-export-help" aria-label={t().svgExportHelpAria} aria-expanded={svgHelpOpen} onclick={(event) => { event.stopPropagation(); svgHelpOpen = !svgHelpOpen; }}>?</button>
							</div>
							{#if svgHelpOpen}
								<div class="saved-work-export-help-table">
									<table>
										<thead>
											<tr><th>{t().svgExportTableFormat}</th><th>{t().svgExportTableUse}</th><th>{t().svgExportTableFeature}</th></tr>
										</thead>
										<tbody>
											<tr><td>{t().svgExportDisplayName}</td><td>{t().svgExportDisplayUse}</td><td>{t().svgExportDisplayFeature}</td></tr>
											<tr><td>{t().svgExportEditableName}</td><td>{t().svgExportEditableUse}</td><td>{t().svgExportEditableFeature}</td></tr>
											<tr><td>{t().svgExportCompatName}</td><td>{t().svgExportCompatUse}</td><td>{t().svgExportCompatFeature}</td></tr>
											<tr><td>{t().svgExportLiveName}</td><td>{t().svgExportLiveUse}</td><td>{t().svgExportLiveFeature}</td></tr>
										</tbody>
									</table>
								</div>
							{/if}
							{#each svgProfiles as [profile, name, sub] (profile)}
								<button type="button" role="menuitem" disabled={busy} onclick={() => exportAs({ form: 'svg', profile })}>
									<span class="saved-work-export-name">{name}</span>
									<span class="saved-work-export-sub">{sub}</span>
								</button>
							{/each}
						</div>
					{/if}
					{#if onDownloadCard}
						<button type="button" role="menuitem" disabled={busy} onclick={() => exportAs({ form: 'card' })}>
							<span class="saved-work-export-name">{cardRunning ? t().cardExportBusy : t().historyCardExport}</span>
							<span class="saved-work-export-sub">{t().tooltipCanvasDownloadCard}</span>
						</button>
					{/if}
					<button type="button" role="menuitem" disabled={busy} onclick={() => exportAs({ form: 'animation' })}>
						<span class="saved-work-export-name">{t().savedWorkExportLayerAnimation}</span>
					</button>
					{@render section('more', t().savedWorkExportMore, t().savedWorkExportMoreSub)}
					{#if openSection === 'more'}
						<div class="saved-work-export-choices" role="group" aria-label={t().savedWorkExportMore}>
							{#if onDownloadDdl}<button type="button" role="menuitem" disabled={busy} onclick={() => exportAs({ form: 'ddl' })}>{t().savedWorkExportDdl}</button>{/if}
							<button type="button" role="menuitem" disabled={busy} onclick={() => exportAs({ form: 'wav' })}>{busy ? t().onpuPreparing : t().onpuExportWav}</button>
							{#if onDownloadWorkPack}<button type="button" role="menuitem" disabled={busy} onclick={() => exportAs({ form: 'workpack' })}>{t().savedWorkExportWorkPack}</button>{/if}
						</div>
					{/if}
				</div>
			{:else}
			<div class="saved-work-export-group">
				{#if onDownloadWorkPack}<button type="button" role="menuitem" disabled={busy} onclick={() => void run(onDownloadWorkPack)}>{t().savedWorkExportWorkPack}</button>{/if}
				<button type="button" role="menuitem" disabled={busy} onclick={openAnimation}>{single ? t().savedWorkExportLayerAnimation : t().savedWorkExportTransitionAnimation}</button>
				{#if transition}
					<button type="button" role="menuitem" disabled={busy} onclick={() => void run((target) => onDownloadContactSheet(target, 'review'))}>{t().savedWorkExportContactSheet}</button>
					<button type="button" role="menuitem" disabled={busy} onclick={() => void run((target) => onDownloadContactSheet(target, 'ai'))}>{t().savedWorkExportAiContactSheet}</button>
				{/if}
			</div>
			{/if}
			{#if error && !fallbackReason}<p class="saved-work-export-error" role="alert">{error}</p>{/if}
		</div>
	{/if}
</div>

{#if animationOpen && snapshot}
	<AnimationExportModal
		initialSettings={animationSettings}
		count={snapshot.ids.length}
		mode={single ? 'layer' : 'transition'}
		scopeDescription={scopeLabel(snapshot)}
		onSave={saveAnimation}
		onClose={() => (animationOpen = false)}
	/>
{/if}

<style>
	.saved-work-export { position: relative; display: inline-flex; }
	.saved-work-export-trigger { display: inline-flex; align-items: center; gap: 5px; border: 1px solid var(--border2); border-radius: var(--btn-sm-radius); padding: var(--btn-sm-padding); background: var(--panel); color: var(--fg); cursor: pointer; font: inherit; font-size: var(--btn-sm-font-size); white-space: nowrap; }
	.saved-work-export-trigger svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; display: block; }
	.saved-work-export.canvas .saved-work-export-trigger { width: 34px; height: 34px; border-radius: 999px; padding: 0; background: var(--floating-control-bg); color: var(--floating-control-fg); box-shadow: 0 1px 6px rgba(0, 0, 0, 0.1); display: inline-flex; align-items: center; justify-content: center; }
	.saved-work-export-trigger:hover:not(:disabled) { background: var(--floating-control-hover); }
	.saved-work-export-trigger:disabled { opacity: .55; cursor: default; }
	.saved-work-export-menu { position: absolute; right: 0; z-index: 110; width: min(280px, calc(100vw - 32px)); max-height: min(520px, calc(100dvh - 160px)); overflow-y: auto; border: 1px solid var(--border2); border-radius: var(--r-lg); background: var(--panel); box-shadow: 0 4px 18px rgba(0, 0, 0, .18); }
	.saved-work-export.canvas .saved-work-export-menu { right: 0; bottom: calc(100% + 6px); }
	.saved-work-export:not(.canvas) .saved-work-export-menu { top: calc(100% + 6px); }
	.saved-work-export-scope { display: grid; gap: 2px; padding: 8px 12px; border-bottom: 1px solid var(--border); color: var(--fg2); font-size: var(--ui-font-size-12); }
	.saved-work-export-scope strong { color: var(--fg); font-size: var(--ui-font-size-12); }
	.saved-work-export-target { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-bottom: 1px solid var(--border); color: var(--fg2); font-size: var(--ui-font-size-12); line-height: 1.5; }
	.saved-work-export-target span { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; overflow-wrap: anywhere; }
	.saved-work-export-target code { flex: 0 0 auto; font-size: var(--ui-font-size-12); }
	.saved-work-export-target img { width: 34px; height: 34px; flex: 0 0 auto; object-fit: contain; border: 1px solid var(--border); background: var(--canvas-paper); }
	.saved-work-export-group + .saved-work-export-group { border-top: 1px solid var(--border); }
	.saved-work-export-heading { padding: 7px 12px 2px; color: var(--fg2); font-size: var(--ui-font-size-12); font-weight: 700; letter-spacing: .08em; }
	.saved-work-export-group button { display: block; width: 100%; border: 0; padding: 7px 12px; background: transparent; color: var(--fg); cursor: pointer; font: inherit; font-size: var(--ui-font-size-12); text-align: left; }
	.saved-work-export-group button:hover:not(:disabled) { background: var(--bg); }
	.saved-work-export-group button:disabled { opacity: .55; cursor: default; }
	.saved-work-export-menu.wide { width: min(480px, calc(100vw - 32px)); }
	.saved-work-export-menu.floating { position: fixed; }
	.saved-work-export-group button { display: grid; gap: 1px; }
	.saved-work-export-group .saved-work-export-section { grid-template-columns: minmax(0, 1fr) auto; }
	.saved-work-export-section .saved-work-export-sub { grid-row: 2; }
	/* Points down while closed and up while open. */
	.saved-work-export-section::after { content: ''; grid-column: 2; grid-row: 1 / span 2; align-self: center; width: 6px; height: 6px; margin: -3px 3px 0 8px; border: solid var(--fg3); border-width: 0 1.5px 1.5px 0; transform: rotate(45deg); }
	.saved-work-export-section[aria-expanded='true']::after { margin-top: 3px; transform: rotate(225deg); }
	.saved-work-export-choices { padding: 2px 0 6px 12px; background: var(--bg2); }
	.saved-work-export-name { font-weight: 500; }
	.saved-work-export-sub { color: var(--fg3); font-size: var(--ui-font-size-11); }
	.saved-work-export-svg-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding-right: 12px; letter-spacing: 0; }
	.saved-work-export-group .saved-work-export-help { display: inline-flex; align-items: center; justify-content: center; width: 18px; height: 18px; padding: 0; border: 1px solid var(--border2); border-radius: 50%; background: var(--bg); color: var(--fg2); font-size: var(--ui-font-size-11); line-height: 1; }
	.saved-work-export-help-table { padding: 8px 12px; background: var(--bg2); border-bottom: 1px solid var(--border); }
	.saved-work-export-help-table table { width: 100%; border-collapse: collapse; font-size: var(--ui-font-size-11); line-height: 1.45; }
	.saved-work-export-help-table th, .saved-work-export-help-table td { padding: 6px 8px; border: 1px solid var(--border); text-align: left; vertical-align: top; }
	.saved-work-export-help-table th { background: var(--bg); color: var(--fg2); font-weight: 700; white-space: nowrap; }
	.saved-work-export-help-table td:first-child { white-space: nowrap; font-weight: 600; }
	.saved-work-export-error { margin: 0; padding: 8px 12px; border-top: 1px solid var(--border); color: var(--danger); font-size: var(--ui-font-size-12); }
	.saved-work-export-notice { margin: 0; padding: 8px 12px; border-bottom: 1px solid var(--border); color: var(--fg); background: var(--bg2); font-size: var(--ui-font-size-12); line-height: 1.5; }
</style>
