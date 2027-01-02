<script lang="ts">
	import { onDestroy, onMount, tick } from 'svelte';
	import type { PaintResult } from '../run/current-work';
	import type { OnpuPlayer, OnpuSnapshot } from '../onpu/player';
	import { prepareMuseum, suits, svgURL, chamber, shapesOf, type Scene } from './museum';
	import { open3d, releaseBoard } from './relief';
	import { readBackdrop, setBackdrop, skyPhase, type Sky } from './museumSky';
	import { SYNTH_RATE } from '../onpu/player';
	import MoviePanel from './MoviePanel.svelte';
	import MuseumOptions from './MuseumOptions.svelte';
	import { Exhibit, LastChoice, museumNotice, OptionsWindow, withinTime } from './museumControls.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { readMuseumIntro, readMusic } from './museumIntro';
	import { readStyle, setStyle, exhibitionMix, keepPerformance, type MuseumStyle } from './museumStyle';
	import { exhibitionAudio } from './museumSpace';
	import { readView, setView, type View } from './museumView';
	// `chosen` is what the window shows; `style` is what is playing and `view`
	// what is on screen.
	type Look = { style:MuseumStyle; view:View };
	let style = $state<MuseumStyle>('quiet'), view = $state<View>('auto');
	let chosen = $state<Look>({style:'quiet',view:'auto'});
	let switching = $state(false), switchFailed = $state(false);
	let originalScore = '';
	let quietLength=0;
	function setOriginalScore(text:string){
		originalScore=text;
		quietLength=text?JSON.parse(text).cycle?.length_samples??0:0;
	}
	import { historyListDescription } from '../../historyManagerPresentation';
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import type { InkuIconName } from '$lib/icons/inkuIconShapes';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	// The last three are for a page that is only the exhibition (src/exhibit-page):
	// it opens by itself, has no launcher to go back to and hears that it ended.
	let { player, workId, result, viewerUrl, title, description:rawDescription, autoOpen=false, movie=true, onClose }: {
		player: OnpuPlayer; workId:string; result:PaintResult; viewerUrl:string;
		title:string; description:string; autoOpen?:boolean; movie?:boolean;
		onClose?:()=>void;
	}=$props();
	const description=$derived(historyListDescription(rawDescription));
	let background=$state<Sky>('auto');
	let intro=$state(true), standard=$state(false);
	let dialog:HTMLDialogElement;
	// The canvas on screen, and while the view changes also the one it is made
	// ready on. Every scene has a canvas of its own.
	let boards=$state<number[]>([]), front=$state(0);
	const canvases=new Map<number,HTMLCanvasElement>();
	let guard:AbortController|undefined;
	let stage=$state<'closed'|'show'>('closed');
	let original=$state(''), compare=$state(false), reading=$state(false);
	let caption=$state(false);
	let status=$state<OnpuSnapshot['status']>('idle');
	let preparing=$state(false);
	let owned=false, frame=0, limit=0, abort:AbortController|undefined;
	type Scenes=Awaited<ReturnType<typeof prepareMuseum>>;
	const exhibit=new Exhibit<Scenes>(), ready=$derived(!!exhibit.scene);
	// The shapes stay when the scene goes, and what suits the work once known.
	let shapes:Scene|undefined, suited:Scenes['shown']|undefined;
	/** The canvas this opening begins with. */
	let board:Promise<number>;
	const words=$derived(!!title.trim() || !!description.trim());
	$effect(()=>{
		const current=player;
		// It may play already, and tells only of changes.
		status=current.snapshot.status;
		return current.subscribe(s=>{status=s.status;});
	});
	const performing=$derived(status==='playing'||status==='paused');
	const captioned=$derived(caption && status!=='error' && status!=='idle');
	const notice=$derived(stage==='show'?museumNotice({status,preparing,switching,failed:switchFailed,original:exhibit.unavailable,standard}):null);
	const noticeText=$derived(notice && {
		stopped:t().museumStopped, preparing:t().museumPreparing, switching:t().museumSwitching,
		failed:t().museumSwitchFailed, original:t().museumPlayingOriginal, standard:t().museumPlayingStandard
	}[notice]);
	const options=new OptionsWindow();
	const optionsId=$props.id();
	let optionsButton:HTMLButtonElement, optionsPanel=$state<HTMLElement>(), optionsHeight=$state(0);
	let lookChoice:LastChoice<Look>;
	async function toggleOptions(){
		options.open=!options.open;
		if(!options.open) return;
		await tick();
		optionsPanel?.querySelector<HTMLElement>('select:enabled,input:checked')?.focus();
	}
	function pressed(event:MouseEvent){
		if(stage!=='show' || !(event.target instanceof Element)) return;
		const outside=!event.target.closest('.options') && !optionsButton.contains(event.target);
		// A press on another control keeps the focus it took.
		if(options.press(event.detail,outside) && !event.target.closest('button')) optionsButton.focus();
	}
	function escaped(event:Event){
		if(options.escape(event.cancelable)) {event.preventDefault();optionsButton.focus();}
		else finish();
	}
	function toggleWords(){
		const shown=captioned||reading;
		caption=false;
		reading=!shown;
	}
	function finish(){
		if(stage==='closed') return;
		stage='closed';
		options.open=false;
		abort?.abort();
		cancelAnimationFrame(frame);
		clearTimeout(limit);
		exhibit.clear();
		shapes=suited=undefined;
		for(const id of [...boards]) removeBoard(id);
		if(owned && player.snapshot.workId===workId) player.endExhibition();
		owned=false;
		setOriginalScore('');
		switching=switchFailed=false;
		URL.revokeObjectURL(original);
		original='';
		dialog?.close();
		onClose?.();
	}
	onDestroy(finish);
	function hidden(){
		if(!document.hidden || stage!=='show') return;
		if(preparing || status==='loading') finish();
		else player.pause();
	}
	async function addBoard(){
		const id=Math.max(front,...boards)+1;
		boards.push(id);
		await tick();
		return id;
	}
	function removeBoard(id:number){
		if(id===front) guard?.abort();
		boards=boards.filter(other=>other!==id);
	}
	// A context waits for all the paint queued before it is made. So the canvas
	// gets its own before the original, which can take seconds, is on screen.
	async function firstBoard(){
		const signal=abort!.signal, id=await addBoard();
		if(signal.aborted) return id;
		try {open3d(canvases.get(id)!);} catch { /* Preparing the scene meets the same. */ }
		original=svgURL(result.svg);
		return id;
	}
	function showBoard(id:number){
		guard?.abort();
		guard=new AbortController();
		front=id;
		canvases.get(id)!.addEventListener('webglcontextlost',()=>{
			exhibit.lose();
		},{signal:guard.signal});
	}
	function drawNow(on:Scenes, position:number){
		const length=player.snapshot.cycleLength, sample=Math.floor(position*length);
		on.draw(sample,background,skyPhase(sample,length,SYNTH_RATE,quietLength));
	}
	function draw(){
		cancelAnimationFrame(frame);
		if(!exhibit.scene || stage!=='show') return;
		const pos=player.position(true);
		if(pos!==null) {
			try {
				drawNow(exhibit.scene,pos);
				exhibit.painted=true;
			} catch {
				exhibit.lose();
				return;
			}
		}
		frame=requestAnimationFrame(draw);
	}
	/** Ends an exhibition still not ready after half a minute, also when an answer never comes. */
	function limitWait(){
		clearTimeout(limit);
		limit=window.setTimeout(()=>{if(notice==='preparing') finish();},30000);
	}
	async function prepare(text:string, making:Promise<Scene>){
		const signal=abort!.signal;
		limitWait();
		try {
			const id=await board;
			if(signal.aborted) return;
			showBoard(id);
			const next=await prepareMuseum(canvases.get(id)!,result,viewerUrl,text,originalScore,signal,making,style,view);
			if(signal.aborted) {next.dispose();return;}
			exhibit.show(next);
			shapes=next.scene;
			if(view==='auto') suited=next.shown;
			await tick();
			if(!signal.aborted) draw();
		} catch {
			if(!signal.aborted) exhibit.lose();
		} finally {
			if(!signal.aborted) preparing=false;
		}
	}
	async function applyStyle(next:MuseumStyle, attempt:AbortSignal){
		const exhibition=abort!.signal, {signal,wait,done}=withinTime(30000,exhibition,attempt);
		try {
			const text=exhibitionMix(originalScore,next);
			const [apply,colour]=await wait(Promise.all([exhibit.scene?.prepareMix(text,next),exhibitionAudio(text,next)]));
			signal.throwIfAborted();
			if(player.snapshot.workId!==workId || !await player.switchMix(text,signal,colour)) throw Error('mix unavailable');
			// What plays by now is the new one, also when another was chosen meanwhile.
			exhibition.throwIfAborted();
			apply?.();
			style=next;
			setStyle(next);
			owned=true;
		} finally {done();}
	}
	// Made ready out of sight while the present scene plays on, and put in its
	// place with the picture of the same moment.
	async function applyView(next:View, attempt:AbortSignal){
		if(!exhibit.shows(next==='auto'?suited:next)){
			const {signal,wait,done}=withinTime(30000,abort!.signal,attempt);
			let id:number|undefined, made:Scenes|undefined;
			try {
				if(next==='auto' && !suited && shapes && exhibit.scene) suited=await wait(suits(canvases.get(front)!,result,shapes,signal));
				if(!exhibit.shows(next==='auto'?suited:next)){
					id=await addBoard();
					signal.throwIfAborted();
					made=await wait(prepareMuseum(canvases.get(id)!,result,viewerUrl,player.scoreText,originalScore,signal,shapes,style,next,true));
					signal.throwIfAborted();
					const position=player.position(true);
					if(position===null) throw Error('performance ended');
					drawNow(made,position);
					const last=front;
					exhibit.show(made,true);
					shapes=made.scene;
					if(next==='auto') suited=made.shown;
					showBoard(id);
					removeBoard(last);
					// The picture before may have been lost, and its drawing with it.
					draw();
				}
			} catch(error) {
				made?.dispose();
				if(id!==undefined) removeBoard(id);
				throw error;
			} finally {done();}
		}
		view=next;
		setView(workId,next);
	}
	async function applyLook(next:Look, attempt:AbortSignal){
		if(next.style!==style) await applyStyle(next.style,attempt);
		if(next.view!==view) await applyView(next.view,attempt);
	}
	async function changeLook(next:Partial<Look>){
		const signal=abort!.signal;
		chosen={...chosen,...next};
		switching=true;
		switchFailed=false;
		const result=await lookChoice.choose(chosen);
		if(signal.aborted || result==='later') return;
		switching=false;
		if(result==='failed') {chosen={style,view};switchFailed=true;}
	}
	function start(){
		caption=intro && words;
		stage='show';
		preparing=true;
		limitWait();
		const signal=abort!.signal;
		const making=shapesOf(result,viewerUrl,signal);
		making.then(scene=>{if(!signal.aborted) shapes=scene;},()=>{});
		const music=readMusic();
		style=readStyle();
		view=readView(workId);
		chosen={style,view};
		const mode=style;
		const preview=music!=='off' || mode!=='quiet';
		standard=false;
		if(!preview && player.snapshot.workId===workId && ['playing','paused'].includes(player.snapshot.status)){
			if(player.snapshot.status==='paused') player.resume();
			setOriginalScore(player.scoreText);
			const text=exhibitionMix(originalScore,mode);
			owned=true;
			void exhibitionAudio(text,mode).then(colour=>{
				if(signal.aborted || player.snapshot.workId!==workId) return false;
				return player.switchMix(text,signal,colour);
			}).then(ok=>{
				if(signal.aborted) return;
				if(!ok) switchFailed=true;
				void prepare(ok?text:originalScore,making);
			});
		} else {
			owned=true;
			let colour:Awaited<ReturnType<typeof exhibitionAudio>>;
			player.play(workId,async text=>{
				// The arranger keeps the unmodified copy for later style changes.
				colour=await exhibitionAudio(text,mode);
				if(signal.aborted) return;
				void prepare(text,making);
			},async text=>{
				if(music==='off' || (music==='painting' && keepPerformance(text))){
					setOriginalScore(text);
					return exhibitionMix(text,mode);
				}
				try {
					const song=await chamber(making,text,signal,music==='painting');
					signal.throwIfAborted();
					standard=song===text;
					setOriginalScore(song);
					return exhibitionMix(song,mode);
				} catch {
					signal.throwIfAborted();
					standard=true;
					setOriginalScore(text);
					return exhibitionMix(text,mode);
				}
			},(pcm,at)=>colour?.(pcm,at));
		}
	}
	function open(){
		if(stage!=='closed') return;
		intro=readMuseumIntro();
		background=readBackdrop();
		abort=new AbortController();
		lookChoice=new LastChoice(()=>({style,view}),applyLook,(a,b)=>a.style===b.style && a.view===b.view);
		compare=reading=preparing=false;
		dialog.showModal();
		start();
		board=firstBoard();
	}
	onMount(()=>{if(autoOpen) open();});
