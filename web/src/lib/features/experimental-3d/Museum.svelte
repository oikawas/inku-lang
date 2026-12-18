<script lang="ts">
	import { onDestroy, tick } from 'svelte';
	import type { PaintResult } from '../run/current-work';
	import type { OnpuPlayer, OnpuSnapshot } from '../onpu/player';
	import { prepareMuseum, svgURL } from './museum';
	let { player, workId, result, viewerUrl, ja, title, description, onReturn }: {
		player: OnpuPlayer; workId:string; result:PaintResult; viewerUrl:string;
		ja:boolean; title:string; description:string; onReturn:()=>void;
	}=$props();
	const tr=(jp:string,en:string)=>ja?jp:en;
	const key='inku.ddl3d.museum.intro';
	let intro=$state(true), mode=$state<'motion'|'quiet'|'still'>('motion');
	let dialog:HTMLDialogElement, canvas:HTMLCanvasElement;
	let stage=$state<'closed'|'intro'|'show'>('closed');
	let original=$state(''), compare=$state(false), reading=$state(false);
	let caption=$state(false);
	let status=$state<OnpuSnapshot['status']>('idle');
	let ready=$state(false), unavailable=$state(false), preparing=$state(false);
	let owned=false, frame=0, abort:AbortController|undefined;
	let scene:Awaited<ReturnType<typeof prepareMuseum>>|undefined;
	const words=$derived(!!title.trim() || !!description.trim());
	const still=$derived(compare || reading || mode==='still' || !ready);
	$effect(()=>{
		const current=player;
		return current.subscribe(s=>{status=s.status;});
	});
	$effect(()=>{
		try { intro=localStorage.getItem(key)!=='off'; } catch { /* private storage */ }
		mode=matchMedia('(prefers-reduced-motion: reduce)').matches?'quiet':'motion';
	});
	function toggle(){
		intro=!intro;
		try {localStorage.setItem(key,intro?'on':'off');} catch { /* session only */ }
	}
	function finish(){
		if(stage==='closed') return;
		stage='closed';
		abort?.abort();
		cancelAnimationFrame(frame);
		scene?.dispose();
		scene=undefined;
		if(owned && player.snapshot.workId===workId) player.endExhibition();
		owned=false;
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
		if(!still && pos!==null) scene.draw(Math.floor(pos*player.snapshot.cycleLength),mode==='quiet');
		frame=requestAnimationFrame(draw);
	}
	async function prepare(text:string){
		const signal=abort!.signal;
		const timer=setTimeout(()=>{if(!signal.aborted && preparing) finish();},30000);
		try {
			const next=await prepareMuseum(canvas,result,viewerUrl,text,signal);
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
	function start(){
		caption=intro && words;
		stage='show';
		preparing=true;
		if(player.snapshot.workId===workId && ['playing','paused'].includes(player.snapshot.status)){
			void prepare(player.scoreText);
		} else {
			owned=true;
			player.play(workId,prepare);
		}
	}
	function open(){
		if(stage!=='closed') return;
		abort=new AbortController();
		canvas.addEventListener('webglcontextlost',()=>{
			ready=false; unavailable=true; cancelAnimationFrame(frame);
		},{signal:abort.signal});
		compare=reading=unavailable=ready=preparing=false;
		original=svgURL(result.svg);
		stage='intro';
		dialog.showModal();
		if(!intro || !words) start();
	}
	function compareArt(){
		if(!compare) player.pause();
		reading=false;
		compare=!compare;
	}
</script>

<svelte:document onvisibilitychange={hidden}/>
<button type="button" class="museum-launch" disabled={status==='loading'||status==='stopping'}
	title={tr('展示を始める・音が鳴ります','Enter exhibition with sound')} onclick={open}>{tr('展示','Exhibit')}</button>
<button type="button" class="pref" aria-pressed={intro} aria-label={tr('導入で題名と記述を表示','Show title and description at entry')}
	title={tr('導入で題名と記述を表示','Show title and description at entry')} onclick={toggle}>{intro?'☑':'☐'} {tr('導入','Intro')}</button>
<dialog bind:this={dialog} oncancel={finish} aria-label={tr('展示','Exhibition')}>
	<div class="room" class:withText={stage==='intro'||reading}>
		<div class="art">
			{#if original}
				<img src={original} alt={title} class:conceal={!still} />
			{/if}
			<canvas bind:this={canvas} class:conceal={still}
				ondblclick={()=>{finish();onReturn();}}></canvas>
			{#if stage==='show' && caption && status!=='error' && status!=='idle'}
				<article class="caption" class:conceal={compare}
					style:animation-play-state={status==='playing' && !preparing && !compare?'running':'paused'}
					onanimationend={()=>{caption=false;}}>
					{#if title}<h2>{title}</h2>{/if}
					{#if description}<p>{description}</p>{/if}
				</article>
			{/if}
		</div>
		{#if stage==='intro'||reading}
			<article>
				{#if title}<h2>{title}</h2>{/if}
				{#if description}<p>{description}</p>{/if}
			</article>
		{/if}
	</div>
	<footer>
		{#if stage==='intro'}
			{#if status!=='playing' && status!=='paused'}<small>{tr('音が鳴ります。いつでも止められます。','Sound will play. Stop at any time.')}</small>{/if}
			<button class="primary" onclick={start}>{status==='playing'||status==='paused'?tr('画に入る','Enter'):tr('演奏を始める','Start music')}</button>
		{:else if stage==='show'}
			{#if status==='error'||status==='idle'}
				<span role="status">{tr('演奏が停止しました','Playback stopped')}</span>
			{:else if preparing||status==='loading'}
				<span role="status">{tr('展示を準備中…','Preparing…')}</span>
			{:else}
				{#if unavailable}<small role="status">{tr('原画で演奏中','Listening with the original')}</small>{/if}
				{#if compare}
					{#if words && intro}<button onclick={()=>{reading=!reading;}}>{reading?tr('言葉を閉じる','Hide text'):tr('言葉をもう一度','Read again')}</button>{/if}
					<button onclick={compareArt}>{tr('展示に戻る','Back to exhibition')}</button>
				{:else}
					<button onclick={()=>status==='paused'?player.resume():player.pause()}>{status==='paused'?tr('再開','Resume'):tr('一時停止','Pause')}</button>
					<button onclick={compareArt}>{tr('原画を見る','Compare original')}</button>
				{/if}
			{/if}
		{/if}
		{#if !compare && !unavailable}
			<select aria-label={tr('展示の動き','Motion')} bind:value={mode}>
				<option value="motion">{tr('立体で聴く','Moving relief')}</option>
				<option value="quiet">{tr('動きを抑える','Reduced motion')}</option>
				<option value="still">{tr('静止画で聴く','Still with sound')}</option>
			</select>
		{/if}
		<button onclick={finish}>{tr('展示を終える','Exit')}</button>
	</footer>
</dialog>

<style>
	button,select{cursor:pointer;color:inherit;background:transparent;border:1px solid #8886;border-radius:1.4em;padding:.5em 1em;font:inherit}
	.museum-launch,.pref{background:var(--bg);color:var(--fg);font-size:.85rem;padding:.32em .62em}
	button:disabled{opacity:.55}
	dialog{margin:auto;border:0;padding:0;background:#111;color:#f3ede2;width:100%;height:100%;max-width:none;max-height:none}
	dialog[open]{display:grid;grid-template-rows:minmax(0,1fr) auto}
	.room,.art{display:grid;min-height:0;min-width:0}
	.withText{padding:clamp(12px,3vmin,48px);gap:4vw;grid-template-columns:minmax(0,3fr) minmax(0,2fr)}
	.art{position:relative;container-type:size;place-items:center;overflow:hidden}
	img,canvas{position:absolute;inset:0;width:100%;height:100%}
	img{object-fit:contain}
	.conceal{visibility:hidden}
	article{align-self:center;max-height:100%;overflow:auto;overflow-wrap:anywhere;white-space:pre-wrap;line-height:2;font:1.08rem/2.1 "Hiragino Mincho ProN",serif;padding:0 5%}
	h2{font-size:clamp(1.4rem,3vw,3rem);line-height:1.45;font-weight:400;letter-spacing:.08em}
	.caption{position:absolute;inset:auto 0 0;max-height:48%;box-sizing:border-box;
		background:linear-gradient(transparent,#101014b8 23%,#101014df);color:#fffaf0;
		padding:clamp(2rem,7cqh,5rem) 5vw 3cqh;text-shadow:0 1px 5px #000;
		animation:words 15s linear forwards}
	.caption h2,.caption p{margin:0;max-width:48em}
	.caption p{font-size:clamp(.95rem,1.5vw,1.25rem);line-height:1.65;margin-top:.45em}
	@keyframes words{0%,86.6667%{opacity:1}100%{opacity:0}}
	footer{display:flex;flex-wrap:wrap;align-items:center;justify-content:center;gap:.6em;padding:.75rem .5rem max(1rem,env(safe-area-inset-bottom));font-size:.9rem}
	.primary,button:hover{background:#ede6d7;color:#191919}
	select{background:#191919}
	@media(max-aspect-ratio:1/1){.withText{grid-template-columns:1fr;grid-template-rows:minmax(0,3fr) minmax(0,2fr)}footer{font-size:.78rem}}
</style>
