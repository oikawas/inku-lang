<script lang="ts">
	import { onDestroy, tick } from 'svelte';
	import type { PaintResult } from '../run/current-work';
	import type { OnpuPlayer, OnpuSnapshot } from '../onpu/player';
	import { prepareMuseum, svgURL, chamber, type Scene } from './museum';
	import { readSky, skyPhase, type Sky } from './museumSky';
	import { SYNTH_RATE } from '../onpu/player';
	import MoviePanel from './MoviePanel.svelte';
	import { readMuseumIntro, readMusic } from './museumIntro';
	import { readStyle, setStyle, exhibitionMix, keepPerformance, type MuseumStyle } from './museumStyle';
	import { exhibitionAudio } from './museumSpace';
	let style = $state<MuseumStyle>('quiet');
	let switching = $state(false), switchFailed = $state(false);
	let originalScore = '';
	import { historyListDescription } from '../../historyManagerPresentation';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	let { player, workId, result, viewerUrl, ja, title, description:rawDescription }: {
		player: OnpuPlayer; workId:string; result:PaintResult; viewerUrl:string;
		ja:boolean; title:string; description:string;
	}=$props();
	const tr=(jp:string,en:string)=>ja?jp:en;
	const description=$derived(historyListDescription(rawDescription));
	const backgroundKey='inku.ddl3d.museum.background';
	let background=$state<Sky>('auto');
	let intro=$state(true), standard=$state(false);
	let dialog:HTMLDialogElement, canvas:HTMLCanvasElement;
	let stage=$state<'closed'|'show'>('closed');
	let original=$state(''), compare=$state(false), reading=$state(false);
	let caption=$state(false);
	let status=$state<OnpuSnapshot['status']>('idle');
	let ready=$state(false), unavailable=$state(false), preparing=$state(false);
	let owned=false, frame=0, abort:AbortController|undefined;
	let scene:Awaited<ReturnType<typeof prepareMuseum>>|undefined;
	const words=$derived(!!title.trim() || !!description.trim());
	$effect(()=>{
		const current=player;
		return current.subscribe(s=>{status=s.status;});
	});
	$effect(()=>{
		try { background=readSky(localStorage.getItem(backgroundKey)); } catch { /* session only */ }
	});
	function finish(){
		if(stage==='closed') return;
		stage='closed';
		abort?.abort();
		cancelAnimationFrame(frame);
		scene?.dispose();
		scene=undefined;
		if(owned && player.snapshot.workId===workId) player.endExhibition();
		owned=false;
		originalScore='';
		switching=switchFailed=false;
		URL.revokeObjectURL(original);
		original='';
		dialog?.close();
	}
	onDestroy(finish);
	function hidden(){
		if(!document.hidden || stage!=='show') return;
		if(preparing || status==='loading') finish();
		else player.pause();
	}
	function draw(){
		if(!scene || stage!=='show') return;
		const pos=player.position(true);
		if(ready && pos!==null) {
			const length=player.snapshot.cycleLength;
			const sample=Math.floor(pos*length);
			try {
				scene.draw(sample,background,skyPhase(sample,length,SYNTH_RATE));
			} catch {
				scene.dispose();
				scene=undefined;
				ready=false; unavailable=true;
				return;
			}
		}
		frame=requestAnimationFrame(draw);
	}
	async function prepare(text:string, prepared?:Scene){
		const signal=abort!.signal;
		const timer=setTimeout(()=>{if(!signal.aborted && preparing) finish();},30000);
		try {
			const next=await prepareMuseum(canvas,result,viewerUrl,text,signal,prepared,style);
			if(signal.aborted) {next.dispose();return;}
			scene=next;
			ready=true;
			await tick();
			if(!signal.aborted) draw();
		} catch {
			if(!signal.aborted) unavailable=true;
		} finally {
			clearTimeout(timer);
			if(!signal.aborted) preparing=false;
		}
	}
	async function changeStyle(select:HTMLSelectElement){
		const next=select.value as MuseumStyle;
		const signal=abort!.signal;
		if(switching || next===style) return;
		switching=true;
		switchFailed=false;
		try {
			const text=exhibitionMix(originalScore,next);
			const [apply,colour]=await Promise.all([scene?.prepareMix(text,next),exhibitionAudio(text,next)]);
			signal.throwIfAborted();
			if(player.snapshot.workId!==workId || !await player.switchMix(text,signal,colour)) throw Error('mix unavailable');
			signal.throwIfAborted();
			apply?.();
			style=next;
			setStyle(next);
			owned=true;
		} catch {
			if(!signal.aborted){select.value=style; switchFailed=true;}
		} finally {
			if(!signal.aborted) switching=false;
		}
	}
	function start(){
		caption=intro && words;
		stage='show';
		preparing=true;
		const music=readMusic();
		style=readStyle();
		const mode=style;
		const preview=music!=='off' || mode!=='quiet';
		standard=false;
		if(!preview && player.snapshot.workId===workId && ['playing','paused'].includes(player.snapshot.status)){
			if(player.snapshot.status==='paused') player.resume();
			originalScore=player.scoreText;
			const text=exhibitionMix(originalScore,mode);
			const signal=abort!.signal;
			owned=true;
			void exhibitionAudio(text,mode).then(colour=>{
				if(signal.aborted || player.snapshot.workId!==workId) return false;
				return player.switchMix(text,signal,colour);
			}).then(ok=>{
				if(signal.aborted) return;
				if(!ok) switchFailed=true;
				void prepare(ok?text:originalScore);
			});
		} else {
			owned=true;
			const signal=abort!.signal;
			let prepared:Scene|undefined;
			let colour:Awaited<ReturnType<typeof exhibitionAudio>>;
			player.play(workId,async text=>{
				// The arranger keeps the unmodified copy for later style changes.
				colour=await exhibitionAudio(text,mode);
				if(signal.aborted) return;
				void prepare(text,prepared);
			},async text=>{
				originalScore=text;
				if(music==='off' || (music==='painting' && keepPerformance(text))) return exhibitionMix(text,mode);
				try {
					const song=await chamber(result,viewerUrl,text,signal,music==='painting');
					signal.throwIfAborted();
					prepared=song.scene;
					standard=song.text===text;
					originalScore=song.text;
					return exhibitionMix(song.text,mode);
				} catch {
					signal.throwIfAborted();
					standard=true;
					originalScore=text;
					return exhibitionMix(text,mode);
				}
			},(pcm,at)=>colour?.(pcm,at));
		}
	}
	function open(){
		if(stage!=='closed') return;
		intro=readMuseumIntro();
		abort=new AbortController();
		canvas.addEventListener('webglcontextlost',()=>{
			ready=false; unavailable=true; cancelAnimationFrame(frame);
		},{signal:abort.signal});
		compare=reading=unavailable=ready=preparing=false;
		original=svgURL(result.svg);
		dialog.showModal();
		start();
	}
	function compareArt(){
		reading=false;
		compare=!compare;
	}
