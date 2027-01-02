import { perspective, type bodyMotion, type Body, type Lean } from './museumBody';
import { exhibitionGround, type RGB } from './museumColor';
import { makeSky, skyChoice, skyTone, type Sky } from './museumSky';
import { COURSE, paintBounds, strokeCourse, strokeTip } from './museumBrush';
import { backplate, composition, illumination, type Link } from './museumLight';
import { skyAir } from './museumSky';
import { interact, type Turn } from './museumDialogue';
import { mayTurn, soften, type movement } from './museumMovement';
import { hangPlate, posePlate, seenAt, type Plate } from './museumPlate';
import type { Pause } from './museumPause';
import type { Part } from './museumRoles';
import type { Stand } from './museumGroups';
import type { Stage } from './museumStage';

// The same object coordinates drive paint on every face. No longitude cut,
// per-face UV islands or discontinuous normals enter the texture lookup.
export const vertex = (space:boolean, body=false) => `#version 300 es
precision highp float;
layout(location=0) in vec3 point;
layout(location=1) in vec3 normal;
uniform vec4 rect, camera, voice;
uniform vec2 size, viewport, paper;
uniform vec3 pivot;${body?`
uniform vec3 lean;
vec3 tilted(vec3 p){
	float along=dot(p.xy,lean.xy), c=cos(lean.z), s=sin(lean.z);
	return vec3(p.xy+lean.xy*(along*(c-1.)-p.z*s),along*s+p.z*c);
}`:''}
uniform ivec2 cut;
uniform vec3 tip[7];
uniform vec4 bounds;
out vec2 paintXY;
uniform bool solid;
out vec3 brush, eyeNormal;
out float glow;
vec3 orbit(vec3 p){
	vec2 a=radians(camera.yz);
	float f=p.z*cos(a.x)-p.x*sin(a.x);
	return vec3(p.x*cos(a.x)+p.z*sin(a.x),
		p.y*cos(a.y)-f*sin(a.y),f*cos(a.y)+p.y*sin(a.y));
}
${space?`
uniform float thin;
out vec2 onPaper;
// The lamp follows a mark that only turns part of the way, by camera.w.
vec3 facing(vec3 p){
	vec2 a=radians(camera.yz)*(1.-camera.w);
	float f=p.z*cos(a.x)-p.x*sin(a.x);
	return vec3(p.x*cos(a.x)+p.z*sin(a.x),
		p.y*cos(a.y)-f*sin(a.y),f*cos(a.y)+p.y*sin(a.y));
}`:''}
void main(){
	float factor=voice.y, angle=voice.z;
	mat2 spin=mat2(cos(angle),sin(angle),-sin(angle),cos(angle));
	glow=voice.w;
	paintXY=vec2(0.);
	vec3 local;
	if(solid){
		vec3 p=point;
		// Move one ring, preserve the starting cap of its dash, and
		// collapse the remaining tube onto the new end to close it.
		if(cut.x>=0 && gl_VertexID>=cut.x && gl_VertexID!=cut.y)
			p=tip[min(6,gl_VertexID-cut.x)];
		paintXY=(p.xy-bounds.xy)*bounds.zw;
		${space?'onPaper=vec2(p.x,-p.y)/paper+.5;':''}
		vec3 offset=vec3(p.x,-p.y,p.z${space?'*thin':''})-pivot;
		brush=vec3(offset.xy/(rect.zw*paper)+.5,offset.z/max(.0001,min(rect.z*paper.x,rect.w*paper.y)));
		${body?'offset=tilted(offset);':''}offset.xy=spin*offset.xy;
		local=orbit(offset)*(size.x/paper.x)*factor;
		eyeNormal=${space?'facing(vec3(spin*vec2(normal.x,-normal.y)*thin,normal.z))':body?'orbit(tilted(vec3(normal.x,-normal.y,normal.z)))':'orbit(vec3(spin*vec2(normal.x,-normal.y),normal.z))'};
	}else{
		brush=vec3(float(gl_VertexID&1),float(gl_VertexID>>1),0.);
		local=vec3(spin*((brush.xy-.5)*rect.zw*size)*factor,0.);
		${space?'local=orbit(local); onPaper=vec2(.5);':''}
		eyeNormal=vec3(0.,0.,1.);
	}
	vec2 p=rect.xy+local.xy;
	float depth=voice.x+local.z;
	float distanceToEye=max(.65,1.-depth*.27);
	gl_Position=vec4(vec2(p.x,-p.y)*2./viewport,-.23*depth,distanceToEye);
}`;
// Paint that stands as a sheet takes light from its peers, but no shading, and
// grows with the tip of its brush.
const sheetLight = (enhanced:boolean, space:boolean) => `
	if(sheet.x>0.){
		vec3 c=color.rgb*(1.+.22*glow);${space?'':`
		// Among solids, dark paint is lifted off a dark sky as a dark solid is.
		c+=vec3(.14,.17,.22)*.62*(1.-smoothstep(.04,.48,max(max(c.r,c.g),c.b)));`}
		${enhanced?`if(touch.z>0.){
			vec2 pos=(gl_FragCoord.xy-.5*screen)/min(screen.x,screen.y);
			float d=length(pos-touch.xy)/touch.z;
			float halo=borrowed.a*exp(-1.6*d*d)+.6*ringsAt(pos);
			c=mix(c,mix(borrowed.rgb,vec3(1.,.93,.77),.12),min(1.,.7*halo))+.12*halo;
		}else c+=.35*borrowed.rgb*borrowed.a;`:''}
		if(sheet.y>=0.){
			float near=1e9, at=0.;
			for(int i=1;i<${COURSE};i++){
				vec2 a=course[i-1].xy, v=course[i].xy-a, q=(brush.xy-.5)*extent.zw-a;
				float u=clamp(dot(q,v)/max(1e-9,dot(v,v)),0.,1.), d=length(q-u*v);
				if(d<near){near=d;at=mix(course[i-1].z,course[i].z,u);}
			}
			color.a*=1.-smoothstep(-sheet.z,sheet.z,at-sheet.y);
		}
		color.rgb=c;
	}`;
