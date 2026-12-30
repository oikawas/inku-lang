import Foundation
import InkuHost

enum DrawingStopAvailability {
    static func visible(running: Bool, projection: Data?) -> Bool {
        guard running else { return false }
        guard let projection, let view = try? ExactJSON(data: projection),
              view["svg_refusal"].object != nil else { return true }
        return view["can_cancel"].bool != false
    }
}

/// Projects only closed failure facts from one execution's terminal view, without reading logs or raw IO.
enum DrawingFailureMessage {
    static func imageFailure(_ refusal: ExactJSON, english: Bool, hasDiagnostic: Bool) -> String {
        let message = english ? "Instructions could not be written from the image. Choose another model and paint again."
            : "画像から指示書を書けませんでした。モデルを変えて、もう一度描いてください。"
        guard (refusal["failure"].string ?? refusal["reason"].string) == "provider_rejected",
              refusal["detail"] == .null, refusal["chatgpt"] == .null, !hasDiagnostic else { return message }
        return message + (english
            ? " The model provider refused the request. The model may not read images."
            : "モデルの提供元が要求を断りました。画像を読めないモデルの場合もあります。")
    }

    /// Web's pipelineAttentionText first ("Review the result… Reason: … (cause; tried N times)"), then the
    /// native diagnosis (stage, network/host reason, operation, HTTP status, URL error code) as details.
    /// `chatGPTCode` is the ChatGPT plan diagnostic this execution reported; Web `pipelineAttentionText` then names it
    /// with `chatgptStatus(code)` instead of the generic cause.
    static func text(for view: PipelineView, language: String, chatGPTCode: String? = nil, copy: ((String, String) -> String)? = nil) -> String? {
        guard view.phase == "failed" else { return nil }
        let english = language == "en"
        let events = (try? ExactJSON(data: view.eventsJSON).array) ?? []
        let failure = events.last { $0["tag"].string == "failed" }?["payload"]
        let action = failure?["stage"].string
        let projection = view.projectionJSON.flatMap { try? ExactJSON(data: $0) }
        if view.phaseReason == "placement_failed" || projection?["message_key"].string == "placementRejected" {
            return english ? "The model returned no usable positions. No child work was saved." : "置き手が使える位置を一つも返さなかったため、子の作品を作りませんでした。"
        }
        if view.phaseReason == "no_placement_targets" {
            return english ? "There are no phrases to reposition." : "置き直せる句がありません。"
        }
        let eventReason = failure?["reason"].string
        let reason = projection == nil ? eventReason : (projection?["display_provider_failure"]["failure"].string
            ?? (eventReason == "svg_too_large" ? eventReason : nil))
        if projection?["message_key"].string == "imageDdlFailed" || (projection == nil && (action == "write_image_ddl" || reason == "image_ddl_failed" || reason == "image_ddl_undrawable")) {
            let missingKey = view.providerMetrics.last(where: { $0.action == "write_image_ddl" })?.diagnostic?.hostCode == "credentials_unavailable"
            return imageFailure(projection?["provider_failure"] ?? failure ?? .null, english: english,
                                hasDiagnostic: chatGPTCode != nil || missingKey)
        }
        if let limit = svgRefusalLimit(projection: projection, failure: failure) {
            return svgLimitText(limit, language: language)
        }
        // Metrics belong to this view's execution. A sketch/catalog failure must not explain a later DDL failure.
        let finalMetric = projection?["show_provider_cause"].bool == false ? nil : action.flatMap { action in view.providerMetrics.last { $0.action == action } }
        // A completed final response can fail core validation; never borrow an earlier retry's network error.
        let metric = finalMetric.flatMap { metric in
            metric.outcome == .failed && reason != nil && metric.failure == reason ? metric : nil
        }
        let stage = action.flatMap { stages[$0] }.map { english ? $0.1 : $0.0 }
            ?? (english ? "Drawing processing" : "描画処理")
        let diagnostic = metric?.diagnostic

        let phaseReason = (projection?["message_key"].string ?? view.phaseReason).map { copy?("attentionReason." + $0, $0) ?? $0 }
            ?? action.flatMap { phaseReasons[$0] }.map { english ? $0.1 : $0.0 } ?? stage
        let attention = copy?("pipelineNeedsAttention", english ? "Review the result of this operation." : "処理の結果を確認してください。")
            ?? (english ? "Review the result of this operation." : "処理の結果を確認してください。")
        var web = attention + (english ? " Reason: " : " 理由: ") + phaseReason
        let matchingStage = projection?["show_provider_cause"].bool ?? view.phaseReason.flatMap { reasonStages[$0] }.map { actions in
            action.map { actions.contains($0) } ?? false
        } ?? false
        let credentials = reason == "provider_rejected" && diagnostic?.hostCode == "credentials_unavailable"
        if matchingStage, let chatGPTCode, finalMetric?.outcome != .completed {
            web += " " + ChatGPTStatusCopy.text(chatGPTCode, language: language)
        } else if matchingStage, let reason, let text = credentials ? (english ? "the model has no API key" : "モデルのAPIキーがありません")
            : causes[reason].map({ english ? $0.1 : $0.0 }) {
            let attempts = finalMetric.map { Int($0.identity.attempt) } ?? 1
            web += english ? " (" + text + (attempts > 1 ? "; tried \(attempts) times" : "") + ")"
                : "（" + text + (attempts > 1 ? "。\(attempts)回試しました" : "") + "）"
        }

        var details: [String] = []
        if let operation = diagnostic?.operation {
            let label: (String, String)
            switch operation {
            case .preparation: label = ("要求準備", "request preparation")
            case .admission: label = ("送信予算の確認・待機", "request-budget admission")
            case .tokenCount: label = ("入力token計測", "input-token counting")
            case .generation: label = ("生成要求", "generation request")
            }
            details.append(english ? label.1 : label.0)
        }
        if let status = metric?.httpStatus ?? diagnostic?.httpStatus, (100...599).contains(status) {
            details.append("HTTP \(status)")
        }
        if let diagnostic, diagnostic.kind == .network,
           diagnostic.errorDomain == NSURLErrorDomain, let code = diagnostic.errorCode {
            details.append("NSURLErrorDomain \(code)")
        }
        if let code = diagnostic?.hostCode, hostReasons[code] != nil { details.append(code) }
        if let reason, causes[reason] != nil, !details.contains(reason) { details.append(reason) }
        let nativeCause = diagnostic.flatMap { diagnosticReason($0, english: english) }
        let suffix = details.isEmpty ? "" : (english
            ? " (" + details.joined(separator: "; ") + ")"
            : "（" + details.joined(separator: "、") + "）")
        let supplement = stage + (nativeCause.map { (english ? ": " : "・") + $0 } ?? "") + suffix
        return web + (english ? " Details: " + supplement + "." : " 詳細: " + supplement + "。")
    }

