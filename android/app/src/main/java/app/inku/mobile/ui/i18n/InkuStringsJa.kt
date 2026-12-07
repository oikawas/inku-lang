package app.inku.mobile.ui.i18n

/**
 * 日本語 -- the source language.
 *
 * The wording here is the canonical one. When a string changes, it changes here
 * first and [InkuStringsEn] follows; the reverse never happens.
 */
object InkuStringsJa : InkuStrings {
    override val nextDrawConditions = "次に描く条件"
    override val conditionModel = "モデル"
    override val conditionCatalog = "色カタログ"
    override val conditionCanvas = "キャンバス"
    override val conditionChange = "変更"
    override val drawRouteHeading = "描き方"
    override val drawRouteWords = "言葉で描く"
    override val drawRoutePlan = "型で描く"
    override val drawRouteImage = "画像から書く"
    override val drawRouteLocalUnavailable = "端末内モデルでは言葉で描くを選べません。"
    override val drawSteps = "通す段"
    override val drawSketch = "写生"
    override val drawCompositionSwitch = "構図・法則・配色"
    override val drawKoteiSwitch = "工程の語"
    override val drawFlowLabel = "流れ"
    override val drawOptions = "オプション"
    override val descriptionHint = "短い文で、表現したいものを入力。"
    override val descriptionCommentHint = "[括弧内文字列はコメント扱い]"
    override val flowDescription = "記述"
    override val flowSketch = "写生"
    override val flowFillPlan = "型を埋める"
    override val flowComposition = "構図と法則"
    override val flowColors = "配色"
    override val flowWrite = "書く"
    override val flowReview = "見比べ"
    override val flowPicture = "画"
    override val readingRead = "記述を読み、その読みで書いた"
    override val readingSupplied = "作者が直した読みで書いた"
    override val readingFallback = "読みが届かず、記述だけから書いた"
    override val readingOff = "読まずに記述だけから書いた"
    override val readingLabel = "読み"
    override val readingText = "読みの文"
    override val readingDropped = "落とした読み"
    override val roundReviewed = "見直した"
    override val roundWritten = "書いた"
    override val roundAskedAgain = "・聞き直し"
    override val roundLabel = "回"
    override val roundInstructions = "指示"
    override val roundProblems = "問題"
    override val compositionThesis = "命題"
    override val compositionForm = "画の型"
    override val compositionMainLaw = "主の法則"
    override val compositionReason = "理由"
    override val compositionThings = "物"
    override val compositionMeasure = "最後の測り"
    override val compositionChangedLines = "変えた行"
    override val colorsNothingToChoose = "記述が全ての色を言うので、塗り替えない"
    override val colorArrangementEditAction = "色の配置を変える"
    override val modelFailed = "描画失敗"
    override val refinementNoneToGenerate = "推敲の要素・指示書・Visionモデルを確認してください。"
    override val modelRecommendation = "速くて安い度"
    override val modelDrawingQuality = "描画力"
    override val modelInstructionsStage = "指示書を書く工程"
    override val modelCompletionStage = "補完"
    override val modelAverageSeconds = "平均秒数"
    override val modelEstimatedCost = "概算コスト"
    override val chatGptPlan: String get() = app.inku.mobile.data.SignInServices.label("chatgpt", "ja")
    override val chatGptConnectionSubtitle = "ChatGPTのアカウントをこの端末へ接続"
    override val chatGptPlanDescription = "対応する描画には、ChatGPTプランの利用枠または設定されたクレジットが使われます。利用枠と上限はChatGPTの設定で管理できます。"
    override val chatGptContinue = "ChatGPTで続ける"
    override val chatGptEnablePlan = "プランの利用を許可する"
    override val chatGptSignOut = "接続を解除"
    override val chatGptManageUsage = "利用枠を管理"
    override val chatGptPending = "Chromeで認証してください。完了したらinkuへ戻ってください。"
    override val chatGptConnected = "接続済み"
    override val chatGptNotConnected = "未接続"
    override val chatGptOpenModels = "モデル設定を開く"
    override val chatGptUsingPlan = "ChatGPTプランを使用中"
    override val chatGptAccountChanged = "前と違うアカウントです。新しい登録でサインインしてください。"
    override val chatGptDisconnectInSettings = "ChatGPT の設定で inku の接続を外せます。外した後のサインインは、新しい登録になります。"
    override val chatGptNewSignIn = "新しい登録でサインイン"
    override val chatGptRetry = "利用枠を確認して再試行"
    override val chatGptModelSettingsGuide = "接続済みです。モデル設定で用途と公開するモデルを選んで保存すると、描画やVisionに使えます。"
    override val chatGptExported = "この登録の更新は移送先が担当します。"
    override val chatGptScopeRequiredStatus = "接続済みですが、プラン利用の許可が必要です。"
    override val chatGptRevocationUnconfirmed = "この端末の認証情報は削除しました。OpenAI側の切断は確認できなかったため、ChatGPTの設定でも接続を確認してください。"
    override val chatGptError: (String) -> String = { code -> when (code) {
        "chatgpt_not_connected", "chatgpt_session_required" -> "ChatGPT でサインインしてください。"
        "chatgpt_scope_required", "chatpass_v2_scope_not_authorized" -> "ChatGPTプランの利用を許可してください。"
        "chatgpt_signed_out", "chatgpt_reauthentication_required", "chatgpt_admission_rejected", "subscription_sharing_invalid_user", "chatpass_v2_invalid_authorization_context" -> "ChatGPTの認証をやり直してください。"
        "chatgpt_session_changed" -> "ChatGPTの登録が変わりました。現在の登録を確認して、描画を新しく始めてください。"
        "chatgpt_quota", "subscription_sharing_usage_limit_exceeded" -> "ChatGPTの利用上限に達しました。「利用枠を管理」で確認してください。"
        "subscription_sharing_user_not_eligible" -> "このアカウントまたはワークスペースでは、ChatGPTプランを使えません。"
        "chatgpt_operation_not_supported", "subscription_sharing_unsupported_capability", "subscription_sharing_route_not_supported" -> "この操作ではChatGPTプランを使えません。対応する描画のモデルとして選んでください。"
        "chatgpt_unpublished", "chatgpt_model_not_offered", "chatgpt_model_unavailable", "chatgpt_catalog_required" -> "本人のモデル一覧を取得し、使うモデルを公開して保存してください。"
        "chatgpt_browser_unavailable" -> "Chromeを開けませんでした。Chromeを使える状態にしてから、接続をやり直してください。"
        "chatgpt_consent_declined", "chatgpt_cancelled" -> "ChatGPTへの接続を中止しました。"
        "chatgpt_identity_invalid", "chatgpt_identity_mismatch", "chatgpt_callback_invalid", "chatgpt_registration_incomplete" -> "ChatGPTの本人確認が完了しませんでした。登録を確認して再認証してください。"
        "chatgpt_storage_unavailable" -> "端末のChatGPT認証情報を読み書きできません。保存情報は消していません。"
        "chatgpt_attempt_busy" -> "ChatGPTの認証が進行中です。完了するか、中止してから始めてください。"
        "chatgpt_profile_limit" -> "この端末のChatGPT登録数の上限に達しました。保存した登録を選んでください。"
        "chatgpt_reserved_provider" -> "ChatGPT でサインインは専用の設定で管理します。"
        "chatgpt_unexpected_tool", "chatgpt_response_invalid", "chatgpt_response_too_large", "chatgpt_response_failed" -> "ChatGPTの応答を描画のデータとして受け取れませんでした。形式の診断が必要です。"
        "chatgpt_refused" -> "ChatGPTがこの要求を断りました。記述を見直してください。"
        "chatgpt_transport_timeout" -> "ChatGPTの応答が制限時間内に返りませんでした。時間を置いて再試行してください。"
        else -> "ChatGPTへの通信が完了しませんでした。接続状態と利用枠を確認し、もう一度試してください。"
    } }
    override val code = "ja"
    override val label = "日本語"

