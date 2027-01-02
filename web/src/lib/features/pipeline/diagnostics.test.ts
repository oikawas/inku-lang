import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

import { en } from '../../i18n/en.ts';
import { ja } from '../../i18n/ja.ts';
import { DIAGNOSTIC_INDEX_FIELDS, formatPipelineDiagnostic, groupLeftOutSentences, type PipelineDiagnostic } from './diagnostics.ts';

test('resource omission names its owner, limit, omitted part, and continued drawing', () => {
	const actual = formatPipelineDiagnostic({
		channel: 'resource',
		value: {
			cause: {
				owner: { kind: 'object', value: { instruction_index: 0, kind: 'source_instruction' } },
				reason: {
					kind: 'budget_exceeded',
					value: { authority: 'hard_policy', dimension: 'logical_objects', maximum: 400, required: 6945 },
				},
			},
			owner: { kind: 'source_instruction', value: { source_instruction_index: 0 } },
		},
	}, ja);

	assert.equal(
		actual,
		'原文の指示 1 の箇所。 描画対象の数は 6945 必要でしたが、上限は 400 でした。 原文の指示 1 を省略しました。 ほかの部分の描画は続けました。',
	);
});

test('partial resource execution names requested and drawn counts without saying the instruction was omitted', () => {
	const actual = formatPipelineDiagnostic({
		channel: 'resource',
		value: {
			cause: {
				owner: { kind: 'object', value: { instruction_index: 0, kind: 'source_instruction' } },
				reason: {
					kind: 'budget_exceeded',
					value: { authority: 'hard_policy', dimension: 'maximum_per_template_primitive_marks', maximum: 240, required: 300 },
				},
			},
			owner: { kind: 'source_instruction', value: { source_instruction_index: 0 } },
			partial_execution: { requested_count: 300, executed_count: 240 },
		},
	}, ja);

	assert.equal(
		actual,
		'原文の指示 1 の箇所。 一つの描画指示が描く印の数は 300 必要でしたが、上限は 240 でした。 300個の要求のうち、実行可能な240個を描画しました。 ほかの部分の描画は続けました。',
	);
});

test('saved render clip omission names its instruction, reason, omission, and continuation', () => {
	const actual = formatPipelineDiagnostic({
		channel: 'render',
		value: {
			instruction_index: 2,
			reason: 'fill_clip_limit_exceeded',
			disposition: 'omitted',
		},
	}, ja);

	assert.equal(
		actual,
		'描画指示 3 の箇所。 クリップ処理の上限を超えました。 描画指示 3 を省略しました。 ほかの部分の描画は続けました。',
	);
});

test('words whose shape could not be decided are named as omitted source words', () => {
	const diagnostic = {
		channel: 'upstream' as const,
		value: {
			disposition: { kind: 'omitted', unit: { kind: 'source_occurrence', span: { start_byte: 12, end_byte: 18 } } },
			issue_kind: 'conflict',
			reason: 'ambiguous_entity_ownership',
			span: { start_byte: 12, end_byte: 18 },
		},
	};

	assert.equal(
		formatPipelineDiagnostic(diagnostic, ja),
		'原文のバイト位置 12〜18。 この言葉がどの形のものか決められませんでした。 原文の言葉 を省略しました。 ほかの部分の描画は続けました。',
	);
	assert.equal(
		formatPipelineDiagnostic(diagnostic, en),
		'Source byte range 12–18. Which shape these words belong to could not be decided. Omitted source words. The rest of the drawing continued.',
	);
});

test('a withheld plugin sentence is explained in the author\'s language', () => {
	assert.equal(
		formatPipelineDiagnostic({ channel: 'plugin', value: { name: 'Nature.若菜', reason: 'plugin_name_mismatch', suggestion: 'Nature.若葉', start_byte: 28, end_byte: 42 } }, ja),
		'プラグイン Nature.若菜 は登録名と一致しないため、この文は描かれていません。Nature.若葉 のことですか。',
	);
	assert.equal(
		formatPipelineDiagnostic({ channel: 'plugin', value: { name: 'Garden.薔薇', reason: 'plugin_not_installed', start_byte: 0, end_byte: 1 } }, ja),
		'プラグイン Garden.薔薇 はこの環境に登録されていないため、この文は描かれていません。',
	);
});

test('retired notation names the braced replacement in both languages', () => {
	const entry = { qualified_name: 'Nature.YoungLeaves', surface_ja: ['若葉'], surface_en: ['young leaves'] };
	const diagnostic = { channel: 'plugin' as const, value: { name: 'Nature.若葉', reason: 'plugin_old_notation', suggestion: 'Nature.YoungLeaves', start_byte: 0, end_byte: 13 } };
	assert.equal(formatPipelineDiagnostic(diagnostic, ja, [entry]), 'Nature.若葉 は古い書き方です。｛若葉｝ で書いてください。');
	assert.equal(formatPipelineDiagnostic(diagnostic, en, [entry]), 'Nature.若葉 uses the old notation. Write {young leaves} instead.');
});