    static func svgLimitText(_ limit: Int, language: String) -> String {
        language == "en" ? "The SVG exceeded the \(limit) MiB limit. The work was not saved. Change the limit in Settings → Limits."
            : "生成SVGが\(limit) MiBの上限を超えました。作品を保存していません。設定→制限値で上限を変更できます。"
    }

    static func svgRefusalLimit(projection: ExactJSON?, failure: ExactJSON?) -> Int? {
        if let refusal = projection?["svg_refusal"], refusal.object != nil,
           let bytes = refusal["limit_bytes"].number.flatMap(UInt64.init) { return Int(bytes / (1_024 * 1_024)) }
        guard failure?["reason"].string == "svg_too_large" else { return nil }
        return failure?["svg_limit_mib"].number.flatMap(Int.init)
    }
    static func isSVGRefusal(_ reason: String) -> Bool {
        ["svg_too_large", "svg_output_too_large"].contains(reason)
    }

    private static func diagnosticReason(_ diagnostic: ProviderAttemptDiagnostic, english: Bool) -> String? {
        if diagnostic.kind == .host, let code = diagnostic.hostCode, let text = hostReasons[code] {
            return english ? text.1 : text.0
        }
        guard diagnostic.kind == .network, diagnostic.errorDomain == NSURLErrorDomain,
              let code = diagnostic.errorCode else { return nil }
        let text: (String, String)
        switch code {
        case -1005: text = ("処理中に接続が失われました", "The connection was lost during this operation")
        case -1001: text = ("通信が期限を超えました", "The network request timed out")
        case -1004: text = ("接続先へ接続できませんでした", "Could not connect to the provider host")
        case -1003, -1006: text = ("接続先を見つけられませんでした", "Could not find the provider host")
        case -1009: text = ("ネットワークを利用できませんでした", "The network was unavailable")
        case -1200, -1201, -1202, -1203, -1204:
            text = ("安全な接続を確認できませんでした", "The secure connection could not be verified")
        case -999: text = ("通信が取り消されました", "The network request was cancelled")
        default: return nil
        }
        return english ? text.1 : text.0
    }

