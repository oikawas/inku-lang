<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { SAIJIKI, saijikiWordsFor, saijikiGroups, bundleLabel, saijikiDescription } from '$lib/saijiki';
	import { saijikiCategoryIcon } from '$lib/icons/saijikiCategoryIcons';
	import { getLang, t } from '$lib/i18n/index.svelte';
	import { pluginDisplayName } from '$lib/plugin-names';
	import { instructionLangOf, type ResolvedInstructionLang } from '$lib/instructionLang';
	import type { PluginEntry } from '$lib/features/ddl-editor/types';
	import { loadSaijikiPreviews } from '$lib/saijiki-preview-loader';

	type SaijikiPreview = {
		categoryKey: string;
		word: string;
		canonicalWord: string;
		effect: string;
		example: string;
		svg: string;
		/** Raster artwork, served by its own route. Set for plugin words;
		    built-in words carry their drawing in `svg` instead. */
		image?: string;
		image2x?: string;
	};

	type Props = {
		open: boolean;
		pluginEntries: PluginEntry[];
		activePreview: SaijikiPreview | null;
		onClose: () => void;
		previewForWord: (categoryKey: string, canonicalWord: string, word: string, wordLang: ResolvedInstructionLang) => SaijikiPreview;
		/** The same preview a built-in word gets, built from the plugin document. */
		previewForPlugin: (entry: PluginEntry, wordLang: ResolvedInstructionLang) => SaijikiPreview;
		onInsertWord?: (word: string) => void;
		ddlLang?: ResolvedInstructionLang | null;
	};

	let {
		open,
		pluginEntries,
		activePreview = $bindable(),
		onClose,
		previewForWord,
		previewForPlugin,
		onInsertWord,
		ddlLang = null,
	}: Props = $props();

	let drawerEl = $state<HTMLDivElement | null>(null);

	// The reference keeps the reader's language even when its clicked word is
	// inserted into the instructions box. The editor's own panel follows DDL.
	const wordLang = $derived(ddlLang ?? instructionLangOf(getLang()));
	function preview(categoryKey: string, canonical: string, word: string): SaijikiPreview {
		const result = previewForWord(categoryKey, canonical, word, wordLang);
		return { ...result, effect: saijikiDescription(categoryKey, canonical, getLang() === 'ja') };
	}
	async function showPreview(categoryKey: string, canonical: string, word: string): Promise<void> {
		activePreview = preview(categoryKey, canonical, word);
		await loadSaijikiPreviews();
		if (activePreview?.categoryKey === categoryKey && activePreview.canonicalWord === canonical) activePreview = preview(categoryKey, canonical, word);
	}

	function selectWord(word: string, preview: SaijikiPreview): void {
		onInsertWord?.(word);
		activePreview = preview;
	}
</script>

<svelte:window
	onpointerdown={(event) => {
		// Pressing outside closes it, the way the provenance drawer already does.
		// The button that opens it is not "outside": it toggles itself, so closing
		// here would be undone by the click that follows this pointerdown, and the
		// drawer would never close from its own button. It is found by the
		// attribute rather than by a class, because a class is a style that can be
		// renamed without anything noticing this reads it.
		if (!open) return;
		const target = event.target as Element | null;
		if (!target) return;
		if (drawerEl?.contains(target)) return;
		if (target.closest?.('[data-saijiki-toggle]')) return;
		onClose();
	}}
/>

