// The place in a picture as one painting behind the things in it: the paper
// with its ground, sky and bands, carried on past the paper's sides.
import type { RGB } from './museumColor';
import { soundRings, type Link } from './museumLight';
import type { Pause } from './museumPause';
import { giveBack, surfaceCanvas } from './museumMeasure';
import { GRID, type Part } from './museumRoles';
import { threadLight } from './museumSky';
import { tileFrame, tileOnPaper } from './museumTiles';

/** How much is painted past each side of the paper, in widths of the paper. */
export const PAST=.75;
/** How far a thing cut by the edge goes on, in widths and heights. */
const REACH=.6;
const SIZE=1536;

/** `matched`: the tile was brought to the saved picture, and `svg` was not. */
type Paint={svg:string;bounds:number[];beyondSvg?:string;matched?:boolean};
type Sheet={tile:HTMLCanvasElement;part:number[];x:number;y:number;w:number;h:number;paint?:Paint;mesh:{positions:Float32Array}|null};
type Decode=(svg:string)=>Promise<HTMLImageElement>;

type Paper={render_canvas_aspect_ratio?:number|null;render_canvas_aspect_id?:string|null;render_canvas_aspect?:string|null;score:unknown};
/** `PAST` in short sides of the paper. A work saved without its ratio has the
 * one of the format its Score names. */
export function beyondPaper(work:Paper,formats:{id:string;ratioW:number;ratioH:number}[]){
	const {canvas}=work.score as {canvas?:string|{aspect?:string}|null};
	const id=work.render_canvas_aspect_id ?? work.render_canvas_aspect ?? (typeof canvas==='string'?canvas:canvas?.aspect);
	const format=formats.find(f=>f.id===id), ratio=Number(work.render_canvas_aspect_ratio) || (format?format.ratioW/format.ratioH:1);
	return Math.min(4,PAST*Math.max(ratio,1/ratio));
}

type Group={id:string;children:Iterable<Group>};
/** The groups that hold the marks. A work fitted into its paper has them in a
 * frame, and an editable picture has all of it in one group. */
export function markGroups<G extends Group>(parent:G):G[] {
	return ([...parent.children] as G[]).flatMap(g=>
		g.id==='layer_10_content' || g.id==='layer_20_presence'?[g]:
		g.id==='inku_fitted_frame' || g.id==='inku_artboard'?markGroups(g):[]);
}

/** The picture without its marks, or null when they cannot be told apart. */
export function paperOnly(svg:string){
	const doc=new DOMParser().parseFromString(svg,'image/svg+xml');
	const marks=markGroups<Element>(doc.documentElement);
	if(!marks.length) return null;
	for(const g of marks) g.remove();
	return new XMLSerializer().serializeToString(doc);
}

/** The level where the ground meets the sky, and whether the picture has one. */
export function horizonOf(parts:Part[]){
	const level=(fits:(p:Part)=>boolean,side:1|3)=>{
		let best:Part|undefined;
		for(const p of parts) if(p.role==='place' && p.edge[0]>0 && p.edge[1]>0 && fits(p) && p.area>(best?.area??0)) best=p;
		return best?.box[side];
	};
	const land=level(p=>p.edge[3]>=.8 && p.box[1]>.1,1)
		?? level(p=>p.edge[2]>=.8 && p.box[3]>.15 && p.box[3]<.92,3);
	return {horizon:land??.62,land:land!==undefined};
}

/** Paint this close to the sides is left out, with the gap a mark leaves there. */
export function insetOf(parts:Part[]){
	return Math.max(.012,...parts.map(p=>p.role==='place' && p.margin?p.margin+.022:0));
}

/** A slanted square: its highest points do not span its width. */
function slanted(points:Float32Array){
	let left=Infinity,right=-Infinity,low=Infinity,high=-Infinity;
	for(let i=0;i<points.length;i+=3){
		left=Math.min(left,points[i]); right=Math.max(right,points[i]);
		low=Math.min(low,points[i+1]); high=Math.max(high,points[i+1]);
	}
	let from=Infinity,to=-Infinity;
	for(let i=0;i<points.length;i+=3) if(points[i+1]>high-.02*(high-low)){
		from=Math.min(from,points[i]); to=Math.max(to,points[i]);
	}
	return to-from<.7*(right-left);
}

/** Past a side of the paper a stretch of ground is mirrored, while a hill, a
 * tree or a cloud cut by it goes on in its own paint. */