    private static let stages: [String: (String, String)] = [
        "read_description": ("記述の読み取り処理", "Description reading processing"),
        "compose_description": ("構図と法則の処理", "Composition and laws processing"),
        "write_description_ddl": ("記述の指示書生成処理", "Description DDL writing processing"),
        "review_description_ddl": ("記述の指示書の見直し処理", "Description DDL review processing"),
        "draw_image_review": ("見直し用の描画処理", "Review drawing processing"),
        "select_image_catalog": ("画像の色カタログ選択", "Image catalog selection"),
        "write_image_ddl": ("画像の指示書生成", "Image instruction writing"),
        "review_image_ddl": ("画像の見比べ", "Image review"),
        "render": ("SVG生成処理", "SVG drawing processing"),
        "generate_sketch": ("写生生成処理", "Sketch-from-life generation processing"),
        "select_description_catalog": ("配色選択処理", "Catalog selection processing"),
        "generate_normalized_ddl": ("指示書生成処理", "DDL generation processing"),
        "read_composition": ("構図読み取り処理", "Composition reading processing"),
        "choose_laws": ("法則の段の処理", "Laws stage processing"),
        "place_words": ("置き手", "Placing words"),
        "choose_colors": ("配色の段の処理", "Color stage processing"),
        "complete_visible_ddl_holes": ("指示書補完処理", "DDL hole-completion processing"),
    ]
    private static let reasonStages: [String: Set<String>] = [
        "stage1_failed": ["generate_normalized_ddl"],
        "hole_completion_failed": ["complete_visible_ddl_holes"],
        "description_ddl_failed": ["read_description", "compose_description", "write_description_ddl", "review_description_ddl"],
        "description_ddl_undrawable": ["read_description", "compose_description", "write_description_ddl", "review_description_ddl"],
    ]
    /// Web ja.ts/en.ts pipelineAttentionReason for the phase a failed action stops.
    private static let phaseReasons: [String: (String, String)] = [
        "render": ("SVGを生成できませんでした", "the SVG could not be drawn"),
        "generate_sketch": ("記述の解釈を完了できませんでした", "the description could not be interpreted"),
        "select_description_catalog": ("記述の解釈を完了できませんでした", "the description could not be interpreted"),
        "generate_normalized_ddl": ("記述の解釈を完了できませんでした", "the description could not be interpreted"),
        "complete_visible_ddl_holes": ("DDLの補完候補を作れませんでした", "a DDL completion proposal could not be prepared"),
    ]
    /// Web ja.ts/en.ts pipelineFailureCause.
    private static let causes: [String: (String, String)] = [
        "svg_too_large": ("生成SVGが設定した容量の上限を超えました。設定→制限値で上限を変更できます", "The SVG exceeds the configured size limit. Change it in Settings → Limits"),
        "transport_timeout": ("モデルの応答が制限時間内に返りませんでした", "the model did not answer within the time limit"),
        "transport_unavailable": ("モデルに接続できませんでした", "the model could not be reached"),
        "rate_limited": ("モデルの提供元が要求を制限しました", "the model provider rate-limited the request"),
        "input_over_budget": ("入力が長く、送信の枠に収まりません。少し待って描き直すか、ほかのモデルを選んでください", "the input is too long for the send budget; paint again a little later or choose another model"),
        "provider_rejected": ("モデルの提供元が要求を断りました", "the model provider refused the request"),
        "malformed_payload": ("モデルの応答を読めませんでした", "the model's answer could not be read"),
        "schema_violation": ("モデルの応答が決まった形になっていませんでした", "the model's answer was not in the expected form"),
        "semantic_violation": ("モデルの応答を描画に使えませんでした", "the model's answer could not be used for the drawing"),
    ]
    static func hostReason(_ code: String, language: String) -> String? {
        if code.hasPrefix("chatgpt_") || ChatGPTStatusCopy.codes.contains(code) {
            return ChatGPTStatusCopy.text(code, language: language)
        }
        guard let pair = hostReasons[code] else { return nil }
        return language == "en" ? pair.1 : pair.0
    }

