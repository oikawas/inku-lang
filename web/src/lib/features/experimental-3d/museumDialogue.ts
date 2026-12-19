import type { RGB } from './museumColor';
import type { Link } from './museumLight';

type Actor={
	x:number; y:number; w:number; h:number; alpha:number; color:RGB;
	sx:number; sy:number; forward:number; direction:number; energy:number;
	end:{continuous:boolean;tip:Float32Array}|null;
};
type View={w:number;h:number;scale:number;ca:number;sa:number;ce:number;se:number;vw:number;vh:number};
export type ResponseLight={color:RGB;gain:number;x:number;y:number;radius:number;wave:number};

// Match the vertex shader, including local depth and the moving cap. The
// sky measures distances in short sides of the viewport, positive Y up.
export function project(m:Actor,v:View){
	const tip=m.end?.continuous?m.end.tip:null;
	let x=0,y=0,z=0;
	if(tip){
		const angle=m.energy*.23*Math.sin(m.direction);
		const c=Math.cos(angle),s=Math.sin(angle);
		const a=tip[18]-(m.x-.5)*v.w,b=-tip[19]-(m.y-.5)*v.h;
		const dx=c*a-s*b,dy=s*a+c*b;
		const k=v.scale*(1+m.energy*.22);
		const f=tip[20]*v.ca-dx*v.sa;
		x=k*(dx*v.ca+tip[20]*v.sa);
		y=k*(dy*v.ce-f*v.se);
		z=k*(f*v.ce+dy*v.se);
	}
	const d=Math.max(.65,1-(m.forward+z)*.27);
	const px=(m.sx+x+Math.cos(m.direction)*.05*m.energy)/d;
	const py=-(m.sy+y+(-.06+.025*Math.sin(m.direction))*m.energy)/d;
	const radius=tip ? .055 : Math.min(.22,Math.max(.025,Math.min(m.w*v.w,m.h*v.h)*v.scale*.52/d));
	const margin=Math.min(v.vw/2-Math.abs(px),v.vh/2-Math.abs(py));
	return {m,px,py,d,radius,tip:!!tip,visible:smooth(margin/.085)*smooth(m.alpha*4),
		dx:0,dy:0,light:{color:[0,0,0] as RGB,gain:0,x:0,y:0,radius,wave:0}};
}
type Point=ReturnType<typeof project>;
function smooth(x:number){x=Math.min(1,Math.max(0,x));return x*x*(3-2*x);}

function stain(p:Point,peer:Point,gain:number,wave:number){
	if(gain<=0) return;
	const l=p.light;
	const f=gain/(l.gain+gain);
	for(let i=0;i<3;i++) l.color[i]+=(peer.m.color[i]-l.color[i])*f;
	const dx=peer.px-p.px,dy=peer.py-p.py;
	const offset=p.tip?0:.62*p.radius/Math.max(.001,Math.hypot(dx,dy));
	l.x+=(dx*offset-l.x)*f; l.y+=(dy*offset-l.y)*f;
	l.gain+=gain;
	l.wave+=(wave-l.wave)*f;
}

export function interact(data:Float32Array,cast:Map<number,Actor>,v:View,link:Link,open:number,wakes?:Float32Array,secondary=false){
	const responses=new Map<Actor,ResponseLight>();
	const points=Array.from(data.subarray(0,data[7]),id=>{
		const m=cast.get(id);
		return m && project(m,v);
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
		stain(a,b,reply+.38*preview,0);
		stain(b,a,contact+.38*preview,Math.max(0,u-1));
		if(wakes && contact>0){
			const offset=secondary?12:4*(i-1);
			wakes.set([b.px,b.py,Math.max(0,u-1),contact],offset);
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
		if(!p) continue;
		if(group>0){
			const u=i/(points.length-1)-.5;
			p.dx+=group*(.66*u-p.px)*.09;
			p.dy+=group*(.16-1.1*u*u-p.py)*.09;
		}
		const scale=Math.min(1,.037/Math.max(.001,Math.hypot(p.dx,p.dy)));
		const dx=p.dx*scale,dy=p.dy*scale;
		p.m.sx+=dx*p.d; p.m.sy-=dy*p.d;
		p.px+=dx;p.py+=dy;
		if(p.light.gain>0){
			p.light.gain=Math.min(1,p.light.gain);
			p.light.x+=p.px;p.light.y+=p.py;
			responses.set(p.m,p.light);
		}
	}
	if(flight){
		const [a,b]=flight;
		link.path.set([a.px,a.py,b.px,b.py]);
	}
	return responses;
}
