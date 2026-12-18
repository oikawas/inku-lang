// Paper coordinates run downwards, in units of the short edge.
// A continuous shallow mesh keeps the original ink, grain and negative space.
const common = `#version 300 es
precision highp float;
uniform sampler2D paint, reliefMap;
uniform vec4 camera;
uniform vec2 accent, size;
float activeInk(vec4 m) {
	float source = dot(round(m.rg * 255.), vec2(256.,1.)) - 1.;
	return m.a * (abs(source-accent.x)<.5 ? accent.y : 0.);
}
`;
const vertex = common + `
out vec2 uv;
uniform ivec2 grid;
float heightAt(vec2 p){
	vec4 m=textureLod(reliefMap,p,0.);
	return m.b*.072 + activeInk(m)*.012;
}
void main(){
	int i=gl_VertexID;
	uv=vec2(i%(grid.x+1),i/(grid.x+1))/vec2(grid);
	vec2 d=.003/size;
	float z=(heightAt(uv)*4.+heightAt(uv+d)+heightAt(uv-d)+
		heightAt(uv+vec2(d.x,-d.y))+heightAt(uv+vec2(-d.x,d.y)))*.125*camera.x;
	vec2 p=(uv-.5)*size;
	vec2 a=radians(camera.yz);
	float x=p.x*cos(a.x)+z*sin(a.x);
	float y=p.y*cos(a.y)-(z*cos(a.x)-p.x*sin(a.x))*sin(a.y);
	gl_Position=vec4(vec2(x,-y)*2./size*(1.+camera.w),-z,1.);
}`;
const fragment = common + `
in vec2 uv;
out vec4 color;
void main(){
	vec4 ink=texture(paint,uv);
	vec2 d=vec2(.0015,.002)/size;
	vec4 m=texture(reliefMap,uv);
	vec4 prior=texture(reliefMap,uv-d);
	vec4 next=texture(reliefMap,uv+d);
	float bevel=(next.b-prior.b)*.14;
	float shadow=max(0.,texture(reliefMap,uv-3.*d).b-m.b)*.19;
	float slant=uv.x+.32*(uv.y-.5)-.5-camera.y*.065;
	float glint=exp(-slant*slant*24.);
	float light=activeInk(m)*(.10+.12*glint+.4*abs(next.a-prior.a));
	vec3 warm=vec3(1.,.935,.79);
	vec3 c=ink.rgb*(1.+camera.x*(bevel-shadow));
	c+=light*warm*(1.-c);
	color=vec4(c,ink.a);
}`;

export function relief(canvas: HTMLCanvasElement, original: HTMLImageElement,
	mask: { map: Uint8Array; width: number; height: number }, pose: (frame:number)=>Float32Array) {
	const gl=canvas.getContext('webgl2',{alpha:false,antialias:true});
	if (!gl) throw Error('WebGL2 unavailable');
	const program=gl.createProgram()!;
	for(const [kind,src] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment]] as const){
		const shader=gl.createShader(kind)!;
		gl.shaderSource(shader,src);
		gl.compileShader(shader);
		if(!gl.getShaderParameter(shader,gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(shader) ?? 'shader');
		gl.attachShader(program,shader);
		gl.deleteShader(shader);
	}
	gl.linkProgram(program);
	if(!gl.getProgramParameter(program,gl.LINK_STATUS)) throw Error('link');
	gl.useProgram(program);
	const loc=(key:string)=>gl.getUniformLocation(program,key);
	const camera=loc('camera'), accent=loc('accent');
	const {width:w,height:h}=mask;
	const short=Math.min(w,h);
	gl.uniform2f(loc('size'),w/short,h/short);
	const textures=[gl.createTexture(),gl.createTexture()];
	for (let i=0;i<2;i++) {
		gl.activeTexture(gl.TEXTURE0+i);
		gl.bindTexture(gl.TEXTURE_2D,textures[i]);
		gl.uniform1i(loc(i?'reliefMap':'paint'),i);
		for(const axis of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D,axis,gl.CLAMP_TO_EDGE);
		// Never interpolate the two bytes of a source ID between marks.
		for(const filter of [gl.TEXTURE_MIN_FILTER,gl.TEXTURE_MAG_FILTER])
			gl.texParameteri(gl.TEXTURE_2D,filter,i?gl.NEAREST:gl.LINEAR);
		if(i) gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,w,h,0,gl.RGBA,gl.UNSIGNED_BYTE,mask.map);
		else gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,original);
	}
	const nx=Math.ceil(w/3),ny=Math.ceil(h/3);
	gl.uniform2i(loc('grid'),nx,ny);
	const indices=new Uint32Array(nx*ny*6);
	for(let y=0,k=0;y<ny;y++) for(let x=0;x<nx;x++){
		const a=y*(nx+1)+x,b=a+nx+1;
		indices.set([a,b,a+1,a+1,b,b+1],k);
		k+=6;
	}
	const triangles=gl.createBuffer();
	gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,triangles);
	gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,indices,gl.STATIC_DRAW);
	if(gl.getError()!==gl.NO_ERROR) throw Error('texture');
	return {
		draw(frame:number,quiet:boolean) {
			const [open,yaw,pitch,zoom,source,power]=pose(frame);
			const density=Math.min(devicePixelRatio,2,2560/Math.max(1,canvas.clientWidth,canvas.clientHeight));
			const width=Math.round(canvas.clientWidth*density),height=Math.round(canvas.clientHeight*density);
			if(canvas.width!==width || canvas.height!==height){canvas.width=width; canvas.height=height;}
			gl.viewport(0,0,width,height);
			gl.clearColor(.065,.065,.065,1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			if(quiet) gl.uniform4f(camera,0,0,0,0);
			else gl.uniform4f(camera,open,yaw,pitch,zoom);
			gl.uniform2f(accent,source,quiet?power*.25:power);
			gl.drawElements(gl.TRIANGLES,indices.length,gl.UNSIGNED_INT,0);
		},
		dispose(){
			for(const texture of textures) gl.deleteTexture(texture);
			gl.deleteBuffer(triangles);
			gl.deleteProgram(program);
		}
	};
}
