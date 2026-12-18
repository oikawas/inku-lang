export type MovieOptions = {
	aspect:'wide'|'tall'|'square';
	high:boolean;
	duration:0|30|60;
	loop:boolean;
	music:boolean;
	words:boolean;
	logo:'off'|'mono'|'color';
	corner:'tl'|'tr'|'bl'|'br';
};
export const rate=48000;
export function moviePlan(options:MovieOptions,cycle:number){
	if(!Number.isSafeInteger(cycle) || cycle<=0) throw Error('invalid cycle');
	const {high,aspect,loop,duration,music}=options;
	const short=high?2160:1080, long=high?3840:1920;
	const width=aspect==='wide'?long:short, height=aspect==='tall'?long:short;
	const fps=high?60:30, step=rate/fps;
	const samples=loop||!duration?cycle:Math.min(cycle,duration*rate);
	const videoRate=high?60e6:12e6, audioRate=high?320000:256000;
	const bytes=Math.ceil((videoRate+(music?audioRate:0))*samples/rate/8);
	return {width,height,fps,step,samples,videoRate,audioRate,bytes};
}

export function exposure(sample:number,total:number,loop:boolean){
	if(loop) return 1;
	const x=Math.max(0,Math.min(1,sample/(rate*.65),(total-sample)/(rate*1.35)));
	return x*x*(3-2*x);
}

// Same row, column, color and spacing as share_card.rs. Checked against
// the original table in the unit suite.
export const tiles:[number,number,string][]=[
	[0,2,'#888888'],[1,1,'#888888'],[1,2,'#555555'],[1,3,'#888888'],
	[2,0,'#111111'],[2,1,'#111111'],[2,2,'#888888'],[2,3,'#2c3e91'],[2,4,'#2c3e91'],
	[3,1,'#111111'],[3,2,'#a2342a'],[3,3,'#2f6b3a'],[3,4,'#2c3e91'],
	[4,2,'#111111'],[4,3,'#2c3e91']
];
export function logoBox(w:number,h:number,corner:MovieOptions['corner']){
	const short=Math.min(w,h), side=Math.round(short*.078), gap=Math.round(short*.033);
	return {x:corner[1]==='l'?gap:w-gap-side,y:corner[0]==='t'?gap:h-gap-side,side};
}
export function logo(ctx:CanvasRenderingContext2D,options:MovieOptions){
	if(options.logo==='off') return;
	const {x,y,side}=logoBox(ctx.canvas.width,ctx.canvas.height,options.corner);
	const cell=side*.76/5.88;
	ctx.fillStyle='rgba(255,253,247,.9)';
	ctx.beginPath();
	ctx.roundRect(x,y,side,side,side*.14);
	ctx.fill();
	for(const [r,c,color] of tiles){
		ctx.fillStyle=options.logo==='color'?color:'#171717';
		ctx.fillRect(x+side*.12+c*cell*1.22,y+side*.12+r*cell*1.22,cell,cell);
	}
}

export function titlePlate(w:number,h:number,title:string,description:string){
	const canvas=document.createElement('canvas');
	canvas.width=w; canvas.height=h;
	const ctx=canvas.getContext('2d')!;
	const shade=ctx.createRadialGradient(w/2,h/2,0,w/2,h/2,Math.hypot(w,h)/2);
	shade.addColorStop(0,'#090911d9'); shade.addColorStop(.62,'#090911a8'); shade.addColorStop(1,'#09091144');
	ctx.fillStyle=shade;
	ctx.fillRect(0,0,w,h);
	ctx.textAlign='center';
	ctx.textBaseline='middle';
	ctx.fillStyle='#fff9ec';
	ctx.shadowColor='#040409';
	ctx.shadowBlur=10;
	const unit=Math.min(w,h);
	const font=(size:number)=>size+'px "Hiragino Mincho ProN","Yu Mincho",serif';
	function lines(text:string,size:number){
		ctx.font=font(size);
		const out:string[]=[];
		for(const paragraph of text.trim().split('\n')){
			let line='',width=0;
			for(const {segment} of new Intl.Segmenter().segment(paragraph)){
				const next=ctx.measureText(segment).width;
				if(width+next>w*.8){out.push(line);line='';width=0;}
				line+=segment; width+=next;
			}
			out.push(line);
		}
		return text.trim()?out:[];
	}
	let size=unit*.069;
	for(;;size*=.9){
		const head=lines(title,size), body=lines(description,size*.44);
		const gap=head.length && body.length?size:0;
		const height=head.length*size*1.38+gap+body.length*size*.78;
		if(height>h*.72 && size>unit*.021) continue;
		let top=(h-height)/2;
		function write(rows:string[],px:number,line:number){
			ctx.font=font(px);
			for(const row of rows){
				ctx.fillText(row,w/2,top+line/2,w*.82);
				top+=line;
			}
		}
		if(height>h*.72) throw Error('words');
		write(head,size,size*1.38);
		if(gap){
			ctx.fillStyle='#ffe6b6'; ctx.fillRect(w/2-size,top+gap/2,size*2,unit*.001);
			ctx.fillStyle='#fff9ec'; top+=gap;
		}
		write(body,size*.44,size*.78);
		return canvas;
	}
}
