import { exhibitionGround, type RGB } from './museumColor';
import { makeSky, type Sky } from './museumSky';
import { paintBounds, strokeTip } from './museumBrush';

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
	float energy=voice.y, direction=voice.z;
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
		float angle=energy*.23*sin(direction);
		mat2 spin=mat2(cos(angle),sin(angle),-sin(angle),cos(angle));
		offset.xy=spin*offset.xy;
		local=orbit(offset)*(size.x/paper.x)*(1.+energy*.22);
		eyeNormal=orbit(vec3(spin*vec2(normal.x,-normal.y),normal.z));
	}else{
		brush=vec3(float(gl_VertexID&1),float(gl_VertexID>>1),0.);
		local=vec3((brush.xy-.5)*rect.zw*size,0.);
		eyeNormal=vec3(0.,0.,1.);
	}
	vec2 p=rect.xy+local.xy+vec2(cos(direction)*.05,-.06+.025*sin(direction))*energy;
	float depth=voice.x+local.z;
	float distanceToEye=max(.65,1.-depth*.27);
	gl_Position=vec4(vec2(p.x,-p.y)*2./viewport,-.23*depth,distanceToEye);
}`;
const fragment = `#version 300 es
precision highp float;
uniform sampler2D paint;
uniform vec4 pigment;
uniform bool solid;
uniform float opacity;
uniform vec2 wash;
in vec2 paintXY;
in vec3 brush, eyeNormal;
in float glow;
out vec4 color;
void main(){
	vec4 ink=texture(paint,brush.xy);
	if(!solid){
		color=vec4(ink.rgb/max(ink.a,.0001),ink.a*opacity);
		return;
	}
	// Fold grain into the side, gradually, through the object's depth.
	// Premultiplied mipmaps and the underlying pigment keep transparent
	// filter margins from drawing dark fringes or opening cracks.
	vec2 sideUV=.5+(brush.xy-.5)*.68+vec2(.21,-.23)*brush.z;
	vec4 side=texture(paint,sideUV);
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
	color=vec4(body,pigment.a*(1.-dry*(.84-.52*rim)));
}`;

export type Solid = {
	axis?:Float32Array; filled:boolean; primitive:string;
	positions:Float32Array; normals:Float32Array; indices:Uint32Array|null;
	color:string; opacity:number; layerZ:number;
};
type Sheet = {tile:HTMLCanvasElement; mesh:Solid|null; source:number; x:number; y:number; w:number; h:number};
type Motion = (sources:number[]) => (frame:number) => Float32Array;

export function relief(canvas: HTMLCanvasElement, original: HTMLImageElement,
	background:string, [w,h]:number[], sheets:Sheet[], prepare:Motion) {
	const gl=canvas.getContext('webgl2',{alpha:false,antialias:true});
	if (!gl) throw Error('WebGL2 unavailable');
	const program=gl.createProgram()!;
	let sky:ReturnType<typeof makeSky>;
	const textures:WebGLTexture[]=[];
	const buffers:WebGLBuffer[]=[];
	const arrays:WebGLVertexArrayObject[]=[];
	function dispose(){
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
		for(const [kind,src] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment]] as const){
			const shader=gl.createShader(kind)!;
			gl.shaderSource(shader,src);
			gl.compileShader(shader);
			gl.attachShader(program,shader);
			gl.deleteShader(shader);
		}
		gl.linkProgram(program);
		if(!gl.getProgramParameter(program,gl.LINK_STATUS)) throw Error('link');
		gl.useProgram(program);
		const loc=(key:string)=>gl.getUniformLocation(program,key);
		const camera=loc('camera'), viewport=loc('viewport'), rect=loc('rect');
		const voice=loc('voice'), opacity=loc('opacity');
		const size=loc('size');
		const pivot=loc('pivot'), solid=loc('solid'), pigment=loc('pigment');
		const cut=loc('cut'), tip=loc('tip[0]'), wash=loc('wash'), bounds=loc('bounds');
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
		const sources=[...new Set(sheets.map(m=>m.source).filter(id=>id>=0))];
		const pose=prepare(sources);
		const short=Math.min(w,h);
		const layers=sheets.map(({tile,source,x,y,w,h,mesh},i)=>{
			const texture=upload(tile);
			tile.width=tile.height=0;
			return {texture,source,x,y,w,h,index:sources.indexOf(source),
				stroke:mesh?strokeTip(mesh.positions,mesh.axis,mesh.indices):null,
				fill:mesh?.filled && !mesh.axis?paintBounds(mesh.positions):null,
				round:mesh?.primitive==='circle'||mesh?.primitive==='ellipse',
				depth:mesh?mesh.layerZ/short:0,
				vao:mesh?geometry(mesh):null, indexed:!!mesh?.indices,
				count:mesh?(mesh.indices?.length??mesh.positions.length/3):4,
				color:mesh?rgb(mesh.color):ground, alpha:mesh?.opacity??1,
				order:i, sx:0, sy:0, forward:0, energy:0,
				direction:(i+1)*2.39996};
		});
		if(gl.getError()!==gl.NO_ERROR) throw Error('texture');
		return {
			draw(frame:number,quiet:boolean,background:Sky,time:number,output?:readonly [number,number]) {
				const data=pose(frame);
				const [open,yaw,pitch,,solo,power]=data;
				const density=Math.min(devicePixelRatio,2,2560/Math.max(1,canvas.clientWidth,canvas.clientHeight));
				const [width,height]=output??[Math.round(canvas.clientWidth*density),Math.round(canvas.clientHeight*density)];
				if(!width || !height) return;
				if(canvas.width!==width || canvas.height!==height){canvas.width=width; canvas.height=height;}
				if(output && (gl.isContextLost() || gl.drawingBufferWidth!==width || gl.drawingBufferHeight!==height))
					throw Error('video surface unavailable');
				gl.viewport(0,0,width,height);
				gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
				sky?.draw(background,time,width,height);
				gl.useProgram(program);
				const span=Math.min(width,height), vw=width/span, vh=height/span;
				const fit=Math.min(vw/w,vh/h), sw=w*fit, sh=h*fit;
				gl.uniform2f(viewport,vw,vh);
				gl.uniform2f(size,sw,sh);
				const travel=quiet?0:open;
				const az=(quiet?0:yaw)*Math.PI/180, el=(quiet?0:pitch)*Math.PI/180;
				const ca=Math.cos(az), sa=Math.sin(az), ce=Math.cos(el), se=Math.sin(el);
				gl.uniform4f(camera,travel,quiet?0:yaw,quiet?0:pitch,0);
				// Expand the space between pivots across the room. A brush
				// mark retains its aspect even when the window is very wide.
				const roomW=sw+(vw-sw)*travel, roomH=sh+(vh-sh)*travel;
				for(const m of layers){
					m.energy=m.index<0?0:travel*data[9+m.index];
					const x=(m.x-.5)*roomW, y=(m.y-.5)*roomH;
					const z=m.depth*travel*roomW+.115*m.energy;
					const forward=z*ca-x*sa;
					m.sx=x*ca+z*sa;
					m.sy=y*ce-forward*se;
					m.forward=forward*ce+y*se;
				}
				// Transparent paint must be composited back to front from
				// the current eye, including the return behind the work.
				layers.sort((a,b)=>Number(b.source<0)-Number(a.source<0) ||
					a.forward-b.forward || a.order-b.order);
				gl.uniform1f(opacity,1);
				for(const m of layers){
					if(m.alpha<=0) continue;
					const pulse=m.index<0?0:data[9+m.index];
					const glow=(m.source===solo?power:0)*.65+open*pulse*.35;
					gl.bindTexture(gl.TEXTURE_2D,m.texture);
					gl.uniform4f(rect,m.sx,m.sy,m.w,m.h);
					gl.uniform4f(voice,m.forward,m.energy,m.direction,quiet?glow*.25:glow);
					gl.bindVertexArray(m.vao);
					gl.uniform1i(solid,m.vao?1:0);
					if(m.vao){
						const amount=m.index<0?0:travel*data[9+sources.length+m.index];
						const end=amount>0 && m.stroke?m.stroke(1-.86*amount):null;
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
					gl.uniform4f(voice,0,0,0,0);
					gl.uniform1f(opacity,1-open);
					gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
				}
			},
			dispose
		};
	} catch(error) {
		dispose();
		throw error;
	}
}
