import type { RGB } from './museumColor';
import type { Link } from './museumLight';

export const skies = ['auto','water','mist','stars','silk','leaves','plain'] as const;
export type Sky = typeof skies[number];
export function readSky(value:string|null):Sky {
	return skies.find(s=>s===value) ?? 'auto';
}

const key='inku.ddl3d.museum.background';
let session:Sky|undefined;
export function readBackdrop():Sky {
	if(session) return session;
	try {return readSky(localStorage.getItem(key));}
	catch {return 'auto';}
}
export function setBackdrop(value:Sky){
	session=value;
	try {
		localStorage.setItem(key,value);
		session=undefined;
	} catch { /* Keep the selection for this session. */ }
}

export function skyTone([r,g,b]:RGB) {
	return Math.min(1,Math.max(0,(.2126*r+.7152*g+.0722*b-.12)/.7));
}

export function skyChoice(choice:Sky, tone:number) {
	if(choice!=='auto') return choice;
	return tone>.68?'mist':tone<.32?'stars':'water';
}

// Use an integral number of periods per performance. Seeking, pausing and
// wrapping the audio clock leave the scenery in exactly the same position.
export function skyPhase(frame:number,length:number,rate:number){
	if(length<=0) return 0;
	const periods=Math.max(1,Math.round(length/(rate*32)));
	return ((frame%length)*periods/length)%1;
}

const palette:Record<Sky,RGB>={
	auto:[.46,.62,.8],water:[.31,.72,.82],mist:[.69,.82,.94],
	stars:[.39,.43,.8],silk:[.95,.38,.22],leaves:[.47,.75,.35],plain:[0,0,0]
};
export function skyAir(choice:Sky,ground:RGB){
	return choice==='plain'?ground:palette[skyChoice(choice,skyTone(ground))];
}

const vertex = `#version 300 es
void main(){
	vec2 corner=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
	gl_Position=vec4(corner*2.-1.,0.,1.);
}`;

/** A thread of light between two marks, over any ground. */
export const threadLight = `
vec3 threadLight(vec3 c,vec2 p,vec4 path,vec4 beam,vec2 arc,float progress){
	if(beam.a>0.){
		vec2 v=path.zw-path.xy;
		float along=clamp(dot(p-path.xy,v)/max(.00001,dot(v,v)),0.,1.);
		vec2 crossway=vec2(-v.y,v.x)/max(.001,length(v));
		vec2 curve=path.xy+along*v+crossway*(4.*along*(1.-along)*arc.x);
		float d=length(p-curve);
		float front=exp(-12.*abs(progress-along));
		front+=arc.y*exp(-12.*abs(1.-progress-along));
		vec3 fire=mix(beam.rgb,vec3(1.,.94,.77),.42);
		float bright=smoothstep(.42,.88,dot(c,vec3(.2126,.7152,.0722)));
		vec3 ink=.58*beam.rgb+vec3(.045,.025,.09);
		float thread=exp(-d*410.)*(.52+.38*front)+.14*exp(-d*80.);
		c=mix(c,ink,clamp(bright*beam.a*thread,0.,1.));
		c+=fire*beam.a*(.23+front)*(.63*exp(-d*430.)+.26*exp(-d*72.))*(1.-bright);
		if(arc.x!=0.){
			vec2 bow=crossway*(4.*progress*(1.-progress)*arc.x);
			float bead=length(p-path.xy-progress*v-bow);
			if(arc.y>0.) bead=min(bead,length(p-path.zw+progress*v-bow));
			c=mix(c,ink,bright*beam.a*.86*exp(-bead*58.));
			c+=beam.a*(vec3(1.,.94,.76)*exp(-bead*220.)+fire*.36*exp(-bead*44.)*(1.-bright));
		}
	}
	return c;
}`;