const fragment = (enhanced:boolean, space:boolean, cards:boolean) => `#version 300 es
precision highp float;
uniform sampler2D paint;
uniform vec4 pigment, part;
uniform bool solid;
uniform float opacity;
uniform vec2 wash;
in vec2 paintXY;
in vec3 brush, eyeNormal;
in float glow;
out vec4 color;
${enhanced?illumination:''}
${space?`
in vec2 onPaper;`:''}${cards?`
uniform vec4 extent;
uniform vec3 sheet, course[${COURSE}];`:''}${space?`
uniform vec2 keep;`:''}
// The tile holds the mark's part on the paper. Past it there is no paint.
vec4 painted(vec2 p){
	vec2 at=(p-part.xy)*part.zw;
	return texture(paint,at)*step(0.,min(min(at.x,at.y),1.-max(at.x,at.y)));
}
void main(){
	vec2 at=brush.xy;
	${space?`// Past the paper a solid keeps the colour it has at the edge.
	if(solid) at+=(clamp(onPaper,.006,.994)-onPaper)/extent.xy;`:''}
	vec4 ink=painted(at);
	if(!solid){
		color=vec4(ink.rgb/max(ink.a,.0001),ink.a*opacity);
		${cards?sheetLight(enhanced,space):''}
		return;
	}
	// Fold grain into the side, gradually, through the object's depth.
	// Premultiplied mipmaps and the underlying pigment keep transparent
	// filter margins from drawing dark fringes or opening cracks.
	vec2 sideUV=.5+(at-.5)*.68+vec2(.21,-.23)*brush.z;
	vec4 side=painted(sideUV);
	ink=mix(ink,side,.52*smoothstep(.0,.45,abs(brush.z)));
	vec3 base=ink.rgb+pigment.rgb*(1.-ink.a);
	float coverage=clamp(ink.a/max(pigment.a,.001),0.,1.);
	vec3 n=eyeNormal/max(length(eyeNormal),.0001);
	if(n.z<0.) n=-n;
	vec3 light=normalize(vec3(-.48,-.68,.62));
	float diffuse=max(0.,dot(n,light));
	float rim=pow(1.-clamp(n.z,0.,1.),3.);
	float shine=pow(max(0.,dot(n,normalize(light+vec3(0.,0.,1.)))),24.);
	vec3 warm=vec3(1.,.935,.79);
	vec3 body=base*(.62+.48*diffuse)*(.83+.17*coverage);
	float dark=1.-smoothstep(.04,.48,max(max(base.r,base.g),base.b));
	body+=warm*(.18*shine+.18*glow)+vec3(.14,.17,.22)*(rim+${space?'.35*':''}dark*diffuse);
	// A curved meniscus on facets, concentric pigment on rounded forms.
	// Keep a translucent shell behind the moving edge.
	// Follow the visible dome through the orbit. A fixed planar circle
	// would read as a straight belt when the camera is side-on.
	float field=wash.y>0.?length(n.xy)+.025*sin(8.*paintXY.x+3.*brush.z):
		paintXY.y+.035*sin(paintXY.x*6.+brush.z*2.);
	float edge=1.07-wash.x;
	float feather=clamp(fwidth(field),.018,.08);
	float wet=1.-smoothstep(edge-feather,edge+feather,field);
	float amount=smoothstep(0.,.12,wash.x);
	float dry=(1.-wet)*amount;
	body+=warm*.28*amount*4.*wet*(1.-wet);
	vec4 lit=vec4(body,1.);
	${enhanced?'vec4 surface=illuminate(body,base,n,rim); if(finishInfo.x!=0.) lit=surface;':''}
	color=vec4(lit.rgb,pigment.a*lit.a*opacity*(1.-dry*(.84-.52*rim)));
	${space?`// A large body keeps the gaps of its paint, and more of its flat colour.
	color=vec4(mix(lit.rgb,base*(.86+.2*diffuse)+warm*.12*glow,keep.y),
		mix(pigment.a*lit.a,ink.a,keep.x)*opacity*(1.-dry*(.84-.52*rim)));`:''}
}`;

