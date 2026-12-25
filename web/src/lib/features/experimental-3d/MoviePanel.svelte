<script lang="ts">
	import { onDestroy, untrack } from 'svelte';
	import { moviePlan, type MovieOptions } from './movieLayout';
	import type { saveMovie } from './movie';
	import { t } from '$lib/i18n/index.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	let {source,pause,disabled}:{source:()=>Parameters<typeof saveMovie>[0];pause:()=>void;disabled:boolean}=$props();
	let panel:HTMLDialogElement;
	let settings=$state<MovieOptions>({aspect:'wide',high:false,duration:0,loop:false,music:true,words:true,logo:'off',corner:'br'});
	let job=$state<AbortController>(), fraction=$state(0), message=$state(''),cycle=$state(1);
	let writer=$state.raw<typeof import('./movie')>(), supported=$state(false);
	const plan=$derived(moviePlan(settings,cycle));
	$effect(()=>{
		if(!writer) return;
		let active=true;
		supported=false;
		message='';
		writer.checkMovie({...settings},cycle).then(()=>{if(active) supported=true;},error=>{
			if(!active) return;
			if(error.message==='aac') message=t().museumMovieNoAac;
			else if(error.message==='size') message=t().museumMovieTooLarge;
			else message=t().museumMovieNoH264;
		});
		return ()=>{active=false;};
	});
	async function open(){
		pause();
		cycle=source().cycle;
		writer=undefined;
		supported=false;
		message='';
		panel.showModal();
		try {writer=await import('./movie');}
		catch {message=t().museumMovieNotLoaded;}
	}
	function cancel(){job?.abort();}
	onDestroy(cancel);
	// The performance or the relief is gone: the window has nothing left to save.
	$effect(()=>{
		if(!disabled) return;
		untrack(cancel);
		panel.close();
	});
	async function start(){
		if(job || !writer || !supported) return;
		const controller=new AbortController();
		job=controller;
		fraction=0;
		message='';
		try {
			await writer.saveMovie(source(),{...settings},controller.signal,n=>fraction=n);
			message=t().museumMovieDone;
		} catch(error){
			const code=error instanceof Error?error.message:'';
			if(controller.signal.aborted || (error instanceof Error && error.name==='AbortError'))
				message=t().museumMovieCanceled;
			else if(code==='words') message=t().museumMovieWordsOverflow;
			else message=t().museumMovieFailed;
		} finally {job=undefined;}
	}
</script>

<Tooltip text={t().museumMovie}>
	<button type="button" class="ghost-btn has-icon museum-tool" {disabled} aria-label={t().museumMovie} onclick={open}><InkuIcon name="btn-export" /><span class="museum-word">{t().museumMovie}</span></button>
</Tooltip>
<dialog bind:this={panel} aria-label={t().museumMovie}
	oncancel={e=>{if(job){e.preventDefault();cancel();}}}>
	<h2>{t().museumMovie}</h2>
	<fieldset disabled={!!job}>
		<label>{t().museumMovieAspect}
			<select bind:value={settings.aspect}>
				<option value="wide">{t().museumMovieWide} 16:9</option>
				<option value="tall">{t().museumMovieTall} 9:16</option>
				<option value="square">{t().museumMovieSquare} 1:1</option>
			</select>
		</label>
		<label>{t().museumMovieQuality}
			<select bind:value={settings.high}>
				<option value={false}>{t().museumMovieNormal} · 30 fps</option>
				<option value={true}>{t().museumMovieHigh} · 60 fps</option>
			</select>
		</label>
		<label>{t().museumMovieDuration}
			<select disabled={settings.loop} bind:value={settings.duration}>
				<option value={0}>{t().museumMovieWhole}</option>
				<option value={30}>{t().museumMovieFirst30}</option>
				<option value={60}>{t().museumMovieFirst60}</option>
			</select>
		</label>
		<label>{t().museumMovieLoop}
			<input type="checkbox" checked={settings.loop} onchange={e=>{
				settings.loop=e.currentTarget.checked;
				if(settings.loop) settings.duration=0;
				settings.words=!settings.loop;
			}}/>
		</label>
		<label>{t().museumWords}<input type="checkbox" bind:checked={settings.words}/></label>
		<label>{t().museumMovieMusic}<input type="checkbox" bind:checked={settings.music}/></label>
		<label>{t().museumMovieLogo}
			<select bind:value={settings.logo}>
				<option value="off">{t().museumMovieLogoOff}</option>
				<option value="mono">{t().museumMovieLogoMono}</option>
				<option value="color">{t().museumMovieLogoColor}</option>
			</select>
		</label>
		{#if settings.logo!=='off'}
			<label>{t().museumMovieCorner}
				<select bind:value={settings.corner}>
					<option value="tl">{t().museumMovieTopLeft}</option>
					<option value="tr">{t().museumMovieTopRight}</option>
					<option value="bl">{t().museumMovieBottomLeft}</option>
					<option value="br">{t().museumMovieBottomRight}</option>
				</select>
			</label>
		{/if}
	</fieldset>
	<p>MP4 · H.264{settings.music?' + AAC':''} · {plan.width} × {plan.height} · {t().museumMovieAbout}{Math.ceil(plan.bytes/1e6)} MB</p>
	{#if job}
		<progress value={fraction} max="1"></progress>
		<p>{fraction===0?t().museumMoviePreparing:t().museumMovieExporting+' '+Math.floor(fraction*100)+'%'}</p>
	{/if}
	<p role="status">{message}</p>
	<div>
		{#if job}
			<button type="button" class="ghost-btn" onclick={cancel}>{t().museumMovieStop}</button>
		{:else}
			<button type="button" class="ghost-btn" onclick={()=>panel.close()}>{t().closeLabel}</button>
			<button type="button" class="ghost-btn ghost-active" disabled={!supported} onclick={start}>{t().museumMovieExport}</button>
		{/if}
	</div>
</dialog>

<style>
	dialog{margin:auto;box-sizing:border-box;width:min(24rem,calc(100vw - 24px));max-height:84dvh;padding:16px;
		border:1px solid var(--border2);border-radius:var(--r-lg);background:var(--panel);color:var(--fg2);
		box-shadow:0 8px 24px #0006;font-size:var(--ui-font-size-12)}
	dialog::backdrop{background:#080810a8}
	h2{margin:0 0 12px;color:var(--fg);font-size:var(--ui-font-size-14);font-weight:600}
	fieldset{border:none;padding:0;margin:0;min-width:0}
	label,div{display:flex;align-items:center;gap:6px;flex-wrap:wrap}
	label{justify-content:space-between;min-height:38px;border-top:1px solid var(--border)}
	div{justify-content:flex-end}
	.ghost-btn{min-height:30px}
	select{min-height:30px;padding:0 8px;border:1px solid var(--border2);border-radius:var(--r);background:var(--bg);color:var(--fg);font:inherit;cursor:pointer}
	select:disabled{opacity:.55}
	input{width:16px;height:16px;margin:0;accent-color:var(--accent)}
	select:focus-visible,input:focus-visible,.ghost-btn:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
	progress{width:100%;accent-color:var(--accent)}
	p{margin:10px 0;color:var(--fg3)}
	p[role='status']{color:var(--fg)}
	@container museum (max-width:62em){
		.ghost-btn,select{min-height:38px}
		label{min-height:46px}
	}
</style>