const fragment = `#version 300 es
precision highp float;
uniform vec2 resolution, parallax;
uniform float accent;
uniform float phase, tone;
uniform float season,progress,progress2;
uniform vec4 path,beam,path2,beam2,wakes[4];
uniform vec2 arc,arc2;
uniform vec3 ground;
uniform int style;
out vec4 color;
const float tau=6.283185307;
float hash(vec2 p){
	vec3 v=fract(p.xyx*vec3(.1031,.1030,.0973));
	v+=dot(v,v.yzx+33.33);
	return fract((v.x+v.y)*v.z);
}
float noise(vec2 p){
	vec2 i=floor(p),f=fract(p);
	f=f*f*(3.-2.*f);
	return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
	           mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
}
float cloud(vec2 p){
	return .54*noise(p)+.27*noise(2.1*p+7.)+.13*noise(4.3*p)+.06*noise(8.7*p);
}
// Two offset banks crossfade while moving in the same direction.
float wind(vec2 p,float t){
	float a=fract(t),b=fract(t+.5);
	return mix(cloud(p-vec2(a*3.,0)),cloud(p-vec2(b*3.,0)),.5+.5*cos(tau*a));
}
vec3 water(vec2 p,float t){
	float y=p.y*9.;
	float swell=sin(y*2.+p.x*3.+t*2.)*.27+sin(p.x*7.-y-t)*.19;
	vec2 q=vec2(p.x*5.+.4*sin(t),y*2.+swell+.4*cos(t));
	float ripple=cloud(q+noise(q*.51)*1.5);
	float crest=sin(13.*y+9.*ripple+2.*swell+3.*t);
	float trail=exp(-13.*pow(abs(p.x-.23+.17*(ripple-.5)),2.));
	float fleck=smoothstep(.68,1.,crest)*smoothstep(.48,.86,ripple);
	vec3 deep=mix(vec3(.018,.09,.16),vec3(.38,.70,.74),tone);
	vec3 pale=mix(vec3(.09,.34,.41),vec3(.89,.94,.88),tone);
	vec3 lake=mix(deep,pale,clamp(.16+.53*ripple+.45*p.y+.10*crest,0.,1.));
	float caustic=pow(max(0.,cos(8.*q.x+7.*ripple+2.*t)*sin(3.*y+4.*ripple-t)),5.);
	return lake+vec3(.24,.64,.66)*caustic*.38+vec3(1.,.95,.77)*trail*(.13+fleck*.72);
}
vec3 mist(vec2 p,float t){
	float bank=wind(p*vec2(1.7,4.2)+vec2(0.,.3*sin(t)),phase);
	float veil=wind(p*vec2(3.,8.)+bank*1.6,phase*2.);
	vec3 blue=mix(vec3(.035,.065,.16),vec3(.48,.68,.85),tone);
	vec3 pearl=mix(vec3(.32,.34,.43),vec3(1.,.96,.87),tone);
	float air=clamp(.34-p.y+.56*smoothstep(.31,.80,bank*.6+veil*.4),0.,1.);
	float opening=smoothstep(.32,.7,bank)*(1.-smoothstep(.35,.65,veil));
	return mix(blue,pearl,air)+.08*smoothstep(.45,.75,veil)+vec3(.35,.21,.08)*opening;
}
float stars(vec2 p,float t,float count){
	vec2 cell=floor(p*count),f=fract(p*count);
	float h=hash(cell);
	vec2 delta=f-(.18+.64*vec2(hash(cell+11.),hash(cell-5.)));
	float d=length(delta);
	float a=.68+.32*sin(t*(3.+floor(h*6.))+h*197.);
	float core=1.-smoothstep(.004,.021+ .022*h,d);
	return step(.63,h)*a*(core+.19*exp(-d*18.));
}
vec3 night(vec2 p,float t){
	float dust=cloud(3.*p+vec2(0.,.06*cos(t)));
	float band=exp(-8.*pow(abs(p.y-.52*p.x+.35*(dust-.5)),2.));
	vec3 sky=mix(vec3(.012,.023,.08),vec3(.14,.20,.34),tone);
	sky+=vec3(.20,.19,.29)*dust*band*(1.+tone);
	float curtain=p.y-.17-.14*sin(p.x*4.+t)-.08*cos(7.*p.x-2.*t)-.21*(dust-.5);
	float rays=noise(vec2(p.x*48.+p.y*7.+sin(t),dust*2.));
	sky+=mix(vec3(.05,.65,.56),vec3(.48,.17,.60),dust)*
		exp(-abs(curtain)*(curtain>0.?6.:22.))*(.32+.52*rays)*(.65+.35*cos(t+3.*p.x));
	sky+=vec3(.68,.80,1.)*stars(p,t,30.)*.66;
	return sky+vec3(1.,.88,.69)*stars(p+2.,t,12.);
}
vec3 silk(vec2 p,float t){
	float x=p.x+.24*p.y+.14*sin(3.*p.y+t)+.06*sin(5.*p.x-2.*t);
	float folds=sin(17.*x+1.7*sin(6.*x+t)+.6*cos(4.*p.y-t));
	float glint=pow(max(0.,folds),9.)*(.38+.4*noise(p*5.));
	vec3 dye=mix(vec3(.17,.012,.045),vec3(.75,.26,.25),tone);
	vec3 coral=mix(vec3(.64,.09,.105),vec3(1.,.78,.62),tone);
	return mix(dye,coral,.47+.29*folds+.14*sin(7.*x-t))+
		vec3(.44,.29,.16)*glint+vec3(.24,.085,.07)*pow(max(0.,sin(8.*x-2.*t)),4.);
}
vec3 leaves(vec2 p,float t){
	vec2 q=p+vec2(.026*sin(t+4.*p.y),.018*cos(2.*t+p.x*7.));
	float shade=cloud(q*5.+2.*noise(q*2.));
	float shafts=noise(vec2((p.x-.37*p.y)*12.+.18*sin(t),.15*cos(t)));
	float spots=smoothstep(.51,.74,shade);
	vec3 moss=mix(vec3(.025,.115,.092),vec3(.35,.62,.46),tone);
	vec3 lime=mix(vec3(.26,.41,.18),vec3(.91,.94,.65),tone);
	return mix(moss,lime,.18+.42*shade+.25*spots)+
		vec3(.32,.31,.14)*shafts*shafts*(.75+p.y)+vec3(.25,.22,.05)*smoothstep(.63,.82,shade);
}
// A second plane moves past the distant sky. All animation clocks are
// integral turns, so neither a seek nor a loop needs accumulated state.
vec3 foreground(vec3 c,vec2 p,float t,float border){
	vec2 q=p+parallax;
	float light=.55+.38*border+.32*accent;
	if(style==1){
		// Narrow moving caustics at the intersections of two wave trains.
		vec2 uv=q*vec2(9.,19.);
		uv+=vec2(sin(uv.y*.7+t)+.6*cos(uv.x+2.*t),cos(uv.x*.8-t)+.7*sin(uv.y-2.*t));
		float net=abs(sin(uv.x*1.6+t)+cos(uv.y*1.3-t)+.35*sin(uv.x+uv.y+2.*t));
		float caustic=1.-smoothstep(.01,.15+fwidth(net),net);
		float shoal=smoothstep(.1,.86,noise(q*3.+vec2(cos(t),sin(t))*.42));
		c+=light*shoal*(vec3(.09,.29,.31)*caustic+vec3(.02,.065,.08)*exp(-net*3.));
	}else if(style==2){
		// Silhouettes separated by layers of drifting valley fog.
		for(int i=0;i<3;i++){
			float z=float(i);
			float x=p.x+parallax.x*(.3+.46*z);
			float ridge=.19-.17*z+.11*sin(4.*x+2.4*z)+.07*cos(9.*x+z)
				+.16*(noise(vec2(7.*x,17.*z))-.5)+.035*noise(vec2(33.*x,z));
			float d=ridge-q.y;
			float bank=smoothstep(-.012,.012,d)*exp(-max(d,0.)*5.);
			vec3 peak=mix(vec3(.035,.09,.19),vec3(.22,.39,.55),tone);
			c=mix(c,peak,bank*(.27+.12*z)*light);
			c+=vec3(.15,.12,.08)*exp(-abs(d+.023)*26.)*(.5+.5*sin(t+6.*x+z));
		}
	}else if(style==3){
		float g=cloud(q*4.+vec2(.14*sin(t),.09*cos(t)));
		float arc=q.y+.57*q.x-.19+.24*(g-.5);
		float dust=exp(-abs(arc)*7.)*smoothstep(.24,.76,g);
		c+=light*dust*mix(vec3(.1,.36,.52),vec3(.62,.22,.33),g);
		c+=vec3(.58,.75,1.)*stars(q+7.,t,56.)*dust;
		vec2 cell=floor(q*5.), f=fract(q*5.)-.5;
		float h=hash(cell+9.);
		f-=.46*(vec2(h,hash(cell-3.))-.5);
		float sparkle=exp(-length(f)*14.)*(.34+exp(-min(abs(f.x),abs(f.y))*140.));
		c+=vec3(.94,.86,.67)*step(.62,h)*sparkle*light*(.7+.3*cos(4.*t+31.*h));
	}else if(style==4){
		float u=q.x+.24*q.y+.14*sin(3.*q.y+t)+.06*sin(5.*q.x-2.*t);
		float seam=17.*u+1.7*sin(6.*u+t)+.6*cos(4.*q.y-t);
		float yarn=cos(19.*seam+sin(q.y*12.+t));
		float sheen=pow(max(0.,sin(seam+.47)),12.);
		float glint=.5+.5*cos(13.*u+8.*q.y-3.*t);
		c+=vec3(.52,.33,.12)*light*sheen*glint*(.65+.35*yarn);
		c*=1.-.25*pow(max(0.,-sin(seam)),3.);
	}else{
		vec2 flow=vec2(.18*sin(t),.18*cos(t));
		vec2 grid=q*vec2(5.,6.)+flow;
		vec2 cell=floor(grid), f=fract(grid)-.5;
		float h=hash(cell);
		float angle=h*11.+.6*sin(2.*t+h*17.);
		vec2 v=mat2(cos(angle),sin(angle),-sin(angle),cos(angle))*f;
		float blade=abs(v.y+.05*sin(v.x*7.))+.82*v.x*v.x;
		float leaf=1.-smoothstep(.075,.093,blade);
		float vein=exp(-abs(v.y+.05*sin(v.x*7.))*155.);
		c=mix(c,mix(vec3(.05,.23,.12),vec3(.83,.86,.28),h)+.14*vein,
			leaf*light*(.13+.46*border)*smoothstep(.24,.6,h));
		c+=vec3(.3,.24,.08)*light*exp(-24.*dot(f,f))*smoothstep(.62,.96,hash(cell+4.));
	}
	return c;
}
vec3 threadLight(vec3 c,vec2 p,vec4 path,vec4 beam,vec2 arc,float progress);
void main(){
	vec2 p=(gl_FragCoord.xy-.5*resolution)/min(resolution.x,resolution.y);
	float t=phase*tau;
	vec3 c;
	vec2 farPlane=p+parallax*.22;
	if(style==1) c=water(farPlane,t);
	else if(style==2) c=mist(farPlane,t);
	else if(style==3) c=night(farPlane,t);
	else if(style==4) c=silk(farPlane,t);
	else if(style==5) c=leaves(farPlane,t);
	else c=ground;
	vec2 edge=gl_FragCoord.xy/resolution-.5;
	if(style!=6){
		// Local rings expand after arrival. The same wave becomes glints
		// in water, a break in cloud, or a halo among the stars.
		float echo=0.;
		for(int i=0;i<4;i++){
			vec4 w=wakes[i];
			if(w.w<=0.) continue;
			vec2 q=p-w.xy;
			if(style==1) q.y*=1.75;
			float r=length(q), front=r-.08-.48*w.z;
			float ring=exp(-abs(front)*(style==1?55.:12.));
			float shimmer=.58+.42*sin(48.*r-12.*w.z+3.*sin(q.x*17.+t));
			echo+=w.w*ring*(.38+.62*shimmer);
		}
		vec3 lightColor=style==1?vec3(.40,.75,.82):style==3?vec3(.43,.57,1.):vec3(1.,.73,.37);
		c=(c-.45)*1.18+.45;
		c=mix(c,lightColor,.19*min(1.,echo))+.24*lightColor*min(1.,echo);
		float hour=season*tau;
		float sun=.5-.5*cos(hour);
		float ray=pow(max(0.,cos(11.*(p.x-.35*p.y)+sin(hour)*2.+.4*sin(t))),8.);
		vec3 amber=style==3?vec3(.08,.02,.12):style==5?vec3(.14,.10,.01):vec3(.17,.06,.01);
		c=c*mix(vec3(1.),vec3(.96,.86,.8),sun)+amber*sun*(.32+ray*(.58+p.y*.2));
		float border=smoothstep(.12,.59,length(edge));
		c=foreground(c,p,t,border);
		c*=1.-.58*dot(edge,edge);
		// Roll off bright highlights instead of clipping them to white.
		vec3 excess=max(c-.82,vec3(0.));
		c=min(c,vec3(.82))+.18*excess/(.18+excess);
	}
	c=threadLight(c,p,path,beam,arc,progress);
	color=vec4(threadLight(c,p,path2,beam2,arc2,progress2),1.);
}
${threadLight}`;

