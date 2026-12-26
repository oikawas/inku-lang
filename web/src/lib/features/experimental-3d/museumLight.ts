import type {RGB} from './museumColor';

type Mark={source:number;x:number;y:number;w:number;h:number;alpha:number;finish:Float32Array;voices?:number[];flat?:boolean};

// Resolve repeated voices before depth sorting. Camera motion must never
// switch the recipient or the refracting surface.
// Something shown flat cannot refract. A place speaks only for a voice that has
// no other mark.
export function composition<T extends Mark>(layers:T[],places:T[]=[]){
	const cast=new Map<number,T>();
	let glass:T|undefined, area=0, bias=0, rise=0;
	const mass=(m:T)=>m.w*m.h*m.alpha;
	for(const m of layers){
		if(m.source<0||!(mass(m)>0)) continue;
		const prev=cast.get(m.source);
		if(!prev||mass(prev)<mass(m)) cast.set(m.source,m);
		if(m.finish[0]===7 && !m.flat && (!glass||mass(glass)<mass(m))) glass=m;
		area+=mass(m); bias+=mass(m)*(m.x-.5); rise+=mass(m)*(.5-m.y);
	}
	// A mark that took over another voice answers for it.
	for(const m of layers) for(const id of m.voices??[]) if(!cast.has(id)) cast.set(id,m);
	const heard=new Set(cast.keys());
	for(const m of places){
		if(m.source<0 || heard.has(m.source) || !(mass(m)>0)) continue;
		const prev=cast.get(m.source);
		if(!prev||mass(prev)<mass(m)) cast.set(m.source,m);
	}
	const balance=(v:number)=>Math.max(-1,Math.min(1,3*v/(area||1)));
	const left=balance(bias), up=balance(rise);
	return {cast,glass,tilt(yaw:number,pitch:number){
		// No zoom or change to the azimuth. Both terms vanish at the seam.
		const side=Math.sin(yaw*Math.PI/180);
		return pitch+(left*4*side+up*3)*side*side;
	}};
}

export type Link={path:Float32Array;color:RGB;power:number;progress:number;bend:number;reunion:boolean};

// Separate texture unit. Only one copy per frame, immediately before the
// featured glass, after all more distant layers and before any foreground.
export function backplate(gl:WebGL2RenderingContext, fallback:WebGLTexture){
	let image:WebGLTexture|null=null, failed=false, width=0,height=0;
	function discard(){
		if(image) gl.deleteTexture(image);
		image=null;
	}
	function bind(texture:WebGLTexture){
		gl.activeTexture(gl.TEXTURE1);
		gl.bindTexture(gl.TEXTURE_2D,texture);
		gl.activeTexture(gl.TEXTURE0);
	}
	bind(fallback);
	return {dispose:discard,copy(w:number,h:number){
		if(failed || w*h>3840*2160) return false;
		gl.activeTexture(gl.TEXTURE1);
		if(width!==w || height!==h){
			discard();
			image=gl.createTexture();
			if(image){
				gl.bindTexture(gl.TEXTURE_2D,image);
				gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
				for(const axis of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T])
					gl.texParameteri(gl.TEXTURE_2D,axis,gl.CLAMP_TO_EDGE);
				gl.texStorage2D(gl.TEXTURE_2D,1,gl.RGB8,w,h);
				width=w; height=h;
			}
		}
		if(image) gl.copyTexSubImage2D(gl.TEXTURE_2D,0,0,0,0,0,w,h);
		gl.activeTexture(gl.TEXTURE0);
		if(!image || gl.getError()!==gl.NO_ERROR){
			discard(); failed=true; bind(fallback);
		}
		return !failed;
	}};
}

/** Sound spreading from where it arrives, drawn the same way on the ground, on
 * the painting and across the marks it passes: thin rings, evenly spaced, that
 * leave the centre at one speed. `q` is measured from the centre in short sides
 * of the screen, `flatten` lays the rings on a surface seen at an angle, and
 * `pixel` is the size of one. No ring is thinner or brighter on any side. */
export const soundRings=`
float soundRings(vec2 q,float flatten,float age,float pixel){
	vec2 s=vec2(q.x,q.y*flatten);
	float r=length(s);
	// Distances are taken across the line as it is seen, so its width is even.
	float slope=length(vec2(s.x,s.y*flatten))/max(r,1e-5);
	float width=max(.0022,.8*pixel), sum=0.;
	for(int i=0;i<3;i++){
		float ring=.6*age-.06*float(i);
		if(ring<=0.) break;
		float line=1.-smoothstep(width-.6*pixel,width+.6*pixel,abs(r-ring)/max(slope,1e-5));
		sum+=line*smoothstep(0.,.05,ring)*(1.-.5*ring/.6);
	}
	return sum;
}
// A ring brightens dark ground, and is drawn into bright ground where light
// would not show.
vec3 ringed(vec3 c,vec3 light,float rings,float bright){
	float e=min(1.,2.*rings);
	return mix(mix(c,light,.25*e)+.3*light*e,mix(c,light*.5,.45*e),bright);
}`;