<div bind:this={drawerEl} class="saijiki-drawer" class:open aria-hidden={!open}>
	<div class="saijiki-inner">
		<div class="saijiki-head">
			<div>
				<div class="saijiki-title">{t().saijikiTitle}</div>
				<div class="saijiki-hint">{t().saijikiHint}</div>
			</div>
			<button class="saijiki-close" onclick={onClose} aria-label={t().closeLabel}><InkuIcon name="btn-close" /></button>
		</div>
		<div class="saijiki-body">
			<div class="saijiki-preview" class:empty={!activePreview}>
				{#if activePreview}
					<!-- A plugin word's artwork is a raster from its own route, so it
					     goes in an <img>: nothing a plugin document ships can put
					     markup on screen. Built-in words keep their inline drawing. -->
					<div class="saijiki-preview-art">
						{#if activePreview.image}
							<img
								src={activePreview.image}
								srcset={activePreview.image2x ? `${activePreview.image} 1x, ${activePreview.image2x} 2x` : undefined}
								alt=""
								loading="lazy"
							/>
						{:else}
							{@html activePreview.svg}
						{/if}
					</div>
					{#key `${activePreview.categoryKey}:${activePreview.word}`}
					<div class="saijiki-preview-copy">
						<div class="saijiki-preview-title">{activePreview.word}</div>
						<div class="saijiki-preview-effect" class:plugin-effect={activePreview.categoryKey === 'plugin'}>{activePreview.effect}</div>
						<div class="saijiki-preview-example"><span class="saijiki-preview-example-label">{t().saijikiPreviewExampleLabel}</span>{activePreview.example}</div>
					</div>
					{/key}
				{:else}
					<div class="saijiki-preview-placeholder">{t().saijikiPreviewPlaceholder}</div>
				{/if}
			</div>
			{#each saijikiGroups(SAIJIKI) as group (group.key)}
				<div class="saijiki-cat-head saijiki-group-head">{bundleLabel(group.key, getLang() === 'ja')}</div>
				{#each group.categories as cat (cat.key)}
				{@const words = saijikiWordsFor(cat.key, wordLang === 'ja')}
				{@const categoryIcon = saijikiCategoryIcon(cat.key)}
				<div class="saijiki-cat">
					<div class="saijiki-cat-head">
						{#if categoryIcon}<InkuIcon name={categoryIcon} />{/if}<span class="saijiki-cat-ja">{cat.label}</span>
						<span class="saijiki-cat-en">{cat.en}</span>
					</div>
					<div class="saijiki-chips">
						{#each words as word, wi (word)}
							{@const canonicalWord = cat.words[wi] ?? word}
							<button
								class="saijiki-chip"
								onpointerdown={(e) => e.preventDefault()}
								onclick={() => { selectWord(word, preview(cat.key, canonicalWord, word)); void showPreview(cat.key, canonicalWord, word); }}
								onpointerenter={() => { void showPreview(cat.key, canonicalWord, word); }}
								onfocus={() => { void showPreview(cat.key, canonicalWord, word); }}
							>{word}</button>
						{/each}
					</div>
				</div>
				{/each}
			{/each}
			{#if pluginEntries.length > 0}
				<div class="saijiki-cat plugin-cat">
					<div class="saijiki-cat-head">
						<span class="saijiki-cat-ja">{t().saijikiPlugins}</span>
					</div>
					<!-- Packed the same way the built-in words are: the note that
					     used to sit under each chip is what the preview above now
					     says, so the chips need no column of their own. -->
					<div class="saijiki-chips">
						{#each pluginEntries as entry (entry.qualified_name)}
							<button
								class="saijiki-chip plugin-chip"
								onpointerdown={(e) => e.preventDefault()}
								onclick={() => selectWord(pluginDisplayName(entry, wordLang), previewForPlugin(entry, wordLang))}
								onpointerenter={() => (activePreview = previewForPlugin(entry, wordLang))}
								onfocus={() => (activePreview = previewForPlugin(entry, wordLang))}
							>{pluginDisplayName(entry, wordLang)}</button>
						{/each}
					</div>
				</div>
			{/if}
		</div>
	</div>
</div>

<style>
	.saijiki-drawer {
		position: fixed; top: 0; right: 0; bottom: 0;
		width: 0; overflow: hidden; z-index: 300;
		transition: width 0.25s cubic-bezier(0.4,0,0.2,1);
		pointer-events: none;
	}
	.saijiki-drawer.open { width: 460px; pointer-events: all; }

	.saijiki-inner {
		width: 460px; height: 100%;
		background: var(--panel2); border-left: 1px solid var(--border);
		display: flex; flex-direction: column;
		box-shadow: -4px 0 24px rgba(0,0,0,0.08);
	}
	.saijiki-head {
		padding: 16px 18px 12px;
		border-bottom: 1px solid var(--border);
		display: flex; align-items: flex-start; justify-content: space-between;
		flex-shrink: 0;
	}
	.saijiki-title {
		font-size: var(--ui-font-size-17); font-weight: 300; letter-spacing: 0.06em; color: var(--fg);
	}
	.saijiki-hint { font-size: var(--ui-font-size-10); color: var(--fg3); margin-top: 3px; line-height: 1.5; }
	.saijiki-close {
		width: 24px; height: 24px; border: none; background: none;
		color: var(--fg3); font-size: var(--ui-font-size-16); cursor: pointer; flex-shrink: 0; margin-top: 2px;
		display: inline-flex; align-items: center; justify-content: center;
	}
	.saijiki-body { flex: 1; overflow-y: auto; padding: 8px 0; }

	/* One height from the start, the picture's and the longest built-in word's lines:
	   the words below stay under the pointer whichever is pointed at. What does not
	   fit (a plugin's long note) scrolls inside. */
	.saijiki-preview {
		position: sticky;
		top: 0;
		z-index: 2;
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		/* 122px of picture and frame, then the words: 104px at the usual text size
		   and 153px at the largest, where the lines also wrap more. */
		height: calc(62px + 164px * var(--ui-text-scale, 1));
		margin: 0 12px 8px;
		padding: 10px;
		border: 1px solid var(--border);
		border-radius: var(--r);
		background: var(--paper-surface-bg);
		box-shadow: 0 6px 18px rgba(37, 34, 26, 0.08);
		backdrop-filter: blur(4px);
	}
	.saijiki-preview.empty {
		box-shadow: none;
		background: var(--paper-surface-bg);
	}
	/* Sized to the artwork rather than to the panel: a plugin preview is a
	   raster, and it is baked at exactly these pixels so it is never
	   scaled. Built-in words draw vectors and are unaffected by the
	   width; both sit centred, which is what they did before. */
	.saijiki-preview-art {
		flex: none;
		width: 216px;
		max-width: 100%;
		height: 92px;
		margin: 0 auto;
		border: 1px solid var(--border);
		border-radius: var(--r);
		overflow: hidden;
		background: var(--canvas-paper);
	}
	.saijiki-preview-art img,
	.saijiki-preview-art :global(svg) {
		display: block;
		width: 100%;
		height: 100%;
		object-fit: contain;
	}
	.saijiki-preview-copy {
		display: flex;
		flex: 1;
		flex-direction: column;
		gap: 3px;
		min-height: 0;
		margin-top: 8px;
		overflow-y: auto;
	}
	.saijiki-preview-copy > * { flex: none; }
	.saijiki-preview-title {
		font-size: var(--ui-font-size-13);
		font-weight: 600;
		color: var(--paper-surface-fg);
	}
	.saijiki-preview-effect {
		font-size: var(--ui-font-size-11);
		line-height: 1.45;
		color: var(--paper-surface-muted);
	}
	.saijiki-preview-effect.plugin-effect { white-space: pre-line; }
	.saijiki-preview-example {
		font-size: var(--ui-font-size-10);
		line-height: 1.4;
		color: var(--paper-surface-subtle);
	}
	.saijiki-preview-placeholder {
		margin: auto;
		font-size: var(--ui-font-size-11);
		line-height: 1.5;
		color: var(--paper-surface-subtle);
	}
	.saijiki-cat { padding: 10px 18px; }
	/* The icon is centred on the line and 5px from the name, as the other labels'; the two names
	   keep their baseline and 7px apart. */
	.saijiki-cat-head { display: flex; align-items: baseline; gap: 5px; margin-bottom: 8px; }
	.saijiki-cat-head > :global(.inku-icon) { align-self: center; }
	/* The heading over several categories stands at their left edge. */
	.saijiki-group-head { margin-bottom: 0; padding: 12px 18px 2px; }
	.saijiki-cat-ja { font-size: var(--ui-font-size-13); font-weight: 400; color: var(--fg); letter-spacing: 0.05em; }
	.saijiki-cat-en { margin-left: 2px; font-size: var(--ui-font-size-9); color: var(--fg3); letter-spacing: 0.1em; text-transform: uppercase; font-weight: 500; }

	.saijiki-chips { display: flex; flex-wrap: wrap; gap: 5px; }
	.saijiki-chip {
		padding: 4px 9px; border: 1px solid var(--border2); border-radius: 3px;
		background: var(--panel); color: var(--fg); font-size: var(--ui-font-size-12); cursor: pointer;
		font-family: inherit; line-height: 1.3; transition: background 0.1s, border-color 0.1s;
	}
	/* The plugin accent is the app's blue, from the tokens, so it follows the
	   theme instead of carrying its own pair of hard-coded colours. Only the
	   accent differs from a built-in chip -- size, padding and packing are the
	   ones above. */
	.saijiki-cat.plugin-cat { border-left: 2px solid var(--accent); }
	.saijiki-chip:hover { background: var(--bg2); border-color: var(--fg3); }
</style>