test('an ambiguous name names its candidates by their primary names', () => {
	const entries = [
		{ qualified_name: 'Sky.Stars', surface_ja: ['星'], surface_en: ['stars'] },
		{ qualified_name: 'Garden.Light', surface_ja: ['灯'], surface_en: ['light'] },
	];
	const diagnostic = { channel: 'plugin' as const, value: { name: '｛ひかり｝', reason: 'plugin_name_ambiguous', candidates: ['Sky.Stars', 'Garden.Light'], start_byte: 0, end_byte: 1 } };
	assert.match(formatPipelineDiagnostic(diagnostic, ja, entries), /｛ひかり｝.*｛星｝、｛灯｝/);
	assert.match(formatPipelineDiagnostic(diagnostic, en, entries), /\{stars\}.*\{light\}/);
});

test('a render warning names the color the core would not use, and that drawing went on', () => {
	const actual = formatPipelineDiagnostic({ channel: 'warning', value: { kind: 'invalid_color', name: 'black' } }, ja);
	assert.equal(actual, '色表の「black」の値が#rrggbbの形ではないため、この値は使わずに描きました。名前つきの色は既定の色で描いています。');
});

test('each render warning of a making process has a text of its own, and an unknown one still names its kind', () => {
	const kinds = ['process_scrape_residue_small', 'process_reserve_unused', 'process_reserve_covers', 'process_dropped_on_arc_pair', 'process_reserve_too_complex', 'process_scrape_kept', 'process_reserve_kept'];
	const texts = new Set<string>();
	for (const pack of [ja, en]) {
		for (const kind of kinds) {
			const text = formatPipelineDiagnostic({ channel: 'warning', value: { kind, instruction_index: 2 } }, pack);
			assert.ok(!text.includes(kind), `${pack.code} ${kind}: ${text}`);
			texts.add(text);
		}
	}
	assert.equal(texts.size, kinds.length * 2);
	assert.match(formatPipelineDiagnostic({ channel: 'warning', value: { kind: 'process_future' } }, ja), /process_future/);
	assert.equal(formatPipelineDiagnostic({ channel: 'warning', value: { kind: 'process_scrape_kept', reason: 'bytes' } }, ja), '書き出しが重すぎるため、削り跡の物を1つ削らずに描きました。');
	assert.equal(formatPipelineDiagnostic({ channel: 'warning', value: { kind: 'process_reserve_kept', instruction_index: 1, reason: 'work' } }, ja), '書き出しが重すぎるため、塗り残しの穴を開けずに物を描きました。');
});

test('a numeric range the author got wrong is said in words, whichever tag carries it', () => {
	// Upstream: the semantic association names its issue under `issue_kind`.
	const invalid = formatPipelineDiagnostic({
		channel: 'upstream',
		value: { issue_kind: 'invalid_numeric_range' },
	}, ja);
	assert.match(invalid, /数値の範囲が正しくありません。/);

	// Downstream: a Score gap is tagged with `type`, not `kind`.
	const unsupported = formatPipelineDiagnostic({
		channel: 'downstream',
		value: { reason: { type: 'unsupported_numeric_range' } },
	}, ja);
	assert.match(unsupported, /まだ数値の範囲を書けません。/);
	assert.doesNotMatch(unsupported, /diagnostic/);
});

test('a fade and colors that shift are said in words, in each language', () => {
	for (const [kind, japanese, english] of [
		['conflicting_fades', /薄れ（〜へ薄れさせて）が二つ書かれています。/, /Two fades \(fading …\) are written in one sentence\./],
		['shift_needs_colors', /段々に移せるのは色の列だけです。/, /Only colors shift through in order\./],
		['invalid_sequence_unit_syntax', /並びの区切り方が読めません。/, /entries of this sequence cannot be told apart/],
	] as const) {
		const upstream = { channel: 'upstream' as const, value: { issue_kind: kind } };
		assert.match(formatPipelineDiagnostic(upstream, ja), japanese);
		assert.match(formatPipelineDiagnostic(upstream, en), english);
	}
	for (const [type, japanese, english] of [
		['unsupported_fade', /2個以上を並べた列、2個以上の散らし（中心から外へだけ）/, /a row of two or more, and on a scatter of two or more \(outward from the center only\)/],
		['fade_direction_off_axis', /薄れの向きが線や列の向きに合いません。/, /does not run along the line or row/],
		['unsupported_color_shift', /並べる列と敷き詰めだけです。/, /only for marks that line up or a tile/],
		['color_shift_longer_than_count', /痕の数より多くなっています。/, /than there are marks/],
		['unsupported_ink_spread_for_technical_pen', /製図ペンの痕には、にじみの揺れを使えません。/, /Ink spread cannot be used on a technical pen mark/],
	] as const) {
		const downstream = { channel: 'downstream' as const, value: { reason: { type } } };
		assert.match(formatPipelineDiagnostic(downstream, ja), japanese);
		assert.match(formatPipelineDiagnostic(downstream, en), english);
		assert.doesNotMatch(formatPipelineDiagnostic(downstream, en), /Reason:/);
	}
});