export function makeSky(gl:WebGL2RenderingContext,ground:RGB){
	const program=gl.createProgram();
	if(!program) return;
	for(const [kind,src] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment]] as const){
		const shader=gl.createShader(kind);
		if(!shader){gl.deleteProgram(program);return;}
		gl.shaderSource(shader,src);
		gl.compileShader(shader);
		gl.attachShader(program,shader);
		gl.deleteShader(shader);
	}
	gl.linkProgram(program);
	if(!gl.getProgramParameter(program,gl.LINK_STATUS)){gl.deleteProgram(program);return;}
	const loc=(name:string)=>gl.getUniformLocation(program,name);
	const resolution=loc('resolution'), phase=loc('phase'), style=loc('style'), light=loc('tone');
	const season=loc('season'),path=loc('path'),beam=loc('beam'),progress=loc('progress'),plain=loc('ground');
	const arc=loc('arc'), parallax=loc('parallax'), accent=loc('accent');
	const path2=loc('path2'),beam2=loc('beam2'),arc2=loc('arc2'),progress2=loc('progress2'),rings=loc('wakes[0]');
	return {
		draw(choice:Sky,time:number,width:number,height:number,cycle:number,link:Link,reply:Link,wakes:Float32Array,
			yawSine:number,pitchSine:number,energy:number,tone=skyTone(ground)){
			if(choice==='plain' && !link.power && !reply.power) return;
			gl.useProgram(program);
			gl.uniform3fv(plain,ground);
			gl.uniform1f(season,cycle);
			gl.uniform2f(parallax,.085*yawSine,.09*pitchSine);
			gl.uniform1f(accent,Math.min(1,energy));
			gl.uniform4fv(path,link.path);
			gl.uniform2f(arc,link.bend,Number(link.reunion));
			gl.uniform4f(beam,...link.color,link.power);
			gl.uniform1f(progress,link.progress);
			gl.uniform4fv(path2,reply.path);
			gl.uniform2f(arc2,reply.bend,Number(reply.reunion));
			gl.uniform4f(beam2,...reply.color,reply.power);
			gl.uniform1f(progress2,reply.progress);
			gl.uniform4fv(rings,wakes);
			gl.uniform2f(resolution,width,height);
			gl.uniform1f(phase,time);
			gl.uniform1f(light,tone);
			gl.uniform1i(style,skies.indexOf(skyChoice(choice,tone)));
			gl.drawArrays(gl.TRIANGLES,0,3);
		},
		dispose(){gl.deleteProgram(program);}
	};
}
