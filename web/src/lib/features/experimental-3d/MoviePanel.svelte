<script lang="ts">
	import { onDestroy } from 'svelte';
	import { moviePlan, type MovieOptions } from './movieLayout';
	import type { saveMovie } from './movie';
	let {source,ja,pause}:{source:()=>Parameters<typeof saveMovie>[0];ja:boolean;pause:()=>void}=$props();
	const tr=(jp:string,en:string)=>ja?jp:en;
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
			if(error.message==='aac') message=tr('AAC 非対応です。音楽をオフにしてお試しください。','AAC unavailable. Try without music.');
			else if(error.message==='size') message=tr('このブラウザでは容量が大きすぎます。短尺か標準画質を選んでください。','Too large for this browser. Choose a shorter clip or standard quality.');
			else message=tr('この画質で H.264 を書き出せません。画質かブラウザを変更してください。','H.264 unavailable at this size. Try a different quality or browser.');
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
		catch {message=tr('書き出し機能を読み込めません。','Could not load video export.');}
	}
	function cancel(){job?.abort();}
	onDestroy(cancel);
	async function start(){
		if(job || !writer || !supported) return;
		const controller=new AbortController();
		job=controller;
		fraction=0;
		message='';
		try {
			await writer.saveMovie(source(),{...settings},controller.signal,n=>fraction=n);
			message=tr('MP4 の書き出しが完了しました。','MP4 export complete.');
		} catch(error){
			const code=error instanceof Error?error.message:'';
			if(controller.signal.aborted || (error instanceof Error && error.name==='AbortError'))
				message=tr('書き出しを中止しました。','Export canceled.');
			else if(code==='words') message=tr('文字が収まりません。縦横比を変えるか文字をオフにしてください。','Text does not fit. Change aspect ratio or turn off text.');
			else message=tr('書き出せませんでした。空き容量や保存先、画質を確認してください。','Could not export. Check free space, destination and quality.');
		} finally {job=undefined;}
	}
</script>

<button onclick={open}>{tr('動画として保存','Save video')}</button>
<dialog bind:this={panel} aria-label={tr('動画として保存','Save video')}
	oncancel={e=>{if(job){e.preventDefault();cancel();}}}>
	<h2>{tr('動画として保存','Save video')}</h2>
	<fieldset disabled={!!job}>
		<label>{tr('画面比率','Aspect ratio')}
			<select bind:value={settings.aspect}>
				<option value="wide">{tr('横長','Landscape')} 16:9</option>
				<option value="tall">{tr('縦長','Portrait')} 9:16</option>
				<option value="square">{tr('正方形','Square')} 1:1</option>
			</select>
		</label>
		<label>{tr('画質','Quality')}
			<select bind:value={settings.high}>
				<option value={false}>{tr('標準','Standard')} · 30 fps</option>
				<option value={true}>{tr('高画質','High')} · 60 fps</option>
			</select>
		</label>
		<label>{tr('長さ','Duration')}
			<select disabled={settings.loop} bind:value={settings.duration}>
				<option value={0}>{tr('演奏一巡','Full cycle')}</option>
				<option value={30}>{tr('冒頭30秒','First 30 s')}</option>
				<option value={60}>{tr('冒頭60秒','First 60 s')}</option>
			</select>
		</label>
		<label>{tr('ループ用（暗転なし）','Loop without fades')}
			<input type="checkbox" checked={settings.loop} onchange={e=>{
				settings.loop=e.currentTarget.checked;
				if(settings.loop) settings.duration=0;
				settings.words=!settings.loop;
			}}/>
		</label>
		<label>{tr('題名と記述','Title and description')}<input type="checkbox" bind:checked={settings.words}/></label>
		<label>{tr('音楽','Music')}<input type="checkbox" bind:checked={settings.music}/></label>
		<label>{tr('inku ロゴ','inku logo')}
			<select bind:value={settings.logo}>
				<option value="off">{tr('表示しない','Off')}</option>
				<option value="mono">{tr('モノクロ','Monochrome')}</option>
				<option value="color">{tr('カラー','Color')}</option>
			</select>
		</label>
		{#if settings.logo!=='off'}
			<label>{tr('ロゴの位置','Logo position')}
				<select bind:value={settings.corner}>
					<option value="tl">{tr('左上','Top left')}</option>
					<option value="tr">{tr('右上','Top right')}</option>
					<option value="bl">{tr('左下','Bottom left')}</option>
					<option value="br">{tr('右下','Bottom right')}</option>
				</select>
			</label>
		{/if}
	</fieldset>
	<p>MP4 · H.264{settings.music?' + AAC':''} · {plan.width} × {plan.height} · {tr('約','≈ ')}{Math.ceil(plan.bytes/1e6)} MB</p>
	{#if job}
		<progress value={fraction} max="1"></progress>
		<p>{fraction===0?tr('準備中…','Preparing…'):tr('書き出し中','Exporting')+' '+Math.floor(fraction*100)+'%'}</p>
	{/if}
	<p role="status">{message}</p>
	<div>
		{#if job}
			<button onclick={cancel}>{tr('中止','Cancel')}</button>
		{:else}
			<button onclick={()=>panel.close()}>{tr('閉じる','Close')}</button>
			<button class="primary" disabled={!supported} onclick={start}>{tr('書き出す','Export')}</button>
		{/if}
	</div>
</dialog>

<style>
	dialog{margin:auto;background:#191919;color:#f3ede2;width:min(24rem,82vw);max-height:84dvh;border:1px solid #ffffff32;border-radius:1.2rem;padding:1.4rem}
	dialog::backdrop{background:#080810a8}
	h2{font:1.4rem serif;letter-spacing:.08em;margin:0 0 1rem}
	fieldset{border:none;padding:0;margin:0;min-width:0}
	label,div{display:flex;align-items:center;justify-content:space-between;gap:.4rem;flex-wrap:wrap}
	label{border-top:1px solid #ffffff19;padding:.44rem 0}
	button,select{cursor:pointer;color:inherit;background:#191919;border:1px solid #8888;border-radius:1.4em;padding:.5em 1em;font:inherit}
	select{padding:.35em .6em}
	.primary,button:hover{background:#ede6d7;color:#191919}
	input{accent-color:#e2bd81;width:1.2rem;height:1.2rem}
	progress{width:100%;accent-color:#e2bd81}
	p{font-size:.85rem;color:#e7d5b4}
</style>
