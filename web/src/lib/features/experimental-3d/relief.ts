import { exhibitionGround, type RGB } from './museumColor';
import { makeSky, type Sky } from './museumSky';
import { paintBounds, strokeTip } from './museumBrush';
import { backplate, composition, illumination, type Link } from './museumLight';
import { skyAir } from './museumSky';
import { interact } from './museumDialogue';
import type { movement } from './museumMovement';
import type { Stage } from './museumStage';

// The same object coordinates drive paint on every face. No longitude cut,
// per-face UV islands or discontinuous normals enter the texture lookup.
const vertex = `#version 300 es
precision highp float;
layout(location=0) in vec3 point;
layout(location=1) in vec3 normal;
uniform vec4 rect, camera, voice;
uniform vec2 size, viewport, paper;
uniform vec3 pivot;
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
		vec3 offset=vec3(p.x,-p.y,p.z)-pivot;
		brush=vec3(offset.xy/(rect.zw*paper)+.5,offset.z/max(.0001,min(rect.z*paper.x,rect.w*paper.y)));
		offset.xy=spin*offset.xy;
		local=orbit(offset)*(size.x/paper.x)*factor;
		eyeNormal=orbit(vec3(spin*vec2(normal.x,-normal.y),normal.z));
	}else{
		brush=vec3(float(gl_VertexID&1),float(gl_VertexID>>1),0.);
		local=vec3(spin*((brush.xy-.5)*rect.zw*size)*factor,0.);
		eyeNormal=vec3(0.,0.,1.);
	}
	vec2 p=rect.xy+local.xy;
	float depth=voice.x+local.z;
	float distanceToEye=max(.65,1.-depth*.27);
	gl_Position=vec4(vec2(p.x,-p.y)*2./viewport,-.23*depth,distanceToEye);
}`;
const fragment = (enhanced:boolean) => `#version 300 es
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
// The tile holds the mark's part on the paper. Past it there is no paint.
vec4 painted(vec2 p){
	vec2 at=(p-part.xy)*part.zw;
	return texture(paint,at)*step(0.,min(min(at.x,at.y),1.-max(at.x,at.y)));
}
void main(){
	vec4 ink=painted(brush.xy);
	if(!solid){
		color=vec4(ink.rgb/max(ink.a,.0001),ink.a*opacity);
		return;
	}
	// Fold grain into the side, gradually, through the object's depth.
	// Premultiplied mipmaps and the underlying pigment keep transparent
	// filter margins from drawing dark fringes or opening cracks.
	vec2 sideUV=.5+(brush.xy-.5)*.68+vec2(.21,-.23)*brush.z;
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
	body+=warm*(.18*shine+.18*glow)+vec3(.14,.17,.22)*(rim+dark*diffuse);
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
}`;

export type Solid = {
	axis?:Float32Array; filled:boolean; primitive:string;
	positions:Float32Array; normals:Float32Array; indices:Uint32Array|null;
	color:string; opacity:number; layerZ:number;
	/** The outline of a hollow round on the canvas plane (x, y pairs). */
	rim?:Float32Array;
};
/** `voices`: instructions without a mark of their own that this one answers for. */
/** `part`: the mark's own 0–1 coordinates to its tile's, (p - xy) * zw. */
type Sheet = {tile:HTMLCanvasElement; part:number[]; mesh:Solid|null; source:number; voices?:number[]; x:number; y:number; w:number; h:number};
export type Motion = (sources:number[]) => {
	pose:(frame:number)=>Float32Array;
	move:ReturnType<typeof movement>;
	finishes:Float32Array[]; notes:Float32Array[]; light:Float32Array;
	dialogue:Float32Array|null;
	counter:Float32Array|null;
	stage?:Stage;
};

