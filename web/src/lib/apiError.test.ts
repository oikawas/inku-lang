import assert from 'node:assert/strict';
import test from 'node:test';

import { describeApiErrorDetail, describeDrawingApiErrorDetail } from './apiError.ts';
import { ja } from './i18n/ja.ts';
import { en } from './i18n/en.ts';

test('image refusal guidance excludes credentials and ChatGPT failures', () => {
	for (const strings of [ja, en]) {
		const message = (failure: Record<string, unknown>) => describeApiErrorDetail({
			code: 'pipeline_author_action_required', current_view: {
				view: { reason: 'image_ddl_failed', message_key: 'imageDdlFailed', display_provider_failure: null,
					provider_failure: { failure: 'provider_rejected', ...failure } }
			}
		}, 422, strings);
		assert.equal(describeApiErrorDetail({ code: 'image_ddl_failed', provider_failure: { failure: 'provider_rejected' } }, 422, strings), message({}));
		assert.equal(describeApiErrorDetail({ code: 'image_ddl_failed', provider_failure: { failure: 'provider_rejected', detail: 'credentials_unavailable' } }, 422, strings), strings.imageDdlFailed);
		assert.ok(message({}).endsWith(strings.imageProviderRejected));
		assert.equal(message({ detail: 'credentials_unavailable' }), strings.imageDdlFailed);
		assert.equal(message({ chatgpt: { code: 'chatgpt_not_connected' } }), strings.imageDdlFailed);
		assert.equal(message({ failure: 'transport_timeout' }), strings.imageDdlFailed);
		assert.equal(describeApiErrorDetail({ code: 'provider_rejected' }, 502, strings), strings.okugakiProviderRejected);
		assert.equal(describeApiErrorDetail({ code: 'model_not_offered' }, 403, strings), strings.errorModelNotOffered);
	}
});

test('expired uploads and failed image decoding tell the author how to select a usable source', () => {
	for (const strings of [ja, en]) {
		assert.equal(describeApiErrorDetail({ code: 'image_expired' }, 410, strings), strings.imageMissing);
		assert.equal(describeApiErrorDetail({ code: 'image_invalid' }, 422, strings), strings.imageInvalid);
		assert.equal(describeApiErrorDetail({ code: 'image_too_large' }, 413, strings), strings.imageTooLarge);
		assert.equal(describeApiErrorDetail({ code: 'image_model_not_vision' }, 422, strings), strings.imageVisionRequired);
	}
});

test('SVG save refusal names the actual configured ceiling in both languages', () => {
	const detail = { code: 'generated_svg_too_large', limit_mib: 7, limit_bytes: 7 * 1024 * 1024 };
	const coreDetail = { reason: 'svg_output_too_large', limit_bytes: 7 * 1024 * 1024, measured: 'final' };
	const legacyDetail = { code: 'svg_too_large', limit_bytes: 7 * 1024 * 1024 };
	assert.equal(describeApiErrorDetail(detail, 422, ja), 'SVGが設定上限（7 MiB）を超えたため、この作品は保存されませんでした。');
	assert.equal(describeApiErrorDetail(detail, 422, en), 'The SVG exceeded the configured limit (7 MiB), so this work was not saved.');
	assert.equal(describeApiErrorDetail({ ...detail, limit_mib: 32 }, 422, ja), ja.errorGeneratedSvgTooLarge(32));
	for (const strings of [ja, en]) {
		assert.equal(describeApiErrorDetail(coreDetail, 422, strings), strings.errorGeneratedSvgTooLarge(7));
		assert.equal(describeApiErrorDetail({ ...coreDetail, measured: 'intermediate' }, 422, strings), strings.errorGeneratedSvgTooLarge(7));
		assert.equal(describeApiErrorDetail(legacyDetail, 422, strings), strings.errorGeneratedSvgTooLarge(7));
		assert.equal(describeApiErrorDetail({ code: 'svg_limit_binding_unavailable' }, 503, strings), strings.errorSvgLimitBindingUnavailable);
		assert.equal(describeApiErrorDetail({ code: 'output_too_large' }, 422, strings), strings.errorScoreNotRenderable(strings.renderRefusalReason('output_too_large')));
		assert.equal(describeApiErrorDetail({ code: 'score_invalid', message: 'score is invalid: bad', reason: 'bad' }, 422, strings), strings.errorScoreInvalid('bad'));
		assert.equal(describeApiErrorDetail({ code: 'generated_svg_too_large' }, 422, strings), 'HTTP 422');
	}
});

test('a failed pipeline action uses its saved phase instead of inventing a provider error', () => {
	const actual = describeApiErrorDetail({
		code: 'pipeline_author_action_required',
		message: 'pipeline author action required',
		current_view: {
			phase: { tag: 'failed', reason: 'stage1_failed' },
			view: { reason: 'stage1_failed', display_provider_failure: null },
			document: null,
			delivery: null,
			result: null,
		},
	}, 409, ja);

	assert.equal(actual, '処理の結果を確認してください。 理由: 記述の解釈を完了できませんでした');
	assert.doesNotMatch(actual, /undefined|モデル提供元|pipeline author action required/);
});

