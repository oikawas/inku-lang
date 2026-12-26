// Paint that matches the saved picture. Marks are painted by the renderer of
// today, so a work saved with an older one can come out paler or in other
// colours. The first part only computes on pixels; the second touches canvases.
import type { Pause } from './museumPause';
import { surfaceCanvas } from './museumMeasure';
import { tileFrame } from './museumTiles';

type Pixels=Uint8ClampedArray;
/** How a mark differs from the saved picture: its strength, and its colour in 0–255. */
export type Shift={gain:number;move:number[]};

/** Mean colour differences up to this (CIE76) are left alone. */
const CLOSE=2;
/** Blocks compared along the longer side. */
const CELLS=64;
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

/** What was changed where a mark is seen: pixels, strength before and after, colour. */
export type Tally={seen:number;before:number;after:number;move:number[]};
export const tally=():Tally=>({seen:0,before:0,after:0,move:[0,0,0]});

/** Give a mark, where it is seen, the strength and colour that turn what lies
 * `under` it into the `goal`. It never gets fainter. */
export function reveal(mark:Pixels,goal:Pixels,under:Pixels,seen:ArrayLike<number>,sum:Tally){
	for(let i=0,j=0;j<mark.length;i++,j+=4){
		if(!seen[i]) continue;
		const before=mark[j+3]/255;
		let after=before;
		for(let c=0;c<3;c++){
			const to=goal[j+c], from=under[j+c];
			after=Math.max(after,to>from?(to-from)/(255-from):to<from?(from-to)/from:0);
		}
		sum.seen++; sum.before+=before; sum.after+=after;
		if(!after) continue;
		for(let c=0;c<3;c++){
			const value=Math.min(255,Math.max(0,under[j+c]+(goal[j+c]-under[j+c])/after));
			sum.move[c]+=(value-mark[j+c])*after;
			mark[j+c]=value;
		}
		mark[j+3]=after*255;
	}
}

export function shiftOf({before,after,move}:Tally):Shift|undefined {
	return before>0 && after>0?{gain:Math.min(3,after/before),move:move.map(v=>v/after)}:undefined;
}

/** Where a mark is hidden, it differs as much as where it is seen. */
export function carry(mark:Pixels,seen:ArrayLike<number>,{gain,move}:Shift){
	for(let i=0,j=0;j<mark.length;i++,j+=4) if(!seen[i] && mark[j+3]){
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
		await pause();
	}
	return apart(small[0],small[1]);
}

/** Pixels worked on between two pauses, and the size of a cell in which a
 * thing keeps the ground around it from being read. */
const STRIP=1<<17, NEAR=4;

/** New tiles whose paint, laid in order, gives the saved picture. Marks that are
 * `ground` are not read close to the things on them, whose edges would stay. */
export async function matchPaint(original:Picture,paper:Paper,sheets:Sheet[],ground:boolean[],[cw,ch]:readonly number[],settled:Settled,pause:Pause){
	const W=density(sheets,[cw,ch]), H=Math.max(2,Math.round(W*ch/cw));
	const goal=surfaceCanvas(W,H), under=surfaceCanvas(W,H), strip=surfaceCanvas(1);
	const quick=document.createElement('canvas');
	quick.width=W; quick.height=H;
	quick.getContext('2d')!.drawImage(original,0,0,W,H);
	await settled(quick);
	goal.drawImage(quick,0,0);
	await pause();
	layPaper(under,paper);
	await pause();
	const top=new Int32Array(W*H).fill(-1), cells=Math.ceil(W/NEAR)+2, near=new Uint8Array(cells*(Math.ceil(H/NEAR)+2));
	const cellOf=(p:number)=>(Math.floor(Math.floor(p/W)/NEAR)+1)*cells+Math.floor(p%W/NEAR)+1;
	/** The rows of a tile, a few at a time, with the pixel of the paper under each. */
	async function rows(sheet:Sheet,visit:(from:number,to:number,paperOf:(x:number,y:number)=>number)=>void){
		const at=tileFrame(sheet), {width,height}=sheet.tile, step=Math.max(1,Math.floor(STRIP/width));
		const column=Int32Array.from({length:width},(_,x)=>{
			const X=Math.floor((at.left+(x+.5)/width*at.width)*W);
			return X>=0 && X<W?X:-1;
		});
		for(let from=0;from<height;from+=step){
			visit(from,Math.min(height,from+step),(x,y)=>{
				const Y=Math.floor((at.top+(y+.5)/height*at.height)*H);
				return column[x]<0 || Y<0 || Y>=H?-1:Y*W+column[x];
			});
			await pause();
		}
	}
	const paints:ImageData[]=[];
	for(const [i,sheet] of sheets.entries()){
		const {width,height}=sheet.tile, pen=surfaceCanvas(width,height);
		pen.drawImage(sheet.tile,0,0);
		const paint=paints[i]=pen.getImageData(0,0,width,height);
		await rows(sheet,(from,to,paperOf)=>{
			for(let y=from;y<to;y++) for(let x=0;x<width;x++){
				if(paint.data[4*(y*width+x)+3]<=FAINT) continue;
				const p=paperOf(x,y);
				if(p<0) continue;
				top[p]=i;
				if(!ground[i]) near[cellOf(p)]=1;
			}
		});
	}
	const beside=(p:number)=>{
		const cell=cellOf(p);
		for(const row of [-cells,0,cells]) if(near[cell+row-1] || near[cell+row] || near[cell+row+1]) return true;
		return false;
	};
	const learned=new Map<number,{shift:Shift;seen:number}>(), tiles:HTMLCanvasElement[]=[], shifts:(Shift|undefined)[]=[];
	for(const [i,sheet] of sheets.entries()){
		const paint=paints[i], {width,height}=paint, at=tileFrame(sheet), sum=tally(), seen=new Uint8Array(width*height);
		delete paints[i];
		await rows(sheet,(from,to,paperOf)=>{
			let any=false;
			for(let y=from;y<to;y++) for(let x=0;x<width;x++){
				const p=paperOf(x,y);
				if(p>=0 && top[p]===i && !(ground[i] && beside(p))) any=!!(seen[y*width+x]=1);
			}
			if(!any) return;
			const high=to-from, [a,b]=[goal,under].map(({canvas})=>{
				strip.canvas.width=width; strip.canvas.height=high;
				strip.drawImage(canvas,at.left*W,(at.top+from/height*at.height)*H,at.width*W,high/height*at.height*H,0,0,width,high);
				return strip.getImageData(0,0,width,high).data;
			});
			reveal(paint.data.subarray(4*from*width,4*to*width),a,b,seen.subarray(from*width,to*width),sum);
		});
		const known=learned.get(sheet.source), enough=sum.seen>(ground[i]?Math.max(8,.15*width*height):8);
		const own=enough?shiftOf(sum):undefined, shift=shifts[i]=own ?? known?.shift;
		if(own && sum.seen>(known?.seen ?? 0)) learned.set(sheet.source,{shift:own,seen:sum.seen});
		if(shift) await rows(sheet,(from,to)=>
			carry(paint.data.subarray(4*from*width,4*to*width),seen.subarray(from*width,to*width),shift));
		const pen=surfaceCanvas(width,height);
		pen.putImageData(paint,0,0);
		under.drawImage(pen.canvas,at.left*W,at.top*H,at.width*W,at.height*H);
		tiles.push(pen.canvas);
		await pause();
	}
	return {tiles,shifts};
}
