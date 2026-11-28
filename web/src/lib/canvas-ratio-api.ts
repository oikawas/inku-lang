import type { CanvasRatio } from './canvas-ratio';
import type { ResolvedInstructionLang } from './instructionLang';

/** Read the declaration using the same core rule as the drawing. */
export async function readDeclaredCanvasRatio(
	apiFetch: (path: string, init?: RequestInit) => Promise<Response>,
	source: string, language: ResolvedInstructionLang | 'auto',
	describeError: (detail: unknown, status: number) => string, signal?: AbortSignal
): Promise<CanvasRatio | null> {
	const response = await apiFetch('/api/ddl/declared-canvas-ratio', {
		method: 'POST', signal, headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({ source, language })
	});
	if (!response.ok) {
		const data = await response.json().catch(() => ({})) as { detail?: unknown };
		throw new Error(describeError(data.detail, response.status));
	}
	const answer = await response.json() as { declared: { width_units: number; height_units: number } | null };
	return answer.declared ? { width: answer.declared.width_units, height: answer.declared.height_units } : null;
}