export type Solid = {
	axis?:Float32Array; filled:boolean; primitive:string;
	positions:Float32Array; normals:Float32Array; indices:Uint32Array|null;
	color:string; opacity:number; layerZ:number;
	/** The outline of a hollow round on the canvas plane (x, y pairs). */
	rim?:Float32Array;
	/** An object's local drawing: shown as painted, as large as its paint. */
	drawing?:boolean;
};
/** `voices`: instructions without a mark of their own that this one answers for. */
/** `part`: the mark's own 0–1 coordinates to its tile's, (p - xy) * zw.
 * `gain`: how much stronger the paint was made, which a translucent body follows. */
type Sheet = {tile:HTMLCanvasElement; part:number[]; mesh:Solid|null; source:number; voices?:number[]; gain?:number; x:number; y:number; w:number; h:number};
export type Motion = (sources:number[]) => {
	pose:(frame:number)=>Float32Array;
	move:ReturnType<typeof movement>;
	finishes:Float32Array[]; notes:Float32Array[]; light:Float32Array;
	dialogue:Float32Array|null;
	counter:Float32Array|null;
	stage?:Stage; bodyAt?:ReturnType<typeof bodyMotion>;
};

/** What each mark is to the picture and where it stands, in the order of the sheets. */
export type Space={parts:Part[]; stands:Stand[]; plate:Plate};

// A scenery behind a picture lends it light and dark only: how strongly, and
// how blurred.
const sceneryLight:Partial<Record<Sky,readonly [number,number]>>={mist:[1.25,5],stars:[1.25,0],water:[.9,1.6]};
const lightOf=(sky:Sky)=>sceneryLight[sky] ?? [1.25,0] as const;

type PaintLayer={
	source:number; vao:WebGLVertexArrayObject|null; alpha:number; opacity:number;
	near:number; forward:number; order:number;
};
const opaque=(m:PaintLayer)=>!!m.vao && m.alpha*m.opacity>.85;

export function paintOrder(body:boolean,space:boolean){
	// The presence sheet draws without depth testing and must go under every mark.
	return (a:PaintLayer,b:PaintLayer)=>Number(b.source<0)-Number(a.source<0) ||
		(body?Number(opaque(b))-Number(opaque(a)):0) ||
		(space?a.near-b.near:a.forward-b.forward) || a.order-b.order;
}

export function open3d(canvas:HTMLCanvasElement) {
	const gl=canvas.getContext('webgl2',{alpha:false,antialias:true});
	if (!gl) throw Error('WebGL2 unavailable');
	return gl;
}

/** Let go of a canvas. Browsers keep few contexts, and one left to the collector
 * still counts. */
export function releaseBoard(canvas:HTMLCanvasElement) {
	canvas.getContext('webgl2')?.getExtension('WEBGL_lose_context')?.loseContext();
}

/** Linking, asking for errors and reading paint all wait for whatever is still to
 * be painted. This lets the graphics finish first and leaves the page free. */
export async function painted(gl:WebGL2RenderingContext, pause:Pause) {
	const done=gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE,0);
	gl.flush();
	while(done && !gl.isContextLost() && gl.getSyncParameter(done,gl.SYNC_STATUS)!==gl.SIGNALED) await pause(true);
	gl.deleteSync(done);
}

