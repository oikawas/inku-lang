// Paint that matches the saved picture. Marks are painted by the renderer of
// today, so a work saved with an older one can come out paler or in other
// colours. The first part only computes on pixels; the second touches canvases.
import type { Pause } from './museumPause';
import { giveBack, surfaceCanvas } from './museumMeasure';
import { tileFrame } from './museumTiles';

type Pixels=Uint8ClampedArray;
/** How a mark differs from the saved picture: its strength, and its colour in 0–255. */
export type Shift={gain:number;move:number[]};

/** Mean colour differences up to this (CIE76) are left alone. */
const CLOSE=2;
/** Blocks compared along the longer side. */
const CELLS=64;
/** Differences in the paint of a mark up to this, in 0–255, are left alone. */
const SLIGHT=12;
/** A mark is judged by what is seen of it when that is more than this share. */
const SHARE=.15;
/** The size of the cells in which marks lie side by side or over each other. */
const NEAR=4;
/** Fainter paint than this does not count as lying over another mark. */
const FAINT=10;

const linear=Float32Array.from({length:256},(_,i)=>{
	const v=i/255;
	return v<=.04045?v/12.92:((v+.055)/1.055)**2.4;
});
function lab(d:Pixels,i:number){
	const r=linear[d[i]], g=linear[d[i+1]], b=linear[d[i+2]];
	const f=(t:number)=>t>.008856?Math.cbrt(t):7.787*t+16/116;
	const x=f((.4124*r+.3576*g+.1805*b)/.95047), y=f(.2126*r+.7152*g+.0722*b), z=f((.0193*r+.1192*g+.9505*b)/1.08883);
	return [116*y-16,500*(x-y),200*(y-z)];
}

/** The mean colours of square blocks. Fine lines that lie a little aside in one
 * of two pictures even out, a different strength or colour does not. */
export function blocks(d:Pixels,width:number,side:number):Pixels {
	const height=d.length/4/width, across=Math.ceil(width/side), down=Math.ceil(height/side);
	const sums=new Float64Array(4*across*down);
	for(let y=0,j=0;y<height;y++) for(let x=0;x<width;x++,j+=4){
		const cell=4*(Math.floor(y/side)*across+Math.floor(x/side));
		for(let c=0;c<3;c++) sums[cell+c]+=d[j+c];
		sums[cell+3]++;
	}
	return Uint8ClampedArray.from(sums,(v,i)=>i%4===3?255:v/sums[i|3]);
}

/** The mean difference in colour of two pictures without clear parts. */
export function apart(a:Pixels,b:Pixels){
	let sum=0;
	for(let i=0;i<a.length;i+=4){
		const p=lab(a,i), q=lab(b,i);
		sum+=Math.hypot(p[0]-q[0],p[1]-q[1],p[2]-q[2]);
	}
	return 4*sum/a.length;
}

/** Left, top, right and bottom in pixels. */
type Box=readonly [number,number,number,number];
/** The pixels from `x` to `end` of the rows of one cell. */
type Run={y:number;x:number;end:number};

/** Where each mark is seen by itself, for marks added in the order they lie. */
export function coverage(width:number,height:number){
	const across=Math.ceil(width/NEAR)+2, over=new Int32Array(across*(Math.ceil(height/NEAR)+2)).fill(-1);
	const filled=new Uint8Array(over.length);
	const cellOf=(x:number,y:number)=>(Math.floor(y/NEAR)+1)*across+Math.floor(x/NEAR)+1;
	/** Whether the mark fills the cell and lies on top in all those around it.
	 * Its edges and thin lines, which a little shift changes, never do. */
	const shows=(i:number,x:number,y:number)=>{
		const cell=cellOf(x,y);
		if(filled[cell]<NEAR*NEAR) return false;
		for(const row of [-across,0,across]) for(const side of [-1,0,1]) if(over[cell+row+side]!==i) return false;
		return true;
	};
	return {
		add(i:number,x:number,y:number){
			const cell=cellOf(x,y);
			if(over[cell]!==i) filled[cell]=0;
			over[cell]=i;
			filled[cell]++;
		},
		/** Where the mark shows within a box: the cells side by side, row after row. */
		seen(i:number,[left,top,right,bottom]:Box){
			const runs:Run[]=[], first=(v:number)=>Math.floor(v/NEAR)*NEAR;
			for(let y=first(top);y<bottom;y+=NEAR) for(let x=first(left);x<right;x+=NEAR) if(shows(i,x,y)){
				const last=runs.at(-1);
				if(last?.y===y && last.end===x) last.end+=NEAR;
				else runs.push({y,x,end:x+NEAR});
			}
			return runs;
		}
	};
}

