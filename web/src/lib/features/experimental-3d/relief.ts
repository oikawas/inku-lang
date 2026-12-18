// Each isolated SVG keeps its own local pivot and sits on a different plane.
// Centers orbit in world space. Turn the sheets partly toward the eye so
// their edges never all disappear at the two side views.
const vertex = `#version 300 es
precision highp float;
uniform vec4 rect, camera, voice;
uniform vec2 size, viewport;
out vec2 uv;
out float glow;
void main(){
	uv=vec2(gl_VertexID&1,gl_VertexID>>1);
	float depth=voice.x, energy=voice.y, direction=voice.z;
	glow=voice.w;
	vec2 local=(uv-.5)*rect.zw*size;
	float turn=energy*.23*sin(direction);
	local=mat2(cos(turn),sin(turn),-sin(turn),cos(turn))*local*(1.+energy*.22);
	vec2 a=radians(camera.yz);
	local*=1.-.28*abs(sin(a));
	vec2 p=rect.xy+local+vec2(cos(direction)*.05,-.06+.025*sin(direction))*energy;
	float distanceToEye=max(.65,1.-depth*.27);
	gl_Position=vec4(vec2(p.x,-p.y)*2./viewport,0.,distanceToEye);
}`;
const fragment = `#version 300 es
precision highp float;
uniform sampler2D paint;
uniform float opacity;
in vec2 uv;
in float glow;
out vec4 color;
void main(){
	vec4 ink=texture(paint,uv);
	float beam=uv.x+.32*(uv.y-.5)-.5;
	float light=glow*(.16+.32*exp(-beam*beam*24.));
	color=vec4(mix(ink.rgb,vec3(1.,.935,.79),light),ink.a*opacity);
}`;

type Sheet = {tile:HTMLCanvasElement; source:number; x:number; y:number; w:number; h:number};
type Motion = (sources:number[]) => (frame:number) => Float32Array;

export function relief(canvas: HTMLCanvasElement, original: HTMLImageElement,
	background:string, [w,h]:number[], sheets:Sheet[], prepare:Motion) {
	const gl=canvas.getContext('webgl2',{alpha:false,antialias:true});
	if (!gl) throw Error('WebGL2 unavailable');
	const program=gl.createProgram()!;
	const textures:WebGLTexture[]=[];
	function dispose(){
		for(const texture of textures) gl!.deleteTexture(texture);
		gl!.useProgram(null);
		gl!.deleteProgram(program);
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
		gl.enable(gl.BLEND);
		gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
		const paper=document.createElement('canvas').getContext('2d')!;
		paper.fillStyle=background;
		paper.fillRect(0,0,1,1);
		const [r,g,b]=paper.getImageData(0,0,1,1).data;
		gl.clearColor(r/255,g/255,b/255,1);
		const flat=upload(original);
		const sources=[...new Set(sheets.map(m=>m.source).filter(id=>id>=0))];
		const pose=prepare(sources);
		const layers=sheets.map(({tile,source,x,y,w,h},i)=>{
			const texture=upload(tile);
			tile.width=tile.height=0;
			return {texture,source,x,y,w,h,index:sources.indexOf(source),
				depth:source<0?0:.84*((i+.5)/sheets.length-.5),
				order:i, sx:0, sy:0, forward:0, energy:0,
				direction:(i+1)*2.39996};
		});
		if(gl.getError()!==gl.NO_ERROR) throw Error('texture');
		return {
			draw(frame:number,quiet:boolean) {
				const data=pose(frame);
				const [open,yaw,pitch,,solo,power]=data;
				const density=Math.min(devicePixelRatio,2,2560/Math.max(1,canvas.clientWidth,canvas.clientHeight));
				const width=Math.round(canvas.clientWidth*density),height=Math.round(canvas.clientHeight*density);
				if(!width || !height) return;
				if(canvas.width!==width || canvas.height!==height){canvas.width=width; canvas.height=height;}
				gl.viewport(0,0,width,height);
				gl.clear(gl.COLOR_BUFFER_BIT);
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
					const pulse=m.index<0?0:data[9+m.index];
					const glow=(m.source===solo?power:0)*.65+open*pulse*.35;
					gl.bindTexture(gl.TEXTURE_2D,m.texture);
					gl.uniform4f(rect,m.sx,m.sy,m.w,m.h);
					gl.uniform4f(voice,m.forward,m.energy,m.direction,quiet?glow*.25:glow);
					gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
				}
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
