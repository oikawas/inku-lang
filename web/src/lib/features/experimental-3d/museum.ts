import { base } from '$app/paths';
import { ONPU_WEB_BUILD } from '../onpu/build.generated';
import type { PaintResult } from '../run/current-work';
import { snapshot } from './input';
import { relief } from './relief';

type Scene = {
	background:string; presenceSvg?:string;
	canvas: [number, number]; version: string;
	marks: { source: number; svg: string; bounds: number[] }[];
};

function geometry(input: string, viewer: string, signal: AbortSignal): Promise<Scene> {
	return new Promise((resolve, reject) => {
		const worker = new Worker(new URL('./museum.worker.ts', import.meta.url), { type: 'module' });
		const timer = setTimeout(cancel, 15000);
		function cancel() { finish(null); }
		function finish(scene: Scene | null) {
			worker.terminate();
			clearTimeout(timer);
			signal.removeEventListener('abort', cancel);
			if (scene?.marks.length) resolve(scene);
			else reject(Error('geometry unavailable'));
		}
		signal.addEventListener('abort', cancel, { once: true });
		worker.onerror = cancel;
		worker.onmessage = e => finish(e.data);
		worker.postMessage({ input, viewer });
	});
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
	const layers = scene.presenceSvg
		? [{source:-1, svg:scene.presenceSvg, bounds:[0,0,w,h]}, ...scene.marks]
		: scene.marks;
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
		sheets.push({tile, source:mark.source, x:(x+bw/2)/w, y:(y+bh/2)/h, w:bw/w, h:bh/h});
	}
	if (!sheets.length) throw Error('empty relief');
	return sheets;
}

interface ABI {
	memory: WebAssembly.Memory;
	onpu_alloc(n:number):number;
	onpu_dealloc(p:number,n:number):void;
	museum_prepare(p:number,n:number,q:number,m:number):number;
	museum_frame(frame:number,p:number):void;
	museum_motion(frame:number,p:number,count:number):void;
}

async function choreography(text: string, score: string, signal: AbortSignal) {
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
	const music = write(text), drawing = write(score);
	if (!api.museum_prepare(...music,...drawing)) throw Error('different score');
	api.onpu_dealloc(...music);
	api.onpu_dealloc(...drawing);
	return (sources:number[]) => {
		const out = Math.ceil(api.onpu_alloc(4*(10+sources.length))/4)*4;
		return (frame:number) => {
			const data = new Float32Array(api.memory.buffer, out, 9+sources.length);
			data.set(sources,9);
			api.museum_frame(frame, out);
			api.museum_motion(frame, out+24, sources.length);
			return data;
		};
	};
}

export async function prepareMuseum(canvas: HTMLCanvasElement, work: PaintResult, viewer: string, music: string, signal: AbortSignal) {
	const version = JSON.parse(music).provenance.render_engine_version;
	const [scene, original, pose] = await Promise.all([
		geometry(snapshot(work), viewer, signal), image(work.svg),
		choreography(music, JSON.stringify(work.score), signal)
	]);
	if (scene.version !== String(version) || String(work.render_engine_version) !== scene.version)
		throw Error('different render version');
	const sheets = await surface(scene, signal);
	signal.throwIfAborted();
	return relief(canvas, original, scene.background, scene.canvas, sheets, pose);
}