    override val settingsLanguageTitle = "言語"
    override val settingsLanguageSubtitle = "画面の文言・歳時記・作品の言葉"
    override val settingsDisplayTitle = "表示"
    override val settingsLimitsTitle = "制限"
    override val settingsLimitsSubtitle = "描画するSVGのサイズ上限"
    override val svgOutputLimitTitle = "SVGサイズ上限（MiB）"
    override val svgOutputLimitDescription = "1〜32の整数。既定・推奨は12 MiBです。生成したSVGが上限を超えた場合は失敗し、作品を自動保存しません。上限を上げるとメモリ使用量が増えることがあります。"
    override val svgOutputLimitInvalid = "1〜32の整数を入力してください。"
    override fun svgOutputTooLarge(limitMiB: Int) = "生成したSVGが${limitMiB} MiBのサイズ上限を超えました。設定の「制限」を確認してください。作品は自動保存されません。"
    override val settingsTextSizeTitle = "文字の大きさ"
    override val settingsTextSizeSubtitle = "端末の文字設定に加えて調整します"
    override val settingsTextSizeSample = "言葉から、ひとつの作品へ。"
    override val settingsThemeTitle = "テーマ"
    override val settingsThemeSubtitle = "外観の明暗を選びます"
    override val settingsThemeSystem = "システム"
    override val settingsThemeLight = "ライト"
    override val settingsThemeDark = "ダーク"
    override val libraryAll = "すべて"
    override val libraryStarred = "スター"
    override val librarySelect = "選択"
    override val libraryDone = "完了"
    override val libraryOrderNewest = "新しい順"
    override val libraryOrderOldest = "古い順"
    override val libraryLayoutGrid = "サムネイル"
    override val libraryLayoutList = "リスト"
    override val libraryDescriptionOrder = "並べ方"
    override val libraryOrderComposition = "構図"
    override val libraryOrderModel = "モデル"
    override val libraryOrderChronological = "時系列"
    override val libraryDescriptionNoRecord = "構図の記録なし"
    override val libraryDescriptionModelNoRecord = "モデルの記録なし"
    override fun libraryDescriptionChildOf(kind: String) = "${kind}の子"
    override val libraryRefresh = "更新"
    override fun librarySelectedCount(count: Int) = "${count}件を選択"
    override val librarySelectAll = "すべて選択"
    override val libraryClearSelection = "選択解除"
    override val libraryEmptyTrash = "ごみ箱を空にする"
    override fun libraryConfirmEmptyTrash(count: Int) = "ごみ箱の${count}件の作品を完全に削除しますか？この操作は取り消せません。"
    override fun libraryConfirmBulkTrash(count: Int) = "選択した${count}件の作品をごみ箱へ移動しますか？"
    override fun libraryConfirmBulkRestore(count: Int) = "選択した${count}件の作品を復元しますか？"
    override fun libraryConfirmBulkDelete(count: Int) = "選択した${count}件の作品を完全に削除しますか？この操作は取り消せません。"
    override val homeDrawPlaceholder = "短い文で、表現したいものを入力。"
    override val libraryMenuDescription = "メニュー"
    override val libraryOpenWorkActions = "作品を推敲"
    override val viewerReturnTo2d = "2Dに戻る"
    override val viewerShare = "共有"
    override val viewerOpenInStudio = "制作で開く"
    override val viewerCopyImage = "クリップボードにコピー"
    override val viewerImageCopied = "クリップボードにコピーしました"
    override val viewerCopyWorkId = "作品IDをコピー"
    override val viewerOldest = "最古へ"
    override val viewerCaptionShow = "詞書の表示"
    override val viewerCaptionDirection = "詞書の書字方向"
    override val viewerCaptionHorizontal = "横書き"
    override val viewerCaptionVertical = "縦書き"
    override val viewerCaptionPosition = "詞書の表示位置"
    override val viewerCaptionLeft = "左"
    override val viewerCaptionRight = "右"
    override val quickDrawDetails = "詳しく描く"
    override val quickDrawSubmit = "描画する"
    override fun quickDrawMeter(characters: Int, lines: Int) = "${characters}文字 · ${lines}行"
    override val quickDrawNeedsReviewGuide = "確認待ちの補完案があります（タップして開く）"
    override val quickDrawHasCandidatesGuide = "未保存の推敲候補があります（タップして開く）"
    override val quickDrawFailedGuide = "前回の描画に失敗しました（タップして再試行）"
    override val quickDrawCompletedBanner = "描き上がりました"
    override val quickDrawOpenWork = "見る"
    override val quickDrawOpenReview = "開く"
    override val quickDrawRetry = "再試行"
    override val waitStepDescription = "記述"
    override val waitStepInstructions = "指示書"
    override val waitStepScore = "楽譜"
    override val waitStepPicture = "画"
    override val quickDrawNotificationTitle = "inku"
    override val quickDrawNotificationBody = "作品が描き上がりました"
    override val textSizeStandard = "標準"
    override val textSizeLarge = "大きめ"
    override val textSizeLargest = "最大"
    override val studioTitle = "制作"
    override val worksTitle = "作品"
    override val historyWorkPackImport = "作品パックを取り込む"
    override val historyWorkPackPreview = "作品パックの取り込みを確認"
    override val historyWorkPackAccept = "取り込む"
    override val savedWorkExportWorkPack = "作品パックに書き出す"
    override fun historyWorkPackCounts(works: Int, skipped: Int, refinements: Int, nodes: Int, edges: Int) =
        "取り込む作品 $works 件、既存のため飛ばす作品 $skipped 件、推敲の記録 $refinements 件\n系譜の節 $nodes 件、辺 $edges 件"
    override val seriesTitle = "系譜"
    override val studioSubtitle = "言葉を記して、描く"
    override val productionTools = "制作ツール"
    override val reviseWork = "推敲する"
    override val back = "戻る"
    override val descriptionEditAction = "記述を変える"
    override val instructionEditAction = "指示書を編集"
    override val layoutEditAction = "配置を変える"
    override val colorCatalogEditAction = "色カタログを変える"
    override val modelEditAction = "モデルを変える"
    override val editingWorkLabel: (String) -> String = { hash -> "対象作品 $hash" }
    override val nextDrawingConditions = "次に描く条件"
    override val interpretationToggle = "指示書を見る"
    override val interpretationHide = "指示書を閉じる"