export const illumination=`${soundRings}
uniform sampler2D behind;
uniform vec4 finishInfo, grain, note, borrowed;
uniform vec4 wake;
uniform vec3 touch;
uniform vec2 screen;
uniform vec3 air;
uniform vec2 moment;
uniform bool refractScene;

// The rings that leave this mark, as they cross it.
float ringsAt(vec2 pos){
	return wake.w>0.?wake.w*soundRings(pos-wake.xy,1.,wake.z,1./min(screen.x,screen.y)):0.;
}
float speck(vec2 p){
	vec3 a=fract(vec3(p.xyx)*vec3(.1031,.11369,.13787));
	a+=dot(a,a.yzx+19.19);
	return fract((a.x+a.y)*a.z);
}

vec4 illuminate(vec3 body,vec3 base,vec3 normal,float rim){
	// Metered in the mark's own coordinates; no UV change at the back.
	float kind=finishInfo.x, rough=finishInfo.y, metal=finishInfo.z;
	float octave=note.x, strike=note.y, tail=note.z, age=note.w;
	float dusk=moment.x, crystal=moment.y;
	vec2 q=brush.xy+vec2(.19,-.24)*brush.z;
	float ca=cos(grain.y),sa=sin(grain.y);
	vec2 uv=mat2(ca,sa,-sa,ca)*q*grain.z;
	float detail=1.-smoothstep(.45,1.6,max(fwidth(uv.x),fwidth(uv.y)));
	float fleck=speck(floor(uv*1.7));
	float groove=sin(uv.y*3.14159),crossing=sin(uv.x*3.14159);
	float ridge=sin(uv.y*1.55+sin(uv.x*.63)+.56*sin(uv.y*3.));
	float tooth=grain.x==1.?2.*fleck-1.:grain.x==2.?groove:grain.x==3.?.5*(groove+crossing):
		grain.x==4.?ridge:grain.x==5.?sin(uv.x*.5+groove):0.;
	if(kind==2. || kind==4.) tooth+=fleck-.5;
	if(kind==8.) tooth+=ridge;
	if(kind==10.) tooth+=groove*.7;
	tooth*=grain.w*detail;
	vec3 n=normalize(normal+vec3(.055,-.095,.001)*tooth);
	float facet=speck(floor(q*12.+.3*sin(q.yx*18.)))-.5;
	float mineral=max(kind==9.?1.:0.,crystal);
	n=normalize(n+vec3(.21,-.32,0.)*mineral*facet*detail);
	float radius=length(n.xy);
	float wave=sin(29.*radius-10.*age+3.*brush.z);
	vec3 key=normalize(vec3(-.58+.29*sin(dusk)+strike*(.16+.3*octave),-.62+.16*cos(dusk),1.));
	float shine=pow(max(0.,dot(n,normalize(key+vec3(0.,0.,1.)))),mix(135.,5.,rough));
	vec3 r=reflect(vec3(0.,0.,-1.),n);
	float ribbon=exp(-abs(r.x+.43*r.y-.4*sin(dusk)-.32*strike)*mix(22.,5.,rough));
	vec3 pearl=mix(vec3(1.,.92,.77),vec3(.74,.88,1.),octave);
	vec3 reflected=mix(air,pearl,.23+.21*r.y+.4*ribbon);
	vec3 c=body*(1.+tooth*.082-.07*rough);
	c=mix(c,reflected*(.4+.7*base),metal*(.26+.23*rim));
	c+=pearl*shine*(1.-rough)*(.42+.22*strike);
	c+=reflected*ribbon*(.055+.32*metal)*(1.-rough);
	if(kind==1.) c+=pearl*pow(ribbon,3.)*(.24+.28*strike);
	if(kind==2.) c+=vec3(.17,.18,.21)*fleck*detail*(.2+strike);
	if(kind==3.) c+=pearl*.16*pow(shine,3.);
	if(kind==4.) c+=vec3(1.,.94,.84)*(.06+.23*step(.91,fleck)*detail*tail);
	if(kind==5.) c+=vec3(1.,.61,.28)*(.08+.27*tail)*(.24+radius*radius);
	if(kind==6.) c+=pearl*.11*(1.-radius)*(.5+tail);
	if(kind==7.){
		float caustic=pow(.5+.5*wave,5.);
		c+=pearl*(.24*rim+.17*caustic*strike+.06*radius);
		if(refractScene){
			vec2 dims=vec2(textureSize(behind,0));
			vec2 pos=gl_FragCoord.xy/dims;
			vec2 border=min(pos,1.-pos);
			float safe=smoothstep(.0,.065,min(border.x,border.y));
			vec2 delta=n.xy*(.034+.009*strike*wave)*safe*min(dims.x,dims.y)/dims;
			vec3 through=textureLod(behind,pos-delta,0.).rgb;
			c=mix(c,through*(.55+.45*base),.35*safe*(1.-rim));
		}
	}
	if(kind==8.) c+=pearl*.13*max(0.,ridge)*detail*(shine+strike);
	if(kind==9.) c+=pearl*.21*max(0.,facet)*detail*(1.+strike);
	if(kind==10.) c+=vec3(.35,.15,.06)*(.3+.5*groove*detail)*(.4+tail);
	if(kind==11.) c+=mix(base,pearl,.35)*(.1+tail*(.26+.12*wave));
	if(touch.z>0.){
		vec2 pos=(gl_FragCoord.xy-.5*screen)/min(screen.x,screen.y);
		float dist=length(pos-touch.xy)/touch.z;
		float halo=exp(-dist*dist*mix(1.35,4.,metal));
		vec3 tint=mix(borrowed.rgb,vec3(1.,.93,.77),.12);
		float light=borrowed.a*halo*(.74-.23*rough)+.6*ringsAt(pos);
		c=mix(c,tint*(1.+.33*metal),light*.83)+light*(.17+.15*rim);
	}else c+=borrowed.rgb*borrowed.a*(.16+.5*radius);
	c+=crystal*pearl*(.12+.23*rim+.27*detail*step(.94,fleck));
	float transmission=finishInfo.w+.25*crystal;
	return vec4(c,1.-transmission*(1.-rim)*.84);
}`;
