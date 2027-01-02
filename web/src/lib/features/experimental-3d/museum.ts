import { sharedBodyMotion, museumBody, type Body } from './museumBody';
import { scoreMarks } from './painting';
import { movement } from './museumMovement';
import { accentMotion, exhibitionMix, type MuseumStyle } from './museumStyle';
import { base } from '$app/paths';
import { ONPU_WEB_BUILD } from '../onpu/build.generated';
import type { PaintResult } from '../run/current-work';
import { snapshot } from './input';
import { open3d, painted, relief, type Motion, type Solid, type Space } from './relief';
import { inherit, openRounds, voice } from './museumRounds';
import { layTiles } from './museumTiles';
import { pacer, type Pause } from './museumPause';
import { asDrawing } from './museumObject';
import { measurer } from './museumMeasure';
import { assignRoles, suitedView, type Look } from './museumRoles';
import { groupMarks, layoutOf, standMarks, type Instruction } from './museumGroups';
import { beyondPaper, layPlate, paperOnly, tint, wholeTile } from './museumPlate';
import { carriedSvg, matchPaint, measureApart, whenFar, withoutTone, type Paper } from './museumPaint';
import { showAs, type View } from './museumView';
import { canvasAspectOptions } from '$lib/plugins/system/canvas-aspect';
import { chooseMovement, findHolds, makeStage, type Cycle, type Movement, type Piece } from './museumStage';
import installation from './installation.json';
import { samePerformanceEngine } from './protocol';