</script>

{#snippet tool(name:InkuIconName, word:string, attributes:HTMLButtonAttributes)}
	<Tooltip text={word}>
		<button type="button" class="ghost-btn has-icon museum-tool" aria-label={word} {...attributes}><InkuIcon {name}/><span class="museum-word">{word}</span></button>
	</Tooltip>
{/snippet}

<svelte:document onvisibilitychange={hidden} onclick={pressed}/>
{#if !autoOpen}
<Tooltip placement="top-left" text={t().museumLaunch}>
	<button type="button" class="museum-launch" disabled={status==='loading'||status==='stopping'}
		aria-label={t().museumLaunch} onclick={open}>
		<InkuIcon name="btn-exhibit" />
	</button>
</Tooltip>
{/if}
<dialog bind:this={dialog} class="exhibit-dark" oncancel={escaped} aria-label={t().museumRoom}>
	<div class="room">
		<div class="art">
			{#if original}
				<img src={original} alt={title} class:conceal={ready && exhibit.painted} />
			{/if}
			{#each boards as id (id)}
				<canvas class:conceal={!ready || !exhibit.painted || id!==front} ondblclick={()=>{if(options.doublePressEnds) finish();}}
					{@attach canvas=>{canvases.set(id,canvas);return ()=>{releaseBoard(canvas);canvases.delete(id);};}}></canvas>
			{/each}
			{#snippet titles()}
				<div class="titles">
					{#if title}<h2>{title}</h2>{/if}
					{#if description}<p>{description}</p>{/if}
				</div>
			{/snippet}
			{#if reading}
				<article>{@render titles()}</article>
			{/if}
			{#if stage==='show' && captioned}
				<article class="caption"
					style:animation-play-state={status==='playing'?'running':'paused'}
					onanimationend={(event)=>{if(event.target===event.currentTarget)caption=false;}}>
					{@render titles()}
				</article>
			{/if}
			{#if compare && ready}
				<img class="reference" src={original} alt={t().museumOriginal+' '+title} />
			{/if}
			{#if options.open}
				<section class="options" id="{optionsId}-options" aria-label={t().museumOptions} bind:this={optionsPanel} bind:clientHeight={optionsHeight}>
					<MuseumOptions view={chosen.view} viewHeld={preparing || !performing} backdrop={background} style={chosen.style} noBackdrop={exhibit.unavailable} styleHeld={preparing || !performing} {switching}
						onBackdrop={value=>setBackdrop(background=value)} onView={view=>changeLook({view})} onStyle={style=>changeLook({style})} />
				</section>
			{/if}
		</div>
	</div>
	<footer style:--options-height={options.open?`${optionsHeight+10}px`:'0px'}>
		{@render tool(status==='paused'?'btn-onpu-play':'btn-onpu-pause',status==='paused'?t().canvasListenResume:t().canvasListenPause,
			{disabled:!performing,onclick:()=>status==='paused'?player.resume():player.pause()})}
		<div class="notice" role="status">{#if noticeText}<span>{noticeText}</span>{/if}</div>
		{@render tool('tab-work',t().museumOriginal,{disabled:!ready,'aria-pressed':compare&&ready,onclick:()=>{compare=!compare;}})}
		{#if words}{@render tool('btn-caption',t().museumWords,{'aria-pressed':captioned||reading,onclick:toggleWords})}{/if}
		<span class="rule"></span>
		<Tooltip text={t().museumOptions}>
			<button type="button" class="ghost-btn has-icon museum-tool" bind:this={optionsButton} aria-label={t().museumOptions}
				aria-expanded={options.open} aria-controls="{optionsId}-options" onclick={toggleOptions}><InkuIcon name="rail-settings"/><span class="museum-word">{t().museumOptions}</span></button>
		</Tooltip>
		{#if stage==='show' && movie}
			<MoviePanel disabled={!ready || switching || !performing || player.snapshot.workId!==workId} pause={()=>player.pause()} source={()=>({
				work:result,viewer:viewerUrl,music:player.scoreText,originalScore,quietLength,cycle:player.snapshot.cycleLength,
				title,description,sky:background,style,view:exhibit.scene!.shown
			})}/>
		{/if}
		{@render tool('btn-close',t().museumExit,{onclick:finish})}
	</footer>
</dialog>

<style>
	.museum-launch{width:34px;height:34px;border:1px solid var(--border2);border-radius:999px;
		background:var(--floating-control-bg);color:var(--floating-control-fg);box-shadow:0 1px 6px rgba(0,0,0,0.1);
		cursor:pointer;display:inline-flex;align-items:center;justify-content:center;padding:0}
	.museum-launch :global(.inku-icon){width:18px;height:18px}
	.museum-launch:hover:not(:disabled){background:var(--floating-control-hover);border-color:rgba(77,95,134,0.45);color:var(--floating-control-fg)}
	.museum-launch:disabled{background:var(--floating-control-disabled-bg);color:var(--floating-control-muted);cursor:not-allowed;opacity:1}
	.museum-launch:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
	dialog{container:museum/inline-size;margin:auto;border:0;padding:0;background:var(--bg);color:var(--fg);font-size:var(--ui-font-size-12);width:100%;height:100%;max-width:none;max-height:none}
	dialog[open]{display:grid;grid-template-rows:minmax(0,1fr) auto}
	.room,.art{display:grid;min-height:0;min-width:0}
	.art{position:relative;background:#111;container-type:size;place-items:center;overflow:hidden}
	img,canvas{position:absolute;inset:0;width:100%;height:100%}
	img{object-fit:contain}
	.reference{inset:auto;top:max(1rem,env(safe-area-inset-top));right:max(1rem,env(safe-area-inset-right));
		width:auto;height:auto;max-width:min(30cqw,24rem);max-height:28cqh;pointer-events:none;
		background:#fff;box-shadow:0 0 0 1px #fff8,0 4px 20px #0006}
	.conceal{visibility:hidden}
	article{position:absolute;inset:0;display:flex;overflow:auto;box-sizing:border-box;
		background:radial-gradient(ellipse at center,#090911c9 0%,#0b0c14a8 42%,#09091154 85%),
			linear-gradient(#0708104d,transparent 24%,transparent 76%,#0708104d);
		color:#fff9ec;text-align:center;text-shadow:0 2px 14px #040409,0 1px 3px #000;
		font-family:"Hiragino Mincho ProN","Yu Mincho",serif}
	.titles{margin:auto;width:min(86%,60rem);padding:6cqh 0;white-space:pre-wrap;overflow-wrap:anywhere}
	h2,p{margin:0 auto;font-weight:400;text-wrap:balance}
	h2{font-size:clamp(1.9rem,7cqmin,5.4rem);letter-spacing:.16em;text-indent:.16em;line-height:1.42}
	p{max-width:36em;font-size:clamp(1rem,2.55cqmin,1.6rem);line-height:1.95;letter-spacing:.06em}
	h2+p::before{content:"";display:block;width:5rem;height:1px;margin:clamp(.85rem,3cqh,2rem) auto;
		background:linear-gradient(90deg,transparent,#ffe6b6,transparent)}
	.caption{animation:words 7.5s linear forwards}
	@keyframes words{0%,86.6667%{opacity:1}100%{opacity:0}}
	.options{position:absolute;right:12px;bottom:12px;box-sizing:border-box;display:grid;gap:12px;
		width:max-content;min-width:300px;max-width:calc(100% - 24px);max-height:calc(100% - 24px);overflow:auto;padding:14px;
		border:1px solid var(--border2);border-radius:var(--r-lg);background:var(--panel);color:var(--fg2);box-shadow:0 8px 24px #0006}
	footer{position:relative;display:flex;align-items:center;gap:6px;border-top:1px solid var(--border);
		padding:8px max(12px,env(safe-area-inset-right)) max(8px,env(safe-area-inset-bottom)) max(12px,env(safe-area-inset-left))}
	footer :global(.museum-tool){min-height:30px;padding:0 10px;gap:6px;white-space:nowrap}
	footer :global(.museum-tool:hover:not(:disabled)){color:var(--fg)}
	footer :global(.museum-tool:is([aria-pressed='true'],[aria-expanded='true'])){border-color:var(--accent);background:var(--accent-light);color:var(--accent)}
	footer :global(.museum-tool:focus-visible){outline:2px solid var(--accent);outline-offset:2px}
	.rule{flex:none;width:1px;height:20px;margin:0 4px;background:var(--border2)}
	.notice{flex:1;min-width:0;padding-left:4px;color:var(--fg3)}
	.notice span{display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
	/* The words are on the buttons, so the bubbles would only repeat them. */
	@container museum (min-width:62.01em){
		footer :global(.tooltip-bubble){display:none}
	}
	/* 900px at the default text size: no room beside the buttons, so the news
	   lies over the picture, and over the window while that is open. */
	@container museum (max-width:75em){
		.notice span{position:absolute;left:0;right:0;bottom:calc(100% + var(--options-height));padding:6px 12px;
			background:color-mix(in srgb,var(--bg) 82%,transparent);color:var(--fg2)}
		.options{max-height:calc(100% - 54px)}
	}
	/* 744px at the default text size, where the English words stop fitting in one row:
	   icons alone, a finger wide. */
	@container museum (max-width:62em){
		footer{padding:8px max(8px,env(safe-area-inset-right)) max(12px,env(safe-area-inset-bottom)) max(8px,env(safe-area-inset-left))}
		footer :global(.museum-tool){width:40px;height:40px;padding:0}
		footer :global(.museum-word){display:none}
		.rule{margin:0}
		.options{left:8px;right:8px;bottom:8px;width:auto;min-width:0;max-width:none}
	}
</style>