    private static let hostReasons: [String: (String, String)] = [
        "provider_not_found": ("設定で接続先を選び直してください", "Choose an available provider in Settings"),
        "model_reference_missing": ("モデルを選んでください", "Choose a model"),
        "provider_configuration_invalid": ("設定で接続先を確認してください", "Check the provider configuration in Settings"),
        "provider_url_invalid": ("接続先の URL を確認してください", "Check the provider URL"),
        "comparison_candidate_requires_edit": ("この候補は指示書の確認が必要です", "Review the instructions for this option"),
        "saved_refinement_options_unavailable": ("保存した描画条件を読み取れません", "The saved drawing settings could not be read"),
        "saved_document_unavailable": ("保存した指示書を読み取れません", "The saved instructions could not be read"),
        "saved_work_changed_or_unavailable": ("元の作品が変わったか、開けなくなりました", "The original work has changed or is unavailable"),
        "credentials_unavailable": ("認証情報を利用できませんでした", "The provider credential was unavailable"),
        "provider_selection_required": ("サービスとモデルの選択が必要です", "A provider and model must be selected"),
        "provider_base_url_invalid": ("接続先の設定が不正です", "The provider endpoint configuration is invalid"),
        "invalid_provider_rate_limits": ("レート制限の設定が不正です", "The provider rate-limit configuration is invalid"),
        "transport_timeout": ("応答が期限を超えました", "The provider request timed out"),
        "rate_limited": ("レート制限により処理できませんでした", "A request rate limit prevented completion"),
        "transport_unavailable": ("通信を完了できませんでした", "The provider connection could not be completed"),
        "malformed_payload": ("応答を読み取れませんでした", "The provider response could not be read"),
        "invalid_json": ("応答を読み取れませんでした", "The provider response could not be read"),
        "duplicate_json_key": ("応答を読み取れませんでした", "The provider response could not be read"),
        "provider_response_too_large": ("応答が上限の大きさを超えました", "The provider response exceeded the size limit"),
    ]
}

/// Web `chatgptStatus(code)` (i18n ja.ts/en.ts:25-54). The exported reference keeps only the fallback, so the table
/// is copied here; a ChatGPT plan failure is worded with it in the drawing status and the plan settings.
public enum ChatGPTStatusCopy {
    public static func text(_ code: String, language: String) -> String {
        if code == "chatgpt_unpublished", let text = ServerTips.text("chatgptModelUnpublished", language: language) { return text }
        let entry = table[code] ?? ("ChatGPT でサインインの接続を確認してください。", "Check the Sign in with ChatGPT connection.")
        return language == "en" ? entry.1 : entry.0
    }

    /// The codes this table words; a test compares them with `fixtures/chatgpt-status-codes.json`.
    static var codes: Set<String> { Set(table.keys) }

