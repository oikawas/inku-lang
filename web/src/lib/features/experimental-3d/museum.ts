import { scoreMarks } from './painting';
import { movement } from './museumMovement';
import { accentMotion, type MuseumStyle } from './museumStyle';
import { base } from '$app/paths';
import { ONPU_WEB_BUILD } from '../onpu/build.generated';
import type { PaintResult } from '../run/current-work';
import { snapshot } from './input';
import { relief, type Motion, type Solid } from './relief';
import { inherit, openRounds, voice } from './museumRounds';
import { chooseMovement, findHolds, makeStage, type Cycle, type Movement, type Piece } from './museumStage';
import installation from './installation.json';
import { samePerformanceEngine } from './protocol';

export type Scene = {
	background:string; presenceSvg?:string;
	canvas: [number, number]; engineVersion: number|string;
	meshes: (Solid & {
		sourceIndex:number; relatedSourceIndex?:number; role:string;
		appearance?:{svg:string; bounds:number[]}; outline?:Float32Array;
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
		return {source:voice(mesh),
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
		sheets.push({tile, mesh:mark.mesh, source:mark.source, voices:[] as number[], x:(x+bw/2)/w, y:(y+bh/2)/h, w:bw/w, h:bh/h});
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
export async function chamber(work:PaintResult,viewer:string,text:string,signal:AbortSignal,painting:boolean) {
	const [scene,{api,write}]=await Promise.all([geometry(snapshot(work),viewer,signal),engine(signal)]);
	if(!samePerformanceEngine(scene.engineVersion,JSON.parse(text).provenance.render_engine_version))
		throw Error('different render version');
	const marks=scoreMarks(scene,painting);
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

// The movement of the whole work. It is chosen once from the marks as shown,
// then timed again for each mix, because a style changes the tempo.
type Broad={kind:Movement|null;pieces:Piece[];short:number};

async function choreography(text: string, score: string, signal: AbortSignal, style: MuseumStyle) {
	const {api,write}=await engine(signal);
	const music = write(text), drawing = write(score);
	if (!api.museum_prepare(...music,...drawing)) throw Error('different score');
	api.onpu_dealloc(...music);
	api.onpu_dealloc(...drawing);
	const cycle:Cycle=JSON.parse(text).cycle;
	return (broad:Broad):Motion => sources => {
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
		let stage;
		if(broad.kind){
			const view=new Float32Array(api.memory.buffer,out,9);
			const holds=findHolds(frame=>{
				api.museum_frame(frame,out);
				api.museum_motion(frame,out+24,0);
				return {open:view[0],yaw:view[1],blend:view[8]};
			},cycle.length_samples);
			stage=makeStage(broad.kind,broad.pieces,broad.short,cycle,holds);
		}
		return {finishes,light,notes,dialogue,counter,stage,move:movement(text,style),pose(frame:number) {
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
			accentMotion(data,n,style);
			return data;
		}};
	};
}

export async function prepareMuseum(canvas: HTMLCanvasElement, work: PaintResult, viewer: string, music: string, signal: AbortSignal, prepared?: Scene, style: MuseumStyle='quiet') {
	const version = JSON.parse(music).provenance.render_engine_version;
	const score=JSON.stringify(work.score);
	const [scene, original, pose] = await Promise.all([
		prepared ?? geometry(snapshot(work), viewer, signal), image(work.svg),
		choreography(music, score, signal, style)
	]);
	if (!samePerformanceEngine(scene.engineVersion,version))
		throw Error('different render version');
	// The composer has already heard the scene as drawn. Reshape a copy.
	const {meshes,folded}=openRounds(scene.meshes,scene.canvas);
	const sheets = await surface({...scene,meshes}, signal);
	inherit(sheets,folded);
	const broad:Broad={kind:chooseMovement(sheets,work.score.instructions as {arrangement?:unknown}[]),
		pieces:sheets.map(({source,mesh,w,h})=>({source,mesh,w,h})),short:Math.min(...scene.canvas)};
	signal.throwIfAborted();
	const view=relief(canvas, original, scene.background, scene.canvas, sheets, pose(broad));
	return {...view, async prepareMix(text:string, next:MuseumStyle) {
		return view.prepareMotion((await choreography(text,score,signal,next))(broad));
	}};
}