test('two points written in numbers are said in words, in each language', () => {
	const invalid = { channel: 'upstream' as const, value: { issue_kind: 'invalid_numeric_segment' } };
	assert.match(formatPipelineDiagnostic(invalid, ja), /3〜48点.*3〜16点.*隣り合う点は別の位置にしてください。/);
	assert.match(formatPipelineDiagnostic(invalid, en), /distinct adjacent points.*3 to 48.*3 to 16/);
	for (const [type, japanese, english] of [
		['unsupported_numeric_segment', /線・自由線を1本引く/, /a standalone row of two or more marks/],
		['numeric_segment_conflict', /回転を道に合わせるときは数値の角度を指定できません。/, /already set the direction and the length/],
	] as const) {
		const downstream = { channel: 'downstream' as const, value: { reason: { type } } };
		assert.match(formatPipelineDiagnostic(downstream, ja), japanese);
		assert.match(formatPipelineDiagnostic(downstream, en), english);
		assert.doesNotMatch(formatPipelineDiagnostic(downstream, en), /Reason:/);
	}
});

test('an angle written in numbers is said in words, in each language', () => {
	const invalid = { channel: 'upstream' as const, value: { issue_kind: 'invalid_numeric_angle' } };
	assert.match(formatPipelineDiagnostic(invalid, ja), /数値で書いた角度（回転〜度）が正しくありません。/);
	assert.match(formatPipelineDiagnostic(invalid, en), /The angle written in numbers \(rotated … degrees\) is not valid\./);
	assert.doesNotMatch(formatPipelineDiagnostic(invalid, en), /Reason:/);
	const conflict = { channel: 'downstream' as const, value: { reason: { type: 'numeric_segment_conflict' } } };
	assert.match(formatPipelineDiagnostic(conflict, ja), /数値の角度/);
	assert.match(formatPipelineDiagnostic(conflict, en), /a numeric angle/);
});

test('missing shapes and their actions, positions and directions are said in words in each language', () => {
	for (const [kind, japanese, english] of [
		['missing_entity_head', /形（円・線など）や背景の色を表す語が無い/, /no word naming a shape \(such as a circle or line\) or a background color/],
		['missing_action_entity', /動作（置く・並べる・背景を埋めるなど）が結ぶ形や色が無い/, /action in this part .* has no shape or color to belong to/],
		['missing_position_entity', /位置が結ぶ形が無い/, /position in this part has no shape to belong to/],
		['missing_layout_direction_entity', /向き（並べる向きなど）が結ぶ形が無い/, /direction in this part .* has no shape to belong to/],
	] as const) {
		const diagnostic = { channel: 'upstream' as const, value: { issue_kind: kind } };
		const japaneseText = formatPipelineDiagnostic(diagnostic, ja);
		const englishText = formatPipelineDiagnostic(diagnostic, en);
		assert.match(japaneseText, japanese);
		assert.match(englishText, english);
		assert.match(japaneseText, /描かずに外しました。/);
		assert.match(englishText, /was left out\./);
		assert.ok(!japaneseText.includes(kind));
		assert.ok(!englishText.includes(kind));
		assert.doesNotMatch(japaneseText, /理由:/);
		assert.doesNotMatch(englishText, /Reason:/);
	}
});

test('invalid background clauses explain the missing color and action target with their source spans', () => {
	// The shared background_draw fixture diagnoses these words in 背景を刷きで埋める。.
	const source = '背景を刷きで埋める。';
	for (const [reason, word] of [['missing_entity_head', '刷き'], ['missing_action_entity', '埋める']] as const) {
		const start = Buffer.byteLength(source.slice(0, source.indexOf(word)));
		const end = start + Buffer.byteLength(word);
		const diagnostic = {
			channel: 'upstream' as const,
			value: { issue_kind: reason, span: { start_byte: start, end_byte: end } },
		};
		const japanese = formatPipelineDiagnostic(diagnostic, ja);
		const english = formatPipelineDiagnostic(diagnostic, en);
		assert.match(japanese, /背景/);
		assert.match(japanese, /色/);
		assert.match(english, /background/);
		assert.match(english, /color/);
		assert.ok(japanese.startsWith(`原文のバイト位置 ${start}〜${end}。`));
		assert.ok(english.startsWith(`Source byte range ${start}–${end}.`));
		assert.ok(!japanese.includes(reason));
		assert.ok(!english.includes(reason));
	}
});

