<script lang="ts">
	import type { Placements } from '../ddl-editor/placements.svelte';
	import type { Mark } from '../ddl-editor/placement-states';
	import { visibleMarks, grab, labelOffset } from './placement-overlay';
	let { placements,zoom=1 }: { placements: Placements; zoom?:number } = $props();
	let paper: HTMLDivElement;
	let release: ReturnType<typeof grab> | undefined;
	let dragging = $state(-1);
	let start = [0, 0];
	let turning = $state(false);
	let preview = $state<Mark>();
	const turns = $derived(visibleMarks(placements.rows).flatMap(p => {
		const mark = dragging === p.index && preview ? preview : p.overlay;
		return mark?.shape === 'turn' ? [mark] : [];
	}));
	let pending: AbortController | undefined;
	let pointer = -1;
	function move(e: PointerEvent) {
		if (dragging < 0 || pointer !== e.pointerId) return;
		e.stopPropagation();
		const { width, height } = paper.getBoundingClientRect();
		if (!turning) {
			offset = 'translate(' + ((e.clientX-start[0])/width*100) + '%,' + ((e.clientY-start[1])/height*100) + '%)';
			return;
		}
		if (pending || !placements.previewTurn) return;
		const controller = pending = new AbortController();
		placements.previewTurn(dragging, [...start, e.clientX, e.clientY, width, height], controller.signal)
			.then(mark => { if (!controller.signal.aborted) preview = mark; })
			.catch(() => { /* Release still submits the final move through the editor. */ })
			.finally(() => { if (pending === controller) pending = undefined; });
	}
	let offset = $state('');
	function down(e: PointerEvent, index: number) {
		e.stopPropagation();
		e.preventDefault();
		if (dragging >= 0) return;
		placements.selected = index;
		if (!placements.move || placements.busy || !e.isPrimary || e.button !== 0) return;
		const rect = paper.getBoundingClientRect();
		release = grab(e, rect, index, placements.move);
		paper.setPointerCapture(e.pointerId);
		turning = placements.rows.find(p => p.index === index)?.overlay?.shape === 'turn';
		pointer = e.pointerId;
		dragging = index;
		start = [e.clientX, e.clientY];
	}
	function cancel() {
		pending?.abort();
		pending = undefined;
		preview = undefined;
		pointer = -1;
		turning = false;
		dragging = -1;
		release = undefined;
		offset = '';
	}
</script>
{#snippet mark(m:Mark,old:boolean)}
 <svg viewBox="0 0 1 1" preserveAspectRatio="none" class:old aria-hidden="true">
 {#if m.shape==='polyline'}
 <polyline points={m.points?.map(p=>p.join(',')).join(' ')}/>
 {:else if m.shape==='frame'}
 <rect x={m.x} y={m.y} width={m.width} height={m.height}/>
 {:else if m.shape==='line' || m.shape==='turn'}
 <line x1={m.x} y1={m.y} x2={m.x2} y2={m.y2}/>
 {/if}
 </svg>
 {#each m.shape==='polyline'?(m.points??[]):m.shape==='line'?[[m.x,m.y],[m.x2,m.y2]]:[[m.cx,m.cy]] as point}
 <i class:old class:handle={m.shape==='turn'} class:cross={m.shape==='cross'} style:left={point[0]*100+'%'} style:top={point[1]*100+'%'}></i>
 {/each}
{/snippet}
<div class="placement-overlay" role="presentation" bind:this={paper} style:--inverse={1/zoom}
 onpointermove={move}
 onpointerup={(e)=>{if(release && pointer===e.pointerId){e.stopPropagation();release(e);cancel();}}} onlostpointercapture={cancel} onpointercancel={cancel}>
 {#each visibleMarks(placements.rows) as p (p.index)}
  {#if p.overlay}
   {@const current = dragging===p.index && preview ? preview : p.overlay}
   {@const label = labelOffset(current, turns)}
   {#if p.previous}
    {@render mark(p.previous,true)}
    <svg viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true"><line class="link" x1={p.previous.cx} y1={p.previous.cy} x2={current.cx} y2={current.cy}/></svg>
   {/if}
   <div class="mark" role="presentation" data-mark={p.index} class:turn={current.shape==='turn'}
    class:active={placements.hover===p.index||placements.selected===p.index}
    style:transform={dragging===p.index?offset:''}
    onpointerdown={(e)=>down(e,p.index)} onpointerenter={()=>placements.hover=p.index} onpointerleave={()=>placements.hover=-1}>
    {@render mark(current,false)}
    <span style:left={current.cx*100+'%'} style:top={current.cy*100+'%'} style:--edge={label.edge} style:--side={label.side}>{p.label}</span>
   </div>
  {/if}
 {/each}
</div>
<style>
 .placement-overlay,.mark,svg{position:absolute;inset:0;width:100%;height:100%;pointer-events:none}
 .placement-overlay{color:var(--fg);filter:drop-shadow(0 0 1px var(--bg));z-index:2}
 .active{color:var(--accent);z-index:1}
 rect,line,polyline{fill:none;stroke:currentColor;stroke-width:2;vector-effect:non-scaling-stroke}
 .mark :is(rect,line,polyline){pointer-events:stroke;cursor:grab;touch-action:none}
 .mark rect{pointer-events:all}
 .old{opacity:.72;stroke-dasharray:4 3}
 .link{stroke-width:1}
 i,span{position:absolute;transform:translate(-50%,-50%);box-sizing:border-box}
 i{transform:translate(-50%,-50%) scale(var(--inverse));width:10px;height:10px;border:2px solid;border-radius:50%;background:var(--bg)}
 i.old{border-style:dashed}
 i.cross{background:none;border:0;width:22px;height:22px}
 .cross::before,.cross::after{position:absolute;content:"";left:0;right:0;top:50%;border-top:2px solid}
 .cross::after{transform:rotate(90deg)}
 .cross.old::before,.cross.old::after{border-top-style:dashed}
 .mark :is(i,span){cursor:grab;touch-action:none;pointer-events:auto}
 span{transform-origin:0 0;transform:scale(var(--inverse)) translate(var(--edge),var(--side));max-width:calc(50% / var(--inverse));overflow:hidden;text-overflow:ellipsis;padding:2px 5px;font:12px/1.3 sans-serif;white-space:nowrap;border-radius:3px;background:var(--bg);user-select:none}
 .mark.turn{z-index:2}
 .mark.turn :is(line,span){pointer-events:none}
 .mark.turn .handle{width:14px;height:14px;cursor:grab}
 .mark.turn .handle:active{cursor:grabbing}
 .active span{outline:1px solid}
</style>
