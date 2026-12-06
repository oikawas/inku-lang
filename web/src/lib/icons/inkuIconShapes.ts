// The shapes of every Inku icon, keyed by name (generated from the icon design data,
// 2026-12-06-r2 and describe-tab-v1; copied by a script, not typed). Each value is the inside
// of an <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"
// stroke-linecap="round" stroke-linejoin="round">. Static, trusted strings only.

export const INKU_ICON_SHAPES = {
	"tab-describe": "<path d=\"M3 2.5h7.5M3 5.5h5.5M3 8.5h3.5\" /><path d=\"M12.8 5.8l1.7 1.7-5.3 5.3-2.4.7.7-2.4Z\" />",
	"tab-image": "<rect x=\"2\" y=\"2.5\" width=\"12\" height=\"11\" rx=\"1.5\" /><path d=\"M2.5 11.5l3.3-3.3 2.5 2.5 2-2 3.2 2.8\" /><circle cx=\"5.5\" cy=\"5.8\" r=\"1\" fill=\"currentColor\" stroke=\"none\" />",
	"tab-batch": "<rect x=\"2\" y=\"2\" width=\"8.5\" height=\"9.5\" rx=\"1.3\" /><path d=\"M4.5 5.2h3.5M4.5 7.8h2.5\" /><path d=\"M10.5 4.5h2a1.2 1.2 0 0 1 1.2 1.2v7.1a1.2 1.2 0 0 1-1.2 1.2H6a1.2 1.2 0 0 1-1.2-1.2v-1.3\" />",
	"label-steps": "<path d=\"M2.5 4.8l1.3 1.3 2.4-2.6M8.5 5h5\" /><path d=\"M2.5 10.8l1.3 1.3 2.4-2.6M8.5 11h5\" />",
	"label-flow": "<path d=\"M2 5h4.5c2 0 1.5 6 3.5 6H14\" /><path d=\"M12 9l2 2-2 2\" />",
	"label-comp-form": "<rect x=\"2\" y=\"2.5\" width=\"12\" height=\"11\" rx=\"1.5\" /><path d=\"M2 6.5h12M7.5 6.5v7\" />",
	"label-main-law": "<path d=\"M8 2l1.4 3.6L13 7l-3.6 1.4L8 12l-1.4-3.6L3 7l3.6-1.4Z\" /><path d=\"M3 14h10\" />",
	"label-laws": "<path d=\"M3 13.5V2.5l10.5 11Z\" /><path d=\"M5.5 11V8l3 3Z\" />",
	"label-color-scheme": "<circle cx=\"6.2\" cy=\"8.5\" r=\"3.8\" /><circle cx=\"10.2\" cy=\"8.5\" r=\"3.8\" /><circle cx=\"8.2\" cy=\"5.2\" r=\"3.2\" opacity=\"0.65\" />",
	"label-reason": "<path d=\"M5.8 11.2c0-1.1-.8-1.8-1.4-2.6a4.2 4.2 0 1 1 7.2 0c-.6.8-1.4 1.5-1.4 2.6\" /><path d=\"M6 12.2h4M6.8 14.2h2.4\" />",
	"label-things": "<path d=\"M8 2l5.5 3v6L8 14l-5.5-3V5Z\" /><path d=\"M2.5 5L8 8l5.5-3M8 8v6\" />",
	"label-ddl": "<path d=\"M3.5 1.5h6L13 5v8.5a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1Z\" /><path d=\"M9.5 1.5V5H13\" /><path d=\"M6.2 8.2L4.8 9.6l1.4 1.4M9.8 8.2l1.4 1.4-1.4 1.4\" />",
	"btn-new": "<path d=\"M8 3v10M3 8h10\" />",
	"btn-change": "<path d=\"M2.5 5h1.9M7.6 5h5.9M2.5 11h6.4M12.1 11h1.4\" /><circle cx=\"6\" cy=\"5\" r=\"1.6\" /><circle cx=\"10.5\" cy=\"11\" r=\"1.6\" />",
	"btn-paint": "<path d=\"M3.5 3.5l8 4.5-8 4.5Z\" /><path d=\"M12.5 2c.2 1.1.6 1.5 1.7 1.7-1.1.2-1.5.6-1.7 1.7-.2-1.1-.6-1.5-1.7-1.7 1.1-.2 1.5-.6 1.7-1.7Z\" />",
	"btn-change-comp": "<path d=\"M2.5 4.5h3l5 7h3M11.5 9.5l2 2-2 2M2.5 11.5h3l5-7h3M11.5 2.5l2 2-2 2\" />",
	"btn-change-layout": "<path d=\"M8 2v12M2 8h12\" /><path d=\"M6 4l2-2 2 2M6 12l2 2 2-2M4 6L2 8l2 2M12 6l2 2-2 2\" />",
	"btn-ddl-new": "<path d=\"M8.5 1.5H3.5a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h7.5\" /><path d=\"M8.5 1.5V5H12v2.5\" /><path d=\"M11.5 9.5v4.5M9.2 11.75h4.5\" />",
	"btn-ddl-editor": "<path d=\"M5 4.5L1.8 8 5 11.5M11 4.5L14.2 8 11 11.5M9.2 3L6.8 13\" />",
	"btn-discard": "<path d=\"M5.5 4L2.5 7l3 3\" /><path d=\"M3 7h6.5a3.5 3.5 0 0 1 0 7H6.5\" />",
	"btn-replay-ddl": "<path d=\"M3 8a5 5 0 1 1 1.5 3.6\" /><path d=\"M3 4.5V8h3.5\" />",
	"canvas": "<rect x=\"3.2\" y=\"3.5\" width=\"9.6\" height=\"9\" rx=\"1.3\" /><path d=\"M5.5 7.2V5.8h1.4M10.5 8.8v1.4H9.1\" />",
	"drawing-model": "<path d=\"M8 3.5v9\" opacity=\"0.65\" /><path d=\"M8 4.2a1.8 1.8 0 0 0-3.2 1 1.75 1.75 0 0 0-.9 2.8 1.8 1.8 0 0 0 .9 2.9A1.75 1.75 0 0 0 8 11.8\" /><path d=\"M8 4.2a1.8 1.8 0 0 1 3.2 1 1.75 1.75 0 0 1 .9 2.8 1.8 1.8 0 0 1-.9 2.9A1.75 1.75 0 0 1 8 11.8\" /><path d=\"M5.8 8h.9M9.3 8h.9\" />",
	"color-catalog": "<path d=\"M8 3.5a4.5 4.5 0 1 0 0 9h.7a1.1 1.1 0 0 0 .8-1.8 1 1 0 0 1 .8-1.7h.9A1.3 1.3 0 0 0 12.5 7.7 4.4 4.4 0 0 0 8 3.5Z\" /><circle cx=\"5.9\" cy=\"7.4\" r=\"0.75\" fill=\"currentColor\" stroke=\"none\" /><circle cx=\"8\" cy=\"5.6\" r=\"0.75\" fill=\"currentColor\" stroke=\"none\" /><circle cx=\"10.1\" cy=\"6.8\" r=\"0.75\" fill=\"currentColor\" stroke=\"none\" />",
	"draw-route": "<path d=\"M8 3.5l3.3 3.7-1.6 4.1H6.3L4.7 7.2Z\" /><path d=\"M8 3.5v4\" /><circle cx=\"8\" cy=\"8.5\" r=\"0.85\" /><path d=\"M5.2 12.5h5.6\" />",
	"route-in-words": "<path d=\"M2 4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v5.5a2 2 0 0 1-2 2H6.5L3 14v-2.5H4A2 2 0 0 1 2 9.5Z\" /><path d=\"M4.8 7.6c1-1.9 2.3-1.9 3.2 0s2.2 1.8 3.2-.4\" />",
	"sketch": "<path d=\"M3.5 5.8V4.3a.8.8 0 0 1 .8-.8h1.5M12.5 5.8V4.3a.8.8 0 0 0-.8-.8h-1.5M3.5 10.2v1.5a.8.8 0 0 0 .8.8h1.5M12.5 10.2v1.5a.8.8 0 0 1-.8.8h-1.5\" /><path d=\"M4.8 8c.9-1.4 2-2.1 3.2-2.1s2.3.7 3.2 2.1c-.9 1.4-2 2.1-3.2 2.1S5.7 9.4 4.8 8Z\" /><circle cx=\"8\" cy=\"8\" r=\"0.95\" fill=\"currentColor\" stroke=\"none\" />",
	"composition": "<rect x=\"3.2\" y=\"3.5\" width=\"9.6\" height=\"9\" rx=\"1.3\" /><path d=\"M9.1 3.5v9M9.1 8.5h3.7\" opacity=\"0.6\" /><path d=\"M3.2 12.5A6.2 6.2 0 0 1 9.1 6.2a3.7 3.7 0 0 1 3.7 3.8 2.2 2.2 0 0 1-2.2 2.2\" />",
	"lift-stroke-limit": "<path d=\"M3.5 10.6c1.3-3.5 2.8-4.7 4.2-2.5s2.6 2.6 4.8-3.4\" /><circle cx=\"4.8\" cy=\"3.7\" r=\"0.9\" fill=\"currentColor\" stroke=\"none\" /><circle cx=\"11.7\" cy=\"10.7\" r=\"0.9\" fill=\"currentColor\" stroke=\"none\" /><circle cx=\"9.6\" cy=\"12.4\" r=\"0.8\" fill=\"currentColor\" stroke=\"none\" />",
	"svg-size": "<path d=\"M5.2 3.5h4l2.4 2.4v5.8a.8.8 0 0 1-.8.8H5.2a.8.8 0 0 1-.8-.8V4.3a.8.8 0 0 1 .8-.8Z\" /><path d=\"M9.2 3.5v2.4h2.4\" /><path d=\"M6.3 8.4h3.5M6.3 10.4h2.2\" />",
	"created": "<circle cx=\"8\" cy=\"8\" r=\"4.5\" /><path d=\"M8 5.5V8l2 1.2\" />",
	"route-with-plan": "<rect x=\"2.5\" y=\"2.5\" width=\"4.5\" height=\"4.5\" rx=\"1\" /><rect x=\"9\" y=\"2.5\" width=\"4.5\" height=\"4.5\" rx=\"1\" /><rect x=\"2.5\" y=\"9\" width=\"4.5\" height=\"4.5\" rx=\"1\" /><rect x=\"9\" y=\"9\" width=\"4.5\" height=\"4.5\" rx=\"1\" />",
} as const;

export type InkuIconName = keyof typeof INKU_ICON_SHAPES;
