export type RGB = [number,number,number];
export type Pigment = { rgb:RGB; opacity:number };

function luminance(rgb:RGB) {
	const linear = rgb.map(c=>c<=.04045?c/12.92:((c+.055)/1.055)**2.4);
	return .2126*linear[0]+.7152*linear[1]+.0722*linear[2];
}

// A mark gets one vote regardless of its triangle count or texture size.
// Prefer the original ground when it separates the prevailing pigments.
export function exhibitionGround(paper:RGB, pigments:Pigment[]):RGB {
	const visible=pigments.filter(p=>p.opacity>0);
	if(!visible.length) return paper;
	const choices:RGB[]=[paper,[.047,.055,.078],[.966,.945,.897],[.44,.46,.49]];
	let best=paper, score=-1;
	for(const bg of choices){
		const base=luminance(bg);
		let total=0;
		for(const {rgb,opacity} of visible){
			const lit=luminance(rgb.map((c,i)=>bg[i]+(c-bg[i])*opacity) as RGB);
			const contrast=(Math.max(lit,base)+.05)/(Math.min(lit,base)+.05);
			total+=Math.min(1,(contrast-1)/3)+.1*Math.log(contrast);
		}
		if(total>score){best=bg;score=total;}
	}
	return best;
}