    override val statusStage1 = "描画を始めています…"
    override val statusStage2 = "描画中…"
    override val statusComposingFromDdl = "DDLからScoreを構成しています..."
    override val statusStopped = "停止しました。"
    // Both were English before the pack existed and were left so by the
    // translation pass; on the Japanese screen they stood out as the only
    // English failure lines.
    override val statusDrawFailed = "描画に失敗しました。"
    override val statusComposeFailed = "DDLからの構成に失敗しました。"
    override val statusSaved: (String) -> String = { hash -> "保存しました $hash" }
    override val statusSaveFailed = "保存に失敗しました。"
    override val restoreDrawingFailed = "前回の描画を復元できませんでした。"
    override val operationFailed = "操作を完了できませんでした。"
    override val pipelineDeclineFailed = "DDLの変更案を断れませんでした。"
    override val drawingContextUnreadable = "描画の状態を読めませんでした。"
    override val drawingContextMissing = "描画の状態が見つかりません。"
    override val candidateNotFound = "案が見つかりません。"
    override val demoFailed = "デモの描画に失敗しました。"
    override val licenseUpdateFailed = "ライセンスへの同意を保存できませんでした。"
    override val pipelineProposal = "DDLの変更案を確認してください。"
    override val pipelineOriginalDdl = "現在のDDL"
    override val pipelineProposedDdl = "変更後のDDL"
    override val pipelineUnreadNotKeptTitle = "案にそのまま残らない語"
    override val pipelineUnreadNotKeptHint = "元の DDL で読めなかった語のうち、案に同じ字では残らない語です。消えたか、別の語に書き換わっています。採用の前に案と見比べてください。"
    override val pipelineApprove = "変更を承認して描画"
    override val pipelineDecline = "変更しない"
    override val pipelineResume = "描画を続ける"
    override val pipelineDdlAuthority = "この作品はDDLをもとに描画します。"
    override val pipelineNewDescription = "記述から新しい作品を作る"
    override val pipelineNewDescriptionNotice = "次の描画は、新しい作品として保存します。"
    override val pipelineCheckDdl = "DDLと描画の診断を確認してください。"
    override val pipelineInterruptedSend = "中断された送信があります。この描画を取り消してから、もう一度始めてください。"
    override val pipelineNeedsAttention = "処理の結果を確認してください。"
    override fun pipelineAttentionReason(reason: String) = "理由: " + when (reason) {
        "stage1_failed" -> "記述の解釈を完了できませんでした"
        "hole_completion_failed" -> "DDLの補完候補を作れませんでした"
        "hole_completion_context_limit" -> "文脈が長すぎて補えなかった"
        "patch_declined" -> "補完候補を採用しませんでした"
        "hole_request_unavailable" -> "補完が必要な箇所を準備できませんでした"
        "compiler_diagnostics" -> "確認または修正が必要な箇所があります"
        "host_commit_failed" -> "作品の保存を完了できませんでした"
        "compiler_boundary_failed" -> "DDLを楽譜へ変換できませんでした"
        "svg_output_too_large" -> "生成したSVGがサイズ上限を超えたため、作品は自動保存されません"
        "image_ddl_failed" -> "写真から指示書を書けませんでした"
        "image_ddl_undrawable" -> "写真から書いた指示書では何も描けませんでした"
        "description_ddl_problems", "description_ddl_failed" -> "記述から指示書を書けませんでした"
        "description_ddl_undrawable" -> "書いた指示書から何も描けませんでした。記述かモデルを変えて、もう一度描いてください"
        else -> reason
    }
    override fun pipelineFailureCause(failure: String, attempts: Int, detail: String?): String {
        val cause = when (failure) {
            "transport_timeout" -> "モデルの応答が制限時間内に返りませんでした"
            "transport_unavailable" -> "モデルに接続できませんでした"
            "rate_limited" -> "モデルの提供元が要求を制限しました"
            "provider_rejected" -> if (detail == "credentials_unavailable") "モデルのAPIキーがありません" else "モデルの提供元が要求を断りました"
            "malformed_payload" -> "モデルの応答を読めませんでした"
            "schema_violation" -> "モデルの応答が決まった形になっていませんでした"
            "semantic_violation" -> "モデルの応答を描画に使えませんでした"
            else -> return ""
        }
        return "（$cause${if (attempts > 1) "。${attempts}回試しました" else ""}）"
    }
    override val pipelineAnswerProposalFirst = "補完候補に答えてから、DDLを編集してください。"
    override val pipelineDiagnostics = "描画の診断"
    override fun pipelinePluginDiagnostic(reason: String, name: String, suggestion: String?) = when (reason) {
        "plugin_disabled" -> "プラグイン $name は無効になっているため、この文は描かれていません。有効にすると描けます。"
        "plugin_name_mismatch" -> "プラグイン $name は登録名と一致しないため、この文は描かれていません。" +
            (suggestion?.let { "$it のことですか。" } ?: "")
        "plugin_version_mismatch" -> "プラグイン $name の中身が作品の保存時と違うため、この文は描かれていません。"
        "plugin_count_out_of_range" -> "プラグイン $name に書いた数がこの語の受けられる範囲の外のため、この文は描かれていません。"
        else -> "プラグイン $name はこの環境に登録されていないため、この文は描かれていません。"
    }
    override fun pipelineRenderWarning(kind: String, name: String?) = when (kind) {
        "invalid_color" -> "色表の「${name ?: "?"}」の値が#rrggbbの形ではないため、この値は使わずに描きました。名前つきの色は既定の色で描いています。"
        "process_scrape_residue_small" -> "削り跡をつけた物が、ほとんど残らずに消えて見えます。描画は続けました。"
        "process_reserve_unused" -> "塗り残しの形に重なる痕がないため、何も欠けていません。描画は続けました。"
        "process_reserve_covers" -> "塗り残しが、ほかの物の大半を欠けさせました。描画は続けました。"
        "process_dropped_on_arc_pair" -> "弧を合わせた形には削り跡・塗り残し・重ね描きを添えられないため、その語を外して描きました。"
        "process_reserve_too_complex" -> "塗り残しの形が複雑すぎるため、その塗り残しは描きませんでした。描画は続けました。"
        "process_scrape_kept" -> "書き出しが重すぎるため、削り跡の物を1つ削らずに描きました。"
        "process_reserve_kept" -> "書き出しが重すぎるため、塗り残しの穴を開けずに物を描きました。"
        else -> "描画の警告があります（$kind）。描画は続けました。"
    }
    override val descriptionOnlyLabels = "記述が通し番号と［　］の注記だけで、描くところが残っていません。描きたいことを書いてください。"
    override fun inputTooLong(kind: String, length: Int, limit: Int) =
        when (kind) { "ddl" -> "指示書"; "sketch" -> "写生文"; else -> "記述" } +
            "が長すぎます（${length}字。上限は${limit}字です）。"
    override fun savedRenderRefused(code: String) = "このScoreは描けません: " + when (code) {
        "resource_authority" -> "作品の資源の方針を確かめられませんでした"
        "performance_stopped" -> "描画が上限に達して止まりました"
        "invalid_score" -> "Scoreが描ける形ではありません"
        "mark_too_large" -> "大きすぎる印があります"
        "output_too_large" -> "描いたSVGが大きすぎます"
        "svg_output_too_large" -> "描いたSVGが設定上限を超えたため、この作品は保存されませんでした"
        "non_finite_value" -> "数でない値（無限大など）があります"
        "invalid_saved_performance" -> "保存された内容を読めません"
        "internal_invariant" -> "描画coreの内部で問題が起きました"
        "invalid_svg_limit" -> "SVGの上限設定が正しくありません"
        else -> code.replace('_', ' ')
    }
    override val pipelineOmissions: (Int) -> String = { count -> "省略した配置・関係: $count 件。ほかの部分は描画を続けます。" }
    override val pipelinePartialExecution: (Int, Int) -> String = { requested, executed ->
        "${requested}個の要求のうち、実行可能な${executed}個を描画しました。"
    }

    override val batchTooManyItems: (Int, Int) -> String = { max, actual ->
        "バッチは最大 $max 件までです。現在: $actual 件"
    }
    override val batchRunning: (Int, Int) -> String = { done, total -> "Batch running: $done/$total" }
    override val batchCompleted: (Int, Int, Int) -> String = { success, failures, total ->
        "Batch completed: 成功 $success / 失敗 $failures / 全 $total"
    }

    override val demoRunning = "デモ実行中"
    override val demoGeneratingPrompt = "デモ指示文生成中"
    override val demoDrawing = "デモ描画中"
    override val demoDrawn: (String) -> String = { hash -> "デモ描画完了 $hash" }
    override val demoNextIn: (Int) -> String = { seconds -> "次の描画まで ${seconds}秒" }
    override val demoStoppedAtLimit: (Int) -> String = { limit -> "デモ上限 $limit 件で停止しました。" }
    override val demoPromptGenerationEmpty = "デモ指示文生成が空でした。"

    override val refinementInProgress = "推敲の候補を生成中です。"
    override val refinementFailed = "候補の生成に失敗しました。"
    override val refinementNeedsDescription = "この作品には記述が無いため、推敲の候補を作れません。記述から描いた作品を選んでください。"
    override val refinementNeedsDdl = "この作品には指示書が無いため、推敲の候補を作れません。"
    override val refinementNoOtherCatalog = "別の色カタログがありません。"
    override val refinementElementLabel: (String) -> String = { id ->
        when (id) {
            "layout" -> "配置"
            "color" -> "色カタログ"
            else -> id
        }
    }
    override val recomposeModeLabel: (String) -> String = { id ->
        when (id) {
            "principled" -> "原理に沿う"
            "chance" -> "偶然に委ねる"
            else -> id
        }
    }
    override fun recomposeReason(reason: String): String = when (reason) {
        "nothing_to_move" -> "この作品には数で書いた範囲が無い。"
        "not_canonical" -> "指示書に未確定の部分があるため、構図を動かせない。"
        "unsupported_sentence" -> "この指示書には構図の変更に対応していない文がある。"
        "unplaced_sentence" -> "範囲も場所も書かれていない文があるため、指示書の範囲は選び直せない。"
        "author_range" -> "作者が指定した範囲を保つため、構図を動かせない。"
        "no_other_answer" -> "今と違う構図が見つからない。"
        "same_ranges" -> "偶然が今と同じ構図の範囲を選んだ。"
        "unsolved" -> "組み合わせが多すぎて別の構図を探せない。"
        "not_canonical_after" -> "変更後の指示書を確かめられないため、構図を動かせない。"
        else -> "別の構図を使えないため、構図の範囲を保つ。"
    }
    override val recomposeKeptRanges = "指示書は変えず、配置の seed を変えて描き直しました。"

