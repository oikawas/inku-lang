import { tilted, type Lean } from './museumBody';
import type { RGB } from './museumColor';
import type { Link } from './museumLight';

type Actor={
	x:number; y:number; w:number; h:number; alpha:number; color:RGB;
	sx:number; sy:number; forward:number; angle:number; scale:number; opacity:number;
	end:{continuous:boolean;tip:Float32Array}|null;
	rim?:Float32Array;
	/** Its own turn from the visitor, when it does not share the room's. */
	turn?:Turn; thin?:number; member?:unknown; lean?:Lean;
};
export type Turn={ca:number;sa:number;ce:number;se:number};
type View=Turn & {w:number;h:number;scale:number;vw:number;vh:number};
export type ResponseLight={color:RGB;gain:number;x:number;y:number;radius:number;wake?:Float32Array};

// Match the vertex shader, including local depth. The sky measures
// distances in short sides of the viewport, positive Y up.
function locate(m:Actor,v:View,point?:[number,number,number]){
	let x=0,y=0,z=0;
	if(point){
		const c=Math.cos(m.angle),s=Math.sin(m.angle);
		const a=point[0]-(m.x-.5)*v.w,b=-point[1]-(m.y-.5)*v.h;
		const pointAt=m.lean?tilted(a,b,point[2],m.lean):{x:a,y:b,z:point[2]};
		const dx=c*pointAt.x-s*pointAt.y,dy=s*pointAt.x+c*pointAt.y;
		const k=v.scale*m.scale,{ca,sa,ce,se}=m.turn??v,out=pointAt.z*(m.thin??1);
		const f=out*ca-dx*sa;
		x=k*(dx*ca+out*sa);
		y=k*(dy*ce-f*se);
		z=k*(f*ce+dy*se);
	}
	const d=Math.max(.65,1-(m.forward+z)*.27);
	return {px:(m.sx+x)/d,py:-(m.sy+y)/d,d};
}

// A hollow round has nothing to light at its centre.
function nearestRim(m:Actor,rim:Float32Array,v:View,x:number,y:number){
	let best={x:0,y:0},gap=Infinity;
	let a=locate(m,v,[rim[rim.length-2],rim[rim.length-1],0]);
	for(let i=0;i<rim.length;i+=2){
		const b=locate(m,v,[rim[i],rim[i+1],0]);
		const dx=b.px-a.px,dy=b.py-a.py;
		const u=Math.min(1,Math.max(0,((x-a.px)*dx+(y-a.py)*dy)/(dx*dx+dy*dy||1)));
		const at={x:a.px+u*dx,y:a.py+u*dy},far=Math.hypot(x-at.x,y-at.y);
		if(far<gap){gap=far;best=at;}
		a=b;
	}
	return best;
}

// The moving cap stands for an unbroken line, the centre for other marks.
export function project(m:Actor,v:View){
	const tip=m.end?.continuous?m.end.tip:null;
	const {px,py,d}=locate(m,v,tip?[tip[18],tip[19],tip[20]]:undefined);
	const radius=tip ? .055*m.scale : Math.min(.22,Math.max(.025,Math.min(m.w*v.w,m.h*v.h)*v.scale*m.scale*.52/d));
	const margin=Math.min(v.vw/2-Math.abs(px),v.vh/2-Math.abs(py));
	return {m,px,py,d,radius,tip:!!tip,visible:smooth(margin/.085)*smooth(m.alpha*4)*m.opacity,
		dx:0,dy:0,light:{color:[0,0,0] as RGB,gain:0,x:0,y:0,radius} as ResponseLight};
}
type Point=ReturnType<typeof project>;
function smooth(x:number){x=Math.min(1,Math.max(0,x));return x*x*(3-2*x);}