/** Sums over the paper where a mark is seen: how much of it is painted, and the
 * colours under it, with it as painted today, and in the saved picture. */
export type Tally={count:number;cover:number;under:number[];now:number[];goal:number[]};
export const tally=():Tally=>({count:0,cover:0,under:[0,0,0],now:[0,0,0],goal:[0,0,0]});

export function count(sum:Tally,j:number,mark:Pixels,under:Pixels,now:Pixels,goal:Pixels,g=j){
	sum.count++;
	sum.cover+=mark[j+3]/255;
	for(let c=0;c<3;c++){
		sum.under[c]+=under[j+c];
		sum.now[c]+=now[j+c];
		sum.goal[c]+=goal[g+c];
	}
}

/** Whether enough of a mark is seen to judge it by. */
const enough=(count:number,painted:number)=>count>SHARE*painted;

/** The strength and colour that bring a mark to the saved picture on average, or
 * nothing when it is there but for a few steps. It never gets fainter. Null when
 * too little of its `painted` pixels is seen to tell. */
export function shiftOf({count,cover,under,now,goal}:Tally,painted:number):Shift|undefined|null {
	if(!enough(count,painted)) return null;
	const off=goal.map((v,c)=>v-now[c]);
	if(Math.max(...off.map(Math.abs))<=SLIGHT*cover) return undefined;
	const own=now.map((v,c)=>v-under[c]), dot=(a:number[])=>a.reduce((sum,v,c)=>sum+v*own[c],0);
	const gain=Math.min(3,Math.max(1,dot(own)?1+dot(off)/dot(own):1));
	return {gain,move:off.map((v,c)=>(v-(gain-1)*own[c])/(gain*cover))};
}

/** Paint with its shift, which holds where the mark is hidden as well. */
export function carry(mark:Pixels,{gain,move}:Shift){
	for(let j=0;j<mark.length;j+=4) if(mark[j+3]){
		mark[j+3]*=gain;
		for(let c=0;c<3;c++) mark[j+c]+=move[c];
	}
}

/** Repaint only what is far from the saved picture. Without it, or when it
 * fails, the paint of today is good enough. */
export async function whenFar<T>(measure:()=>Promise<number>,repaint:()=>Promise<T>,pause:Pause):Promise<T|null> {
	try {
		return await measure()>CLOSE?await repaint():null;
	} catch {
		await pause(true);
		return null;
	}
}

/** The picture without the thin tone a print has over all of it, which no mark
 * and no paper is painted with here. */
export const withoutTone=(svg:string)=>
	svg.replace(/<rect\b[^>]*\sid="layer_15_plate_tone"[^>]*?(\/>|>\s*<\/rect>)/,'');

/** The same shift for paint that is still a drawing. */
export function carriedSvg(svg:string,{gain,move}:Shift){
	const row=(c:number)=>[0,1,2].map(k=>k===c?1:0).join(' ')+' 0 '+(move[c]/255).toFixed(5);
	return svg.replace(/<svg\b[^>]*>/,open=>open+
		'<filter id="saved-paint" filterUnits="userSpaceOnUse" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB">'+
		`<feColorMatrix values="${[0,1,2].map(row).join(' ')} 0 0 0 ${gain.toFixed(5)} 0"/></filter><g filter="url(#saved-paint)">`)
		.replace(/<\/svg>\s*$/,'</g></svg>');
}