    override val variationAmplitudeLabel: (String) -> String = { id ->
        when (id) {
            "small" -> "控えめ"
            "medium" -> "中庸"
            "large" -> "大胆"
            else -> id
        }
    }

    override val comparisonModelSelectPrompt = "比較するモデルを1つ以上選択してください。"
    override val comparisonModelChoiceBlocked = "対象作品を描いたモデルは選べません。"
    override val comparisonKindLabel: (String) -> String = { id ->
        when (id) {
            "adjust" -> "調整"
            "model" -> "モデル"
            else -> id
        }
    }
    override val comparisonKindDescription: (String) -> String = { id ->
        when (id) {
            "adjust" -> "描画要素を編集する"
            "model" -> "モデルを編集する"
            else -> id
        }
    }

    override val workActionTool = "てざわりを変える"
    override val toolChangeHint = "てざわり（筆記具）だけを替えます。配置・色・支持体は保ちます。てざわりを書いていない文には、新しい語を書き足します。"
    override val toolChangeUniform = "すべての文を同じ筆記具にする"
    override val toolChangePerSentence = "文ごとに違う筆記具にする"
    override val toolChangePerSentenceCandidate: (Int) -> String = { number -> "文ごと $number" }
    override val toolChangePlaceholder = "替え方を選んで「4案を作る」を押すと、筆記具を替えた4案を並べます。もう一度押すと、並んでいる案を捨てて新しい4案に替えます。"
    override val toolChangeNone = "この作品には、てざわりを替えられる文がありません。"
    override val toolChangeMakeFour = "4案を作る"
    override val toolChangeDiscard = "破棄"
    override val toolChangeDiscardAndClose = "すべて破棄して閉じる"
    override val derivationOrigin = "起点"
    override val derivationUnknown = "不明"
    override val derivationLabel: (String) -> String = { kind ->
        when (kind) {
            "age_change" -> "経年"
            "canvas_aspect_change" -> "キャンバス変更"
            "canvas_fit" -> "はめ込み"
            "catalog_change" -> "色"
            "chunk_move" -> "まとまりの手"
            "color_arrangement_change" -> "配色"
            "composition_form_change" -> "構図と法則"
            "ddl_edit" -> "DDL編集"
            "description_edit" -> "記述編集"
            "external_seed_change" -> "外部の種"
            "ground_change" -> "支持体"
            "hacho_change" -> "破調"
            "language_comparison" -> "言語"
            "layout_change" -> "配置"
            "laws_change" -> "法則"
            "model_comparison" -> "モデル"
            "reinterpretation" -> "解釈"
            "render_engine_change" -> "描画エンジン"
            "renga_reply" -> "連歌の付句"
            "replay" -> "再描画"
            "sketch_grain_change" -> "写生の有無"
            "tool_change" -> "てざわり"
            "touch_change" -> "タッチ"
            "variation" -> "変奏（旧）"
            else -> derivationUnknown
        }
    }

    override val modelCatalogRefreshed = "ローカルモデルカタログを更新しました。"
    override val modelListFetchFailed = "モデルリスト取得に失敗しました。"
    override val modelListAccessDenied: (Int) -> String = { code -> "モデルリストを取得できませんでした（HTTP $code）。APIキーと利用権限を確認してください。" }
    override val modelListFetching: (String) -> String = { id -> "$id のモデルリストを取得しています..." }
    override val modelListFetched: (Int, String) -> String = { count, suffix ->
        "${count}件のモデルを取得しました。$suffix"
    }
    override val modelListNvidiaSuffix = " Gemma-4-31bを選択できます。"
    override val modelSettingsSaved = "モデル設定を保存しました。"
    override val modelSettingsSaveFailed = "モデル設定の保存に失敗しました。"
    override val apiKeyDeleted = "APIキーを削除しました。"
    override val apiKeyDeleteFailed = "APIキー削除に失敗しました。"
    override val serviceDeleted = "サービスを削除しました。"
    override val serviceDeleteFailed = "サービス削除に失敗しました。"
    override val modelLicenseFirst: (String) -> String = { name -> "先に${name}のライセンス同意を押してください。" }
    override val modelDownloadAlreadyRunning = "モデル取得はすでに実行中です。"
    override val modelDownloadStarting = "モデル取得を開始しています..."
    override val modelRedownloadStarting = "モデルを再取得しています..."
    override val modelDownloadFinished = "モデル取得が完了しました。"
    override val modelRedownloadFinished = "モデル再取得が完了しました。"
    override val modelDownloadCancelled = "モデル取得を中断しました。"
    override val modelDownloadFailed = "モデル取得に失敗しました。"
    override val modelLocalInfoMissing: (String, String) -> String = { stage, modelId ->
        "$stage のローカルモデル情報がありません: $modelId"
    }
    override val modelNotDownloadedYet: (String, String, String) -> String = { stage, name, state ->
        "$stage の $name は未取得です。モデル設定で取得を完了してください。現在: $state"
    }

    override val errorServiceIdFormat = "Service ID は英数字・_・- で入力してください。"
    override val errorProviderDailyBudget = "モデル提供元の1日の要求上限に達しました。"
    override val errorProviderInputBudget = "入力がモデル提供元のトークン上限を超えています。"
    override val errorProviderInputCount = "入力トークン数を確認できませんでした。"
    override val errorDuplicateModelIds = "同じモデル ID が複数あります。"
    override val errorServiceNotFound: (String) -> String = { id -> "サービスが見つかりません: $id" }
    override val errorProviderModelsUnsupported: (String) -> String = { name ->
        "$name のモデル取得はAndroid版では未対応です。"
    }
    override val errorProviderNotFoundForModel: (String) -> String = { modelId ->
        "モデルに対応する接続先が見つかりません: $modelId"
    }
    override val errorModelNotAvailable: (String) -> String = { modelId ->
        "使用できる公開済みモデルを選択してから描いてください: $modelId"
    }
    override val errorProviderBaseUrlMissing: (String) -> String = { name -> "$name のBase URLが未設定です。" }
    override val errorProviderApiKeyMissing: (String) -> String = { name -> "$name のAPIキーが未設定です。" }
    override val errorModelInfoMissing: (String) -> String = { modelId -> "モデル情報がありません: $modelId" }
    override val errorModelNotReady: (String) -> String = { name ->
        "$name は未取得です。Settingsで取得を完了してください。"
    }
    override val errorModelPathMissing: (String) -> String = { name -> "$name の保存先がありません。" }
    override val errorModelFileMissing: (String, String) -> String = { name, path ->
        "$name のモデルファイルが見つかりません: $path"
    }
    override val errorBaseUrlInvalid = "Base URLが正しいURLではありません。"
    override val errorBaseUrlInsecure =
        "安全でないBase URLです。HTTPS、または端末内localhost/127.0.0.1のHTTPのみ使用できます。"