export type Past='fold'|'real'|'none';
export function pastSide(part:Part,reaches:boolean,mesh:{positions:Float32Array}|null,painted:boolean):Past {
	if(part.kind==='laid') return 'fold';
	if(!reaches) return 'none';
	const cut=(part.primitive!=='square' || (!!mesh && slanted(mesh.positions))) && part.box[2]-part.box[0]<.6;
	return cut && painted?'real':'fold';
}

/** The places that stand in front of a chosen scenery. What covers the whole
 * paper would hide it. */
export function bandsOf(parts:Part[]){
	const held=new Map<number,Uint8Array>();
	for(const p of parts) if(p.role==='place'){
		const all=held.get(p.source) ?? new Uint8Array(GRID*GRID);
		held.set(p.source,all);
		for(let i=0;i<all.length;i++) all[i]|=p.hold[i];
	}
	return parts.filter(p=>p.role==='place' && p.kind!=='air' &&
		held.get(p.source)!.reduce((a,b)=>a+b,0)<.9*GRID*GRID).map(p=>p.order);
}

type Tones={mean:RGB;high:RGB;above:RGB;wet:boolean};
export type Plate=Tones & {
	/** The paper with its places, and only the bands on clear ground. */
	full:HTMLCanvasElement; bands:HTMLCanvasElement|null;
	horizon:number; land:boolean; inset:number;
};

function tonesOf(full:HTMLCanvasElement,horizon:number):Tones {
	const pen=surfaceCanvas(32), k=full.width/(1+2*PAST);
	pen.imageSmoothingQuality='high';
	pen.drawImage(full,PAST*k,0,k,full.height,0,0,32,32);
	const d=pen.getImageData(0,0,32,32).data;
	const mean=(from:number,to:number)=>{
		const sum:RGB=[0,0,0];
		for(let i=32*from;i<32*to;i++) for(let c=0;c<3;c++) sum[c]+=d[4*i+c]/255/32/(to-from);
		return sum;
	};
	const line=Math.max(1,Math.min(31,Math.round(horizon*32))), below=mean(line,32);
	return {mean:mean(0,32),high:mean(0,10),above:mean(0,line),wet:below[2]-below[0]>.12*Math.max(...below)};
}

export async function layPlate(paper:HTMLImageElement|null,background:string,sheets:Sheet[],parts:Part[],
	[cw,ch]:readonly number[],decode:Decode,pause:Pause):Promise<Plate> {
	const k=SIZE/Math.max(cw,ch), W=cw*k, H=Math.round(ch*k), inset=insetOf(parts);
	const width=Math.round(W*(1+2*PAST)), X=(x:number)=>(x+PAST)*W, sides=[inset,1-inset];
	// The parts meet between two pixels. Half a pixel of each leaves a line.
	const joints=sides.map(side=>Math.round(X(side)));
	const ground=surfaceCanvas(Math.round(W),H);
	if(paper) ground.drawImage(paper,0,0,Math.round(W),H);
	else {ground.fillStyle=background;ground.fillRect(0,0,Math.round(W),H);}
	await pause();
	const canvas=()=>{
		const c=document.createElement('canvas');
		c.width=width; c.height=H;
		return c.getContext('2d')!;
	};
	const within=(pen:CanvasRenderingContext2D,from:number,to:number,paint:()=>void)=>{
		pen.save();
		pen.beginPath();
		pen.rect(from,0,to-from,H);
		pen.clip();
		paint();
		pen.restore();
	};
	const past=(pen:CanvasRenderingContext2D,side:number,paint:()=>void)=>
		within(pen,side?joints[1]:0,side?width:joints[0],paint);
	const mirrored=(pen:CanvasRenderingContext2D,side:number,paint:()=>void)=>past(pen,side,()=>{
		pen.translate(2*joints[side],0);
		pen.scale(-1,1);
		paint();
	});
	const inside=(pen:CanvasRenderingContext2D,paint:()=>void)=>within(pen,joints[0],joints[1],paint);

	const full=canvas(), lay=()=>full.drawImage(ground.canvas,X(0),0,W,H);
	inside(full,lay); mirrored(full,0,lay); mirrored(full,1,lay);
	giveBack(ground);
	const standing=new Set(bandsOf(parts)), bands=standing.size?canvas():null;
	const probe=surfaceCanvas(GRID);
	for(const [i,part] of parts.entries()){
		if(part.role!=='place') continue;
		const sheet=sheets[i], at=tileFrame(sheet), {paint}=sheet;
		probe.clearRect(0,0,GRID,GRID);
		probe.drawImage(sheet.tile,at.left*GRID,at.top*GRID,at.width*GRID,at.height*GRID);
		const ways=sides.map(side=>{
			const column=probe.getImageData(Math.min(GRID-1,Math.floor(side*GRID)),0,1,GRID).data;
			return pastSide(part,column.some((v,y)=>y%4===3 && v>8),sheet.mesh,!!paint?.beyondSvg);
		});
		const beyond=ways.includes('real')?await decode(paint!.beyondSvg!):null;
		await pause();
		for(const pen of standing.has(i)?[full,bands!]:[full]){
			const put=()=>pen.drawImage(sheet.tile,X(at.left),at.top*H,at.width*W,at.height*H);
			inside(pen,put);
			for(const [side,way] of ways.entries()){
				if(way==='fold') mirrored(pen,side,put);
				else if(way==='real'){
					const [x,y,w,h]=paint!.bounds;
					past(pen,side,()=>pen.drawImage(beyond!,X(x/cw),y*k,w*k,h*k));
				}
			}
			await pause();
		}
	}
	const {horizon,land}=horizonOf(parts);
	return {...tonesOf(full.canvas,horizon),full:full.canvas,bands:bands?.canvas??null,horizon,land,inset};
}