test('a stage whose every model call timed out says so, and how often it tried', () => {
	// A run whose four Stage 1 attempts all timed out ended with only "the
	// description could not be interpreted".
	const failed = (stage: string) => describeApiErrorDetail({
		code: 'pipeline_author_action_required',
		current_view: {
			phase: { tag: 'failed', reason: 'stage1_failed' },
			provider_failure: { failure: 'transport_timeout', stage, attempt: 4, elapsed_ms: 300000 },
			view: { reason: 'stage1_failed', display_provider_failure: stage === 'stage1'
				? { failure: 'transport_timeout', stage, attempt: 4, elapsed_ms: 300000 } : null },
		},
	}, 409, ja);

	assert.equal(failed('stage1'), '処理の結果を確認してください。 理由: 記述の解釈を完了できませんでした（モデルの応答が制限時間内に返りませんでした。4回試しました）');
	// Another stage's failure does not explain this one.
	assert.equal(failed('stage2'), '処理の結果を確認してください。 理由: 記述の解釈を完了できませんでした');
});

test('a required pipeline patch points to the existing approval view', () => {
	const actual = describeApiErrorDetail({
		code: 'pipeline_patch_approval_required',
		message: 'pipeline patch approval required',
		current_view: { phase: { tag: 'awaiting_patch_approval' } },
	}, 409, ja);

	assert.equal(actual, ja.pipelinePatchHint);
});

test('a real provider failure keeps its localized stage, status, and provider message', () => {
	const actual = describeApiErrorDetail({
		code: 'provider_error',
		stage: 'interpret',
		provider_status: 502,
		message: 'upstream disconnected',
	}, 500, ja);

	assert.equal(actual, '指示書を書くのモデル提供元がエラーを返しました（HTTP 502）。\nupstream disconnected');
});

test('the account deletions the server refuses read in the page language', () => {
	assert.equal(describeApiErrorDetail({ code: 'user_has_history', message: 'user has history' }, 409, ja), ja.errorUserHasWorks);
	assert.equal(
		describeApiErrorDetail({ code: 'user_is_lineage_origin', message: 'x' }, 409, ja),
		ja.errorUserIsLineageOrigin
	);
});

test('the last administrator and a withheld model read in the page language', () => {
	assert.equal(describeApiErrorDetail({ code: 'last_administrator', message: 'x' }, 409, ja), ja.errorLastAdministrator);
	assert.equal(describeApiErrorDetail({ code: 'current_password_invalid', message: 'x' }, 400, ja), ja.errorCurrentPasswordInvalid);
	// The same refusal arrives as a string from the routes that call a model and
	// as a code from the authoring pipeline.
	assert.equal(describeApiErrorDetail({ code: 'model_not_offered', message: 'model is not offered on this server' }, 403, ja), ja.errorModelNotOffered);
	assert.equal(
		describeApiErrorDetail({ code: 'model_not_offered', message: 'model not offered' }, 403, ja),
		ja.errorModelNotOffered
	);
});

test('a Score the server refuses reads with its headline in the page language', () => {
	assert.equal(
		describeApiErrorDetail({ code: 'score_invalid', message: 'score is invalid: instructions.0: bad shape', reason: 'instructions.0: bad shape' }, 422, ja),
		ja.errorScoreInvalid('instructions.0: bad shape')
	);
	assert.equal(
		describeApiErrorDetail({ code: 'score_not_renderable', message: 'x', reason: 'mark bounds exceed eight canvases' }, 422, ja),
		ja.errorScoreNotRenderable('mark bounds exceed eight canvases')
	);
});

test('a Score the render core will not draw again reads its reason in the page language', () => {
	// The core's own message stays in the server log; the code names the reason.
	assert.equal(
		describeApiErrorDetail({ code: 'mark_too_large', message: 'mark too large' }, 422, ja),
		'このScoreは描けません: 大きすぎる印があります'
	);
});

test('a work saved before the Saijiki migration says so in the page language', () => {
	assert.equal(
		describeApiErrorDetail({ code: 'saijiki_migration_required', message: 'saijiki migration required' }, 409, ja),
		ja.errorSaijikiMigrationRequired
	);
});

test('an unknown HTTP code has a drawing-specific sentence only for drawing', () => {
	for (const strings of [ja, en]) {
		assert.equal(describeDrawingApiErrorDetail({code: 'http_500'}, 500, strings), strings.drawingStartFailed);
		assert.equal(describeDrawingApiErrorDetail('http_500', 500, strings), strings.drawingStartFailed);
		assert.equal(describeDrawingApiErrorDetail({code: 'model_not_offered'}, 403, strings), strings.errorModelNotOffered);
	}
});

test('a refused drawing says why when the core named a reason, and that it can be drawn again otherwise', () => {
	const refused = { code: 'semantic_violation', message: 'semantic violation' };
	for (const strings of [ja, en]) {
		assert.equal(describeApiErrorDetail({ ...refused, reason: 'mark_too_large' }, 422, strings),
			strings.errorScoreNotRenderable(strings.renderRefusalReason('mark_too_large')));
		assert.equal(describeApiErrorDetail(refused, 422, strings), strings.errorPictureNotMade);
	}
	assert.equal(describeApiErrorDetail(refused, 422, ja), '絵にできませんでした。もう一度描けます。');
	assert.equal(describeDrawingApiErrorDetail({ ...refused, reason: 'mark_too_large' }, 422, ja),
		'このScoreは描けません: 大きすぎる印があります');
});
