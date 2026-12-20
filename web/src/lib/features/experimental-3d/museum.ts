import { base } from '$app/paths';
import { ONPU_WEB_BUILD } from '../onpu/build.generated';
import type { PaintResult } from '../run/current-work';
import { snapshot } from './input';
import { relief, type Solid } from './relief';
import installation from './installation.json';
import { samePerformanceEngine } from './protocol';

export type Scene = {
	background:string; presenceSvg?:string;
	canvas: [number, number]; engineVersion: number|string;
	meshes: (Solid & {
		sourceIndex:number; relatedSourceIndex?:number; role:string;
		appearance?:{svg:string; bounds:number[]};
	})[];
	inputDigest:string; diagnostics:string[]; recoveries:unknown[];
};

// Use the registered viewer's own mesh worker and its matching adapter.
async function geometry(input: string, viewer: string, signal: AbortSignal): Promise<Scene> {
	const root = new URL(installation.viewerUrl,location.origin);
	const adapter = new URL('wasm/score_adapter.js',new URL(viewer,location.origin));
	if(adapter.origin!==location.origin || !adapter.pathname.startsWith('/experimental/ddl-3d/')) throw Error('viewer');
	const scene = await new Promise<Scene>((resolve, reject) => {
		const worker = new Worker(new URL(installation.prepareWorker,root).href, { type: 'module' });
		const timer = setTimeout(cancel, 15000);
		function cancel() { finish(null); }
		function finish(scene: Scene | null) {
			worker.terminate();
			clearTimeout(timer);
			signal.removeEventListener('abort', cancel);
			if (scene?.meshes.length) resolve(scene);
			else reject(Error('geometry unavailable'));
		}
		signal.addEventListener('abort', cancel, { once: true });
		worker.onerror = cancel;
		worker.onmessage = e => finish(e.data.ok ? e.data.packet : null);
		worker.postMessage({ inputJson:input, wasmUrl:adapter.href });
	});
	if(scene.meshes.length>1024 || scene.recoveries.length ||
		scene.diagnostics.some(d=>/missing|process_approximated|invalid_color/.test(d))) throw Error('incomplete geometry');
	if(crypto.subtle){
		const hash=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(input));
		if(Array.from(new Uint8Array(hash),b=>b.toString(16).padStart(2,'0')).join('')!==scene.inputDigest)
			throw Error('snapshot mismatch');
	}
	return scene;
}

export function svgURL(svg: string) {
	return URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
}

async function image(svg: string) {
	const img = new Image();
	img.src = svgURL(svg);
	try { await img.decode(); return img; }
	finally { URL.revokeObjectURL(img.src); }
}

// Decode full, independent painted marks so a moving foreground can uncover
// a previously obscured stroke. Bound texture memory even on dense scores.
async function surface(scene: Scene, signal: AbortSignal) {
	const [w,h] = scene.canvas;
	const layers = scene.meshes.map(mesh=>{
		if(!mesh.appearance) throw Error('missing paint');
		return {source:mesh.role==='pair-fill'?mesh.relatedSourceIndex??mesh.sourceIndex:mesh.sourceIndex,
			...mesh.appearance,mesh:mesh as Solid|null};
	});
	if(scene.presenceSvg) layers.unshift({source:-1,svg:scene.presenceSvg,bounds:[0,0,w,h],mesh:null});
	const area = layers.reduce((sum,m)=>sum+m.bounds[2]*m.bounds[3],0);
	const scale = Math.min(2048/Math.max(w,h), Math.sqrt(12_000_000/area));
	const sheets = [];
	for (const mark of layers) {
		signal.throwIfAborted();
		const [x,y,bw,bh] = mark.bounds;
		if (!mark.svg || ![x,y,bw,bh].every(Number.isFinite)) throw Error('missing paint');
		if (bw<=0 || bh<=0 || x>=w || y>=h || x+bw<=0 || y+bh<=0) continue;
		const tile = document.createElement('canvas');
		tile.width = Math.min(2048, Math.max(2, Math.ceil(bw*scale)));
		tile.height = Math.min(2048, Math.max(2, Math.ceil(bh*scale)));
		tile.getContext('2d')!.drawImage(await image(mark.svg),0,0,tile.width,tile.height);
		sheets.push({tile, mesh:mark.mesh, source:mark.source, x:(x+bw/2)/w, y:(y+bh/2)/h, w:bw/w, h:bh/h});
	}
	if (!sheets.length) throw Error('empty relief');
	return sheets;
}

interface ABI {
	memory: WebAssembly.Memory;
	onpu_alloc(n:number):number;
	onpu_dealloc(p:number,n:number):void;
	museum_arrange(p:number,n:number,q:number,m:number,out:number,cap:number):number;
	museum_prepare(p:number,n:number,q:number,m:number):number;
	museum_frame(frame:number,p:number):void;
	museum_motion(frame:number,p:number,count:number):void;
	museum_brush(frame:number,p:number,count:number):void;
	museum_finish(source:number,p:number):void;
	museum_light(frame:number,p:number,count:number):void;
	museum_dialogue?(frame:number,p:number):void;
	museum_counterpoint?(frame:number,p:number):void;
}