/** The tile and frame of a thing. With a decoder, its paint goes on past the paper. */
export async function wholeTile(sheet:Sheet,[cw,ch]:readonly number[],decode:Decode|null){
	const at=tileFrame(sheet), {tile,paint,mesh}=sheet;
	const asShown={tile,x:at.left+at.width/2,y:at.top+at.height/2,w:at.width,h:at.height,part:[0,0,1,1]};
	if(!decode || !paint?.beyondSvg || !mesh) return asShown;
	let l=Infinity,r=-Infinity,t=Infinity,b=-Infinity;
	for(let i=0;i<mesh.positions.length;i+=3){
		const x=mesh.positions[i]/cw+.5, y=.5-mesh.positions[i+1]/ch;
		l=Math.min(l,x); r=Math.max(r,x); t=Math.min(t,y); b=Math.max(b,y);
	}
	if((l>-.01 && t>-.01 && r<1.01 && b<1.01) || l>1 || t>1 || r<0 || b<0) return asShown;
	const [x,y,w,h]=paint.bounds;
	const box=[Math.max(x/cw,-REACH),Math.max(y/ch,-REACH),Math.min((x+w)/cw,1+REACH),Math.min((y+h)/ch,1+REACH)];
	// A whole number of pixels to the paper, so that its edge falls between two.
	const wide=box[2]-box[0], high=(box[3]-box[1])*ch/cw;
	const kx=Math.max(1,Math.floor(Math.min(tile.width/at.width,2040/Math.max(wide,high),Math.sqrt(3e6/(wide*high)))));
	const ky=Math.max(1,Math.round(kx*ch/cw));
	const x0=Math.floor(box[0]*kx), y0=Math.floor(box[1]*ky), x1=Math.ceil(box[2]*kx), y1=Math.ceil(box[3]*ky);
	const canvas=document.createElement('canvas');
	canvas.width=x1-x0; canvas.height=y1-y0;
	const pen=canvas.getContext('2d')!;
	const put=(image:HTMLImageElement)=>pen.drawImage(image,x/cw*kx-x0,y/ch*ky-y0,w/cw*kx,h/ch*ky);
	put(await decode(paint.beyondSvg));
	pen.beginPath();
	pen.rect(-x0,-y0,kx,ky);
	pen.clip();
	pen.clearRect(-x0,-y0,kx,ky);
	if(paint.matched){
		const [sx,sy,sw,sh]=tileOnPaper(tile.width,tile.height,at);
		pen.drawImage(tile,sx,sy,sw,sh,(at.left+sx/tile.width*at.width)*kx-x0,(at.top+sy/tile.height*at.height)*ky-y0,
			sw/tile.width*at.width*kx,sh/tile.height*at.height*ky);
	}else put(await decode(paint.svg));
	return {tile:canvas,x:(x0+x1)/2/kx,y:(y0+y1)/2/ky,w:(x1-x0)/kx,h:(y1-y0)/ky,part:[0,0,1,1]};
}

