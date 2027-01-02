// How each mark sits on the paper, read from its paint and its solid. This part
// touches canvases; what the numbers mean is decided in museumRoles.ts.
import type { Look } from './museumRoles';
import { GRID as N } from './museumRoles';
import { tileFrame } from './museumTiles';
import type { Solid } from './relief';

type Sheet={tile:HTMLCanvasElement;part:number[];mesh:Solid|null;x:number;y:number;w:number;h:number};
// One paper's width of margin on every side, for solids that leave the paper.
const M=3*N, FINE=32;

export function surfaceCanvas(width:number,height=width){
	const canvas=document.createElement('canvas');
	canvas.width=width; canvas.height=height;
	return canvas.getContext('2d',{willReadFrequently:true})!;
}

/** Give back the memory of surfaces that are done with. */
export function giveBack(...pens:CanvasRenderingContext2D[]){
	for(const {canvas} of pens) canvas.width=canvas.height=0;
}

function forFaces(mesh:Solid,visit:(a:number,b:number,c:number)=>void){
	const ix=mesh.indices, count=ix?ix.length:mesh.positions.length/3;
	for(let t=0;t<count;t+=3) ix?visit(ix[t],ix[t+1],ix[t+2]):visit(t,t+1,t+2);
}

/** Trace the faces that look at the visitor. `x` and `y` place a vertex. */
function traceFront(pen:CanvasRenderingContext2D,mesh:Solid,x:(i:number)=>number,y:(i:number)=>number){
	pen.beginPath();
	forFaces(mesh,(a,b,c)=>{
		const ax=x(a),ay=y(a),bx=x(b),by=y(b),cx=x(c),cy=y(c);
		if((bx-ax)*(cy-ay)-(cx-ax)*(by-ay)>=0) return;
		pen.moveTo(ax,ay); pen.lineTo(bx,by); pen.lineTo(cx,cy); pen.closePath();
	});
}

/** What a solid covers, in cells: on the paper, past it, and along its outline.
 * `pixels` show a part of the grid outside which nothing of it lies. `on` hears of
 * each cell covered on the paper, row after row. */
export function covered(pixels:Uint8ClampedArray,[left,top,width,height]:readonly number[],on:(cell:number)=>void){
	const filled=(x:number,y:number)=>x>=0 && y>=0 && x<width && y<height && pixels[4*(y*width+x)+3]>127;
	let within=0, outside=0, rim=0;
	for(let y=0;y<height;y++) for(let x=0;x<width;x++){
		if(!filled(x,y)) continue;
		const X=left+x-N, Y=top+y-N;
		if(X>=0 && X<N && Y>=0 && Y<N){
			within++;
			on(Y*N+X);
		}else outside++;
		rim+=Number(!filled(x+1,y))+Number(!filled(x-1,y))+Number(!filled(x,y+1))+Number(!filled(x,y-1));
	}
	return {within,outside,rim};
}