async function engine(signal:AbortSignal){
	const url = base + '/' + ONPU_WEB_BUILD.directory + '/inku_onpu.wasm';
	const response = await fetch(url, {signal});
	const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {});
	const api = instance.exports as unknown as ABI;
	const write = (s:string) => {
		const bytes = new TextEncoder().encode(s);
		const p = api.onpu_alloc(bytes.length);
		new Uint8Array(api.memory.buffer, p, bytes.length).set(bytes);
		return [p,bytes.length] as const;
	};
	return {api,write};
}

// Resolve the same painted bounds once for orchestration and drawing.
// The score, including its seed and sample positions, stays lossless in Rust.
export async function chamber(work:PaintResult,viewer:string,text:string,signal:AbortSignal) {
	const [scene,{api,write}]=await Promise.all([geometry(snapshot(work),viewer,signal),engine(signal)]);
	if(!samePerformanceEngine(scene.engineVersion,JSON.parse(text).provenance.render_engine_version))
		throw Error('different render version');
	const [w,h]=scene.canvas;
	const grid=(v:number)=>Math.max(0,Math.min(1024,Math.round(1024*v)));
	const marks=scene.meshes.flatMap(mesh=>{
		if(!mesh.appearance || mesh.role==='pair-fill')return [];
		const [x,y,bw,bh]=mesh.appearance.bounds;
		const left=grid(x/w),right=grid((x+bw)/w),top=grid(y/h),bottom=grid((y+bh)/h);
		if(left>=right || top>=bottom)return [];
		return [{source:mesh.sourceIndex,related:mesh.relatedSourceIndex??null,
			x:(left+right)>>1,y:(top+bottom)>>1,width:right-left,height:bottom-top}];
	});
	const music=write(text), bounds=write(JSON.stringify(marks));
	const cap=2*1024*1024,out=api.onpu_alloc(cap);
	try {
		const size=api.museum_arrange(...music,...bounds,out,cap);
		return {scene,text:size?new TextDecoder().decode(new Uint8Array(api.memory.buffer,out,size)):text};
	} finally {
		api.onpu_dealloc(...music);
		api.onpu_dealloc(...bounds);
		api.onpu_dealloc(out,cap);
	}
}

async function choreography(text: string, score: string, signal: AbortSignal) {
	const {api,write}=await engine(signal);
	const music = write(text), drawing = write(score);
	if (!api.museum_prepare(...music,...drawing)) throw Error('different score');
	api.onpu_dealloc(...music);
	api.onpu_dealloc(...drawing);
	return (sources:number[]) => {
		const n=sources.length;
		const extended=n<=1024 && typeof api.museum_finish==='function' && typeof api.museum_light==='function';
		const out = Math.ceil(api.onpu_alloc(4*(18+6*n+48))/4)*4;
		const extra=out+4*(9+2*n);
		const lights=new Float32Array(api.memory.buffer,extra,8+4*n);
		const offset=extra+lights.byteLength;
		const dialogue=extended && api.museum_dialogue ? new Float32Array(api.memory.buffer,offset,24) : null;
		const counter=dialogue && api.museum_counterpoint ? new Float32Array(api.memory.buffer,offset+96,24) : null;
		const finishes=sources.map(id=>{
			if(!extended) return new Float32Array(8);
			api.museum_finish(id,extra);
			return lights.slice(0,8);
		});
		lights.fill(0);
		const light=lights.subarray(0,8);
		const notes=sources.map((_,i)=>lights.subarray(8+i*4,12+i*4));
		return {finishes,light,notes,dialogue,counter,pose(frame:number) {
			const data = new Float32Array(api.memory.buffer, out, 9+2*sources.length);
			data.set(sources,9);
			data.set(sources,9+sources.length);
			api.museum_frame(frame, out);
			api.museum_motion(frame, out+24, sources.length);
			api.museum_brush(frame, out+4*(9+sources.length), sources.length);
			if(extended){
				for(let i=0;i<n;i++) notes[i][0]=sources[i];
				api.museum_light(frame,extra,n);
				if(dialogue) api.museum_dialogue!(frame,offset);
				if(counter) api.museum_counterpoint!(frame,offset+96);
			}
			return data;
		}};
	};
}

export async function prepareMuseum(canvas: HTMLCanvasElement, work: PaintResult, viewer: string, music: string, signal: AbortSignal, prepared?: Scene) {
	const version = JSON.parse(music).provenance.render_engine_version;
	const [scene, original, pose] = await Promise.all([
		prepared ?? geometry(snapshot(work), viewer, signal), image(work.svg),
		choreography(music, JSON.stringify(work.score), signal)
	]);
	if (!samePerformanceEngine(scene.engineVersion,version))
		throw Error('different render version');
	const sheets = await surface(scene, signal);
	signal.throwIfAborted();
	return relief(canvas, original, scene.background, scene.canvas, sheets, pose);
}