type Sheet={tile:HTMLCanvasElement;part:number[];source:number;x:number;y:number;w:number;h:number};
/** Resolves when the paint of a canvas is done, so that reading it does not wait. */
export type Settled=(canvas:HTMLCanvasElement)=>Promise<void>;
type Picture=HTMLImageElement|HTMLCanvasElement;
export type Paper={image:HTMLImageElement|null;color:string};

function layPaper(pen:CanvasRenderingContext2D,{image,color}:Paper){
	const {width,height}=pen.canvas;
	if(image) pen.drawImage(image,0,0,width,height);
	else {pen.fillStyle=color;pen.fillRect(0,0,width,height);}
}

/** Pixels of the paper across under the least finely painted tile, for its width. */
function density(sheets:Sheet[],[cw,ch]:readonly number[]){
	const finest=Math.min(...sheets.map(s=>s.tile.width/tileFrame(s).width));
	return Math.max(2,Math.floor(Math.min(finest,2048,2048*cw/ch)));
}

/** How far the marks, laid in order on the paper, are from the saved picture. */
export async function measureApart(original:Picture,paper:Paper,sheets:Sheet[],canvas:readonly number[],settled:Settled,pause:Pause){
	// Half as fine as the tiles, as scaling skips pixels any further down.
	const width=Math.ceil(density(sheets,canvas)/2), height=Math.max(1,Math.round(width*canvas[1]/canvas[0]));
	const [goal,made]=[0,1].map(()=>{
		const picture=document.createElement('canvas');
		picture.width=width; picture.height=height;
		return picture.getContext('2d')!;
	});
	goal.drawImage(original,0,0,width,height);
	await pause();
	layPaper(made,paper);
	for(const sheet of sheets){
		const at=tileFrame(sheet);
		made.drawImage(sheet.tile,at.left*width,at.top*height,at.width*width,at.height*height);
		await pause();
	}
	const small=[];
	for(const pen of [goal,made]){
		await settled(pen.canvas);
		small.push(blocks(pen.getImageData(0,0,width,height).data,width,Math.max(1,Math.round(Math.max(width,height)/CELLS))));
		giveBack(pen);
		await pause();
	}
	return apart(small[0],small[1]);
}

/** Pixels worked on between two pauses. */
const STRIP=1<<17;

/** Tiles that, laid in order, come close to the saved picture. Those of marks
 * that do already, or that are hardly seen, are returned as they are. */