    // --- Screens (InkuApp.kt) ----------------------------------------------
    override val refineOneKindOnly = "1 回の推敲で変えられるのは 1 種類だけです。"
    override val providerAdd = "AIサービスを追加"
    override val apiKey = "APIキー"
    override val apiKeyDelete = "APIキーを削除"
    override val apiKeySet = "APIキーを設定"
    override val apiKeyUnset = "APIキー未設定"
    override val apiKeySetAlready = "APIキー設定済み"
    override val baseUrlChange = "Base URLを変更"
    override val drawFromDdl = "DDLから描画"
    override val ddlOverwriteTitle = "DDLの編集結果が失われます"
    override fun canvasFitMessage(declared: String, paper: String) = "このDDLは画面比${declared}で書かれています。今の紙（${paper}）にどう描きますか。はめ込むと、構図をそのままの比で紙の中央に置き、余白は地になります。"
    override val canvasFitRun = "はめ込んで描く"
    override val canvasFitStretch = "この紙に合わせて描く"
    override val ddlOverwriteRedraw = "記述から描き直す"
    override fun chatGptSignOutBody(label: String) = "「$label」の ChatGPT でサインインを切ります。もう一度使うには再認証が必要です。"
    override val discard = "破棄"
    override val ddl3dMode = "2D / 3D表示"
    override val ddl3dTitle = "3D表示（実験）"
    override val ddl3dPreparing = "3Dを準備中…"
    override val ddl3dFailed = "この作品を3Dで表示できません。2Dで閲覧を続けられます。"
    override val ddl3dDetails = "詳細"
    override val ddl3dRetry = "再試行"
    override val ddl3dReturn = "2Dに戻る"
    override val ddl3dNotices = "3D表示（実験）のライセンス"
    override val ddl3dShareFailed = "3D表示の画像・モデルを書き出せませんでした。"
    override val discardCandidatesTitle = "保存していない候補を破棄しますか"
    override fun discardCandidatesBody(count: Int) = "保存していない候補${count}件は残りません。残すものは先に「保存」してください。"
    override val discardInstructionsTitle = "指示書の編集を破棄しますか"
    override val discardInstructionsBody = "閉じると、この作品の指示書は保存したものに戻ります。直した指示書で描くには「DDLから描画」を押してください。"
    override val pipelineProposalNotAnswered = "DDLの変更案の承認が必要なため、止めました。"
    override val ddlEdit = "DDL編集"
    override val mascotSubtitle = "Incu (立方体) または Yuragi (蟹)"
    override val mascotIncu = "Incu (立方体)"
    override val localModelNote = "LiteRT-LM でローカル実行する Gemma モデルです。"
    override val exportPngTooLarge = "PNG出力サイズが大きすぎます。キャンバス比率または出力サイズを下げてください。"
    override val exportPngHeightOutOfRange: (Int, Int) -> String = { min, max -> "PNGの高さは${min}〜${max}pxにしてください。テンプレートの高さを直してください。" }
    // Web's wording (`settingsPngAlpha`); the earlier label read the opposite way.
    override val pngAlphaWhite = "白背景時アルファチャンネルを有効にする"
    override val stagesShared = "描画の全工程で共通"
    override val uiModeSubtitle = "UIの表示密度・構成"
    override val displaySafeMarginsSubtitle = "全画面表示でカメラ穴や画面端を避けます。用紙の比率は変わりません。"
    override val displaySafeMarginsToggle = "横方向の安全領域を使う"
    override val exportSubtitle = "Web版の出力設定"
    override val svgDisplayNote = "Web表示向けの標準SVG"
    override val mascotYuragi = "Yuragi (蟹)"
    override val exportHeightPx = "Y軸px"
    override val drawFromDdlButton = "▶  DDLから描画"
    override val demoStartButton = "▶  デモ開始"
    override val batchDrawButton = "▶  バッチ描画"
    override val starredOnly = "★ 星のみ"
    override val fullScreen = "⛶ 全画面"
    override val artworkDisplaying = "作品を表示中"
    override val artworkDisplayFailed = "作品を表示できませんでした。"
    override val artworkDetailFailed = "拡大表示を更新できませんでした。"
    override val exportButton = "⬆ 書き出し"
    override val settingsMisc = "その他"
    override val replaceSuffix = "を置換"
    override val application = "アプリケーション"
    override val export = "エクスポート"
    override val catalogDetail = "カタログ詳細"
    override val cancel = "キャンセル"
    override val canvas = "キャンバス"
    override val serviceId = "サービスID"
    override val serviceDeleteAction = "サービスを削除"
    override val serviceDeleteTitle = "サービス削除"
    override val serviceName = "サービス名"
    override val serviceNameChange = "サービス名を変更"
    override val uiModeSimple = "シンプルモード"
    override val uiModeSimpleLong = "シンプルモード表示"
    override val seedPhrase = "シードフレーズ"
    override val download = "ダウンロード"
    override val licenseBeforeDownload = "ダウンロード前に Gemma のライセンス同意が必要です。"
    override val templateEdit = "テンプレートを編集"
    override val templateAdd = "テンプレート追加"
    override val restoreDefaults = "デフォルト値に戻す"
    override val demo = "デモ"
    override val demoPromptWriting = "デモ指示文生成"
    override val demoView = "デモ表示"
    override val batch = "バッチ"
    override val batchHistory = "バッチ指示履歴"
    override val versionInfo = "バージョン情報"
    override val uiModeFull = "フルモード"
    override val uiModeFullLong = "フルモード表示"
    override val promptLabel = "プロンプト"
    override val searchPlaceholderLong = "プロンプト・ハッシュ・モデルで検索"
    override val noMatchingWorks = "条件に合う作品はありません。"
    // The trash takes web's words (`historyMoveToTrash`, `confirmTrashMessage`, ...).
    override val moveToTrash = "ごみ箱へ移動"
    override val trashedBadge = "ごみ箱"
    override val trashView: (Int) -> String = { count -> "ごみ箱 ($count)" }
    override val trashEmpty = "ごみ箱は空です。"
    override val restoreWork = "復元"
    override val deleteForGood = "完全削除"
    override val confirmTrash: (Int) -> String = { count -> "${count}件をごみ箱に移動しますか？" }
    override val confirmRestore: (Int) -> String = { count -> "${count}件を復元しますか？" }
    override val confirmDeleteForGood: (Int) -> String = { count -> "${count}件を完全に削除しますか？元に戻せません。" }
    override val confirmRun = "実行"
    override val workTrashed = "ごみ箱に移動しました。"
    override val workRestored = "ごみ箱から戻しました。"
    override val workDeleted = "完全に削除しました。"
    override val trashedWorkNote = "この作品はごみ箱にあります。"
    override val mascotTitle = "マスコット選択"
    override val model = "モデル"
    override val modelListFetch = "モデルリスト取得"
    override val modelListFetchSaveFirst = "取得する前に、モデル選択の変更を保存またはキャンセルしてください。"
    override val modelSearch = "モデル検索"
    override val modelSettings = "モデル設定"
    override val modelSelection = "モデル選択"
    override val modelPickerNotInList = "一覧にない"
    override val modelDetails = "モデル詳細"
    override val connectionSettings = "接続設定"
    override val modelPublishedCount: (Int) -> String = { count -> "$count モデルを公開中" }
    override val modelPickerCount: (Int, Int) -> String = { visible, total -> "$visible / $total モデルを表示" }
    override val modelDraftChanges = "未保存の変更"
    override val publishedModels = "ユーザーに公開するモデル"
    override val licenseAndDownload = "ライセンス/ダウンロード"
    override val licenseAndDownloaded = "ライセンス/取得済み"
    override val licenseAccepted = "ライセンスは同意済みです。"
    override val licenseAccept = "ライセンス同意"
    override val licenseRequired = "ライセンス同意が必要"
    override val apiKeyLocalNote = "ローカルLLMの場合、APIキー無しで利用可能な場合があります。"
    override val localModels = "ローカルモデル"
    override val svgPortableNote = "互換性重視のポータブルSVG"
    override val provenanceHash = "作品の来歴ハッシュ"
    override val workLineage = "作品の系譜"
    override val lineageVertical = "縦"
    override val lineageHorizontal = "横"
    override val lineageDisplayed = "表示中"
    override val lineageDeleted = "削除済み"
    override val lineageChildren: (Int) -> String = { count -> "子作品 ${count}件" }
    override val save = "保存"
    override val lineageEmpty = "作品を選ぶと、ここに系譜が表示されます。"
    override val saving = "保存中…"
    override val saved = "保存済み"
    override val makeCandidates = "候補を作る"
    override val candidateTapToReplace = "候補タップで置換"
    override val stop = "停止"
    override val selectNone = "全解除"
    override val selectAll = "全選択"
    override val noPublishedModels = "公開モデルは未選択です。"
    override val noPublishedModelsLong = "公開モデルは未選択です。接続先設定でモデルを選択してください。"
    override val supportedModel = "サポート対象"
    override val downloadAgain = "再取得"
    override val sketchFromLife = "写生"
    override val workActionSketchRedraw = "写生なし／ありで描き直す"
    override val workActionSketchWithMode: (String) -> String = { mode -> "写生${mode}で描き直す" }
    override val sketchTextEditLabel = "写生文"
    override val sketchTextRedraw = "直した写生文で描き直す"
    override val delete = "削除"
    override val downloading = "取得中"
    override val downloadable = "取得可能"
    override val downloaded = "取得済み"
    override val downloadState = "取得状況"
    override val accepted = "同意済み"
    override val name = "名前"
    override val change = "変更"
    override val failedLines = "失敗した行"
    override val demoSubtitle = "実行 / seed phrase / interval"
    override val demoRunAndSeed = "実行とシードフレーズ"
    override val history = "履歴"
    override val providerKind = "接続形式"
    override val paint = "描画する"
    override val drawingModel = "描画モデル"
    override val drawing = "描画中"
    override val imageSelectingCatalog = "画像から色カタログを選んでいます…"
    override val imageWritingDdl = "画像から指示書を書いています…"
    override val imageRevisingDdl = "指示書を直しています…"
    override val imageReviewingDdl = "画像と描いた画を見比べています…"
    override val readDrawReading = "記述を読んでいます…"
    override val readDrawComposing = "構図と法則を決めています…"
    override val readDrawRecomposing = "構図と法則を決め直しています…"
    override val readDrawWriting = "指示書を書いています…"
    override val readDrawRevising = "指示書を直しています…"
    override val readDrawReviewing = "描いた画を見て直しています…"
    override val stageReadingComposition = "構図の読み中…"
    override val stageChoosingColors = "配色の選択中…"
    override val stageChoosingLaws = "法則の選択中…"
    override val runStageCatalog = "色カタログ"; override val runStageReading = "読む"; override val runStageComposition = "構図"; override val runStageWriting = "書く"
    override val runStageReview = "見比べ"; override val runStageColors = "配色"; override val runStageLaws = "法則"; override val runStageInterpret = "型を埋める"
    override val runStageSketch = "写生"; override val runStageCompositionReading = "構図の読み"; override val runStageCompletion = "補完"
    override val runStageImageCatalog = "画像の色カタログ"; override val runStageImageWriting = "画像から書く"; override val runStageImageReview = "画像との見比べ"
    override val runFinishedReading = "読みました"; override val runFinishedReadingDropped: (String) -> String = { "読みました（$it 語を外した）" }
    override val runFinishedComposition: (String, String) -> String = { things, law -> "構図：物 $things つ・主の法則 $law" }
    override val runFinishedWriting = "書きました"; override val runFinishedReview = "見比べて直しました"
    override val runFinishedCatalog: (String, String) -> String = { stage, catalog -> "$stage：$catalog" }
    override val runFinishedLaw: (String, String) -> String = { stage, law -> "$stage：主の法則 $law" }
    override val runFinishedReady: (String) -> String = { "$it：完了" }
    override val runFinishedFallback: (String) -> String = { "$it：既定の形で続けました" }
    override val runFinishedRetried: (String) -> String = { "$it：問い直しました" }
    override val runLocalReview = "見比べ用に描いています…"; override val runLocalRender = "描いています…"; override val runLocalSave = "保存しています…"
    override val runStatusStageTokens: (String, String) -> String = { input, output -> "入力 $input・出力 $output" }
    override val runStatusTotalTokens: (String, String) -> String = { input, output -> "合計 入力 $input・出力 $output" }
    override val runStatusPartialTokens: (String, String) -> String = { input, output -> "合計（一部不明）入力 $input・出力 $output" }
    override val runStatusReceived: (String) -> String = { "受信 $it KB" }; override val runStatusElapsed: (String) -> String = { "経過 ${it}s" }
    override val batchRowOfTotal: (Int, Int) -> String = { current, total -> "$total 行中 $current 行目" }
    override val batchElapsed: (String) -> String = { "バッチ開始から $it" }
    override val elapsedSeconds: (String) -> String = { "$it 秒" }
    override val elapsedMinutes: (String, String) -> String = { m, s -> "$m 分 $s 秒" }
    override val elapsedHours: (String, String, String) -> String = { h, m, s -> "$h 時間 $m 分 $s 秒" }
    override val runStatusAwaitingReply: (Int, Int) -> String = { attempt, maxAttempts -> "応答待ち（$attempt/${maxAttempts}回目）" }
    override val runStatusRetrying: (Int, Int) -> String = { attempt, maxAttempts -> "再試行中（$attempt/${maxAttempts}回目）" }
    override val runStatusAskingAgain: (Int, Int) -> String = { attempt, maxAttempts -> "断られた案を理由を添えて問い直し中（$attempt/${maxAttempts}回目）" }
    override val pipelineUncompletedHoles = "補えなかった箇所"
    override fun pipelineHoleCompletionReason(reason: String): String = when (reason) {
        "established_fact_changed" -> "元の文で読めた語（位置・個数・色・形・動作など）が案で消えた"
        "owner_association_changed" -> "語と形の結びつきが案で変わった"
        "target_unresolved" -> "案にも読めない語が残り、描ける文にならなかった"
        "new_diagnostic" -> "案に新しい読めない語句が入った"
        "numeric_range_outside_words" -> "数の範囲が、括弧の前の位置の語の範囲から外れた"
        "range_words_not_kept" -> "言葉を直した範囲の、括弧の前の言葉か範囲の形が案で変わった"
        "dependency_rejected", "dependency_unresolved" -> "一緒に直す別の文が補えなかった"
        "outside_explicit_changed" -> "案が穴の外の書いた内容を変えた"
        "schema_violation" -> "モデルの答えが読めなかった"
        "unsupported" -> "今の文法では書けないと答えた"
        "ambiguous" -> "意味を一つに決められないと答えた"
        "context_limit" -> "文脈が長すぎて補えなかった"
        else -> if (reason.isEmpty()) "検査で断られた" else "検査で断られた（$reason）"
    }
    override val renderExpression = "描画表現"
    override val refinementElements = "描画要素"
    override val newApiKey = "新しいAPIキー"
    override val makeNewOrigin = "新しい起点にする"
    override val newWork = "新規作成"
    override val wildToggle = "筆致制限を外す"
    override val latest = "最新"
    override val tapSaijikiWord = "本文の歳時記語をタップ"
    override val tapWordToSelect = "本文の語をタップで選択"
    override val search = "検索"
    override val saijiki = "歳時記"
    override val saijikiDescriptionFallback = "記述の解釈に影響する語彙です。"
    override val svgGeneric = "汎用SVG"
    override val confirm = "決定"
    override val producedInstructions = "生成された指示文"
    override val producedInterpretation = "生成された指示書"
    override val working = "生成中…"
    override val lineage = "系譜"
    override fun lineageGenerations(maximum: Int, current: Int) = "系譜 $maximum-$current"
    override val tooltipLineage = "作品の派生関係を表示します。"
    override fun tooltipLineageGenerations(maximum: Int, current: Int) =
        "作品の派生関係を表示します。$maximum-$current は、この系譜のいちばん深い世代が $maximum、表示中の作品が $current 世代目であることを表します（起点が 1）。"
    override val lineageLoading = "系譜を読み込み中…"
    override val materials = "素材"
    override val materialsClose = "素材を閉じる"
    override val edit = "編集"
    override val svgEditable = "編集用SVG"
    override val svgEditableNote = "編集用メタデータとIDを含む"
    override val svgLive = "ライブ用SVG"
    override val svgLiveNote = "命令ごとに描く映像ソフト向けの、構造つきの完成画"
    override val renderExpressionSubtitle = "脱・規則化"
    override val colorCatalog = "色カタログ"
    override val colorCatalogAuto = "記述から自動選択"
    override val colorCatalogAutoDescription = "描画ごとに記述を読み、合う色カタログを選びます。"
    override val uiModeTitle = "表示モード"
    override val generationInfoTokensLabel = "生成情報のトークン数"
    override val generationInfoTokensDescription = "生成情報の「tokens in / out」に、作品を描いた送信の合計だけを出すか、型を埋める・法則・配色などの行も出すかを選びます。"
    override val generationInfoTokensTotal = "合計だけ"
    override val generationInfoTokensDetail = "詳細（工程ごとの行も出す）"
    override val displaySafeMarginsTitle = "端末表示余白"
    override val svgDisplay = "表示用SVG"
    override val demoInterval = "表示間隔"
    override val autoRepair = "補正"
    override val ddlLabelIn: (String) -> String = { lang -> if (lang == "en") "指示書（英語DDL）" else "指示書（日本語DDL）" }
    override val tooltipDdlLang = "指示書はこの言語の文法で読みます。数値の範囲の書き方も日本語と英語で違います。平仮名・片仮名・漢字が1字でもあれば日本語DDLになるので、英語の指示書に日本語の名前が1つ入るだけで日本語として読みます。"
    override val rangeNumbers = "範囲の数"
    override val rangeEditNote = "枠で範囲を確認できます。絵は「DDLから描画」で描き直します。"
    override fun completionRangeState(state: String) = when (state) {
        "completed" -> "補完"
        "numbers_changed" -> "数を直した"
        "words_changed" -> "言葉を直した"
        else -> ""
    }
    override fun completionRangeWordsEdited(count: Int) =
        "言葉を直した範囲が $count つあります。描くと補完がその範囲の数を書き直し、承認を求めます。"
    override val rangeInvalid = "例：日本語は（横1/3-2/3、縦2/3〜1）、英語は (horizontal 1/3 to 2/3, vertical 2/3 to 1)。日本語のつなぎは 〜・～・~・-・－、英語は to・-・– です。数は0から1で、始まりを終わりより小さくしてください。枠は最後の有効な範囲を示しています。"
    override val rangeClose = "範囲の編集を閉じる"
    override val awaitingInterpretation = "指示書を待機中…"
    override val miscSubtitle = "言語・文字の大きさ・表示"
    override val description = "記述"
    override val camera = "カメラ"
    override val cameraShutter = "シャッター"
    override val cameraCapturing = "撮影中"
    override val bundledPluginsTitle = "同梱プラグイン"
    override val ddlImportFile = "読込"
    override val ddlImportInvalid = "DDLファイルを読めませんでした"
    override fun ddlImportMigrated(count: Int) = "旧い歳時記から $count 箇所を書き換えました。"
    override fun ddlImportApproximated(words: Int, references: Int): String {
        val parts = listOfNotNull(
            words.takeIf { it > 0 }?.let { "語 $it 箇所" },
            references.takeIf { it > 0 }?.let { "定義の参照 $it 件" },
        )
        return if (parts.isEmpty()) "" else "旧い歳時記に無い" + parts.joinToString("と") + "は、近い語で読みました。"
    }
    override val ddlImportRequiresV2 = "この書き出しは古い形式です。v2 で書き出し直してください。"
    override fun ddlImportedPlugins(names: String) = "DDLと一緒にプラグイン定義を読み込みました（$names）。次の新しい作品だけに使います。"
    override val ddlExportWithPlugins = "DDL（プラグイン定義付き）"
    override val ddlExportWithPluginsNote = "DDLと、それが使うプラグインの定義。別の環境で読み込んでも同じ構図で描けます"
    override val bundledPluginsSubtitle = "無効にすると新しい作品で使われず、その語の文は理由を示して描かれません。保存済みの作品は自分の定義で描き直せます。"
    override val bundledPluginScene = "情景の語"
    override val bundledPluginObject = "物の語"
    override fun bundledPluginExample(word: String) = "例文：｛$word｝。"
    override fun pluginEditorReason(reason: String, suggestion: String?, candidates: List<String>) = when (reason) {
        "plugin_disabled" -> "無効になっています。有効にすると描けます。"
        "plugin_name_mismatch" -> suggestion?.let { "$it のことですか。" } ?: "入っていない名前です。"
        "plugin_name_ambiguous" -> "複数の語に当たります：${candidates.joinToString("、")}。"
        "plugin_version_mismatch" -> "作品に保存された版と一致しません。"
        "plugin_count_out_of_range" -> "数がこの語の受けられる範囲の外です。"
        else -> "入っていない名前です。"
    }
    override val pluginOffersTitle = "提示したプラグイン"
    override val pluginOffersNone = "提示なし"
    override val pluginOffersOmitted = "上限で落とした語"
    override fun pluginOfferStage(stage: String) = when (stage) { "generate_normalized_ddl" -> "下絵"; "write_description_ddl" -> "書く"; "review_description_ddl" -> "見直す"; "chunk_rewrite" -> "まとまりの書き直し"; else -> stage }
    override fun pluginOfferReason(reason: String) = when (reason) { "brace" -> "括弧で書いた"; "ddl" -> "DDL にあった"; "name" -> "名が記述に現れた"; else -> "" }
    override fun bundledPluginsToggle(words: String) = "使う（$words）"
    override val cameraReadyToEdit = "編集できます"
    override val cameraModelNotReady = "選択した端末内モデルが準備されていません。設定のモデルから取得するか、モデル選択を変えてください。"
    override val cameraCaptureUnavailable = "カメラを起動できませんでした"
    override val cameraEmptyImage = "撮影画像を受け取れませんでした"
    override val cameraDecodeFailed = "画像を準備できませんでした"
    override val cameraAnalysisFailed = "画像の解析に失敗しました"
    override val cameraEmptyResult = "画像の解析結果が空でした"
    override val retry = "再試行"
    override val menu = "メニュー"
    override val settings = "設定"
    override val saijikiTapNote = "語を押すと DDL 編集欄へ挿入します。"
    override val descriptionField = "説明"
    override val add = "追加"
    override val ddlOverwriteBody = "通常の描画を実行すると、現在の指示書（正規化DDL）は記述から書いた指示書で上書きされます。"
    override val selected = "選択中"
    override val close = "閉じる"
    override val renderTabArtwork = "描画"
    override val generationInfoTitle = "生成情報"
    override val generationInfoInputSection = "入力"
    override val generationInfoSketchSection = "写生"
    override val generationInfoInterpretationSection = "解釈"
    override val generationInfoPerformanceSection = "演奏"
    override val generationInfoIdentitySection = "同一性"
    override val generationInfoRunSection = "実行"
    override val generationInfoInputOrigin = "起点"
    override val generationInfoInputRoute = "経路"
    override val generationInfoVisionProvider = "Vision provider"
    override val generationInfoVisionModel = "Vision model"
    override val generationInfoVisionPromptVersion = "観察指示版"
    override val generationInfoVisionOutputMode = "Output mode"
    override val generationInfoNormalizedImageDimensions = "正規化撮影寸法"
    override val generationInfoInputOriginCamera = "カメラ"
    override val generationInfoInputOriginPhotoPicker = "既存の写真"
    override val generationInfoInputRouteLocalDescriptionToNim = "端末内記述 → NIM"
    override val generationInfoInputRouteLocalDdlToNimStage2 = "端末内DDL → NIM 旧 Stage 2"
    override val generationInfoInputRouteDescriptionToPipeline = "写真の記述 → 描画設定"
    override val generationInfoInputRouteDdlToPipelineStage2 = "写真のDDL → 旧描画設定の補完"
    override val generationInfoInputRouteImageDdlToPipeline = "写真から書いたDDL → 見比べて直す"
    override val generationInfoVisionOutputModeDescription = "記述"
    override val generationInfoVisionOutputModeDdl = "DDL"
    override val generationInfoSketchGrain = "区切り"
    override val generationInfoSketchState = "写生の記録"
    override val generationInfoStage1Model = "指示書のモデル"
    override val generationInfoStage2Model = "補完のモデル"
    override val generationInfoLanguageRequested = "要求した言語"
    override val generationInfoLanguageResolved = "解決した言語"
    override val generationInfoInterpretationSeed = "解釈 seed"
    override val generationInfoVariationAmplitude = "変奏（旧）"
    override val generationInfoVariationSeed = "変奏（旧） seed"
    override val generationInfoCompositionSeed = "配置 seed"
    override val generationInfoRenderSeed = "render seed"
    override val generationInfoSeedText = "種テキスト"
    override val generationInfoRenderWild = "筆致制限を外す"
    override val generationInfoColorCatalog = "色カタログ"
    override val catalogReadingSelection = "選び方"
    override val catalogReadingLabel = "色の読み"
    override val catalogReadingModel = "光と色の読みから選んだ"
    override val catalogReadingSeed = "読めるものが無く、実行の種で選んだ"
    override val catalogReadingFallback = "選びに失敗し既定のカタログ"
    override val catalogReadingDropped: (Int, Int) -> String = { axes, colors -> "記述に無いため落とした項目：軸 $axes・色 $colors" }
    override val generationInfoColorMap = "色の対応"
    override val generationInfoCanvasAspect = "キャンバス"
    override val generationInfoCanvasRatio = "キャンバスの比率"
    override val generationInfoRenderHash = "作品の来歴ハッシュ"
    override val generationInfoRenderEngineId = "Render engine ID"
    override val generationInfoRenderEngineVersion = "Render engine version"
    override val generationInfoCreated = "作成日"
    override val generationInfoElapsed = "処理時間"
    override val generationInfoWildLifted = "外した"
    override val generationInfoWildNotLifted = "外さない"
    override val parentSuffix: (String, String) -> String = { hash, catalog -> " 親: $hash / $catalog" }
    override val downloadOf: (String) -> String = { name -> "$name の取得" }
    override val choiceSameAsTarget: (String) -> String = { label -> "$label（対象と同じ）" }
    override val optionCount: (Int) -> String = { count -> "${count}案" }
    override val batchFailureLine: (Int, String, String) -> String = { line, input, message -> "${line}行目  $input  $message" }
    override val filteredOfTotal: (Int, Int) -> String = { filtered, total -> "$filtered/${total}件" }
    override val groupAlternatives: (String) -> String = { group -> "$group / 代替候補" }
    override val lineNumber: (Int) -> String = { line -> "${line}行目" }
    override val batchHistoryPill: (String, Int) -> String = { first, lines -> "$first（${lines}行）" }
    override val ofOneHundred: (Int) -> String = { count -> "${count}件/100件" }
    override val apiKeyDeleteBody: (String) -> String = { name -> "$name の保存済みAPIキーを削除します。" }
    override val serviceDeleteBody: (String) -> String = { name -> "$name をモデル接続先から削除します。" }
    override val seconds: (Int) -> String = { seconds -> "${seconds}秒" }
    override val llmSummary: (String) -> String = { model -> "LLM $model · デモ・描画の全工程で共通" }
    override val llmSummaryDot: (String) -> String = { model -> "LLM · $model · デモ・描画の全工程で共通" }
    override val qualityTier: (String) -> String = { tier -> "品質: $tier" }
    override val batchTally: (Int, Int, Int) -> String = { success, failures, total -> "成功 $success / 失敗 $failures / 全 $total" }
    override val exportOf: (String) -> String = { hash -> "書き出し  F$hash" }
    override val latestOf: (String) -> String = { hash -> "最新 F$hash" }
    override val remainingSeconds: (Int) -> String = { seconds -> "残り ${seconds}秒" }
    override val modelsToCompare: (Int) -> String = { max -> "比較するモデル (最大 $max)" }
    override val downloadStateOf: (String, String) -> String = { state, progress -> "状態: $state$progress" }
    override val generationOf: (Int) -> String = { n -> "第${n}世代" }

