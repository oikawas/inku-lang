// Whether this build shows Listen (Q3, the author's default of 2026-12-11:
// during S5 and S6 only the 5173 build, never a public release).
//
// 5173 runs the development server (`vite dev`); a public release is
// `vite build` (web/Dockerfile). So Listen shows by default on a development
// server and never by default in a built bundle. `VITE_ONPU_LISTEN` overrides
// either way: `1`/`on` shows it, `0`/`off` hides it. Nothing in this
// repository's release path sets it (the-listen-button-is-one-control-that-
// turns-into-stop.test.ts reads the Dockerfile, the compose files and the
// workflows for it).

export type ListenFlagEnv = Readonly<{ DEV?: boolean; VITE_ONPU_LISTEN?: string }>;

export function onpuListenEnabled(env: ListenFlagEnv): boolean {
	const value = env.VITE_ONPU_LISTEN?.trim().toLowerCase();
	if (value === '1' || value === 'on') return true;
	if (value === '0' || value === 'off') return false;
	return env.DEV === true;
}