test('fineness, underlayer and an amplitude alone are said in words, in each language', () => {
	for (const [kind, japanese, english] of [
		['conflicting_surface_finenesses', /大きさの語（細かい・粗い）が二つ/, /Two size words/],
		['conflicting_surface_underlayers', /きめの下塗りが二つ/, /written twice on one mark/],
		['conflicting_surface_processes', /削り跡・塗り残し・重ね描きのうち二つ以上/, /Two or more of scraped, reserved and restated/],
	] as const) {
		const upstream = { channel: 'upstream' as const, value: { issue_kind: kind } };
		assert.match(formatPipelineDiagnostic(upstream, ja), japanese);
		assert.match(formatPipelineDiagnostic(upstream, en), english);
	}
	for (const [type, japanese, english] of [
		['unsupported_surface_fineness', /きめの語（細かい・粗い・密な・疎な）は、閉じた形の質感/, /A texture word .* goes only on the texture of a closed shape/],
		['unsupported_surface_underlayer', /きめの下塗りは、閉じた形の質感/, /The texture word underpainted goes only on the texture of a closed shape/],
		['fluctuation_amplitude_without_quality', /揺れる・波打つと一緒に書いてください。/, /with swaying or undulating\. Alone it makes no sway\./],
		['unsupported_surface_brushmarks', /刷毛目は、閉じた形と、幅を書かず始点に戻る線/, /Brushmarks works only on a closed shape/],
		['unsupported_surface_without_face', /幅を書かず始点に戻る線/, /returns to its start without a specified width/],
		['unsupported_process', /塗り残しは、閉じた形と、幅を書かず始点に戻る線/, /Reserved works only on a closed shape/],
	] as const) {
		const downstream = { channel: 'downstream' as const, value: { reason: { type } } };
		assert.match(formatPipelineDiagnostic(downstream, ja), japanese);
		assert.match(formatPipelineDiagnostic(downstream, en), english);
		assert.doesNotMatch(formatPipelineDiagnostic(downstream, en), /Reason:/);
	}
});

const shared = JSON.parse(readFileSync(new URL('../../../../../fixtures/pipeline-diagnostic-reasons.json', import.meta.url), 'utf8')) as {
	index_keys: { field: string; label: string }[];
	reasons: string[];
};

test('the diagnostic index fields are the shared ones, in the same order', () => {
	assert.deepEqual(
		DIAGNOSTIC_INDEX_FIELDS.map(([field, label]) => ({ field, label })),
		shared.index_keys,
	);
});

test('every shared diagnostic reason has its own sentence in both languages', () => {
	for (const language of [ja, en]) {
		for (const reason of shared.reasons) {
			const text = language.pipelineDiagnosticReason(reason);
			assert.ok(text && text !== language.pipelineDiagnosticReason('__unknown_reason__'), reason);
			assert.ok(!text.includes(reason), reason);
		}
	}
});

test('measurement diagnostics explain signs, precision and overflow in both languages', () => {
	for (const language of [ja, en]) {
		for (const key of ['invalid_exact_decimal', 'invalid_numeric_position']) {
			const text = language.pipelineDiagnosticReason(key);
			assert.match(text, /符号|sign/);
			assert.match(text, /6桁|six decimal places/);
			assert.match(text, /1,000,000/);
		}
		assert.match(language.pipelineDiagnosticReason('unsupported_numeric_position'), /桁数|too many digits/);
	}
});

test('an imported definition that is missing or changed is said in words', () => {
	assert.equal(ja.pipelineDiagnosticReason('imported_plugin_not_installed'), '取り込んだ定義はこの機器に導入されていません。');
	assert.equal(en.pipelineDiagnosticReason('imported_plugin_differs_from_installed'), 'The imported definition differs from the installed definition.');
});

test('sentences left out for one limit are named together, and records without names stay', () => {
	const omission = (line: number, name?: string): PipelineDiagnostic => ({
		channel: 'resource',
		value: {
			cause: { reason: { kind: 'budget_exceeded', value: { dimension: 'object_templates', maximum: 64 } } },
			...(name === undefined ? {} : { label: { line, name } }),
		},
	});
	const grouped = groupLeftOutSentences([
		omission(2, '中の横一列'), omission(2, '中の横一列'), omission(3, '左の継ぎ目'), omission(4, '上の帯'), omission(5),
	]);
	assert.equal(grouped.length, 2);
	assert.equal(
		formatPipelineDiagnostic(grouped[0], ja),
		'「中の横一列」「左の継ぎ目」ほか 1 件は描かれませんでした。描く文の数が上限の 64 を超えたためです。ほかの部分は描きました。',
	);
	assert.deepEqual(groupLeftOutSentences([omission(5)]), [omission(5)]);
});