function stain(p:Point,peer:Point,gain:number){
	if(gain<=0) return;
	const l=p.light;
	const f=gain/(l.gain+gain);
	for(let i=0;i<3;i++) l.color[i]+=(peer.m.color[i]-l.color[i])*f;
	const dx=peer.px-p.px,dy=peer.py-p.py;
	// A hollow round keeps the direction of its peer until the marks settle.
	const offset=p.tip?0:p.m.rim?1:.62*p.radius/Math.max(.001,Math.hypot(dx,dy));
	l.x+=(dx*offset-l.x)*f; l.y+=(dy*offset-l.y)*f;
	l.gain+=gain;
}

export function interact(data:Float32Array,cast:Map<number,Actor>,v:View,link:Link,open:number,wakes?:Float32Array,secondary=false){
	const responses=new Map<Actor,ResponseLight>();
	// One mark may answer for two voices. It moves and lights up once.
	const known=new Map<Actor,Point>();
	const points=Array.from(data.subarray(0,data[7]),id=>{
		const m=cast.get(id);
		if(!m) return;
		const point=known.get(m)??project(m,v);
		known.set(m,point);
		return point;
	});
	let group=data[4]*open;
	let flight:[Point,Point]|undefined;
	for(let i=1;i<points.length;i++){
		const a=points[i-1], b=points[i];
		if(!a||!b){group=0;continue;}
		const k=8+5*(i-1),u=data[k], affinity=data[k+4];
		const x=b.px-a.px,y=b.py-a.py,d=Math.hypot(x,y);
		const visibility=a.visible*b.visible*smooth((d-.035)/.08);
		group=Math.min(group,visibility);
		if(!visibility) continue;
		const strength=visibility*open;
		const power=data[k+1]*strength, contact=data[k+2]*strength, reply=data[k+3]*strength;
		const preview=i===1?data[5]*strength:0;
		const pull=(.006+.025*affinity)*(power*.65+contact*.35);
		const side=.018*power*Math.sin(Math.PI*u)*(i%2?1:-1);
		const dx=(x*pull-y*side)/d,dy=(y*pull+x*side)/d;
		a.dx+=dx; a.dy+=dy; b.dx-=dx; b.dy-=dy;
		stain(a,b,reply+.38*preview);
		stain(b,a,contact+.38*preview);
		// The rings start when the light arrives.
		if(wakes && contact>0 && u>1){
			const offset=secondary?12:4*(i-1);
			wakes.set([b.px,b.py,u-1,contact],offset);
			b.light.wake=wakes.subarray(offset,offset+4);
		}
		if(power>0){
			flight=[a,b];link.power=power;link.progress=u;
			link.reunion=i===1 && !!data[6];
			link.bend=(i%2?1:-1)*(secondary?-.75:1)*Math.min(.105,d*.23);
			for(let j=0;j<3;j++) link.color[j]=a.m.color[j]*(1-u)+b.m.color[j]*u;
		}
	}
	// Draw the cast toward a shallow arc only once, without changing depth.
	for(const [i,p] of points.entries()){
		if(!p || !known.delete(p.m)) continue;
		if(group>0){
			const u=i/(points.length-1)-.5;
			p.dx+=group*(.66*u-p.px)*.09;
			p.dy+=group*(.16-1.1*u*u-p.py)*.09;
		}
		const scale=p.m.member?0:Math.min(1,.037/Math.max(.001,Math.hypot(p.dx,p.dy)));
		const dx=p.dx*scale,dy=p.dy*scale;
		p.m.sx+=dx*p.d; p.m.sy-=dy*p.d;
		p.px+=dx;p.py+=dy;
		if(p.light.gain>0){
			p.light.gain=Math.min(1,p.light.gain);
			p.light.x+=p.px;p.light.y+=p.py;
			if(p.m.rim) Object.assign(p.light,nearestRim(p.m,p.m.rim,v,p.light.x,p.light.y));
			responses.set(p.m,p.light);
		}
	}
	if(flight){
		const [a,b]=flight;
		link.path.set([a.px,a.py,b.px,b.py]);
	}
	return responses;
}
