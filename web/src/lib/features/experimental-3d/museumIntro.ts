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
