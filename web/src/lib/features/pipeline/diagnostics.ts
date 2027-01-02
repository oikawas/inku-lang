import type { LangPack } from '../../i18n/types.ts';
import { pluginDisplayName, type PluginNameEntry } from '../../plugin-names.ts';

export type PipelineDiagnosticChannel = 'plugin' | 'upstream' | 'downstream' | 'resource' | 'relation' | 'render' | 'catalog' | 'warning';

export type PipelineDiagnostic = {
	channel: PipelineDiagnosticChannel;
	value: unknown;
};

export type PipelineHistoryDiagnostics = {
	upstream_diagnostics: unknown[];
	downstream_diagnostics: unknown[];
	resource_omissions: unknown[];
	relation_omissions: unknown[];
	render_diagnostics: Record<string, unknown> | null;
	resource_execution: Record<string, unknown> | null;
	plugin_diagnostics?: PluginDiagnostic[];
	/** What the render core drew around without stopping; kept only when there were any. */
	render_warnings?: unknown[];
};

/** Why a plugin sentence was not drawn, from the shared explainer. */
export type PluginDiagnostic = {
	name: string;
	reason: 'plugin_not_installed' | 'plugin_disabled' | 'plugin_name_mismatch' | 'plugin_version_mismatch' | 'plugin_count_out_of_range' | 'plugin_name_ambiguous' | 'plugin_old_notation';
	suggestion?: string;
	candidates?: string[];
	start_byte: number;
	end_byte: number;
};

type JsonObject = Record<string, unknown>;

function object(value: unknown): JsonObject | null {
	return value !== null && typeof value === 'object' && !Array.isArray(value)
		? value as JsonObject
		: null;
}

function kind(value: unknown): string | null {
	if (typeof value === 'string') return value;
	const item = object(value);
	return typeof item?.kind === 'string' ? item.kind : null;
}

export const RENDER_NOTICE_KINDS = ['newer_score_version', 'unsupported_score_version'] as const;

export function renderNotices(diagnostics: PipelineDiagnostic[]): { kind: string; name: string | null }[] {
	return diagnostics.flatMap((diagnostic) => {
		const value = object(diagnostic.value);
		const warningKind = kind(value);
		if (diagnostic.channel !== 'warning' || !warningKind || !(RENDER_NOTICE_KINDS as readonly string[]).includes(warningKind)) return [];
		return [{ kind: warningKind, name: typeof value?.name === 'string' ? value.name : null }];
	});
}

function typeTag(value: unknown): string | null {
	const item = object(value);
	return typeof item?.type === 'string' ? item.type : null;
}

function reasonOf(value: JsonObject): string {
	const cause = object(value.cause);
	for (const candidate of [value.reason, value.failure, cause?.reason, cause?.failure, value.issue_kind]) {
		if (typeof candidate === 'string') return candidate;
		// A Score gap names its kind under `type` (serde's tag on ScoreFieldGap);
		// the other reasons use `kind`.
		const tagged = kind(candidate) ?? typeTag(candidate);
		if (tagged) return tagged;
	}
	return 'diagnostic';
}

function budgetReason(value: JsonObject, strings: LangPack): string | null {
	const cause = object(value.cause);
	const reason = object(cause?.reason ?? value.reason ?? value.failure);
	if (kind(reason) !== 'budget_exceeded') return null;
	const detail = object(reason?.value);
	if (
		typeof detail?.dimension !== 'string'
		|| typeof detail.required !== 'number'
		|| typeof detail.maximum !== 'number'
	) return null;
	return strings.pipelineDiagnosticBudgetExceeded(
		strings.pipelineDiagnosticPart(detail.dimension),
		detail.required,
		detail.maximum,
	);
}