export async function matchPaint(original:Picture,paper:Paper,sheets:Sheet[],[cw,ch]:readonly number[],settled:Settled,pause:Pause){
	const W=density(sheets,[cw,ch]), H=Math.max(2,Math.round(W*ch/cw));
	const [goal,under,now,mark]=[0,1,2,3].map(()=>surfaceCanvas(W,H));
	const quick=document.createElement('canvas').getContext('2d')!;
	quick.canvas.width=W; quick.canvas.height=H;
	quick.drawImage(original,0,0,W,H);
	await settled(quick.canvas);
	goal.drawImage(quick.canvas,0,0);
	await pause();
	const wanted=goal.getImageData(0,0,W,H).data;
	giveBack(quick,goal);
	await pause();
	layPaper(under,paper);
	await pause();
	const lay=(pen:CanvasRenderingContext2D,{tile,...sheet}:Sheet)=>{
		const at=tileFrame(sheet);
		pen.drawImage(tile,at.left*W,at.top*H,at.width*W,at.height*H);
	};
	const marks=coverage(W,H);
	/** The part of the paper a tile covers. */
	const boxOf=(sheet:Sheet):Box=>{
		const at=tileFrame(sheet), within=(v:number,size:number)=>Math.min(size,Math.max(0,v));
		return [within(Math.floor(at.left*W),W),within(Math.floor(at.top*H),H),
			within(Math.ceil((at.left+at.width)*W),W),within(Math.ceil((at.top+at.height)*H),H)];
	};
	/** A few rows of cells at a time. */
	async function rows([left,top,right,bottom]:Box,visit:(x:number,y:number,width:number,height:number)=>void){
		const width=right-left;
		if(!width) return;
		const step=NEAR*Math.ceil(STRIP/width/NEAR);
		for(let y=top;y<bottom;y+=step){
			visit(left,y,width,Math.min(step,bottom-y));
			await pause();
		}
	}
	const alone=async(sheet:Sheet,box:Box)=>{
		await rows(box,(...part)=>mark.clearRect(...part));
		lay(mark,sheet);
	};
	const painted:number[]=[];
	for(const [i,sheet] of sheets.entries()){
		const box=boxOf(sheet);
		painted[i]=0;
		await alone(sheet,box);
		await rows(box,(left,top,width,height)=>{
			const {data}=mark.getImageData(left,top,width,height);
			for(let y=0,j=3;y<height;y++) for(let x=0;x<width;x++,j+=4) if(data[j]>FAINT){
				marks.add(i,left+x,top+y);
				painted[i]++;
			}
		});
	}
	/** Another tile with the shift, for the paint of `sheet`. */
	const shifted=async({tile}:Sheet,shift:Shift)=>{
		const {width,height}=tile, pen=surfaceCanvas(width,height), step=Math.ceil(STRIP/width);
		pen.drawImage(tile,0,0);
		for(let y=0;y<height;y+=step){
			const strip=pen.getImageData(0,y,width,Math.min(step,height-y));
			carry(strip.data,shift);
			pen.putImageData(strip,0,y);
			await pause();
		}
		return pen.canvas;
	};
	const tiles=sheets.map(s=>s.tile), shifts:(Shift|undefined)[]=[], unknown:number[]=[];
	const learned=new Map<number,{shift?:Shift;seen:number}>();
	for(const [i,sheet] of sheets.entries()){
		const sum=tally(), seen=marks.seen(i,boxOf(sheet));
		// Only what shows is read, and nothing of a mark that will not be judged.
		if(enough(seen.reduce((all,{x,end})=>all+NEAR*(end-x),0),painted[i])){
			const box:Box=[Math.min(...seen.map(run=>run.x)),seen[0].y,Math.max(...seen.map(run=>run.end)),seen.at(-1)!.y+NEAR];
			await alone(sheet,box);
			await rows(box,(...part)=>now.drawImage(under.canvas,...part,...part));
			lay(now,sheet);
			let next=0;
			await rows(box,(left,top,width,height)=>{
				const [a,b,c]=[mark,under,now].map(pen=>pen.getImageData(left,top,width,height).data);
				for(let from=next;from<seen.length && seen[from].y<top+height;from=next){
					const {y}=seen[from];
					while(seen[next]?.y===y) next++;
					// In the order of the pixels, on which the last bits of a sum depend.
					for(let row=y;row<y+NEAR;row++) for(let r=from;r<next;r++){
						const {x,end}=seen[r], j=4*((row-top)*width+x-left), g=4*(row*W+x);
						for(let k=0;k<4*(end-x);k+=4) count(sum,j+k,a,b,c,wanted,g+k);
					}
				}
			});
		}
		const found=shiftOf(sum,painted[i]), shift=shifts[i]=found ?? undefined;
		if(found===null) unknown.push(i);
		else if(sum.count>(learned.get(sheet.source)?.seen ?? 0)) learned.set(sheet.source,{shift,seen:sum.count});
		if(shift) tiles[i]=await shifted(sheet,shift);
		lay(under,{...sheet,tile:tiles[i]});
		await pause();
	}
	giveBack(under,now,mark);
	// A mark hardly seen differs as much as another of the same instruction.
	for(const i of unknown){
		const shift=shifts[i]=learned.get(sheets[i].source)?.shift;
		if(shift) tiles[i]=await shifted(sheets[i],shift);
	}
	return {tiles,shifts};
}