    override val exportTemplateBuiltinDescription: (Int) -> String = { px -> "PNG / Y軸 ${px}px" }

    override val stateExpanded = "展開中"
    override val stateCollapsed = "折りたたみ中"
    override val worksScrollbarDescription = "作品のスクロールバー"
    override val listSeparator = "・"
    override val statusRendered: (String) -> String = { hash -> "描画しました（F$hash）" }
    override val statusComposed: (String) -> String = { hash -> "指示書から描画しました（F$hash）" }
    override val promptEmpty = "記述が空です。"
    override val batchEmpty = "バッチが空です。"
    override val hashCopied = "ハッシュをコピーしました。"
    override val exportPreparing: (String) -> String = { format -> "$format を準備しています…" }
    override val exportDone: (String, String) -> String = { format, hash -> "$format を書き出しました（F$hash）" }
    override val exportFailed: (String) -> String = { format -> "$format の書き出しに失敗しました。" }
    override val copy = "コピー"
    override val providerLabel = "接続先"

    override val settingsQuickSwitches = "クイック切替"
    override val uiModeCustom = "カスタム"
    override val settingsDisplayAndControls = "表示と操作"
    override val settingsStudioAndDrawing = "制作・描画"
    override val drawDefaultsTitle = "描くときのデフォルト"
    override val drawDefaultsSubtitle = "記述・画像・バッチの既定条件"
    override val drawDefaultsPaneSubtitle = "記述・画像・バッチ"
    override val settingsConnectionsAndModels = "接続とモデル"
    override val settingsExportAndLimits = "書き出しと制限"
    override val settingsVocabularyAndData = "歳時記とデータ"
    override val saijikiPaneTitle = "歳時記・未読語"
    override val saijikiPaneSubtitle = "歳時記の語・未読語台帳"
    override val dataPaneTitle = "バックアップとデータ"
    override val dataPaneSubtitle = "データベースのバックアップ・復元"
    override val settingsAboutAndLogs = "inku について・ログ"
    override val aboutInku = "inku について"
    override val drawingLogTitle = "描画ログ"
    override val drawingLogSubtitle = "直近 100 件の実測メトリクス"
    override val drawingLogPaneSubtitle = "直近 100 件"
    override val imageUploadNoticeTitle = "画像を外部モデルへ送信しますか？"
    override val imageUploadNoticeBody = "選んだ画像（または撮影した写真）を縮小・再圧縮して外部Visionモデルへ送信し、作品を描きます。元写真はアプリ内に保存しません。"
    override val continueAction = "続ける"
    override val discardEdits = "編集を破棄"
    override val ddlRangeCursorHint = "数値範囲にカーソルを置くと、作品上に範囲枠をプレビューします。"
    override val imageTab = "画像"
    override val workInfo = "作品情報"
    override val shareCardTitle = "共有カード（PNG）"
    override val shareCardSubtitle = "作品に記述と色カタログを添えたカード画像"
    override val lineageOverview = "全体図"
    override val lineageOverviewClose = "全体図を閉じる"
    override val lineageColophonButton = "奥書を読む"
    override val lineageReadColophon = "奥書を読む"
    override val selectionDone = "選択終了"
    override val expandAll = "すべて展開"
    override val workPackExportShort = "パック書出"
    override fun lineageExpandChildren(hidden: Int) = "▶ 子を開く（+$hidden）"
    override fun lineageCollapseChildren(children: Int) = "▼ 子を畳む（$children）"
    override val lineageDetails = "系譜の詳細"
    override val startMultiSelect = "複数選択を開始"
    override val clipboardImageSize = "クリップボード画像サイズ"
    override val clipboardImageSizeSubtitle = "作品を画像としてコピーするときの高さ（px）です。"
    override val showCaptionInViewer = "ビューアで詞書きを表示"
    override val drawWaitMotionToggle = "描画待機モーションを有効化"
    override val captionSettingsTitle = "詞書きの表示"
    override val captionSettingsSubtitle = "表示のオン/オフ・縦横・左右位置"
    override val drawMotionTitle = "描画モーション"
    override val drawMotionSubtitle = "描画待機中のマスコットと進行アニメーション"
    override val enableDrawMotion = "描画モーションをオンにする"
    override val generationInfoDetails = "詳細"
    override val generationInfoPrompt = "プロンプト"
    override val paletteNameSeparator = "・"