export type Scene = {
	background:string; presenceSvg?:string;
	canvas: [number, number]; engineVersion: number|string;
	meshes: (Solid & {
		sourceIndex:number; relatedSourceIndex?:number; role:string;
		appearance?:{svg:string; bounds:number[]; beyondSvg?:string; objectBox?:number[]; boxedBounds?:number[]}; outline?:Float32Array;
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

/** The exhibition also asks for the paint past the paper, in short sides of it. */
function request(work:PaintResult) {
	return JSON.stringify({...JSON.parse(snapshot(work)),beyond_paper:beyondPaper(work,canvasAspectOptions())});
}

/** The shapes of a work, made while the exhibition still waits for its music.
 * Whoever needs them hears of a failure; nobody has to. */
export function shapesOf(work:PaintResult, viewer:string, signal:AbortSignal):Promise<Scene> {
	const shapes=(async()=>geometry(request(work),viewer,signal))();
	shapes.catch(()=>{});
	return shapes;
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
async function surface(scene: Scene, pause: Pause) {
	const [w,h] = scene.canvas;
	const layers = scene.meshes.map(mesh=>{
		if(!mesh.appearance) throw Error('missing paint');
		return {source:voice(mesh),paint:mesh.appearance,mesh:mesh as Solid|null,object:!!mesh.appearance.objectBox};
	});
	if(scene.presenceSvg) layers.unshift({source:-1,paint:{svg:scene.presenceSvg,bounds:[0,0,w,h]},mesh:null,object:false});
	if(layers.some(({paint})=>!paint.svg || !paint.bounds.every(Number.isFinite))) throw Error('missing paint');
	const tiles = layTiles(layers.map(m=>m.paint.bounds), scene.canvas);
	const sheets = [];
	for (const [i,mark] of layers.entries()) {
		await pause();
		const [x,y,bw,bh] = mark.paint.bounds, laid = tiles[i];
		if (!laid) continue;
		const tile = document.createElement('canvas');
		tile.width = laid.width;
		tile.height = laid.height;
		// A drawing that cannot be painted leaves only its own place empty.
		const picture = await image(mark.paint.svg).catch(e=>{ if(mark.object) return null; throw e; });
		if(picture) tile.getContext('2d')!.drawImage(picture,...laid.at);
		const sheet={tile, part:laid.part as number[], paint:mark.paint, mesh:mark.mesh, source:mark.source, voices:[] as number[], x:(x+bw/2)/w, y:(y+bh/2)/h, w:bw/w, h:bh/h};
		if(mark.object) sheet.mesh=asDrawing(mark.mesh!,sheet,scene.canvas);
		sheets.push(sheet);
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
export async function chamber(shapes:Promise<Scene>,text:string,signal:AbortSignal,painting:boolean) {
	const [scene,{api,write}]=await Promise.all([shapes,engine(signal)]);
	if(!samePerformanceEngine(scene.engineVersion,JSON.parse(text).provenance.render_engine_version))
		throw Error('different render version');
	const marks=scoreMarks(scene,painting);
	const music=write(text), bounds=write(JSON.stringify(marks));
	const cap=2*1024*1024,out=api.onpu_alloc(cap);
	try {
		const size=api.museum_arrange(...music,...bounds,out,cap);
		return size?new TextDecoder().decode(new Uint8Array(api.memory.buffer,out,size)):text;
	} finally {
		api.onpu_dealloc(...music);
		api.onpu_dealloc(...bounds);
		api.onpu_dealloc(out,cap);
	}
}

// The movement of the whole work. It is chosen once from the marks as shown,
// then timed again for each mix, because a style changes the tempo.
type Broad={body?:Body;paths?:ReturnType<typeof sharedBodyMotion>;kind:Movement|null;pieces:Piece[];short:number};

async function choreography(text: string, score: string, signal: AbortSignal, style: MuseumStyle, originalScore:string) {
	const {api,write}=await engine(signal);
	// The same WASM instance can measure the quiet opening before loading
	// the selected mix. Create the long-lived views only after both loads.
	function prepare(mix:string,length:number,out:number){
		const music=write(mix),drawing=write(score);
		if(!api.museum_prepare(...music,...drawing)) throw Error('different score');
		api.onpu_dealloc(...music);
		api.onpu_dealloc(...drawing);
		const view=new Float32Array(api.memory.buffer,out,6);
		let still=0;
		for(;still<length/2;still+=2400){
			api.museum_frame(still,out);
			if(view[0]>=1) break;
		}
		return still;
	}
	const cycle:Cycle=JSON.parse(text).cycle;
	return (broad:Broad):Motion => sources => {
		const n=sources.length;
		const extended=n<=1024 && typeof api.museum_finish==='function' && typeof api.museum_light==='function';
		const out = Math.ceil(api.onpu_alloc(4*(18+6*n+48))/4)*4;
		let still:number;
		if(broad.body && !broad.paths){
			const quiet=exhibitionMix(originalScore,'quiet');
			const song=JSON.parse(quiet);
			const opening=prepare(quiet,song.cycle.length_samples,out);
			broad.paths=sharedBodyMotion(song,broad.body,broad.pieces.map(p=>p.source),opening);
			still=quiet===text?opening:prepare(text,cycle.length_samples,out);
		}else still=prepare(text,cycle.length_samples,out);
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
		const view=new Float32Array(api.memory.buffer,out,9);
		let stage;
		if(broad.kind){
			const holds=findHolds(frame=>{
				api.museum_frame(frame,out);
				api.museum_motion(frame,out+24,0);
				return {open:view[0],yaw:view[1],blend:view[8]};
			},cycle.length_samples);
			stage=makeStage(broad.kind,broad.pieces,broad.short,cycle,holds);
		}
		return {finishes,light,notes,dialogue,counter,stage,bodyAt:broad.paths?.(cycle.length_samples),move:movement(text,style,still),pose(frame:number) {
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

type Sheets=Awaited<ReturnType<typeof surface>>;
type Judged={sheets:Sheets;parts:ReturnType<typeof assignRoles>;layout:ReturnType<typeof layoutOf>};

async function judge(gl:WebGL2RenderingContext,scene:Scene,score:PaintResult['score'],pause:Pause):Promise<Judged> {
	const sheets=await surface(scene,pause);
	const measure=measurer(scene.canvas), looks:Look[]=[];
	await painted(gl,pause);
	for(const sheet of sheets){
		looks.push(measure(sheet));
		await pause();
	}
	const layout=layoutOf(score.instructions as Instruction[],sheets.map(s=>s.source));
	return {sheets,layout,parts:assignRoles(sheets,looks,layout.rows)};
}

/** Which way of showing suits a work whose shapes are known. */
export async function suits(canvas:HTMLCanvasElement,work:PaintResult,scene:Scene,signal:AbortSignal) {
	const pause=pacer(signal);
	const {shown}=await showAs('auto',signal,async()=>
		suitedView((await judge(open3d(canvas),scene,work.score,pause)).parts,scene.canvas[0]),async()=>{});
	return shown;
}

/** Give back the memory of tiles that were replaced or left out. */
function dropUnused(old:Sheets,used:Sheets) {
	const kept=new Set(used.map(s=>s.tile));
	for(const {tile} of old) if(!kept.has(tile)) tile.width=tile.height=0;
}

async function paperOf(svg:string,color:string):Promise<Paper> {
	const paper=paperOnly(svg);
	return {image:paper?await image(paper):null,color};
}

// When the marks as painted today are far from the saved picture, return them
// with its strength and colours.
async function matched(gl:WebGL2RenderingContext,original:HTMLImageElement,svg:string,ready:Promise<Paper>|Paper,scene:Scene,
	sheets:Sheets,pause:Pause):Promise<Sheets|null> {
	const settled=async(canvas:HTMLCanvasElement)=>{
		// Canvases are painted apart from the graphics, which wait only for what they use.
		const texture=gl.createTexture();
		gl.bindTexture(gl.TEXTURE_2D,texture);
		gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,canvas);
		await painted(gl,pause);
		gl.deleteTexture(texture);
	};
	return whenFar(async()=>{
		const paper=await ready, plain=withoutTone(svg);
		if(plain!==svg) original=await image(plain);
		await pause();
		return measureApart(original,paper,sheets,scene.canvas,settled,pause);
	},async()=>{
		const {tiles,shifts}=await matchPaint(original,await ready,sheets,scene.canvas,settled,pause);
		const made=sheets.map((sheet,i)=>{
			const {beyondSvg}=sheet.paint as {beyondSvg?:string}, shift=shifts[i];
			if(!shift) return sheet;
			const changed={...sheet,tile:tiles[i],gain:shift.gain,paint:{...sheet.paint,matched:true,
				beyondSvg:beyondSvg && carriedSvg(beyondSvg,shift)}};
			return sheet.mesh?.drawing?{...changed,mesh:asDrawing(sheet.mesh,changed,scene.canvas)}:changed;
		});
		dropUnused(sheets,made);
		return made;
	},pause);
}

async function pastPaper(sheet:Sheets[number],canvas:Scene['canvas'],card=true) {
	try { return await wholeTile(sheet,canvas,card?image:null); }
	catch(e) {
		if(!sheet.mesh?.drawing) throw e;
		return wholeTile(sheet,canvas,null);
	}
}

// The picture as a space: its places become one painting, and the rest stands
// in front of it in groups.
async function spaceOf({sheets,parts,layout}:Judged,scene:Scene,paper:Paper,pause:Pause) {
	const stands=standMarks(parts,groupMarks(parts,layout),Math.min(...scene.canvas));
	await pause();
	const plate=await layPlate(paper.image,scene.background,sheets,parts,scene.canvas,image,pause);
	const placed=[];
	for(const [i,sheet] of sheets.entries()){
		await pause();
		if(parts[i].role==='place'){placed.push(sheet);continue;}
		const whole=await pastPaper(sheet,scene.canvas,stands[i].card);
		const mesh=sheet.mesh as Scene['meshes'][number]|null;
		placed.push({...sheet,...whole,tile:tint(i,parts,sheets,whole),
			mesh:mesh && !mesh.filled && mesh.outline?{...mesh,rim:mesh.outline}:mesh});
	}
	return {sheets:placed,space:{parts,stands,plate} satisfies Space};
}

// A picture with many filters takes seconds as a direct texture. By way of a
// canvas it takes a fraction, at the price of slightly different grain.
function quickly(image:HTMLImageElement) {
	const canvas=document.createElement('canvas');
	canvas.width=image.naturalWidth; canvas.height=image.naturalHeight;
	canvas.getContext('2d')!.drawImage(image,0,0);
	return canvas;
}

/** The picture painted aside, pixel for pixel as a direct texture but for a few
 * bytes by one step. The direct one halts the page until all its filters are done.
 * A bitmap ignores what WebGL is told about alpha, so it has to be asked for here. */
async function aside(image:HTMLImageElement) {
	try { return await createImageBitmap(image,{premultiplyAlpha:'premultiply'}); }
	catch { return null; }
}

/** `running`: the exhibition goes on meanwhile and must not halt. */
export async function prepareMuseum(canvas: HTMLCanvasElement, work: PaintResult, viewer: string, music: string, originalScore:string, signal: AbortSignal, prepared?: Scene|Promise<Scene>, style: MuseumStyle='quiet', view: View='auto', running=false) {
	const version = JSON.parse(music).provenance.render_engine_version;
	const score=JSON.stringify(work.score), pause=pacer(signal);
	// Opening it later would wait for all the paint queued by then.
	const gl=open3d(canvas);
	let bitmap:ReturnType<typeof aside>|undefined;
	const [scene, original, pose] = await Promise.all([
		prepared ?? shapesOf(work, viewer, signal), image(work.svg).then(picture=>{
			if(view==='solid' && !running) bitmap=aside(picture);
			return picture;
		}),
		choreography(music, score, signal, style, originalScore)
	]);
	if (!samePerformanceEngine(scene.engineVersion,version))
		throw Error('different render version');
	let judged:Judged|undefined;
	const {shown,made:{drawing,broad}}=await showAs(view,signal,async()=>{
		judged=await judge(gl,scene,work.score,pause);
		return suitedView(judged.parts,scene.canvas[0]);
	},async shown=>{
		// Its tiles are used up from here on, also when this fails.
		const known=judged;
		judged=undefined;
		let sheets:Sheets, space:Space|undefined;
		if(shown==='solid' && !running) bitmap??=aside(original);
		const broad:Broad={kind:null,pieces:[],short:Math.min(...scene.canvas)};
		if(shown==='space'){
			const paper=await paperOf(work.svg,scene.background);
			const found=known ?? await judge(gl,scene,work.score,pause);
			const saved=await matched(gl,original,work.svg,paper,scene,found.sheets,pause);
			({sheets,space}=await spaceOf(saved?{...found,sheets:saved}:found,scene,paper,pause));
		}else {
			const all=known?.sheets ?? await surface(scene,pause);
			const saved=await matched(gl,original,work.svg,paperOf(work.svg,scene.background),scene,all,pause);
			// The composer has already heard the scene as drawn. Reshape a copy.
			const {meshes,opened,folded}=openRounds(scene.meshes,scene.canvas);
			// Tiles are finer when fewer marks share the room for them.
			if(folded.length && !saved) sheets=await surface({...scene,meshes},pause);
			else sheets=(saved ?? all).flatMap(sheet=>{
				if(!sheet.mesh || sheet.mesh.drawing) return [sheet];
				const mesh=opened.get(sheet.mesh);
				return mesh?[{...sheet,mesh}]:[];
			});
			for(const [i,sheet] of sheets.entries()) if(sheet.mesh?.drawing) sheets[i]={...sheet,...await pastPaper(sheet,scene.canvas)};
			dropUnused(saved ?? all,sheets);
			inherit(sheets,folded);
			broad.kind=chooseMovement(sheets,work.score.instructions as Instruction[]);
			const circles=new Set(scene.meshes.flatMap(mesh=>{
				const round=opened.get(mesh);
				return mesh.primitive==='circle' && round?.rim?[round]:[];
			}));
			broad.body=museumBody(sheets,scene.canvas,circles,broad.kind);
			if(broad.body) broad.kind=null;
			broad.pieces=sheets.map(({source,mesh,w,h})=>({source,mesh,w,h}));
		}
		const flat=async()=>space || running?quickly(original):await bitmap ?? original;
		return {broad,drawing:await relief(gl, flat, scene.background, scene.canvas, sheets, pose(broad), pause, space, broad.body)};
	}).finally(()=>{void bitmap?.then(made=>made?.close());});
	return {...drawing, scene, shown, async prepareMix(text:string, next:MuseumStyle) {
		return drawing.prepareMotion((await choreography(text,score,signal,next,originalScore))(broad));
	}};
}
