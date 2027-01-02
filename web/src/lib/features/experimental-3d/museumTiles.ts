// How finely each mark's paint is rastered, and which part of it.

const LONGEST=2048, PIXELS=12_000_000;
/** Clear pixels around a mark cut by the paper, so that its cut edge fades. */
const MARGIN=2;

export type Tile={
	width:number; height:number;
	/** Where the whole mark is drawn on the tile: x, y, width, height. */
	at:[number,number,number,number];
	/** The mark's own 0–1 coordinates to the tile's: (p - xy) * zw. */
	part:[number,number,number,number];
};

/** One tile per mark; null for a mark that is not on the paper.
 * Paint ends at the paper's edge, so only the part inside it takes pixels. Large
 * arcs that leave the paper would otherwise blur every mark of the work. */
export function layTiles(bounds:number[][], [w,h]:number[]):(Tile|null)[] {
	const inside=bounds.map(([x,y,bw,bh])=>{
		const left=Math.max(0,x), top=Math.max(0,y);
		return [left,top,Math.min(w,x+bw)-left,Math.min(h,y+bh)-top];
	});
	const area=inside.reduce((sum,[,,pw,ph])=>sum+Math.max(0,pw)*Math.max(0,ph),0);
	const scale=Math.min(LONGEST/Math.max(w,h),Math.sqrt(PIXELS/area));
	const pixels=(length:number,most=LONGEST)=>Math.min(most,Math.max(2,Math.ceil(length*scale)));
	return bounds.map(([x,y,bw,bh],i)=>{
		const [left,top,pw,ph]=inside[i];
		if(!(pw>0 && ph>0)) return null;
		if(x>=0 && y>=0 && x+bw<=w && y+bh<=h){
			const width=pixels(bw), height=pixels(bh);
			return {width,height,at:[0,0,width,height],part:[0,0,1,1]};
		}
		const width=pixels(pw,LONGEST-2*MARGIN)+2*MARGIN, height=pixels(ph,LONGEST-2*MARGIN)+2*MARGIN;
		const kx=(width-2*MARGIN)/pw, ky=(height-2*MARGIN)/ph;
		const at:Tile['at']=[MARGIN-(left-x)*kx,MARGIN-(top-y)*ky,bw*kx,bh*ky];
		return {width,height,at,part:[-at[0]/at[2],-at[1]/at[3],at[2]/width,at[3]/height]};
	});
}

/** Give back the memory of tiles that were replaced or left out. */
export function dropUnused(old:{tile:HTMLCanvasElement}[],used:{tile:HTMLCanvasElement}[]) {
	const kept=new Set(used.map(s=>s.tile));
	for(const {tile} of old) if(!kept.has(tile)) tile.width=tile.height=0;
}

/** The part of the paper a tile shows, in widths and heights of the paper. */
export function tileFrame({x,y,w,h,part}:{x:number;y:number;w:number;h:number;part:number[]}){
	return {left:x-w/2+part[0]*w, top:y-h/2+part[1]*h, width:w/part[2], height:h/part[3]};
}

/** The pixels of a tile that lie on the paper, without the clear ones around. */
export function tileOnPaper(width:number,height:number,{left,top,width:w,height:h}:ReturnType<typeof tileFrame>){
	const from=(start:number,length:number,pixels:number)=>Math.max(0,Math.round(-start/length*pixels));
	const to=(start:number,length:number,pixels:number)=>Math.min(pixels,Math.round((1-start)/length*pixels));
	const x=from(left,w,width), y=from(top,h,height);
	return [x,y,to(left,w,width)-x,to(top,h,height)-y] as const;
}