/** The places painted later over a thing, asked for with its order. */
export function placesOver(parts:Part[]){
	const cellsOf=({mask}:Part)=>{
		const cells=new Uint32Array(Math.ceil(mask.length/32));
		for(let i=0;i<mask.length;i++) if(mask[i]) cells[i>>5]|=1<<(i&31);
		return cells;
	};
	const places=parts.filter(p=>p.role==='place').map(place=>({place,cells:cellsOf(place)}));
	return (order:number)=>{
		const own=places.length?cellsOf(parts[order]):null;
		return places.filter(({place,cells})=>place.order>order && cells.some((v,i)=>v & own![i])).map(({place})=>place);
	};
}

/** Haze, light and shade painted later over a thing tint the thing itself. */
export function tint(over:Part[],sheets:Sheet[],target:{tile:HTMLCanvasElement;x:number;y:number;w:number;h:number}){
	if(!over.length) return target.tile;
	const {width,height}=target.tile, canvas=document.createElement('canvas');
	canvas.width=width; canvas.height=height;
	const pen=canvas.getContext('2d')!, left=target.x-target.w/2, top=target.y-target.h/2;
	pen.drawImage(target.tile,0,0);
	pen.globalCompositeOperation='source-atop';
	for(const p of over){
		const at=tileFrame(sheets[p.order]);
		pen.drawImage(sheets[p.order].tile,(at.left-left)/target.w*width,(at.top-top)/target.h*height,
			at.width/target.w*width,at.height/target.h*height);
	}
	return canvas;
}

/** How the painting lies on the screen from one viewpoint. `front` and `rear`
 * are the shares of its face and of its mirrored back. */
export type Pose={slide:number;front:number;rear:number;floor:number};
export function posePlate(yaw:number,down:number,open:number,horizon:number):Pose {
	const a=yaw*Math.PI/180, c=Math.cos(a);
	const share=(v:number)=>{
		const t=Math.min(1,Math.max(0,(v-.08)/.5));
		return t*t*(3-2*t);
	};
	// From above, the ground reaches further up and the sky gives way.
	const lift=Math.min(.45,.5*Math.sin(Math.max(0,down)*Math.PI/180))*open;
	const floor=Math.max(horizon-lift,horizon*(1-Math.min(.6,lift/.62)),horizon-1.5*(1-horizon)*Math.min(1,lift/.45));
	return {slide:.42*Math.sin(a),front:share(c),rear:share(-c),floor};
}

/** Where a point of the paper is seen, from the middle of the screen in sizes
 * of the painting, and how clearly. */
export function seenAt(x:number,y:number,{slide,front,rear,floor}:Pose,horizon:number,inset:number){
	const near=(x-.5)/(1-2*inset);
	return {
		x:front>=rear?near-slide:-near-slide,
		y:(y>=horizon?floor+(y-horizon)*(1-floor)/(1-horizon):y*floor/horizon)-.5,
		clear:Math.max(front,rear)
	};
}

