// Intentionally owned by the bridge. Do not import the independent experiment.
export const PROTOCOL = 'inku.ddl3d.v1';

// The saved SVG may have been painted by an older renderer. Both the
// exhibition geometry and the music are performed again from the Score.
export function samePerformanceEngine(sceneVersion:unknown, musicVersion:unknown):boolean {
	const version = (value:unknown) => {
		if (typeof value === 'number' && Number.isSafeInteger(value) && value > 0) return String(value);
		return typeof value === 'string' && /^[1-9]\d*$/.test(value) ? value : null;
	};
	const scene = version(sceneVersion);
	return scene !== null && scene === version(musicVersion);
}
export type InitialView = { pixelWidth: number; pixelHeight: number; panX: number; panY: number; zoom: number };
export type ViewerCommand = { id: number; action: 'zoom' | 'reset'; value?: number };
export type ViewMode = 'glass' | 'solids';
export type LoadWork = {
	inputJson: string; locale: 'ja' | 'en'; theme: 'light' | 'dark';
	viewState?: ViewState; initialView?: InitialView; viewMode?: ViewMode;
};
export const VIEW_MODE_KEY = 'inku.ddl3d.viewMode';
export type ViewState = {
	position: [number, number, number]; target: [number, number, number]; zoom: number;
	projection: 'perspective' | 'orthographic'; depth: number; orthoHeight: number;
	layerSpacing?: number;
	background?: 'none' | 'support' | 'sky' | 'stars' | 'paint' | 'white' | 'black';
	referenceHeight?: number;
	displayZoom?: number;
	viewMode?: ViewMode;
	glass?: { angle: number; leaf: number; light: number; glassColor: 'none' | 'background' | 'layers'; frictionless: boolean };
	solids?: { frictionless: boolean; light: number; open: boolean };
};
function validSolids(value: unknown): boolean {
	if (!value || typeof value !== 'object') return false;
	const s = value as NonNullable<ViewState['solids']>;
	return typeof s.frictionless === 'boolean' && Number.isFinite(s.light) && s.light >= -1 && s.light <= 1 && typeof s.open === 'boolean';
}
function validGlass(value: unknown): boolean {
	if (!value || typeof value !== 'object') return false;
	const g = value as NonNullable<ViewState['glass']>;
	const within = (n: number, low: number, high: number) => Number.isFinite(n) && n >= low && n <= high;
	return within(g.angle, 0, 2) && within(g.leaf, 0, 1) && within(g.light, -1, 1)
		&& ['none', 'background', 'layers'].includes(g.glassColor) && typeof g.frictionless === 'boolean';
}
export function validViewState(value: unknown): value is ViewState {
	if (!value || typeof value !== 'object') return false;
	const v = value as ViewState;
	const vector = (a: number[]) => Array.isArray(a) && a.length === 3 && a.every(n => Number.isFinite(n) && Math.abs(n) < 10000);
	return vector(v.position) && vector(v.target) && Number.isFinite(v.zoom) && v.zoom >= 0.001 && v.zoom <= 1000
		&& (v.projection === 'perspective' || v.projection === 'orthographic') && v.depth >= 0.1 && v.depth <= 3
		&& (v.layerSpacing === undefined || (Number.isFinite(v.layerSpacing) && v.layerSpacing >= 0 && v.layerSpacing <= 3))
		&& (v.background === undefined || ['none', 'support', 'sky', 'stars', 'paint', 'white', 'black'].includes(v.background))
		&& (v.referenceHeight === undefined || (Number.isFinite(v.referenceHeight) && v.referenceHeight > 0 && v.referenceHeight < 1000))
		&& (v.displayZoom === undefined || (Number.isFinite(v.displayZoom) && v.displayZoom > 0 && v.displayZoom <= 10000))
		&& (v.viewMode === undefined || v.viewMode === 'glass' || v.viewMode === 'solids')
		&& (v.glass === undefined || validGlass(v.glass))
		&& (v.solids === undefined || validSolids(v.solids))
		&& Number.isFinite(v.orthoHeight) && v.orthoHeight > 0 && v.orthoHeight < 1000;
}
let previous: { inputJson: string; state: ViewState } | null = null;
export function remember(inputJson: string, state: ViewState) { previous = { inputJson, state }; }
export function recall(inputJson: string): ViewState | undefined { return previous?.inputJson === inputJson ? previous.state : undefined; }
