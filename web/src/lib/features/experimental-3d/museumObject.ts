// An object word is painted as its local drawing. The solid it came with is only
// the box it was placed in, so the drawing stands as a sheet of its own size.
import { surfaceCanvas } from './museumMeasure';
import { tileFrame } from './museumTiles';
import type { Solid } from './relief';

type Box={left:number;top:number;right:number;bottom:number};
const FINEST=512;

/** Where the paint of a picture lies, in its pixels, and its mean colour. */
export function paintIn(data:ArrayLike<number>,width:number,height:number):(Box & {color:string})|null {
	let left=width,top=height,right=0,bottom=0,all=0;
	const sum=[0,0,0];
	for(let y=0;y<height;y++) for(let x=0;x<width;x++){
		const i=4*(y*width+x), alpha=data[i+3];
		if(alpha<=8) continue;
		left=Math.min(left,x); right=Math.max(right,x+1); top=Math.min(top,y); bottom=Math.max(bottom,y+1);
		all+=alpha;
		for(let c=0;c<3;c++) sum[c]+=data[i+c]*alpha;
	}
	if(!all) return null;
	return {left,top,right,bottom,color:'#'+sum.map(v=>Math.round(v/all).toString(16).padStart(2,'0')).join('')};
}

/** The sheet's outline on the paper (0–1). Paint cut by an edge of the paper
 * goes on to the end of its own frame. */
export function reachOf(seen:Box,frame:Box):Box {
	const near=.01;
	return {
		left:seen.left<=near && frame.left<0?frame.left:seen.left,
		top:seen.top<=near && frame.top<0?frame.top:seen.top,
		right:seen.right>=1-near && frame.right>1?frame.right:seen.right,
		bottom:seen.bottom>=1-near && frame.bottom>1?frame.bottom:seen.bottom
	};
}

/** A new mesh: the composer reads the scene it was given. */
export function asDrawing(mesh:Solid,sheet:{tile:HTMLCanvasElement;part:number[];x:number;y:number;w:number;h:number;paint:{bounds:number[]}},
	[cw,ch]:readonly number[]):Solid {
	const {tile,paint:{bounds:[x,y,w,h]}}=sheet, at=tileFrame(sheet);
	const k=Math.min(1,FINEST/Math.max(tile.width,tile.height));
	const width=Math.max(1,Math.round(tile.width*k)), height=Math.max(1,Math.round(tile.height*k));
	const pen=surfaceCanvas(width,height);
	pen.imageSmoothingQuality='high';
	pen.drawImage(tile,0,0,width,height);
	const found=paintIn(pen.getImageData(0,0,width,height).data,width,height);
	const frame={left:x/cw,top:y/ch,right:(x+w)/cw,bottom:(y+h)/ch};
	const {left,top,right,bottom}=found?reachOf({
		left:at.left+found.left/width*at.width, right:at.left+found.right/width*at.width,
		top:at.top+found.top/height*at.height, bottom:at.top+found.bottom/height*at.height
	},frame):frame;
	const corner=(u:number,v:number)=>[(u-.5)*cw,(.5-v)*ch,0];
	return {...mesh,drawing:true,opacity:1,color:found?.color ?? mesh.color,
		positions:new Float32Array([corner(left,bottom),corner(right,bottom),corner(right,top),corner(left,top)].flat()),
		normals:new Float32Array([0,0,1,0,0,1,0,0,1,0,0,1]),indices:new Uint32Array([0,1,2,0,2,3])};
}