    override val drawDefaultsDrawingModel = "描画モデル"
    override val drawDefaultsVisionModel = "画像を読むモデル"
    override val modelPickerVisionHint = "画像を読むVision処理に使うモデルを選択します。"
    override val modelPickerSingleHint = "選んだモデルをこの操作に使います。"
    override val modelPickerNoModels = "選べるモデルがありません。設定 → モデル設定 で使用するモデルを選択してください。"
    override fun modelPickerSelected(name: String) = "選択中 $name"
    override val modelPickerConfirm = "決定"
    override val modelUnset = "未設定"
    override val drawDefaultsChooseVisionModel = "画像を読むモデルを選んでください。設定 → 描くときのデフォルト の「画像」で選べます。"

    override val workConditionsLabel = "表示中作品の条件"
    override val workConditionCanvas = "キャンバス"
    override val workConditionModel = "描画モデル"
    override val workConditionVisionModel = "画像を読むモデル"
    override val workConditionCatalog = "色カタログ"
    override val workConditionRoute = "描き方"
    override val workConditionSketch = "写生"
    override val workConditionComposition = "構図・法則・配色"
    override val workConditionWild = "筆致制限を外す"
    override val workConditionSize = "サイズ"
    override val workConditionCreated = "作成"
    override val workConditionOn = "オン"
    override val workConditionOff = "オフ"
    override val workConditionRead = "言葉で描く"
    override val workConditionStages = "型で描く"
    override val workConditionFixed = "固定"
    override val workConditionUnavailable = "N/A"
    override val workConditionCatalogAuto = "記述から自動選択"
    override val workConditionCatalogAutoFailed = "自動に失敗し、既定"
    override val workConditionCatalogAutoFailedDescription = "記述からの自動選択に失敗し、既定にした"
    override val workConditionCatalogAutoFailedImage = "画像からの自動選択に失敗し、既定にした"
    override val workConditionStage1Short = "解釈"
    override val workConditionStage2Short = "描画"
    override val workConditionCatalogRetired = "引退済み"
    override val workConditionCatalogNoRecord = "当時の色は記録がない"
    override fun workConditionCatalogNote(name: String, notes: List<String>) = "$name（${notes.joinToString("・")}）"
}