    private static let table: [String: (String, String)] = [
        "chatgpt_unpublished": ("選択したモデルは ChatGPT で公開していません。モデルを選び直すか、ChatGPT の公開モデル選択で公開してください。", "The selected model is not published from ChatGPT. Choose another model or publish it in the ChatGPT public model selection."),
        "chatgpt_provider_selection_required": ("ChatGPT にサインインしてモデルを選んでください。", "Sign in to ChatGPT and choose a model."),
        "chatgpt_session_pin_required": ("ChatGPT の接続を確認し、もう一度やり直してください。", "Check the ChatGPT connection and try again."),
        "chatgpt_session_pin_conflict": ("異なる ChatGPT の登録が混在しています。接続を確認してください。", "These requests use different ChatGPT accounts. Check the connection."),
        "chatgpt_session_stale": ("ChatGPT の接続が古くなりました。サインインし直してください。", "The ChatGPT session has expired. Sign in again."),
        "chatgpt_operation_not_supported": ("この操作には ChatGPT を使えません。別の接続先を選んでください。", "ChatGPT does not support this action. Choose another provider."),
        "chatgpt_attempt_busy": ("ChatGPT の接続操作が終わるまでお待ちください。", "Wait for the current ChatGPT connection attempt to finish."),
        "chatgpt_attempt_not_found": ("ChatGPT の接続操作を最初からやり直してください。", "Start the ChatGPT connection again."),
        "chatgpt_auth_unavailable": ("ChatGPT の認証を開始できません。", "ChatGPT authentication could not start."),
        "chatgpt_callback_invalid": ("ChatGPT の認証結果を確認できません。", "The ChatGPT sign-in response could not be verified."),
        "chatgpt_credentials_unavailable": ("ChatGPT の認証情報を読み取れません。", "The ChatGPT credentials could not be read."),
        "chatgpt_credentials_write_failed": ("ChatGPT の認証情報を保存できません。", "The ChatGPT credentials could not be saved."),
        "chatgpt_endpoint_invalid": ("ChatGPT の接続先を確認してください。", "Check the ChatGPT endpoint."),
        "chatgpt_flow_invalid": ("ChatGPT の認証をやり直してください。", "Restart ChatGPT sign-in."),
        "chatgpt_identity_invalid": ("ChatGPT のアカウントを確認できません。", "The ChatGPT account could not be verified."),
        "chatgpt_models_unavailable": ("ChatGPT のモデル一覧を取得できません。", "The ChatGPT model list is unavailable."),
        "chatgpt_profile_limit": ("ChatGPT の登録数が上限に達しました。", "The ChatGPT registration limit has been reached."),
        "chatgpt_provider_settings_invalid": ("ChatGPT の接続設定を確認してください。", "Check the ChatGPT connection settings."),
        "chatgpt_publication_invalid": ("ChatGPT で使うモデルの選択を確認してください。", "Check the models selected for ChatGPT."),
        "chatgpt_storage_full": ("ChatGPT の登録を保存する空き容量がありません。", "There is not enough space to save the ChatGPT registration."),
        "chatgpt_models_loading": ("モデル一覧を取得しています…",
            "Loading models…"),
        "chatgpt_connected": ("接続済み",
            "Connected"),
        "chatgpt_signed_out": ("未接続",
            "Not connected"),
        "chatgpt_exported": ("この登録の更新は移送先が担当します。",
            "The receiving host renews this account."),
        "chatgpt_scope_required": ("接続済みですが、プラン利用の許可が必要です。",
            "Connected. Plan usage needs your permission."),
        "chatgpt_mode_not_allowed": ("デベロッパーモードまたはシングルユーザーモードが必要です。",
            "Developer mode or single-user mode is required."),
        "chatgpt_disabled": ("ChatGPT でサインインは無効です。",
            "Sign in with ChatGPT is disabled."),
        "chatgpt_owner_not_allowed": ("このアカウントは接続の所有者ではありません。",
            "This account does not own the connection."),
        "chatgpt_startup_unverified": ("ChatGPT でサインインに対応した起動入口を使用してください。",
            "Use the startup command that supports Sign in with ChatGPT."),
        "chatgpt_local_authorization_required": ("Macの専用アプリで認証し、保護された経路で登録を移送してください。",
            "Sign in with the Mac helper, then transfer the account through the protected connection."),
        "chatgpt_helper_requested": ("ブラウザの確認画面で「inku ChatGPT」を開いてください。開かない場合は下のリンクで再度開くか、このMacに専用アプリをセットアップしてください。",
            "Allow your browser to open inku ChatGPT. If it does not open, use the link below or set up the dedicated helper on this Mac."),
        "chatgpt_browser_unavailable": ("設定を始めたブラウザを開けませんでした。ブラウザの状態を確認してから、もう一度接続してください。",
            "The browser where you started setup could not be opened. Check it before connecting again."),
        "chatgpt_browser_required": ("このMacのChromeまたはBraveで認証してください。",
            "Authorize using Chrome or Brave on this Mac."),
        "chatgpt_reauthentication_required": ("保存した登録で再認証してください。",
            "Sign in again with the saved account."),
        "chatgpt_session_changed": ("登録が変更されました。状態を確認してください。",
            "The account changed. Check the connection."),
        "chatgpt_not_connected": ("ChatGPT でサインインしてください。",
            "Sign in with ChatGPT."),
        // One connection per host (the author, 2026-11-14): another account, and the guidance with signing out.
        "chatgpt_account_changed": ("前と違うアカウントです。新しい登録でサインインしてください。",
            "This is a different account. Sign in with a new registration."),
        "chatgpt_disconnect_in_settings": ("ChatGPT の設定で inku の接続を外せます。外した後のサインインは、新しい登録になります。",
            "You can remove inku's connection in ChatGPT's settings. Signing in after that makes a new registration."),
        // Sign in with ChatGPT step 4 (the author's answer): a time limit, and an answer that cannot be drawing data.
        "chatgpt_transport_timeout": ("ChatGPTの応答が制限時間内に返りませんでした。時間を置いて再試行してください。",
            "ChatGPT did not answer within the time limit. Try again later."),
        "chatgpt_response_failed": ("ChatGPT の応答が途中で失敗しました。もう一度お試しください。",
            "ChatGPT's response failed partway. Please try again."),
        "chatgpt_response_invalid": ("ChatGPTの応答を描画のデータとして受け取れませんでした。形式の診断が必要です。",
            "The ChatGPT response could not be used as drawing data. A protocol diagnosis is needed."),
        "chatgpt_response_too_large": ("ChatGPTの応答を描画のデータとして受け取れませんでした。形式の診断が必要です。",
            "The ChatGPT response could not be used as drawing data. A protocol diagnosis is needed."),
        "chatgpt_quota": ("プラン利用の上限に達しました。利用枠を確認してください。",
            "Plan usage reached its limit. Check your usage."),
        "subscription_sharing_usage_limit_exceeded": ("プラン利用の上限に達しました。利用枠を確認してください。",
            "Plan usage reached its limit. Check your usage."),
        "subscription_sharing_invalid_user": ("このアカウントでは ChatGPT のプランを使えません。サインインし直してください。",
            "This account can't use the ChatGPT plan here. Please sign in again."),
        "subscription_sharing_user_not_eligible": ("このアカウントではプランを利用できません。",
            "Plan usage is unavailable for this account."),
        "subscription_sharing_usage_unavailable": ("利用枠を確認できませんでした。時間を置いて再試行してください。",
            "Usage could not be checked. Try again later."),
        "chatgpt_admission_rejected": ("ChatGPTが要求を受け付けませんでした。認証情報を保持しています。接続を確認してください。",
            "ChatGPT could not admit this request. Check the connection; credentials were retained."),
        "chatpass_v2_invalid_authorization_context": ("ChatGPTの認可状態が拒否されました。接続を確認してください。",
            "The ChatGPT authorization context was rejected. Check the connection."),
        "chatpass_v2_scope_not_authorized": ("プラン利用の許可がありません。明示的に利用を許可してください。",
            "Plan usage permission is missing. Grant permission explicitly."),
        "subscription_sharing_unsupported_capability": ("この要求にはChatGPTプラン共有で未対応の機能があります。",
            "This request uses a capability unsupported by ChatGPT plan sharing."),
        "subscription_sharing_route_not_supported": ("この経路はChatGPTプラン共有では未対応です。",
            "This route is unsupported by ChatGPT plan sharing."),
        "subscription_sharing_user_unavailable": ("アカウントを確認できませんでした。時間を置いて再試行してください。",
            "The account could not be checked. Try again later."),
        "chatgpt_transport_unavailable": ("ChatGPTとの通信が途切れました。時間を置いて再試行してください。",
            "The ChatGPT connection was interrupted. Try again later."),
        "chatgpt_response_incomplete": ("応答が完了しませんでした。途中の出力は採用していません。",
            "The response did not finish. Partial output was discarded."),
        "chatgpt_model_not_offered": ("選択したモデルは利用できません。モデル設定で一覧を取得し、公開するモデルを選んで保存してください。",
            "The selected model is unavailable. Fetch the list in Model settings, select models to publish and save."),
        "chatgpt_unexpected_tool": ("ChatGPTの応答が描画用の関数呼出し形式と一致しませんでした。応答形式の診断が必要です。",
            "The ChatGPT response did not match the drawing function-call format. Response diagnostics are needed."),
        "chatgpt_refused": ("ChatGPTが要求を拒否しました。記述を見直してください。",
            "ChatGPT declined the request. Revise your description."),
        "chatgpt_revocation_unconfirmed": ("ローカル接続は解除しました。ChatGPT側の解除は未確認です。ChatGPT設定で確認してください。",
            "Signed out locally. Remote revocation is unconfirmed. Check ChatGPT settings."),
        "chatgpt_cancelled": ("接続操作を中止しました。",
            "Connection cancelled."),
    ]
}