const vertex=`#version 300 es
void main(){
	vec2 corner=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
	gl_Position=vec4(corner*2.-1.,0.,1.);
}`;
const fragment=`#version 300 es
precision highp float;
uniform sampler2D plate, rows, upper, lower;
uniform vec2 screen, span;
uniform vec4 pose;
uniform float horizon, inset;
uniform bool chosen;
uniform vec4 motion;
uniform vec4 path,beam,path2,beam2,wakes[4],tints[4];
uniform vec3 spots[4];
uniform vec2 arc,arc2,progress;
out vec4 color;
const vec3 luma=vec3(.2126,.7152,.0722);
// near: from the middle of the paper, whose sides are at -.5 and .5
vec4 painting(float near,float v){
	float past=max(0.,abs(near)-.485), away=max(max(-v,v-1.),0.);
	vec2 at=vec2((.5+near*(1.-2.*inset)+${PAST})/${1+2*PAST},clamp(v,.004,.996));
	float fine=max(0.,log2(float(textureSize(plate,0).y)*span.y/screen.y));
	vec4 paint=textureLod(plate,at,max(fine,clamp(max(max(0.,past-.2)*9.,away*9.),0.,6.)));
	return mix(paint,texture(rows,vec2(near<0.?.17:.83,at.y)),smoothstep(.12,.62,past));
}
vec3 soft(sampler2D image,vec2 s,float level){
	vec2 r=exp2(level)/vec2(textureSize(image,0));
	vec3 sum=vec3(0.);
	float weight=0.;
	for(int j=-2;j<=2;j++) for(int i=-2;i<=2;i++){
		float g=exp(-.45*float(i*i+j*j));
		sum+=g*textureLod(image,s+vec2(i,j)*r*.7,max(0.,level-1.)).rgb;
		weight+=g;
	}
	return sum/weight;
}
// Only the light and dark of a scenery, never its colour.
float shade(sampler2D image,vec2 s,vec2 way){
	vec3 c=way.y>3.?soft(image,s,way.y):textureLod(image,s,way.y).rgb;
	return way.x*(dot(c,luma)-dot(soft(image,s,7.).rgb,luma));
}
${threadLight}${soundRings}
void main(){
	vec2 s=gl_FragCoord.xy/screen;
	vec2 p=(vec2(s.x,1.-s.y)-.5)*span;
	float v0=.5+p.y, floorAt=pose.w;
	float v=v0>=floorAt?horizon+(v0-floorAt)*(1.-horizon)/max(.05,1.-floorAt):v0*horizon/max(floorAt,.01);
	// From the side only the rows of the picture remain.
	vec4 seen=texture(rows,vec2(.5,clamp(v,.004,.996)));
	seen=mix(seen,painting(p.x+pose.x,v),pose.y);
	seen=mix(seen,painting(-p.x-pose.x,v),pose.z);
	vec3 c=seen.rgb;
	if(chosen) c+=texture(upper,s).rgb*(1.-seen.a);
	else{
		float light=shade(upper,s,motion.xy);
		if(motion.z>0.) light=mix(light,shade(lower,s,motion.zw),smoothstep(floorAt-.012,floorAt+.012,v0));
		c=light>0.?c+(1.-c)*light*.8+light*.12:c*(1.+light*1.1);
	}
	vec2 q=(gl_FragCoord.xy-.5*screen)/min(screen.x,screen.y);
	float echo=0.;
	for(int i=0;i<4;i++){
		if(wakes[i].w>0.) echo+=wakes[i].w*soundRings(q-wakes[i].xy,1.,wakes[i].z,1./min(screen.x,screen.y));
		if(tints[i].a>0.){
			float d=length(q-spots[i].xy)/spots[i].z;
			float halo=exp(-1.35*d*d);
			c=mix(c,mix(tints[i].rgb,vec3(1.,.93,.77),.12),min(1.,.45*tints[i].a*halo))+.1*tints[i].a*halo;
		}
	}
	c=ringed(c,vec3(1.,.87,.62),echo,smoothstep(.5,.75,dot(seen.rgb,luma)));
	c=threadLight(c,q,path,beam,arc,progress.x);
	color=vec4(clamp(threadLight(c,q,path2,beam2,arc2,progress.y),0.,1.),1.);
}`;

const ROWS=512;
/** The mean colour of every row: past the left side, on the paper, past the right. */
function rowsOf(image:HTMLCanvasElement,inset:number){
	const total=1+2*PAST, strip=surfaceCanvas(3,ROWS), out=strip.createImageData(3,ROWS), width=60;
	for(const [k,[from,to]] of [[0,.3*total],[PAST+inset+.04,PAST+1-inset-.04],[.7*total,total]].entries()){
		const pen=surfaceCanvas(width,ROWS);
		pen.imageSmoothingQuality='high';
		pen.drawImage(image,from/total*image.width,0,(to-from)/total*image.width,image.height,0,0,width,ROWS);
		const d=pen.getImageData(0,0,width,ROWS).data, sums=new Float32Array(4*ROWS);
		for(let i=0;i<d.length;i+=4){
			const y=4*Math.floor(i/4/width), a=d[i+3];
			for(let c=0;c<3;c++) sums[y+c]+=d[i+c]*a;
			sums[y+3]+=a;
		}
		for(let y=0;y<ROWS;y++){
			const sum=[0,0,0,0];
			for(let e=-3;e<=3;e++) for(let c=0;c<4;c++) sum[c]+=sums[4*Math.min(ROWS-1,Math.max(0,y+e))+c];
			for(let c=0;c<3;c++) out.data[4*(3*y+k)+c]=sum[3]?sum[c]/sum[3]:0;
			out.data[4*(3*y+k)+3]=sum[3]/7/width;
		}
	}
	strip.putImageData(out,0,0);
	return strip.canvas;
}

export type Scenery={
	/** The strength of the scenery's light and its blur, above and below the horizon. */
	motion:readonly [number,number,number,number];
	link:Link; reply:Link; wakes:Float32Array;
	spots:{x:number;y:number;radius:number;color:RGB;gain:number}[];
};

