import { base } from '$app/paths';
import { ONPU_WEB_BUILD } from '../onpu/build.generated';
import type { PaintResult } from '../run/current-work';
import { snapshot } from './input';
import { relief } from './relief';

type Scene = {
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

// RGB encodes source+1 (two bytes) and height. Each mask is the original
// painter's isolated mark, with the transform and clipping already baked in.
async function surface(scene: Scene, signal: AbortSignal) {
	const mask = document.createElement('canvas');
	const [w, h] = scene.canvas;
	const scale = 768 / Math.max(w, h);
	mask.width = Math.round(w * scale);
	mask.height = Math.round(h * scale);
	const ctx = mask.getContext('2d', { willReadFrequently: true })!;
	const map = new Uint8Array(mask.width * mask.height * 4);
	let visible = false;
	for (const [i, mark] of scene.marks.entries()) {
		signal.throwIfAborted();
		if (!mark.svg || mark.source >= 65535) throw Error('missing paint');
		const [x,y,bw,bh] = mark.bounds.map(v => v * scale);
		const left = Math.max(0, Math.floor(x)), top = Math.max(0, Math.floor(y));
		const width = Math.min(mask.width, Math.ceil(x + bw)) - left;
		const height = Math.min(mask.height, Math.ceil(y + bh)) - top;
		if (width <= 0 || height <= 0) continue;
		ctx.clearRect(left, top, width, height);
		ctx.drawImage(await image(mark.svg), x,y,bw,bh);
		const alpha = ctx.getImageData(left,top,width,height).data;
		const depth = 0.22 + 0.78 * (i+1) / scene.marks.length;
		for (let row=0; row<height; row++) {
			for (let col=0; col<width; col++) {
				const a = alpha[4*(row*width+col)+3];
				if (a < 8) continue;
				const j = 4*((top+row)*mask.width+left+col);
				visible = true;
				map[j] = (mark.source+1) >> 8;
				map[j+1] = (mark.source+1) & 255;
				map[j+2] = Math.round(map[j+2]*(1-a/255) + depth*a);
				map[j+3] = a;
			}
		}
	}
	if (!visible) throw Error('empty relief');
	return { map, width: mask.width, height: mask.height };
}

interface ABI {
	memory: WebAssembly.Memory;
	onpu_alloc(n:number):number;
	onpu_dealloc(p:number,n:number):void;
	museum_prepare(p:number,n:number,q:number,m:number):number;
	museum_frame(frame:number,p:number):void;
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
	const out = api.onpu_alloc(24);
	return (frame:number) => {
		api.museum_frame(frame, out);
		return new Float32Array(api.memory.buffer, out, 6);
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
	const mask = await surface(scene, signal);
	signal.throwIfAborted();
	return relief(canvas, original, mask, pose);
}