export function measurer([cw,ch]:readonly number[]){
	const pen=surfaceCanvas(M), fine=surfaceCanvas(FINE);
	/** How much of a line's paint lies outside the front of its tube. */
	function spill(sheet:Sheet,mesh:Solid){
		const {tile}=sheet, at=tileFrame(sheet), k=Math.min(1,700/Math.max(tile.width,tile.height));
		const w=Math.max(2,Math.round(tile.width*k)), h=Math.max(2,Math.round(tile.height*k));
		const q=surfaceCanvas(w,h);
		const paint=()=>{
			const d=new Uint32Array(q.getImageData(0,0,w,h).data.buffer);
			let sum=0;
			for(let i=0;i<d.length;i++) sum+=d[i]>>>24;
			return sum;
		};
		q.imageSmoothingQuality='high';
		q.drawImage(tile,0,0,w,h);
		const all=paint(), p=mesh.positions;
		if(!all) {giveBack(q);return 0;}
		q.globalCompositeOperation='destination-in';
		traceFront(q,mesh,i=>(p[3*i]/cw+.5-at.left)/at.width*w,i=>(.5-p[3*i+1]/ch-at.top)/at.height*h);
		q.fill();
		const inside=paint();
		giveBack(q);
		return 1-inside/all;
	}
	return (sheet:Sheet):Look=>{
		const {tile,mesh}=sheet, at=tileFrame(sheet);
		pen.clearRect(0,0,M,M);
		pen.drawImage(tile,N+at.left*N,N+at.top*N,at.width*N,at.height*N);
		const ink=pen.getImageData(N,N,N,N).data;
		const mask=new Uint8Array(N*N), rows=new Uint8Array(N), cols=new Uint8Array(N), edge=[0,0,0,0];
		let cover=0, strong=0, sumX=0, sumY=0, x0=N, y0=N, x1=-1, y1=-1;
		for(let y=0;y<N;y++) for(let x=0;x<N;x++){
			const alpha=ink[4*(y*N+x)+3]/255;
			if(alpha<=.12) continue;
			cover++;
			sumX+=x+.5; sumY+=y+.5;
			if(alpha>.5) strong++;
			rows[y]=cols[x]=mask[y*N+x]=1;
			x0=Math.min(x0,x); x1=Math.max(x1,x); y0=Math.min(y0,y); y1=Math.max(y1,y);
			if(!x) edge[0]++;
			if(x===N-1) edge[1]++;
			if(!y) edge[2]++;
			if(y===N-1) edge[3]++;
		}
		const sum=(list:Uint8Array)=>list.reduce((a,b)=>a+b,0);
		const look:Look={
			mask, hold:new Uint8Array(N*N), cover:cover/N/N, firm:cover?strong/cover:0,
			edge:edge.map(v=>v/N) as Look['edge'],
			acrossX:!!cols[0] && !!cols[N-1] && sum(cols)>=.95*N,
			acrossY:!!rows[0] && !!rows[N-1] && sum(rows)>=.95*N,
			relief:0, front:0, beyond:0, filling:0, density:1, face:0, spill:0, width:0, margin:0,
			box:x1<0?[sheet.x,sheet.y,sheet.x,sheet.y]:[x0/N,y0/N,(x1+1)/N,(y1+1)/N],
			mid:[sheet.x,sheet.y], size:[0,0,0], reach:0,
			heart:cover?[sumX/cover/N,sumY/cover/N]:[sheet.x,sheet.y]
		};
		if(mesh){
			const p=mesh.positions, low=[Infinity,Infinity,Infinity], high=[-Infinity,-Infinity,-Infinity];
			for(let i=0;i<p.length;i++){low[i%3]=Math.min(low[i%3],p[i]);high[i%3]=Math.max(high[i%3],p[i]);}
			const left=low[0]/cw+.5, right=high[0]/cw+.5, top=.5-high[1]/ch, bottom=.5-low[1]/ch;
			look.size=[high[0]-low[0],high[1]-low[1],high[2]-low[2]];
			look.reach=Math.max(high[2],-low[2]);
			look.mid=[(left+right)/2,(top+bottom)/2];
			const inside=(v:number)=>Math.min(1,Math.max(0,v));
			if(x1<0) look.box=[inside(left),inside(top),inside(right),inside(bottom)];
			for(const gap of [left,1-right,top,1-bottom]) if(gap>.001 && gap<.05) look.margin=Math.max(look.margin,gap);
			pen.clearRect(0,0,M,M);
			traceFront(pen,mesh,i=>N+(p[3*i]/cw+.5)*N,i=>N+(.5-p[3*i+1]/ch)*N);
			pen.fill();
			if(mesh.axis){pen.lineWidth=.9;pen.stroke();}
			// Its frame, with room for the points a stroke draws out of sharp corners.
			const from=(v:number)=>Math.max(0,Math.floor(N+v*N)-6), to=(v:number)=>Math.min(M,Math.ceil(N+v*N)+6);
			const frame=[from(left),from(top),to(right)-from(left),to(bottom)-from(top)] as const;
			let under=0;
			const {within,outside,rim}=frame[2]>0 && frame[3]>0?covered(pen.getImageData(...frame).data,frame,cell=>{
				if(!mesh.drawing) look.hold[cell]=1;
				if(mesh.axis) mask[cell]=1;
				under+=ink[4*cell+3]/255;
			}):{within:0,outside:0,rim:0};
			look.front=within/N/N;
			look.beyond=within+outside?outside/(within+outside):0;
			look.filling=under/Math.max(1,within);
			// Four times the area over the outline: the side of a square, but the
			// narrow body of a crescent.
			look.width=rim?4*(within+outside)/rim/N:0;
			if(!mesh.filled && !mesh.axis && mesh.primitive==='square'){
				// A hollow square is only its frame. It still holds the room inside.
				const w=look.size[0]/cw/2, h=look.size[1]/ch/2;
				for(let y=0;y<N;y++) for(let x=0;x<N;x++)
					if(Math.abs((x+.5)/N-look.mid[0])<=w && Math.abs((y+.5)/N-look.mid[1])<=h) look.hold[y*N+x]=1;
			}
			if(mesh.filled && !mesh.axis){
				// Measured on the mark's own tile, so that small marks count too.
				fine.clearRect(0,0,FINE,FINE);
				fine.drawImage(tile,0,0,FINE,FINE);
				const d=fine.getImageData(0,0,FINE,FINE).data;
				let paint=0, front=0;
				for(let i=3;i<d.length;i+=4) paint+=d[i]/255;
				forFaces(mesh,(a,b,c)=>{
					const area=(p[3*b]-p[3*a])*(p[3*c+1]-p[3*a+1])-(p[3*c]-p[3*a])*(p[3*b+1]-p[3*a+1]);
					if(area>0) front+=area/2;
				});
				look.face=front/cw/ch;
				if(front>0) look.density=paint/FINE/FINE*at.width*at.height/look.face/mesh.opacity;
			}
			if(mesh.axis) look.spill=spill(sheet,mesh);
		}
		for(let i=0;i<N*N;i++) if(mask[i]) look.hold[i]=1;
		if(!look.hold.includes(1)){
			const x=Math.floor(look.mid[0]*N), y=Math.floor(look.mid[1]*N);
			if(x>=0 && y>=0 && x<N && y<N) look.hold[y*N+x]=1;
		}
		// How uneven the upper outline is: a mountain, not a stretch of ground.
		let crest=1, foot=0;
		for(let x=Math.floor(N*.05);x<N*.95;x++){
			let y=0;
			while(y<N && !mask[y*N+x]) y++;
			if(y<N){crest=Math.min(crest,y/N);foot=Math.max(foot,y/N);}
		}
		look.relief=foot-crest;
		return look;
	};
}