/** Texture units 2 to 5 are its own. Images are taken as premultiplied. */
export function hangPlate(gl:WebGL2RenderingContext,plate:Plate){
	const program=gl.createProgram()!, textures:WebGLTexture[]=[];
	for(const [kind,src] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment]] as const){
		const shader=gl.createShader(kind)!;
		gl.shaderSource(shader,src);
		gl.compileShader(shader);
		gl.attachShader(program,shader);
		gl.deleteShader(shader);
	}
	gl.linkProgram(program);
	function dispose(){
		for(const texture of textures) gl.deleteTexture(texture);
		gl.deleteProgram(program);
	}
	if(!gl.getProgramParameter(program,gl.LINK_STATUS)){dispose();throw Error('plate');}
	const loc=(name:string)=>gl.getUniformLocation(program,name);
	function texture(image?:HTMLCanvasElement,mips=true){
		const made=gl.createTexture()!;
		textures.push(made);
		gl.bindTexture(gl.TEXTURE_2D,made);
		for(const axis of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D,axis,gl.CLAMP_TO_EDGE);
		gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,mips?gl.LINEAR_MIPMAP_LINEAR:gl.LINEAR);
		if(image){
			gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,image);
			if(mips) gl.generateMipmap(gl.TEXTURE_2D);
		}
		return made;
	}
	function hang(image:HTMLCanvasElement){
		const made={rows:texture(rowsOf(image,plate.inset),false),image:texture(image)};
		image.width=image.height=0;
		return made;
	}
	gl.activeTexture(gl.TEXTURE2);
	const above=texture(), below=texture();
	const full=hang(plate.full), bands=plate.bands && hang(plate.bands);
	gl.activeTexture(gl.TEXTURE0);
	const units=['upper','lower','plate','rows'].map(loc);
	const screen=loc('screen'),span=loc('span'),pose=loc('pose'),horizon=loc('horizon'),inset=loc('inset');
	const chosen=loc('chosen'),motion=loc('motion'),progress=loc('progress'),wakes=loc('wakes[0]'),spots=loc('spots[0]'),tints=loc('tints[0]');
	const lines=[['path','beam','arc'],['path2','beam2','arc2']].map(names=>names.map(loc));
	const around=new Float32Array(12), colours=new Float32Array(16);
	function copy(into:WebGLTexture,width:number,height:number){
		gl.activeTexture(gl.TEXTURE2);
		gl.bindTexture(gl.TEXTURE_2D,into);
		gl.copyTexImage2D(gl.TEXTURE_2D,0,gl.RGB,0,0,width,height,0);
		gl.generateMipmap(gl.TEXTURE_2D);
		gl.activeTexture(gl.TEXTURE0);
	}
	return {
		bands:!!bands,
		/** Keep the scenery just drawn as the light below the horizon. */
		keepBelow(width:number,height:number){copy(below,width,height);},
		/** Draw over the scenery just drawn: the whole picture, or the bands of it
		 * in front of a scenery that the visitor chose. */
		draw(width:number,height:number,size:readonly [number,number],at:Pose,ownPlace:boolean,look:Scenery){
			const {image,rows}=ownPlace?full:bands!;
			copy(above,width,height);
			gl.useProgram(program);
			for(const [i,t] of [above,below,image,rows].entries()){
				gl.activeTexture(gl.TEXTURE2+i);
				gl.bindTexture(gl.TEXTURE_2D,t);
				gl.uniform1i(units[i],2+i);
			}
			gl.activeTexture(gl.TEXTURE0);
			gl.uniform2f(screen,width,height);
			gl.uniform2f(span,...size);
			gl.uniform4f(pose,at.slide,at.front,at.rear,at.floor);
			gl.uniform1f(horizon,plate.horizon);
			gl.uniform1f(inset,plate.inset);
			gl.uniform1i(chosen,ownPlace?0:1);
			gl.uniform4fv(motion,look.motion);
			for(const [i,link] of [look.link,look.reply].entries()){
				gl.uniform4fv(lines[i][0],link.path);
				gl.uniform4f(lines[i][1],...link.color,link.power);
				gl.uniform2f(lines[i][2],link.bend,Number(link.reunion));
			}
			gl.uniform2f(progress,look.link.progress,look.reply.progress);
			gl.uniform4fv(wakes,look.wakes);
			colours.fill(0);
			for(const [i,s] of look.spots.slice(0,4).entries()){
				around.set([s.x,s.y,s.radius],3*i);
				colours.set([...s.color,s.gain],4*i);
			}
			gl.uniform3fv(spots,around);
			gl.uniform4fv(tints,colours);
			gl.disable(gl.BLEND);
			gl.drawArrays(gl.TRIANGLES,0,3);
			gl.enable(gl.BLEND);
		},
		dispose
	};
}