/** A sentence left out whole for a limit, with the name the core gave it. */
function leftOutSentence(diagnostic: PipelineDiagnostic): { line: number; name: string; dimension: string; maximum: number } | null {
	const value = object(diagnostic.value);
	const label = object(value?.label);
	const reason = object(object(value?.cause)?.reason);
	const detail = object(reason?.value);
	if (
		diagnostic.channel !== 'resource' || value?.partial_execution !== undefined
		|| typeof label?.line !== 'number' || typeof label.name !== 'string'
		|| kind(reason) !== 'budget_exceeded'
		|| typeof detail?.dimension !== 'string' || typeof detail.maximum !== 'number'
	) return null;
	return { line: label.line, name: label.name, dimension: detail.dimension, maximum: detail.maximum };
}

/** One notice per limit for the sentences it left out, named, in place of one
 * per omission. A record without names keeps its omissions as they are. */
export function groupLeftOutSentences(diagnostics: PipelineDiagnostic[]): PipelineDiagnostic[] {
	const groups = new Map<string, Record<string, unknown>[]>();
	return diagnostics.flatMap((diagnostic) => {
		const sentence = leftOutSentence(diagnostic);
		if (!sentence) return [diagnostic];
		const key = `${sentence.dimension}:${sentence.maximum}`;
		const omissions = groups.get(key);
		if (omissions) {
			omissions.push(object(diagnostic.value)!);
			return [];
		}
		const first = [object(diagnostic.value)!];
		groups.set(key, first);
		return [{ channel: 'resource' as const, value: { kind: 'left_out_sentences', omissions: first } }];
	});
}

function leftOutNotice(value: JsonObject, strings: LangPack): string | null {
	if (value.kind !== 'left_out_sentences' || !Array.isArray(value.omissions)) return null;
	const sentences = value.omissions.flatMap((omission) => leftOutSentence({ channel: 'resource', value: omission }) ?? []);
	const names = [...new Map(sentences.map((sentence) => [`${sentence.line}:${sentence.name}`, sentence.name])).values()];
	if (names.length === 0) return null;
	const { dimension, maximum } = sentences[0];
	const named = names.length === 1
		? strings.pipelineDiagnosticLeftOutOne(names[0])
		: names.length === 2
			? strings.pipelineDiagnosticLeftOutTwo(names[0], names[1])
			: strings.pipelineDiagnosticLeftOutMore(names[0], names[1], names.length - 2);
	const because = dimension === 'object_templates'
		? strings.pipelineDiagnosticSentenceLimit(maximum)
		: dimension === 'primitive_marks'
			? strings.pipelineDiagnosticMarkLimit(maximum)
			: strings.pipelineDiagnosticPartLimit(strings.pipelineDiagnosticPart(dimension), maximum);
	return [named, because, strings.pipelineDiagnosticRestDrawn].join(strings.code === 'ja' ? '' : ' ');
}

/** The index fields a diagnostic can carry, in the order they are read (`fixtures/pipeline-diagnostic-reasons.json`). */
export const DIAGNOSTIC_INDEX_FIELDS = [
	['source_instruction_index', 'source_instruction'],
	['instruction_index', 'instruction'],
	['target_instruction_index', 'target_instruction'],
	['anchor_index', 'anchor'],
	['target_anchor_index', 'target_anchor'],
	['placement_group_index', 'placement_group'],
	['group_index', 'group'],
] as const;

function firstIndex(value: unknown): { kind: string; index: number } | null {
	const item = object(value);
	if (!item) return null;
	for (const [field, label] of DIAGNOSTIC_INDEX_FIELDS) {
		if (typeof item[field] === 'number') return { kind: label, index: item[field] };
	}
	for (const child of [item.owner, item.value, item.unit, item.disposition]) {
		const found = firstIndex(child);
		if (found) return found;
	}
	return null;
}

function sourceSpan(value: JsonObject): { start: number; end: number } | null {
	const direct = object(value.span);
	if (typeof direct?.start_byte === 'number' && typeof direct.end_byte === 'number') {
		return { start: direct.start_byte, end: direct.end_byte };
	}
	const owner = object(value.owner);
	const spans = owner?.spans;
	if (Array.isArray(spans)) {
		const first = object(spans[0]);
		if (typeof first?.start_byte === 'number' && typeof first.end_byte === 'number') {
			return { start: first.start_byte, end: first.end_byte };
		}
	}
	return null;
}

