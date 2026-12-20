const key='inku.ddl3d.museum.intro';
let session:boolean|undefined;

export function readMuseumIntro(){
	if(session!==undefined) return session;
	try {return localStorage.getItem(key)!=='off';}
	catch {return true;}
}

export function setMuseumIntro(enabled:boolean){
	try {
		localStorage.setItem(key,enabled?'on':'off');
		session=undefined;
	} catch {session=enabled;}
}

const chamberKey='inku.ddl3d.museum.chamber.v1';
export type ExhibitionMusic='off'|'on'|'painting';
let selected:ExhibitionMusic|undefined;
// Preserve 'on' from the original chamber preview.
function choice(value:string|null):ExhibitionMusic{
	return value==='on' || value==='painting' ? value : 'off';
}
export function readMusic():ExhibitionMusic{
	if(selected!==undefined) return selected;
	try {return choice(localStorage.getItem(chamberKey));}
	catch {return 'off';}
}
export function setMusic(value:string){
	selected=choice(value);
	try {
		localStorage.setItem(chamberKey,selected);
		selected=undefined;
	} catch { /* use this session */ }
}