type Picture=HTMLImageElement|HTMLCanvasElement|ImageBitmap;

export async function relief(gl: WebGL2RenderingContext, original: ()=>Promise<Picture>,
	background:string, [w,h]:number[], sheets:Sheet[], prepare:Motion, pause:Pause, space?:Space, body?:Body) {
	const canvas=gl.canvas as HTMLCanvasElement;
	let program=gl.createProgram()!;
	let sky:ReturnType<typeof makeSky>;
	let plate:ReturnType<typeof backplate>|undefined;
	let scenery:ReturnType<typeof hangPlate>|undefined;
	const textures:WebGLTexture[]=[];
	const buffers:WebGLBuffer[]=[];
	const arrays:WebGLVertexArrayObject[]=[];
	function dispose(){
		plate?.dispose();
		scenery?.dispose();
		sky?.dispose();
		gl.bindVertexArray(null);
		for(const array of arrays) gl.deleteVertexArray(array);
		for(const buffer of buffers) gl.deleteBuffer(buffer);
		for(const texture of textures) gl.deleteTexture(texture);
		gl.useProgram(null);
		gl.deleteProgram(program);
	}
	function geometry(mesh:Solid){
		const vao=gl.createVertexArray();
		if(!vao) throw Error('vertex array');
		arrays.push(vao);
		gl.bindVertexArray(vao);
		for(const [i,data] of [mesh.positions,mesh.normals,mesh.indices].entries()){
			if(!data) continue;
			const target=i===2?gl.ELEMENT_ARRAY_BUFFER:gl.ARRAY_BUFFER;
			const buffer=gl.createBuffer();
			if(!buffer) throw Error('geometry allocation');
			buffers.push(buffer);
			gl.bindBuffer(target,buffer);
			gl.bufferData(target,data,gl.STATIC_DRAW);
			if(i<2){
				gl.enableVertexAttribArray(i);
				gl.vertexAttribPointer(i,3,gl.FLOAT,false,0,0);
			}
		}
		gl.bindVertexArray(null);
		return vao;
	}
	function upload(image:Picture){
		const texture=gl.createTexture();
		if(!texture) throw Error('texture allocation');
		textures.push(texture);
		gl.bindTexture(gl.TEXTURE_2D,texture);
		for(const axis of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T])
			gl.texParameteri(gl.TEXTURE_2D,axis,gl.CLAMP_TO_EDGE);
		gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR);
		gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,image);
		gl.generateMipmap(gl.TEXTURE_2D);
		return texture;
	}
	try {
		await painted(gl,pause);
		// What an attempt before this one on the same canvas left behind.
		while(gl.getError()!==gl.NO_ERROR);
		const cards=!!space || sheets.some(({mesh})=>mesh?.drawing);
		for(const enhanced of [true,false]){
			for(const [kind,src] of [[gl.VERTEX_SHADER,vertex(!!space,!!body)],[gl.FRAGMENT_SHADER,fragment(enhanced,!!space,cards)]] as const){
				const shader=gl.createShader(kind)!;
				gl.shaderSource(shader,src);
				gl.compileShader(shader);
				gl.attachShader(program,shader);
				gl.deleteShader(shader);
			}
			gl.linkProgram(program);
			if(gl.getProgramParameter(program,gl.LINK_STATUS)) break;
			if(!enhanced) throw Error('link');
			gl.deleteProgram(program);
			program=gl.createProgram()!;
		}
		await pause();
		gl.useProgram(program);
		const loc=(key:string)=>gl.getUniformLocation(program,key);
		const camera=loc('camera'), viewport=loc('viewport'), rect=loc('rect');
		const voice=loc('voice'), opacity=loc('opacity');
		const size=loc('size');
		const lean=body?loc('lean'):null;
		const pivot=loc('pivot'), solid=loc('solid'), pigment=loc('pigment');
		const cut=loc('cut'), tip=loc('tip[0]'), wash=loc('wash'), bounds=loc('bounds'), part=loc('part');
		const thin=loc('thin'), keep=loc('keep'), extent=loc('extent'), flatSheet=loc('sheet'), course=loc('course[0]');
		gl.uniform2f(loc('paper'),w,h);
		gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,true);
		gl.depthFunc(gl.LEQUAL);
		gl.enable(gl.BLEND);
		gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
		const paper=document.createElement('canvas').getContext('2d',{willReadFrequently:true})!;
		const palette=new Map<string,RGB>();
		function rgb(color:string):RGB {
			const known=palette.get(color);
			if(known) return known;
			paper.clearRect(0,0,1,1);
			paper.fillStyle=color;
			paper.fillRect(0,0,1,1);
			const [r,g,b]=paper.getImageData(0,0,1,1).data;
			const value:RGB=[r/255,g/255,b/255];
			palette.set(color,value);
			return value;
		}
		const ground=exhibitionGround(rgb(background),sheets.flatMap(({mesh})=>
			mesh?[{rgb:rgb(mesh.color),opacity:mesh.opacity}]:[]));
		gl.clearColor(...ground,1);
		await pause();
		sky=makeSky(gl,ground);
		await pause();
		if(space) scenery=hangPlate(gl,space.plate);
		await pause();
		const picture=await original();
		await pause();
		const flat=upload(picture);
		// Not the original itself, which others show.
		if('close' in picture) picture.close();
		else if('getContext' in picture) picture.width=picture.height=0;
		if(loc('behind')) plate=backplate(gl,flat);
		gl.uniform1i(loc('behind'),1);
		const refraction=loc('refractScene'), air=loc('air'), moment=loc('moment');
		const finishInfo=loc('finishInfo'), grain=loc('grain'), note=loc('note'), borrowed=loc('borrowed');
		const touch=loc('touch'), wake=loc('wake'), screen=loc('screen');
		const sources=[...new Set(sheets.flatMap(m=>[m.source,...m.voices??[]]).filter(id=>id>=0))];
		let motion=prepare(sources);
		const {finishes}=motion;
		const empty=new Float32Array(8), still=new Float32Array(4);
		const short=Math.min(w,h);
		const layer=({tile,part,source,voices=[],gain=1,x,y,w:width,h:height,mesh}:Sheet,i:number)=>{
			const member=body?.members[i];
			const own=space?.parts[i], stand=space?.stands[i]??member?.stand, place=own?.role==='place', card=!mesh || !!mesh.drawing || !!stand?.card;
			const texture=place?null:upload(tile);
			tile.width=tile.height=0;
			const index=sources.indexOf(source);
			return {texture,part,source,voices,parts:[index,...voices.map(id=>sources.indexOf(id))],
				x,y,w:width,h:height,index,rim:mesh?.rim,finish:finishes[index]??empty,own,stand,member,lean:undefined as Lean|undefined,place,flat:card,drawing:!!mesh?.drawing,
				stroke:mesh && !place?strokeTip(mesh.positions,mesh.axis,mesh.indices):null,
				course:mesh && card && !place?strokeCourse([(x-.5)*w,(.5-y)*h],mesh.positions,mesh.axis,mesh.indices):null,
				fill:mesh?.filled && !mesh.axis?paintBounds(mesh.positions):null,
				round:mesh?.primitive==='circle'||mesh?.primitive==='ellipse',
				depth:mesh?mesh.layerZ/short:0,
				vao:mesh && !card && !place?geometry(mesh):null, indexed:!!mesh?.indices,
				count:mesh && !card?(mesh.indices?.length??mesh.positions.length/3):4,
				color:mesh?rgb(mesh.color):ground, alpha:Math.min(1,(mesh?.opacity??1)*gain),
				order:i, sx:0, sy:0, forward:0, near:0, energy:0,
				yaw:0,pitch:0,lamp:0,thin:stand?.thin??1,turn:undefined as Turn|undefined,
				amount:0,end:null as ReturnType<NonNullable<ReturnType<typeof strokeTip>>>|null,
				angle:0,scale:1,opacity:1,pulse:0,glow:0};
		};
		const layers:ReturnType<typeof layer>[]=[];
		for(const [i,sheet] of sheets.entries()){
			await pause();
			layers.push(layer(sheet,i));
			if(i%8===7) await painted(gl,pause);
		}
		await painted(gl,pause);
		if(gl.getError()!==gl.NO_ERROR) throw Error('texture');
		const places=layers.filter(m=>m.place), things=layers.filter(m=>!m.place);
		const {cast,glass,tilt}=composition(things,places);
		const compare=paintOrder(!!body,!!space);
		const link:Link={path:new Float32Array(4),color:[0,0,0],power:0,progress:0,bend:0,reunion:false};
		const reply:Link={...link,path:new Float32Array(4),color:[0,0,0]};
		const wakes=new Float32Array(16), calm=new Float32Array(16), unlit:Link={...link,path:new Float32Array(4)};
		let lastFrame=-1, lastSky:Sky|undefined;
		return {
			prepareMotion(next:Motion) {
				const prepared=next(sources);
				return ()=>{motion=prepared; lastFrame=-1;};
			},
			draw(frame:number,background:Sky,time:number,output?:readonly [number,number]) {
				const {pose,notes,light,dialogue,counter,stage}=motion;
				const density=Math.min(devicePixelRatio,2,2560/Math.max(1,canvas.clientWidth,canvas.clientHeight));
				const [width,height]=output??[Math.round(canvas.clientWidth*density),Math.round(canvas.clientHeight*density)];
				if(!width || !height) return;
				if(!output && frame===lastFrame && background===lastSky && canvas.width===width && canvas.height===height) return;
				lastFrame=frame; lastSky=background;
				const data=pose(frame);
				const [open,orbit,elevation,,solo,power]=data;
				const yaw=orbit+(stage?open*stage.yaw(frame):0);
				const pitch=tilt(yaw,elevation);
				// A chosen background keeps its own scenery, behind the bands of the picture.
				const ownPlace=!!space && background==='auto';
				if(canvas.width!==width || canvas.height!==height){canvas.width=width; canvas.height=height;}
				if(output && (gl.isContextLost() || gl.drawingBufferWidth!==width || gl.drawingBufferHeight!==height))
					throw Error('video surface unavailable');
				gl.viewport(0,0,width,height);
				gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
				gl.useProgram(program);
				gl.uniform3fv(air,ownPlace && space?space.plate.high:skyAir(background,ground));
				const span=Math.min(width,height), vw=width/span, vh=height/span;
				const fit=Math.min(vw/w,vh/h), sw=w*fit, sh=h*fit;
				gl.uniform2f(viewport,vw,vh);
				gl.uniform2f(screen,width,height);
				gl.uniform2f(size,sw,sh);
				const az=yaw*Math.PI/180, el=pitch*Math.PI/180;
				const ca=Math.cos(az), sa=Math.sin(az), ce=Math.cos(el), se=Math.sin(el);
				gl.uniform4f(camera,open,yaw,pitch,0);
				// Expand the space between pivots across the room. A brush
				// mark retains its aspect even when the window is very wide.
				const roomW=sw+(vw-sw)*open, roomH=sh+(vh-sh)*open;
				let accent=0;
				const plateAt=space && posePlate(yaw,-pitch,open,space.plate.horizon);
				for(const m of layers){
					m.pulse=m.index<0?0:Math.max(...m.parts.map(i=>data[9+i]));
					m.energy=open*m.pulse;
					if(m.alpha>0) accent=Math.max(accent,m.energy);
					if(m.place && space && plateAt){
						// It stays in the painting, and takes light where it is seen there.
						const at=seenAt(...m.own!.heart,plateAt,space.plate.horizon,space.plate.inset);
						m.sx=at.x*sw; m.sy=at.y*sh; m.opacity=at.clear;
						continue;
					}
					const {stand,member}=m;
					m.amount=m.index<0?0:open*data[9+sources.length+m.index]*(member?.kind==='line'?.1:1);
					m.end=m.stroke && (m.amount>0 || dialogue?.[7]) ? m.stroke(1-.86*m.amount):null;
					const g=stage?.at(m.order,frame);
					const x=((stand?.x??m.x)-.5)*(stand?sw+(roomW-sw)*stand.spread:roomW)+(g?.x??0)*open*roomW;
					const y=((stand?.y??m.y)-.5)*(member?sh:roomH)+(g?.y??0)*open*roomW;
					m.glow=(g?.glow??0)*open;
					const moved=motion.move(m.source,frame,m.energy), path=soften(moved,stand?.calm??1,stand?.turns??mayTurn(m.w,m.h));
					m.angle=(path?.angle??0)+(g?.angle??0)*open;
					m.scale=(path?.scale??1)*(1+((g?.scale??1)-1)*open);
					m.opacity=path?.opacity??1;
					const z=member?0:((stand?.z??m.depth)+(g?.z??0))*open*roomW+.055*m.energy*(stand?.calm??1)+(path?.z??0);
					const forward=z*ca-x*sa;
					m.sx=x*ca+z*sa+(member?0:path?.x??0);
					m.sy=y*ce-forward*se+(member?0:path?.y??0);
					m.forward=forward*ce+y*se;
					if(stand){
						// Groups pass each other whole. Within one, marks keep the
						// spacing of the picture and turn only part of the way.
						m.near=(stand.z*open*roomW*ca-x*sa)*ce+y*se;
						const part=stand.limit>0, layered=member?1:1+.6*sa*sa;
						m.yaw=part?stand.limit*sa:yaw; m.pitch=part?.3*pitch:pitch; m.lamp=part?.7:0;
						const a=m.yaw*Math.PI/180, b=m.pitch*Math.PI/180;
						const turn=m.turn={ca:Math.cos(a),sa:Math.sin(a),ce:Math.cos(b),se:Math.sin(b)};
						let lx=(m.x-stand.x)*sw, ly=(m.y-stand.y)*sh, lz=stand.rise*open*sw*layered;
						if(member && motion.bodyAt){
							const at=motion.bodyAt(member,frame,open,(m.x-stand.x)*w,(m.y-stand.y)*h);
							m.lean=at.lean;
							lx=at.x*fit; ly=at.y*fit; lz=at.z*fit;
							const depth=(at.z*ca-at.x*sa)*ce+at.y*se;
							m.scale*=perspective(member,depth,open);
						}
						const f=lz*turn.ca-lx*turn.sa;
						m.sx+=lx*turn.ca+lz*turn.sa;
						m.sy+=ly*turn.ce-f*turn.se;
						m.forward+=f*turn.ce+ly*turn.se;
					}
				}
				// Transparent paint must be composited back to front from
				// the current eye, including the return behind the work.
				things.sort(compare);
				const from=dialogue?undefined:cast.get(light[1]), to=dialogue?undefined:cast.get(light[2]);
				link.power=reply.power=0;
				wakes.fill(0);
				const view={w,h,scale:sw/w,ca,sa,ce,se,vw,vh};
				const responses=dialogue?.[7]?interact(dialogue,cast,view,link,open,wakes):null;
				const answers=counter?.[7]?interact(counter,cast,view,reply,open,wakes,true):null;
				if(from && to && from!==to && light[4]>0){
					const u=light[3], strength=light[4]*open;
					const dx=to.sx-from.sx,dy=to.sy-from.sy;
					const pull=.035*strength*Math.sin(Math.PI*u);
					if(!from.member){from.sx+=dx*pull; from.sy+=dy*pull;}
					if(!to.member){to.sx-=dx*pull; to.sy-=dy*pull;}
					for(const [i,m] of [from,to].entries()){
						const d=Math.max(.65,1.-m.forward*.27);
						link.path[2*i]=m.sx/d;
						link.path[2*i+1]=-m.sy/d;
					}
					for(let i=0;i<3;i++) link.color[i]=from.color[i]*(1-u)+to.color[i]*u;
					link.progress=u;
					if(Math.hypot(dx,dy)>.04 && link.path.every((v,i)=>Math.abs(v)<.5*(i%2?vh:vw))) link.power=strength;
				}
				if(scenery && space && plateAt && (ownPlace || scenery.bands)){
					const {mean,above,land,wet}=space.plate, tone=ownPlace?skyTone(mean):skyTone(ground);
					const behind=(kind:Sky)=>sky?.draw(kind,time,width,height,light[0],unlit,unlit,calm,sa,se,accent,tone);
					let upper=skyChoice(background,tone), lower=upper;
					if(ownPlace){
						// The ripples of water belong to a picture with blue in it.
						if(land){upper=skyTone(above)<.32?'stars':'mist'; lower=wet?'water':'mist';}
						else if(upper==='water' && mean[2]-mean[0]<=.12*Math.max(...mean)) upper=lower='mist';
					}
					if(lower!==upper){behind(lower);scenery.keepBelow(width,height);}
					behind(upper);
					scenery.draw(width,height,[vw/sw,vh/sh],plateAt,ownPlace,{
						motion:[...lightOf(upper),...(lower===upper?[0,0] as const:lightOf(lower))],
						link,reply,wakes,spots:places.flatMap(m=>{
							const lit=responses?.get(m)??answers?.get(m);
							return lit?[{...lit,gain:lit.gain*m.opacity}]:[];
						})
					});
				}else sky?.draw(background,time,width,height,light[0],link,reply,wakes,sa,se,accent);
				gl.useProgram(program);
				for(const m of things){
					if(m.alpha<=0) continue;
					const glow=(m.source===solo||m.voices.includes(solo)?power:0)*.65+open*m.pulse*.35+m.glow;
					gl.bindTexture(gl.TEXTURE_2D,m.texture);
					gl.uniform4f(rect,m.sx,m.sy,m.w,m.h);
					gl.uniform4fv(part,m.part);
					gl.uniform4f(voice,m.forward,m.scale,m.angle,glow);
					gl.uniform1f(opacity,m.opacity);
					gl.bindVertexArray(m.vao);
					gl.uniform1i(solid,m.vao?1:0);
					if(m.own){
						gl.uniform4f(camera,open,m.yaw,m.pitch,m.lamp);
						gl.uniform1f(thin,m.thin);
						gl.uniform4f(extent,m.w,m.h,m.w*w,m.h*h);
						const mass=m.own.role==='mass';
						gl.uniform2f(keep,mass?1:0,mass?.8:0);
					}
					const amount=m.amount;
					const end=amount>0?m.end:null;
					if(m.vao || space || m.drawing){
						const peer=m===from?to:m===to?from:undefined;
						const share=peer?light[4]*open*(m===from?1-light[3]:light[3]):0;
						const response=responses?.get(m)??answers?.get(m);
						gl.uniform4f(borrowed,...(response?.color??peer?.color??ground),response?.gain??share);
						gl.uniform3f(touch,response?.x??0,response?.y??0,response?.radius??0);
						gl.uniform4fv(wake,response?.wake??still);
					}
					if(m.vao){
						gl.uniform4fv(finishInfo,m.finish,0,4);
						gl.uniform4fv(grain,m.finish,4,4);
						gl.uniform4fv(note,notes[m.index]??empty,0,4);
						gl.uniform2f(moment,light[0]*Math.PI*2,m===cast.get(light[5])?light[6]*open:0);
						gl.uniform1i(refraction,m===glass && open>0 && plate?.copy(width,height)?1:0);
						gl.uniform2i(cut,end?.ring??-1,end?.cap??-1);
						if(end) gl.uniform3fv(tip,end.tip);
						gl.uniform2f(wash,m.fill?amount*(m.stand?.calm??1):0,m.round?1:0);
						if(m.fill) gl.uniform4fv(bounds,m.fill);
						gl.enable(gl.DEPTH_TEST);
						// Clear paint must not hide the pieces of its group behind it.
						if(body){
							gl.depthMask(opaque(m));
							gl.uniform3f(lean,m.lean?.u??0,m.lean?.v??0,m.lean?.angle??0);
						}else if(m.own) gl.depthMask(m.alpha*m.opacity>.85 && !(m.own.role==='mass' && m.own.firm<.8));
						// Closed solids contribute the camera-facing shell once.
						// Blending rear triangles too leaves stripes on washes.
						gl.enable(gl.CULL_FACE);
						gl.uniform3f(pivot,(m.x-.5)*w,(m.y-.5)*h,0);
						gl.uniform4f(pigment,...m.color,m.alpha);
						if(m.indexed) gl.drawElements(gl.TRIANGLES,m.count,gl.UNSIGNED_INT,0);
						else gl.drawArrays(gl.TRIANGLES,0,m.count);
					}else{
						if(m.own || m.drawing){
							gl.enable(gl.DEPTH_TEST);
							gl.depthMask(false);
							const drawn=end && m.course?m.course.length*(1-.86*amount):-1;
							gl.uniform3f(flatSheet,1,drawn,.012*short);
							if(drawn>=0) gl.uniform3fv(course,m.course!.placed);
						}else gl.disable(gl.DEPTH_TEST);
						gl.disable(gl.CULL_FACE);
						gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
						if(!space && m.drawing){
							gl.depthMask(true);
							gl.uniform3f(flatSheet,0,-1,0);
						}
					}
				}
				if(space || body){
					gl.depthMask(true);
					gl.uniform3f(flatSheet,0,-1,0);
				}
				gl.bindVertexArray(null);
				gl.disable(gl.DEPTH_TEST);
				gl.disable(gl.CULL_FACE);
				gl.uniform1i(solid,0);
				// Fade through the unmodified original at the loop seam.
				if(open<1){
					gl.bindTexture(gl.TEXTURE_2D,flat);
					gl.uniform4f(camera,0,0,0,0);
					gl.uniform4f(rect,0,0,1,1);
					gl.uniform4f(part,0,0,1,1);
					gl.uniform4f(voice,0,1,0,0);
					gl.uniform1f(opacity,1-open);
					gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
				}
				if(gl.isContextLost() || gl.getError()!==gl.NO_ERROR) throw Error('exhibit draw');
			},
			dispose
		};
	} catch(error) {
		dispose();
		throw error;
	}
}