function omittedUnit(value: JsonObject, channel: PipelineDiagnosticChannel): { kind: string; index?: number } | null {
	const disposition = object(value.disposition);
	const dispositionKind = kind(value.disposition);
	const isOmitted = channel === 'resource'
		|| channel === 'relation'
		|| value.disposition === 'omitted'
		|| dispositionKind === 'omitted'
		|| dispositionKind === 'relation_omitted';
	if (!isOmitted) return null;
	const unit = disposition?.unit ?? value.owner ?? value;
	const indexed = firstIndex(unit);
	return {
		kind: kind(unit) ?? indexed?.kind ?? 'part',
		...(indexed ? { index: indexed.index } : {}),
	};
}

export function formatPipelineDiagnostic(
	diagnostic: PipelineDiagnostic,
	strings: LangPack,
	entries: PluginNameEntry[] = [],
): string {
	const value = object(diagnostic.value);
	if (!value) return strings.pipelineDiagnosticUnknown;
	if (diagnostic.channel === 'plugin') {
		const plugin = value as PluginDiagnostic;
		const lang = strings.code === 'ja' ? 'ja' : 'en';
		const display = (name: string) => {
			const entry = entries.find(item => item.qualified_name === name || [...(item.surface_ja ?? []), ...(item.surface_en ?? [])].some(n => n.normalize('NFKC').toLowerCase() === name.normalize('NFKC').toLowerCase()));
			return entry ? pluginDisplayName(entry, lang) : name.includes('.') ? name : lang === 'ja' ? `｛${name}｝` : `{${name}}`;
		};
		const suggestion = plugin.suggestion ? display(plugin.suggestion) : null;
		if (plugin.reason === 'plugin_name_ambiguous') return `${plugin.name}: ${strings.ddlPluginReason(plugin.reason, null, (plugin.candidates ?? []).map(display))}`;
		return strings.pipelinePluginDiagnostic(plugin.reason, plugin.name, suggestion);
	}
	if (diagnostic.channel === 'warning') {
		return strings.pipelineRenderWarning(kind(value) ?? 'warning', typeof value.name === 'string' ? value.name : null);
	}
	if (diagnostic.channel === 'catalog') {
		const entry = entries.find(item => item.qualified_name === value.qualified_name);
		const name = entry ? `${pluginDisplayName(entry, strings.code === 'ja' ? 'ja' : 'en')}: ` : '';
		return name + strings.pipelineDiagnosticReason(reasonOf(value));
	}
	const leftOut = leftOutNotice(value, strings);
	if (leftOut) return leftOut;
	const parts: string[] = [];
	const span = sourceSpan(value);
	const owner = firstIndex(value.owner ?? value);
	if (span) {
		parts.push(strings.pipelineDiagnosticSourceRange(span.start, span.end));
	} else if (owner) {
		parts.push(strings.pipelineDiagnosticOwner(strings.pipelineDiagnosticPart(owner.kind), owner.index + 1));
	}
	parts.push(budgetReason(value, strings) ?? strings.pipelineDiagnosticReason(reasonOf(value)));
	const partial = object(value.partial_execution);
	if (typeof partial?.requested_count === 'number' && typeof partial.executed_count === 'number') {
		parts.push(strings.pipelineDiagnosticPartialExecution(partial.requested_count, partial.executed_count));
		parts.push(strings.pipelineDiagnosticContinued);
	} else {
		const omitted = omittedUnit(value, diagnostic.channel);
		if (!omitted) return parts.join(' ');
		parts.push(strings.pipelineDiagnosticOmitted(strings.pipelineDiagnosticPart(omitted.kind), omitted.index === undefined ? null : omitted.index + 1));
		parts.push(strings.pipelineDiagnosticContinued);
	}
	return parts.join(' ');
}
