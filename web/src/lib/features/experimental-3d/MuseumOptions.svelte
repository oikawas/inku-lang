<script lang="ts">
	// What a visitor can choose about the exhibition: the settings page and the
	// exhibition's own window draw this same part. It only picks values; carrying a
	// new style into the music that is playing is the exhibition's work.
	import { t } from '$lib/i18n/index.svelte';
	import { readMuseumIntro, setMuseumIntro, readMusic, setMusic, type ExhibitionMusic } from './museumIntro';
	import type { Sky } from './museumSky';
	import type { MuseumStyle } from './museumStyle';
	import type { View } from './museumView';
	let { view, backdrop, style, onView, onBackdrop, onStyle, page=false, viewHeld=false, noBackdrop=false, styleHeld=false, switching=false }: {
		/** Chosen for one work, so the settings page has none. */
		view?:View; onView?:(value:View)=>void;
		backdrop:Sky; style:MuseumStyle; onBackdrop:(value:Sky)=>void; onStyle:(value:MuseumStyle)=>void;
		/** On the settings page: its spacing, and a note on the styles. */
		page?:boolean;
		viewHeld?:boolean;
		/** Only the original is shown, so there is no backdrop to change. */
		noBackdrop?:boolean;
		/** Nothing is playing yet. The choice keeps the focus but does not move. */
		styleHeld?:boolean;
		switching?:boolean;
	}=$props();
	const id=$props.id();
	const field=$derived(page?'settings-field':'field');
	const views=$derived([
		['auto',t().museumViewAuto],['solid',t().museumViewSolid],['space',t().museumViewSpace]
	] as const satisfies readonly (readonly [View,string])[]);
	const backdrops=$derived([
		['auto',t().museumBackdropAuto],['water',t().museumBackdropWater],['mist',t().museumBackdropMist],['stars',t().museumBackdropStars],
		['silk',t().museumBackdropSilk],['leaves',t().museumBackdropLeaves],['plain',t().museumBackdropPlain]
	] as const satisfies readonly (readonly [Sky,string])[]);
	const styles=$derived([
		['quiet',t().settingsMuseumQuiet],['beat',t().settingsMuseumBeat],['festival',t().settingsMuseumFestival]
	] as const satisfies readonly (readonly [MuseumStyle,string])[]);
	const musics=$derived([
		['off',t().settingsMuseumStandard],['on',t().settingsMuseumChamber],['painting',t().settingsMuseumPainting]
	] as const satisfies readonly (readonly [ExhibitionMusic,string])[]);
	let music=$state(readMusic());
	let intro=$state(readMuseumIntro());
</script>

{#snippet segments(name:string, label:string, words:readonly (readonly [string,string])[], chosen:string, choose:(value:string)=>void, held=false, busy=false, note='')}
	<div class={field}>
		<span id="{id}-{name}">{label}</span>
		<div class="segments" class:held role="radiogroup" aria-labelledby="{id}-{name}" aria-disabled={held||undefined} aria-busy={busy||undefined}>
			{#each words as [value, word] (value)}
				<label><input type="radio" name="{id}-{name}" {value} checked={chosen===value} aria-disabled={held||undefined}
					onclick={event=>{if(held) event.preventDefault();}} onchange={()=>choose(value)} /><span>{word}</span></label>
			{/each}
		</div>
		{#if note}<div class="note">{note}</div>{/if}
	</div>
{/snippet}

{#if view && onView}
	{@render segments('view',t().museumView,views,view,value=>onView(value as View),viewHeld,switching)}
{/if}
<div class={field}>
	<label for="{id}-backdrop">{t().museumBackdrop}</label>
	<select id="{id}-backdrop" value={backdrop} disabled={noBackdrop} onchange={event=>onBackdrop(event.currentTarget.value as Sky)}>
		{#each backdrops as [value, word] (value)}<option {value}>{word}</option>{/each}
	</select>
</div>
{@render segments('style',t().settingsMuseumStyle,styles,style,value=>onStyle(value as MuseumStyle),styleHeld,switching,page?t().settingsMuseumStyleNote:'')}
{#if !page}
	<hr />
	<div class="note">{t().museumNextTime}</div>
{/if}
{@render segments('music',t().settingsMuseumMusic,musics,music,value=>{setMusic(value);music=readMusic();})}
<label class={page?'setting-toggle':'check'}>
	<input type="checkbox" checked={intro} onchange={event=>{setMuseumIntro(event.currentTarget.checked);intro=readMuseumIntro();}} />
	<span>{t().settingsMuseumIntro}</span>
</label>

<style>
	.field{display:grid;gap:6px;min-width:0}
	.note{color:var(--fg3);font-size:var(--ui-font-size-11)}
	hr{width:100%;margin:0;border:0;border-top:1px solid var(--border)}
	select{min-width:min(220px,100%);height:30px;min-height:30px;padding:0 8px;border:1px solid var(--border2);border-radius:var(--r);
		background:var(--bg);color:var(--fg);font:inherit;font-size:var(--ui-font-size-12);cursor:pointer}
	select:disabled{opacity:.55;cursor:default}
	/* The framed track of the drawing-method switch, over real radio buttons:
	   the arrow keys move the choice and a screen reader counts it. */
	.segments{display:flex;gap:2px;box-sizing:border-box;max-width:100%;padding:2px;border:1px solid var(--border2);border-radius:7px;background:var(--bg)}
	.segments label{position:relative;display:flex;flex:1 1 0;min-width:min-content;min-height:26px;border-radius:5px;cursor:pointer}
	.segments input{position:absolute;inset:0;width:100%;height:100%;margin:0;opacity:0;cursor:inherit}
	.segments span{display:flex;flex:1;align-items:center;justify-content:center;padding:0 8px;border-radius:5px;
		color:var(--fg2);font-size:var(--ui-font-size-12);text-align:center;white-space:nowrap}
	.segments label:hover span{color:var(--fg)}
	.segments input:checked+span{background:var(--bg3);color:var(--fg);font-weight:600}
	.held{opacity:.55}
	.held label{cursor:default}
	.check{display:flex;align-items:center;gap:7px;cursor:pointer}
	.check input{margin:0;accent-color:var(--accent)}
	select:focus-visible,.check input:focus-visible,.segments input:focus-visible+span{outline:2px solid var(--accent);outline-offset:2px}
	/* The exhibition's window on a phone: a finger's height, and long words wrap. */
	@container museum (max-width:62em){
		select{height:38px}
		.segments label{min-height:34px}
		.segments span{padding:0 6px;white-space:normal}
	}
</style>
