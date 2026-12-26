// How a work is shown: as solids, as the space of its picture, or whichever suits it.
export const views=['auto','solid','space'] as const;
export type View=typeof views[number];

const key='inku.ddl3d.museum.view', MOST=200;
type Choice=[work:string,view:View];
let session:Choice[]|undefined;

function choices():Choice[] {
	if(session) return session;
	try {
		const saved:unknown=JSON.parse(localStorage.getItem(key) ?? '[]');
		return Array.isArray(saved)?saved.filter((c):c is Choice=>
			Array.isArray(c) && typeof c[0]==='string' && (c[1]==='solid' || c[1]==='space')):[];
	} catch {return [];}
}

/** What was chosen for this work. A work without an ID has nothing to remember by. */
export function readView(work:string|null|undefined):View {
	return choices().find(([id])=>id===work)?.[1] ?? 'auto';
}

/** Only works that differ from the automatic choice take a place, the latest last. */
export function setView(work:string|null|undefined,view:View){
	if(!work) return;
	const next=choices().filter(([id])=>id!==work);
	if(view!=='auto') next.push([work,view]);
	session=next.slice(-MOST);
	try {
		localStorage.setItem(key,JSON.stringify(session));
		session=undefined;
	} catch { /* Keep the selection for this session. */ }
}
