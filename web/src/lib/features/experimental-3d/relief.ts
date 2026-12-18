// Each isolated SVG keeps its own local pivot and sits on a different plane.
// Project in short-edge units, then restore the painting's aspect ratio.
const vertex = `#version 300 es
precision highp float;
uniform vec4 rect, camera, voice;
uniform vec2 size, target;
out vec2 uv;
out float glow;
void main(){
	uv=vec2(gl_VertexID&1,gl_VertexID>>1);
	float depth=voice.x, energy=voice.y, direction=voice.z;
	glow=voice.w;
	vec2 local=(uv-.5)*rect.zw*size;
	float turn=energy*.23*sin(direction);
	local=mat2(cos(turn),sin(turn),-sin(turn),cos(turn))*local*(1.+energy*.22);
	vec2 p=(rect.xy-target)*size+local;
	p+=vec2(cos(direction)*.05,-.06+.025*sin(direction))*energy;
	float z=depth*camera.x+.115*energy;
	vec2 a=radians(camera.yz);
	float x=p.x*cos(a.x)+z*sin(a.x);
	float forward=z*cos(a.x)-p.x*sin(a.x);
	float y=p.y*cos(a.y)-forward*sin(a.y);
	float distanceToEye=max(.5,1.-(forward*cos(a.y)+p.y*sin(a.y))*.48);
	gl_Position=vec4(vec2(x,-y)*2./size*(1.+camera.w),0.,distanceToEye);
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
		const camera=loc('camera'), target=loc('target'), rect=loc('rect');
		const voice=loc('voice'), opacity=loc('opacity');
		gl.uniform2f(loc('size'),w/Math.min(w,h),h/Math.min(w,h));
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
		const centers=new Map<number,{x:number;y:number;n:number}>();
		const layers=sheets.map(({tile,source,x,y,w,h},i)=>{
			const c=centers.get(source) ?? {x:0,y:0,n:0};
			c.x+=x; c.y+=y; c.n++;
			centers.set(source,c);
			const texture=upload(tile);
			tile.width=tile.height=0;
			return {texture,source,x,y,w,h,index:sources.indexOf(source),
				depth:source<0?0:.20*((i+1)/sheets.length-.5),
				direction:(i+1)*2.39996};
		});
		if(gl.getError()!==gl.NO_ERROR) throw Error('texture');
		function center(source:number,axis:'x'|'y'){
			const c=source<0?null:centers.get(source);
			return c?Math.max(-.42,Math.min(.42,c[axis]/c.n-.5)):0;
		}
		return {
			draw(frame:number,quiet:boolean) {
				const data=pose(frame);
				const [open,yaw,pitch,zoom,solo,power,from,to,blend]=data;
				const density=Math.min(devicePixelRatio,2,2560/Math.max(1,canvas.clientWidth,canvas.clientHeight));
				const width=Math.round(canvas.clientWidth*density),height=Math.round(canvas.clientHeight*density);
				if(canvas.width!==width || canvas.height!==height){canvas.width=width; canvas.height=height;}
				gl.viewport(0,0,width,height);
				gl.clear(gl.COLOR_BUFFER_BIT);
				const focus=(axis:'x'|'y')=>.5+(quiet?0:zoom/(1+zoom))*
					(center(from,axis)*(1-blend)+center(to,axis)*blend);
				gl.uniform2f(target,focus('x'),focus('y'));
				if(quiet) gl.uniform4f(camera,0,0,0,0);
				else gl.uniform4f(camera,open,yaw,pitch,zoom);
				gl.uniform1f(opacity,1);
				for(const m of layers){
					const pulse=m.index<0?0:data[9+m.index];
					const energy=quiet?0:open*pulse;
					const glow=(m.source===solo?power:0)*.65+open*pulse*.35;
					gl.bindTexture(gl.TEXTURE_2D,m.texture);
					gl.uniform4f(rect,m.x,m.y,m.w,m.h);
					gl.uniform4f(voice,m.depth,energy,m.direction,quiet?glow*.25:glow);
					gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
				}
				// Fade through the unmodified original at the loop seam.
				if(open<1){
					gl.bindTexture(gl.TEXTURE_2D,flat);
					gl.uniform4f(rect,.5,.5,1,1);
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
