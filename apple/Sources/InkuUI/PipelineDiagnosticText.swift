import Foundation
import InkuHost

/// Web features/pipeline/diagnostics.ts: a diagnostic's location, reason, and disposition.
@MainActor enum PipelineDiagnosticText {
    static let indices = [("source_instruction_index", "source_instruction"), ("instruction_index", "instruction"), ("target_instruction_index", "target_instruction"), ("anchor_index", "anchor"), ("target_anchor_index", "target_anchor"), ("placement_group_index", "placement_group"), ("group_index", "group")]
    /// The render warnings of the making processes (相の筆), each with a text of its own.
    private static let processWarningKinds: Set<String> = ["process_scrape_residue_small", "process_reserve_unused", "process_reserve_covers", "process_dropped_on_arc_pair", "process_reserve_too_complex", "process_scrape_kept", "process_reserve_kept"]
    private static let scoreWarningKinds: Set<String> = ["newer_score_version", "unsupported_score_version", "score_version_mismatch"]
    static let renderNoticeKinds: Set<String> = ["newer_score_version", "unsupported_score_version"]
    private static func kind(_ value: ExactJSON) -> String? { value.string ?? value["kind"].string }
    private static func index(_ value: ExactJSON, depth: Int = 0) -> (String, Int)? {
        guard value.object != nil, depth < 30 else { return nil }
        for (field, label) in indices { if let n = value[field].number.flatMap(Int.init) { return (label, n) } }
        for field in ["owner", "value", "unit", "disposition"] { if let found = index(value[field], depth: depth + 1) { return found } }
        return nil
    }
    private static func part(_ value: String, _ display: DisplaySettings) -> String {
        display.webCopy("diagnosticPart." + value, value)
    }
    private static func reason(_ value: ExactJSON) -> String {
        for item in [value["reason"], value["failure"], value["cause"]["reason"], value["cause"]["failure"], value["issue_kind"]] {
            if let name = kind(item) ?? item["type"].string { return name }
        }
        return "diagnostic"
    }
    private static func template(_ key: String, _ fallback: String, _ args: [String], _ display: DisplaySettings) -> String {
        let raw = ServerTips.template(key, language: display.preferences.language, argumentCount: args.count) ?? fallback
        return String(format: raw, arguments: args)
    }
    private static func copiedTemplate(_ key: String, _ fallback: String, _ args: [String], _ display: DisplaySettings) -> String {
        String(format: display.webCopy(key, fallback), arguments: args)
    }
    /// Web diagnostics.ts leftOutSentence: a sentence left out whole for a limit, with the core's name.
    private static func leftOut(_ value: ExactJSON, _ channel: String) -> (line: String, name: String, dimension: String, maximum: String)? {
        let reason = value["cause"]["reason"], detail = reason["value"]
        guard channel == "resource", value["partial_execution"] == .null, kind(reason) == "budget_exceeded",
              let line = value["label"]["line"].number, let name = value["label"]["name"].string,
              let dimension = detail["dimension"].string, let maximum = detail["maximum"].number else { return nil }
        return (line, name, dimension, maximum)
    }
    /// One notice per limit for the sentences it left out, named, in place of one per omission.
    /// A record without names keeps its omissions as they are.
    static func notices(_ entries: [(channel: String, value: ExactJSON)], display: DisplaySettings, pluginWords: [PluginWord] = []) -> [(text: String, values: [ExactJSON])] {
        var out: [(text: String, values: [ExactJSON])] = []
        var groups: [(key: String, at: Int, names: [(line: String, name: String)], dimension: String, maximum: String)] = []
        for entry in entries {
            guard let sentence = leftOut(entry.value, entry.channel) else {
                out.append((format(entry.value, channel: entry.channel, display: display, pluginWords: pluginWords), [entry.value]))
                continue
            }
            let key = sentence.dimension + ":" + sentence.maximum
            let index = groups.firstIndex { $0.key == key } ?? groups.count
            if index == groups.count {
                groups.append((key, out.count, [], sentence.dimension, sentence.maximum))
                out.append(("", []))
            }
            out[groups[index].at].values.append(entry.value)
            if !groups[index].names.contains(where: { $0.line == sentence.line && $0.name == sentence.name }) {
                groups[index].names.append((sentence.line, sentence.name))
            }
        }
        let japanese = display.preferences.language != "en"
        for group in groups {
            let names = group.names.map(\.name)
            let named = names.count == 1
                ? template("pipelineDiagnosticLeftOutOne", "「%@」は描かれませんでした。", [names[0]], display)
                : names.count == 2
                    ? template("pipelineDiagnosticLeftOutTwo", "「%@」「%@」は描かれませんでした。", [names[0], names[1]], display)
                    : template("pipelineDiagnosticLeftOutMore", "「%@」「%@」ほか %@ 件は描かれませんでした。", [names[0], names[1], String(names.count - 2)], display)
            let because = group.dimension == "object_templates"
                ? template("pipelineDiagnosticSentenceLimit", "描く文の数が上限の %@ を超えたためです。", [group.maximum], display)
                : group.dimension == "primitive_marks"
                    ? template("pipelineDiagnosticMarkLimit", "痕の数が上限の %@ を超えたためです。", [group.maximum], display)
                    : template("pipelineDiagnosticPartLimit", "%@が上限の %@ を超えたためです。", [part(group.dimension, display), group.maximum], display)
            let rest = display.webCopy("pipelineDiagnosticRestDrawn", "ほかの部分は描きました。")
            out[group.at].text = [named, because, rest].joined(separator: japanese ? "" : " ")
        }
        return out
    }
    static func format(_ value: ExactJSON, channel: String, display: DisplaySettings, pluginWords: [PluginWord] = []) -> String {
        guard value.object != nil else { return display.webCopy("pipelineDiagnosticUnknown", "詳しい診断情報があります。") }
        if channel == "plugin" {
            let code = value["reason"].string ?? "plugin_not_installed", name = value["name"].string ?? ""
            if code == "plugin_name_mismatch", let suggestion = value["suggestion"].string, !suggestion.isEmpty {
                return copiedTemplate("diagnosticPlugin.suggestion", "%@ %@", [name, suggestion], display)
            }
            return copiedTemplate("diagnosticPlugin." + code, "%@", [name], display)
        }
        if channel == "warning" {
            let code = kind(value) ?? "warning"
            if processWarningKinds.contains(code) { return display.webCopy("diagnosticWarning." + code, code) }
            if scoreWarningKinds.contains(code) { return copiedTemplate("diagnosticWarning." + code, "%@", [value["name"].string ?? "null"], display) }
            return copiedTemplate(code == "invalid_color" ? "diagnosticWarning.invalid_color" : "diagnosticWarning.other", "%@", [code == "invalid_color" ? (value["name"].string ?? "?") : code], display)
        }
        let name = reason(value)
        // Older works retain this omission even though new drawings clip at the paper edge.
        let fallback = name == "geometry_extent_out_of_bounds"
            ? display.label("描いたときに形が紙からはみ出したためです。", "The shape extended beyond the paper when this work was drawn.")
            : display.label("理由: \(name)。", "Reason: \(name).")
        let reasonText = display.webCopy("diagnosticReason." + name, fallback)
        if channel == "catalog" {
            let id = value["qualified_name"].string
            let word = pluginWords.first { $0.id == id }
            let label = word.map { $0.displayName(language: display.preferences.language == "en" ? "en" : "ja") } ?? id
            return label.map { $0 + ": " + reasonText } ?? reasonText
        }
        var parts: [String] = []
        let span = value["span"].object != nil ? value["span"] : (value["owner"]["spans"].array?.first ?? .null)
        let owner = index(value["owner"].object != nil ? value["owner"] : value)
        if let start = span["start_byte"].number, let end = span["end_byte"].number {
            parts.append(template("pipelineDiagnosticSourceRange", "原文のバイト位置 %@〜%@。", [start, end], display))
        } else if let owner {
            parts.append(template("pipelineDiagnosticOwner", "%@ %@ の箇所。", [part(owner.0, display), String(owner.1 + 1)], display))
        }
        let cause = value["cause"]["reason"] != .null ? value["cause"]["reason"] : value["reason"] != .null ? value["reason"] : value["failure"]
        let budget = cause["value"]
        if kind(cause) == "budget_exceeded", let dimension = budget["dimension"].string, let required = budget["required"].number, let maximum = budget["maximum"].number {
            parts.append(template("pipelineDiagnosticBudgetExceeded", "%@は %@ 必要でしたが、上限は %@ でした。", [part(dimension, display), required, maximum], display))
        } else { parts.append(reasonText) }
        if let requested = value["partial_execution"]["requested_count"].number, let executed = value["partial_execution"]["executed_count"].number {
            parts.append(template("pipelineDiagnosticPartialExecution", "%@個の要求のうち、実行可能な%@個を描画しました。", [requested, executed], display))
            parts.append(display.webCopy("pipelineDiagnosticContinued", "ほかの部分の描画は続けました。"))
        } else {
            let disposition = value["disposition"], dispositionKind = kind(disposition)
            if channel == "resource" || channel == "relation" || ["omitted", "relation_omitted"].contains(dispositionKind ?? "") {
                let unit = disposition["unit"] != .null ? disposition["unit"] : value["owner"] != .null ? value["owner"] : value
                let i = index(unit), unitKind = kind(unit) ?? i?.0 ?? "part"
                if let i { parts.append(template("pipelineDiagnosticOmitted", "%@ %@ を省略しました。", [part(unitKind, display), String(i.1 + 1)], display)) }
                else { parts.append(copiedTemplate("diagnosticOmitted.noIndex", "%@ を省略しました。", [part(unitKind, display)], display)) }
                parts.append(display.webCopy("pipelineDiagnosticContinued", "ほかの部分の描画は続けました。"))
            }
        }
        return parts.joined(separator: " ")
    }
    static func formatDocument(_ raw: String, display: DisplaySettings, pluginWords: [PluginWord] = []) -> String {
        let lines = notices(entries(raw), display: display, pluginWords: pluginWords).map(\.text)
        return lines.isEmpty ? display.webCopy("pipelineDiagnosticUnknown", "詳しい診断情報があります。") : lines.joined(separator: "\n")
    }
    static func renderNotices(_ entries: [(channel: String, value: ExactJSON)]) -> [String] {
        entries.compactMap { entry in
            guard entry.channel == "warning", let code = kind(entry.value), renderNoticeKinds.contains(code) else { return nil }
            return code
        }
    }
    static func entries(_ raw: String) -> [(channel: String, value: ExactJSON)] {
        guard let data = raw.data(using: .utf8), let json = try? ExactJSON(data: data) else { return [] }
        let record = json["plugin_diagnostics"]
        let plugins = record.array ?? (record["schema"].string == "inku.plugin-diagnostics.v1" ? record["plugins"].array : nil) ?? []
        let upstream = (json["upstream_diagnostics"].array ?? []).filter { item in
            let span = item["span"]
            return !plugins.contains { $0["start_byte"] == span["start_byte"] && $0["end_byte"] == span["end_byte"] }
        }
        func items(_ values: [ExactJSON]?, _ channel: String) -> [(channel: String, value: ExactJSON)] {
            (values ?? []).map { (channel, $0) }
        }
        return items(plugins, "plugin") + items(json["catalog_diagnostics"].array, "catalog") + items(upstream, "upstream")
            + items(json["downstream_diagnostics"].array, "downstream") + items(json["resource_omissions"].array, "resource")
            + items(json["relation_omissions"].array, "relation") + items(json["render_diagnostics"]["diagnostics"].array, "render")
            + items(json["resource_execution"]["omissions"].array, "resource") + items(json["resource_execution"]["relation_omissions"].array, "relation")
            + items(json["render_warnings"].array, "warning")
    }
}
