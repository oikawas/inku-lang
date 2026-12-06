// The shapes of every Inku icon, keyed by name (generated from the icon design data,
// 2026-12-06-r4 and describe-tab-v3; copied by a script, not typed). Each value is the inside
// of an <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"
// stroke-linecap="round" stroke-linejoin="round">. Static, trusted strings only.

export const INKU_ICON_SHAPES = {
	"tab-describe": "<path d=\"M3 3.2h6.5M3 5.8h4.8M3 8.4h3.2\" /><path d=\"M11.6 6.2l1.4 1.4-4.7 4.7-2.1.6.6-2.1Z\" />",
	"tab-image": "<rect x=\"2.5\" y=\"3\" width=\"11\" height=\"10\" rx=\"1.4\" /><path d=\"M3 11.2l2.9-2.9 2.2 2.2 1.8-1.8 3.1 2.5\" /><circle cx=\"5.6\" cy=\"5.9\" r=\"0.9\" fill=\"currentColor\" stroke=\"none\" />",
	"tab-batch": "<rect x=\"3\" y=\"3\" width=\"7.4\" height=\"8\" rx=\"1.2\" /><path d=\"M5.1 5.6h3.2M5.1 7.8h2.2\" /><path d=\"M10.4 5h1.6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-1\" />",
	"label-steps": "<path d=\"M2.5 4.8l1.3 1.3 2.4-2.6M8.5 5h5\" /><path d=\"M2.5 10.8l1.3 1.3 2.4-2.6M8.5 11h5\" />",
	"label-flow": "<path d=\"M2 4h4.5c2 0 1.5 6 3.5 6H14\" /><path d=\"M12 8l2 2-2 2\" />",
	"label-comp-form": "<rect x=\"3.2\" y=\"3.5\" width=\"9.6\" height=\"9\" rx=\"1.3\" /><path d=\"M3.2 6.8h9.6M7.8 6.8v5.7\" />",
	"label-main-law": "<path d=\"M8 3.6l1 2.6 2.6 1-2.6 1-1 2.6-1-2.6-2.6-1 2.6-1Z\" /><path d=\"M4 12.5h8\" />",
	"label-laws": "<path d=\"M3.8 12.5v-9l8.5 9Z\" /><path d=\"M5.9 10.4V8.3l2.1 2.1Z\" />",
	"label-color-scheme": "<circle cx=\"6.3\" cy=\"9.1\" r=\"3.4\" /><circle cx=\"9.7\" cy=\"9.1\" r=\"3.4\" /><circle cx=\"8\" cy=\"6.3\" r=\"2.8\" opacity=\"0.65\" />",
	"label-reason": "<path d=\"M6.6 10.1c0-.7-.5-1.2-.9-1.7a2.85 2.85 0 1 1 4.6 0c-.4.5-.9 1-.9 1.7\" /><path d=\"M6.6 11.2h2.8M7.1 12.5h1.8\" />",
	"label-things": "<path d=\"M8 3.6l4.2 2.2v4.4L8 12.4l-4.2-2.2V5.8Z\" /><path d=\"M3.8 5.8L8 8l4.2-2.2M8 8v4.4\" />",
	"label-ddl": "<path d=\"M4.75 3h4.5L12.25 6v6a1 1 0 0 1-1 1h-6.5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Z\" /><path d=\"M9.25 3v3h3\" /><path d=\"M6.75 8.2L5.55 9.4l1.2 1.2M9.75 8.2l1.2 1.2-1.2 1.2\" />",
	"btn-new": "<path d=\"M8 3v10M3 8h10\" />",
	"btn-change": "<path d=\"M2.5 5h1.9M7.6 5h5.9M2.5 11h6.4M12.1 11h1.4\" /><circle cx=\"6\" cy=\"5\" r=\"1.6\" /><circle cx=\"10.5\" cy=\"11\" r=\"1.6\" />",
	"btn-paint": "<path d=\"M2.5 4.25l8 4.5-8 4.5Z\" /><path d=\"M11.5 2.75c.2 1.1.6 1.5 1.7 1.7-1.1.2-1.5.6-1.7 1.7-.2-1.1-.6-1.5-1.7-1.7 1.1-.2 1.5-.6 1.7-1.7Z\" />",
	"btn-change-comp": "<path d=\"M3 4.6h2.5l4.8 6.8H13M11.4 9.8L13 11.4 11.4 13M3 11.4h2.5l4.8-6.8H13M11.4 3L13 4.6l-1.6 1.6\" />",
	"btn-change-layout": "<path d=\"M8 3v10M3 8h10\" /><path d=\"M6.4 4.6L8 3l1.6 1.6M6.4 11.4L8 13l1.6-1.6M4.6 6.4L3 8l1.6 1.6M11.4 6.4L13 8l-1.6 1.6\" />",
	"btn-ddl-new": "<path d=\"M8.5 3H4.2a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h5.8\" /><path d=\"M8.5 3v2.8h2.8V7.6\" /><path d=\"M11 9.2V13M9.1 11.1h3.8\" />",
	"btn-ddl-editor": "<path d=\"M5 4.5L1.8 8 5 11.5M11 4.5L14.2 8 11 11.5M9.2 3L6.8 13\" />",
	"btn-discard": "<path d=\"M5.75 3L2.75 6l3 3\" /><path d=\"M3.25 6h6.5a3.5 3.5 0 0 1 0 7h-3\" />",
	"btn-replay-ddl": "<path d=\"M3 8a5 5 0 1 1 1.5 3.6\" /><path d=\"M3 4.5V8h3.5\" />",
	"canvas": "<rect x=\"3.2\" y=\"3.5\" width=\"9.6\" height=\"9\" rx=\"1.3\" /><path d=\"M5.5 7.2V5.8h1.4M10.5 8.8v1.4H9.1\" />",
	"drawing-model": "<path d=\"M8 3.5v9\" opacity=\"0.65\" /><path d=\"M8 4.2a1.8 1.8 0 0 0-3.2 1 1.75 1.75 0 0 0-.9 2.8 1.8 1.8 0 0 0 .9 2.9A1.75 1.75 0 0 0 8 11.8\" /><path d=\"M8 4.2a1.8 1.8 0 0 1 3.2 1 1.75 1.75 0 0 1 .9 2.8 1.8 1.8 0 0 1-.9 2.9A1.75 1.75 0 0 1 8 11.8\" /><path d=\"M5.8 8h.9M9.3 8h.9\" />",
	"color-catalog": "<path d=\"M8 3.5a4.5 4.5 0 1 0 0 9h.7a1.1 1.1 0 0 0 .8-1.8 1 1 0 0 1 .8-1.7h.9A1.3 1.3 0 0 0 12.5 7.7 4.4 4.4 0 0 0 8 3.5Z\" /><circle cx=\"5.9\" cy=\"7.4\" r=\"0.75\" fill=\"currentColor\" stroke=\"none\" /><circle cx=\"8\" cy=\"5.6\" r=\"0.75\" fill=\"currentColor\" stroke=\"none\" /><circle cx=\"10.1\" cy=\"6.8\" r=\"0.75\" fill=\"currentColor\" stroke=\"none\" />",
	"draw-route": "<path d=\"M8 3.5l3.3 3.7-1.6 4.1H6.3L4.7 7.2Z\" /><path d=\"M8 3.5v4\" /><circle cx=\"8\" cy=\"8.5\" r=\"0.85\" /><path d=\"M5.2 12.5h5.6\" />",
	"route-in-words": "<path d=\"M2.8 4.6A1.6 1.6 0 0 1 4.4 3h7.2a1.6 1.6 0 0 1 1.6 1.6v4.6a1.6 1.6 0 0 1-1.6 1.6H6.8L3.8 13v-2.2h.6a1.6 1.6 0 0 1-1.6-1.6Z\" /><path d=\"M5.2 7.2c.8-1.5 1.9-1.5 2.7 0s1.9 1.5 2.7-.3\" />",
	"sketch": "<path d=\"M3.5 5.8V4.3a.8.8 0 0 1 .8-.8h1.5M12.5 5.8V4.3a.8.8 0 0 0-.8-.8h-1.5M3.5 10.2v1.5a.8.8 0 0 0 .8.8h1.5M12.5 10.2v1.5a.8.8 0 0 1-.8.8h-1.5\" /><path d=\"M4.8 8c.9-1.4 2-2.1 3.2-2.1s2.3.7 3.2 2.1c-.9 1.4-2 2.1-3.2 2.1S5.7 9.4 4.8 8Z\" /><circle cx=\"8\" cy=\"8\" r=\"0.95\" fill=\"currentColor\" stroke=\"none\" />",
	"composition": "<rect x=\"3.2\" y=\"3.5\" width=\"9.6\" height=\"9\" rx=\"1.3\" /><path d=\"M9.1 3.5v9M9.1 8.5h3.7\" opacity=\"0.6\" /><path d=\"M3.2 12.5A6.2 6.2 0 0 1 9.1 6.2a3.7 3.7 0 0 1 3.7 3.8 2.2 2.2 0 0 1-2.2 2.2\" />",
	"lift-stroke-limit": "<path d=\"M3.5 10.6c1.3-3.5 2.8-4.7 4.2-2.5s2.6 2.6 4.8-3.4\" /><circle cx=\"4.8\" cy=\"3.7\" r=\"0.9\" fill=\"currentColor\" stroke=\"none\" /><circle cx=\"11.7\" cy=\"10.7\" r=\"0.9\" fill=\"currentColor\" stroke=\"none\" /><circle cx=\"9.6\" cy=\"12.4\" r=\"0.8\" fill=\"currentColor\" stroke=\"none\" />",
	"svg-size": "<path d=\"M5.2 3.5h4l2.4 2.4v5.8a.8.8 0 0 1-.8.8H5.2a.8.8 0 0 1-.8-.8V4.3a.8.8 0 0 1 .8-.8Z\" /><path d=\"M9.2 3.5v2.4h2.4\" /><path d=\"M6.3 8.4h3.5M6.3 10.4h2.2\" />",
	"created": "<circle cx=\"8\" cy=\"8\" r=\"4.5\" /><path d=\"M8 5.5V8l2 1.2\" />",
	"route-with-plan": "<rect x=\"3\" y=\"3\" width=\"4\" height=\"4\" rx=\"0.9\" /><rect x=\"9\" y=\"3\" width=\"4\" height=\"4\" rx=\"0.9\" /><rect x=\"3\" y=\"9\" width=\"4\" height=\"4\" rx=\"0.9\" /><rect x=\"9\" y=\"9\" width=\"4\" height=\"4\" rx=\"0.9\" />",
} as const;

export type InkuIconName = keyof typeof INKU_ICON_SHAPES;