</script>

<svelte:document onvisibilitychange={hidden}/>
<Tooltip placement="top-left" text={tr('展示を始める・音が鳴ります','Enter exhibition with sound')}>
	<button type="button" class="museum-launch" disabled={status==='loading'||status==='stopping'}
		aria-label={tr('展示を始める・音が鳴ります','Enter exhibition with sound')} onclick={open}>
		<InkuIcon name="btn-exhibit" />
	</button>
</Tooltip>
<dialog bind:this={dialog} oncancel={finish} aria-label={tr('展示','Exhibition')}>
	<div class="room">
		<div class="art">
			{#if original}
				<img src={original} alt={title} class:conceal={ready} />
			{/if}
			<canvas bind:this={canvas} class:conceal={!ready}
				ondblclick={finish}></canvas>
			{#snippet titles()}
				<div class="titles">
					{#if title}<h2>{title}</h2>{/if}
					{#if description}<p>{description}</p>{/if}
				</div>
			{/snippet}
			{#if reading}
				<article>{@render titles()}</article>
			{/if}
			{#if stage==='show' && caption && status!=='error' && status!=='idle'}
				<article class="caption"
					style:animation-play-state={status==='playing'?'running':'paused'}
					onanimationend={(event)=>{if(event.target===event.currentTarget)caption=false;}}>
					{@render titles()}
				</article>
			{/if}
			{#if compare && ready}
				<img class="reference" src={original} alt={tr('原画','Original')+' '+title} />
			{/if}
		</div>
	</div>
	<footer>
		{#if stage==='show'}
			{#if status==='error'||status==='idle'}
				<span role="status">{tr('演奏が停止しました','Playback stopped')}</span>
			{:else if status==='loading'}
				<span role="status">{tr('展示を準備中…','Preparing…')}</span>
			{:else}
				{#if standard}<small role="status">{tr('通常版で演奏中','Playing standard score')}</small>{/if}
				{#if unavailable}<small role="status">{tr('原画で演奏中','Listening with the original')}</small>{/if}
				<button onclick={()=>status==='paused'?player.resume():player.pause()}>{status==='paused'?tr('再開','Resume'):tr('一時停止','Pause')}</button>
				{#if ready}
					<button aria-pressed={compare} onclick={compareArt}>{tr('原画を見る','Compare original')}</button>
					{#if compare && words && intro && !caption}
						<button onclick={()=>{reading=!reading;}}>{reading?tr('言葉を閉じる','Hide text'):tr('言葉をもう一度','Read again')}</button>
					{/if}
				{/if}
			{/if}
		{/if}
		{#if !unavailable}
			<label>{tr('背景','Backdrop')}
				<select value={background} onchange={e=>{
					background=readSky(e.currentTarget.value);
					try { localStorage.setItem(backgroundKey,background); } catch { /* session only */ }
				}}>
					<option value="auto">{tr('おまかせ','Automatic')}</option>
					<option value="water">{tr('揺らぐ水面','Rippling water')}</option>
					<option value="mist">{tr('霧の渡る空','Passing mist')}</option>
					<option value="stars">{tr('星の瞬く夜','Starlit night')}</option>
					<option value="silk">{tr('緋色の絹','Crimson silk')}</option>
					<option value="leaves">{tr('木漏れ日','Dappled green')}</option>
					<option value="plain">{tr('単色','Solid color')}</option>
				</select>
			</label>
		{/if}
		{#if stage==='show' && (status==='playing'||status==='paused') && player.snapshot.workId===workId}
			<label>{tr('鑑賞スタイル','Viewing style')}
				<select value={style} disabled={switching || preparing} onchange={e=>changeStyle(e.currentTarget)}>
					<option value="quiet">{tr('静かに','Quiet')}</option>
					<option value="beat">{tr('ビート','Beat')}</option>
					<option value="festival">{tr('祝祭','Festival')}</option>
				</select>
			</label>
			{#if switching}<small role="status">{tr('切り替え中…','Switching…')}</small>
			{:else if switchFailed}<small role="status">{tr('切り替えられませんでした','Could not switch styles')}</small>{/if}
		{/if}
		{#if stage==='show' && ready && !switching && (status==='playing'||status==='paused') && player.snapshot.workId===workId}
			<MoviePanel {ja} pause={()=>player.pause()} source={()=>({
				work:result,viewer:viewerUrl,music:player.scoreText,cycle:player.snapshot.cycleLength,
				title,description,sky:background,style
			})}/>
		{/if}
		<button onclick={finish}>{tr('終了','Exit')}</button>
	</footer>
</dialog>

<style>
	button,select{cursor:pointer;color:inherit;background:transparent;border:1px solid #8886;border-radius:1.4em;padding:.5em 1em;font:inherit}
	.museum-launch{width:34px;height:34px;border:1px solid var(--border2);border-radius:999px;
		background:var(--floating-control-bg);color:var(--floating-control-fg);box-shadow:0 1px 6px rgba(0,0,0,0.1);
		cursor:pointer;display:inline-flex;align-items:center;justify-content:center;padding:0}
	.museum-launch :global(.inku-icon){width:18px;height:18px}
	.museum-launch:hover:not(:disabled){background:var(--floating-control-hover);border-color:rgba(77,95,134,0.45);color:var(--floating-control-fg)}
	.museum-launch:disabled{background:var(--floating-control-disabled-bg);color:var(--floating-control-muted);cursor:not-allowed;opacity:1}
	.museum-launch:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
	button:disabled{opacity:.55}
	dialog{margin:auto;border:0;padding:0;background:#111;color:#f3ede2;width:100%;height:100%;max-width:none;max-height:none}
	dialog[open]{display:grid;grid-template-rows:minmax(0,1fr) auto}
	.room,.art{display:grid;min-height:0;min-width:0}
	.art{position:relative;container-type:size;place-items:center;overflow:hidden}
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
	footer{display:flex;flex-wrap:wrap;align-items:center;justify-content:center;gap:.6em;padding:.75rem .5rem max(1rem,env(safe-area-inset-bottom));font-size:.9rem}
	button:hover{background:#ede6d7;color:#191919}
	button[aria-pressed="true"]{background:#efc27b;border-color:#efc27b;color:#20170a}
	select{background:#191919}
	@media(max-aspect-ratio:1/1){footer{font-size:.78rem}}
</style>