export function relief(canvas: HTMLCanvasElement, original: HTMLImageElement,
	background:string, [w,h]:number[], sheets:Sheet[], prepare:Motion) {
	const gl=canvas.getContext('webgl2',{alpha:false,antialias:true});
	if (!gl) throw Error('WebGL2 unavailable');
	let program=gl.createProgram()!;
	let sky:ReturnType<typeof makeSky>;
	let plate:ReturnType<typeof backplate>|undefined;
	const textures:WebGLTexture[]=[];
	const buffers:WebGLBuffer[]=[];
	const arrays:WebGLVertexArrayObject[]=[];
	function dispose(){
		plate?.dispose();
		sky?.dispose();
		gl!.bindVertexArray(null);
		for(const array of arrays) gl!.deleteVertexArray(array);
		for(const buffer of buffers) gl!.deleteBuffer(buffer);
		for(const texture of textures) gl!.deleteTexture(texture);
		gl!.useProgram(null);
		gl!.deleteProgram(program);
	}
	function geometry(mesh:Solid){
		const vao=gl!.createVertexArray();
		if(!vao) throw Error('vertex array');
		arrays.push(vao);
		gl!.bindVertexArray(vao);
		for(const [i,data] of [mesh.positions,mesh.normals,mesh.indices].entries()){
			if(!data) continue;
			const target=i===2?gl!.ELEMENT_ARRAY_BUFFER:gl!.ARRAY_BUFFER;
			const buffer=gl!.createBuffer();
			if(!buffer) throw Error('geometry allocation');
			buffers.push(buffer);
			gl!.bindBuffer(target,buffer);
			gl!.bufferData(target,data,gl!.STATIC_DRAW);
			if(i<2){
				gl!.enableVertexAttribArray(i);
				gl!.vertexAttribPointer(i,3,gl!.FLOAT,false,0,0);
			}
		}
		gl!.bindVertexArray(null);
		return vao;
	}
	function upload(image:HTMLImageElement|HTMLCanvasElement){
		const texture=gl!.createTexture();
		if(!texture) throw Error('texture allocation');
		textures.push(texture);
		gl!.bindTexture(gl!.TEXTURE_2D,texture);
		for(const axis of [gl!.TEXTURE_WRAP_S,gl!.TEXTURE_WRAP_T])
			gl!.texParameteri(gl!.TEXTURE_2D,axis,gl!.CLAMP_TO_EDGE);
		gl!.texParameteri(gl!.TEXTURE_2D,gl!.TEXTURE_MIN_FILTER,gl!.LINEAR_MIPMAP_LINEAR);
		gl!.texImage2D(gl!.TEXTURE_2D,0,gl!.RGBA,gl!.RGBA,gl!.UNSIGNED_BYTE,image);
		gl!.generateMipmap(gl!.TEXTURE_2D);
		return texture;
	}
	try {
		for(const enhanced of [true,false]){
			for(const [kind,src] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment(enhanced)]] as const){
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
		gl.useProgram(program);
		const loc=(key:string)=>gl.getUniformLocation(program,key);
		const camera=loc('camera'), viewport=loc('viewport'), rect=loc('rect');
		const voice=loc('voice'), opacity=loc('opacity');
		const size=loc('size');
		const pivot=loc('pivot'), solid=loc('solid'), pigment=loc('pigment');
		const cut=loc('cut'), tip=loc('tip[0]'), wash=loc('wash'), bounds=loc('bounds'), part=loc('part');
		gl.uniform2f(loc('paper'),w,h);
		gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,true);
		gl.depthFunc(gl.LEQUAL);
		gl.enable(gl.BLEND);
		gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
		const paper=document.createElement('canvas').getContext('2d')!;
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
		sky=makeSky(gl,ground);
		const flat=upload(original);
		if(loc('behind')) plate=backplate(gl,flat);
		gl.uniform1i(loc('behind'),1);
		const refraction=loc('refractScene'), air=loc('air'), moment=loc('moment');
		const finishInfo=loc('finishInfo'), grain=loc('grain'), note=loc('note'), borrowed=loc('borrowed');
		const touch=loc('touch'), screen=loc('screen');
		const sources=[...new Set(sheets.flatMap(m=>[m.source,...m.voices??[]]).filter(id=>id>=0))];
		let motion=prepare(sources);
		const {finishes}=motion;
		const empty=new Float32Array(8);
		const short=Math.min(w,h);
		const layers=sheets.map(({tile,part,source,voices=[],x,y,w,h,mesh},i)=>{
			const texture=upload(tile);
			tile.width=tile.height=0;
			const index=sources.indexOf(source);
			return {texture,part,source,voices,parts:[index,...voices.map(id=>sources.indexOf(id))],
				x,y,w,h,index,rim:mesh?.rim,finish:finishes[index]??empty,
				stroke:mesh?strokeTip(mesh.positions,mesh.axis,mesh.indices):null,
				fill:mesh?.filled && !mesh.axis?paintBounds(mesh.positions):null,
				round:mesh?.primitive==='circle'||mesh?.primitive==='ellipse',
				depth:mesh?mesh.layerZ/short:0,
				vao:mesh?geometry(mesh):null, indexed:!!mesh?.indices,
				count:mesh?(mesh.indices?.length??mesh.positions.length/3):4,
				color:mesh?rgb(mesh.color):ground, alpha:mesh?.opacity??1,
				order:i, sx:0, sy:0, forward:0, energy:0,
				amount:0,end:null as ReturnType<NonNullable<ReturnType<typeof strokeTip>>>|null,
				angle:0,scale:1,opacity:1,pulse:0,glow:0};
		});
		if(gl.getError()!==gl.NO_ERROR) throw Error('texture');
		const {cast,glass,tilt}=composition(layers);
		const link:Link={path:new Float32Array(4),color:[0,0,0],power:0,progress:0,bend:0,reunion:false};
		const reply:Link={...link,path:new Float32Array(4),color:[0,0,0]};
		const wakes=new Float32Array(16);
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
				if(canvas.width!==width || canvas.height!==height){canvas.width=width; canvas.height=height;}
				if(output && (gl.isContextLost() || gl.drawingBufferWidth!==width || gl.drawingBufferHeight!==height))
					throw Error('video surface unavailable');
				gl.viewport(0,0,width,height);
				gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
				gl.useProgram(program);
				gl.uniform3fv(air,skyAir(background,ground));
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
				for(const m of layers){
					m.pulse=m.index<0?0:Math.max(...m.parts.map(i=>data[9+i]));
					m.energy=open*m.pulse;
					if(m.alpha>0) accent=Math.max(accent,m.energy);
					m.amount=m.index<0?0:open*data[9+sources.length+m.index];
					m.end=m.stroke && (m.amount>0 || dialogue?.[7]) ? m.stroke(1-.86*m.amount):null;
					const g=stage?.at(m.order,frame);
					const x=(m.x-.5)*roomW+(g?.x??0)*open*roomW, y=(m.y-.5)*roomH+(g?.y??0)*open*roomW;
					m.glow=(g?.glow??0)*open;
					const path=motion.move(m.source,frame,m.energy);
					m.angle=(path?.angle??0)+(g?.angle??0)*open;
					m.scale=(path?.scale??1)*(1+((g?.scale??1)-1)*open);
					m.opacity=path?.opacity??1;
					const z=(m.depth+(g?.z??0))*open*roomW+.055*m.energy+(path?.z??0);
					const forward=z*ca-x*sa;
					m.sx=x*ca+z*sa+(path?.x??0);
					m.sy=y*ce-forward*se+(path?.y??0);
					m.forward=forward*ce+y*se;
				}
				// Transparent paint must be composited back to front from
				// the current eye, including the return behind the work.
				layers.sort((a,b)=>Number(b.source<0)-Number(a.source<0) ||
					a.forward-b.forward || a.order-b.order);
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
					from.sx+=dx*pull; from.sy+=dy*pull;
					to.sx-=dx*pull; to.sy-=dy*pull;
					for(const [i,m] of [from,to].entries()){
						const d=Math.max(.65,1.-m.forward*.27);
						link.path[2*i]=m.sx/d;
						link.path[2*i+1]=-m.sy/d;
					}
					for(let i=0;i<3;i++) link.color[i]=from.color[i]*(1-u)+to.color[i]*u;
					link.progress=u;
					if(Math.hypot(dx,dy)>.04 && link.path.every((v,i)=>Math.abs(v)<.5*(i%2?vh:vw))) link.power=strength;
				}
				sky?.draw(background,time,width,height,light[0],link,reply,wakes,sa,se,accent);
				gl.useProgram(program);
				for(const m of layers){
					if(m.alpha<=0) continue;
					const glow=(m.source===solo||m.voices.includes(solo)?power:0)*.65+open*m.pulse*.35+m.glow;
					gl.bindTexture(gl.TEXTURE_2D,m.texture);
					gl.uniform4f(rect,m.sx,m.sy,m.w,m.h);
					gl.uniform4fv(part,m.part);
					gl.uniform4f(voice,m.forward,m.scale,m.angle,glow);
					gl.uniform1f(opacity,m.opacity);
					gl.bindVertexArray(m.vao);
					gl.uniform1i(solid,m.vao?1:0);
					if(m.vao){
						const peer=m===from?to:m===to?from:undefined;
						const share=peer?light[4]*open*(m===from?1-light[3]:light[3]):0;
						const response=responses?.get(m)??answers?.get(m);
						gl.uniform4f(borrowed,...(response?.color??peer?.color??ground),response?.gain??share);
						if(response) gl.uniform4f(touch,response.x,response.y,response.radius,response.wave);
						else gl.uniform4f(touch,0,0,0,0);
						gl.uniform4fv(finishInfo,m.finish,0,4);
						gl.uniform4fv(grain,m.finish,4,4);
						gl.uniform4fv(note,notes[m.index]??empty,0,4);
						gl.uniform2f(moment,light[0]*Math.PI*2,m===cast.get(light[5])?light[6]*open:0);
						gl.uniform1i(refraction,m===glass && open>0 && plate?.copy(width,height)?1:0);
						const amount=m.amount;
						const end=amount>0?m.end:null;
						gl.uniform2i(cut,end?.ring??-1,end?.cap??-1);
						if(end) gl.uniform3fv(tip,end.tip);
						gl.uniform2f(wash,m.fill?amount:0,m.round?1:0);
						if(m.fill) gl.uniform4fv(bounds,m.fill);
						gl.enable(gl.DEPTH_TEST);
						// Closed solids contribute the camera-facing shell once.
						// Blending rear triangles too leaves stripes on washes.
						gl.enable(gl.CULL_FACE);
						gl.uniform3f(pivot,(m.x-.5)*w,(m.y-.5)*h,0);
						gl.uniform4f(pigment,...m.color,m.alpha);
						if(m.indexed) gl.drawElements(gl.TRIANGLES,m.count,gl.UNSIGNED_INT,0);
						else gl.drawArrays(gl.TRIANGLES,0,m.count);
					}else{
						gl.disable(gl.DEPTH_TEST);
						gl.disable(gl.CULL_FACE);
						gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
					}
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
