import Foundation
import InkuCore
import InkuHost
import InkuPersistence

/// Everything in this projection belongs to the work captured when its pane opened.
/// An older work's absent journal remains absent; current settings never fill it in.
struct SavedGenerationInformation: Sendable {
    let presentation: SavedWorkPresentation?
    let context: SavedAuthoringContext?
    let metrics: [ProviderAttemptMetric]
    /// The sends' tokens by stage as saved with the work (2026-12-07, I-761); nil for a work saved before.
    let providerUsage: ExactJSON?
    let generation: Int?
    let edge: LineageEdge?
    let annotation: LibraryAnnotation

    let prompts: [ExactJSON]?

    init(presentation: SavedWorkPresentation?, context: SavedAuthoringContext?, metrics: [ProviderAttemptMetric],
         providerUsage: ExactJSON? = nil, generation: Int?, edge: LineageEdge?, annotation: LibraryAnnotation) {
        self.presentation = presentation; self.context = context; self.metrics = metrics; self.providerUsage = providerUsage
        self.generation = generation; self.edge = edge; self.annotation = annotation
        self.prompts = presentation?.promptJSON.flatMap { try? ExactJSON(data: $0).array }
    }

    func prompt(_ action: String) -> ExactJSON? {
        prompts?.last { $0["action"].string == action }?["prompt"]
    }

    func prompt(stage: String) -> ExactJSON? {
        prompts?.last { SavedWorkPresentation.promptStage(for: $0) == stage }?["prompt"]
    }

    func pluginOffers(japanese: Bool) -> [String] {
        guard let data = context?.configuration, let config = try? ExactJSON(data: data) else { return [] }
        return Self.pluginOffers(configuration: config, japanese: japanese)
    }

    static func pluginOffers(configuration config: ExactJSON, japanese: Bool) -> [String] {
        let records = config["plugin_offers"].array ?? []
        guard !records.isEmpty else { return [] }
        let definitions = config["definitions"].array ?? []
        let candidates: [ExactJSON] = definitions.enumerated().map { index, definition in
            .object(["source_id": .string("saved:\(index)"), "definition_json": .string(definition.text), "summary": .string("")])
        }
        let request: ExactJSON = .object(["maximum_entries": .integer(max(1, candidates.count)), "language": .string(japanese ? "ja" : "en"),
            "canonical": .array(candidates), "legacy": .array([]), "bundled_packages": .array([])])
        let catalog = try? ExactJSON(data: InkuCore.resolveMacroCatalog(request.data))
        let entries = catalog?["entries"].array ?? []
        func name(_ item: ExactJSON) -> String {
                let id = item["qualified_name"].string ?? ""
                let saved = entries.first { $0["qualified_name"].string == id }?["definition"]["names"][japanese ? "ja" : "en"].array?.first?.string
                return item[japanese ? "written_ja" : "written_en"].string.flatMap { $0.isEmpty ? nil : $0 }
                    ?? saved.map { japanese ? "｛\($0)｝" : "{\($0)}" } ?? id
        }
        return records.flatMap { record -> [String] in
            let offered = record["offer"]["offered"].array ?? record["offered"].array ?? []
            let omitted = record["offer"]["omitted"].array ?? record["omitted"].array ?? []
            let stage: String = switch record["stage"].string {
            case "generate_normalized_ddl": japanese ? "下絵" : "Underdrawing"
            case "write_description_ddl": japanese ? "書く" : "Writing"
            case "review_description_ddl": japanese ? "見比べ" : "Review"
            case "chunk_rewrite": japanese ? "まとまりの書き直し" : "Chunk rewrite"
            default: record["stage"].string ?? ""
            }
            let rendered = offered.map { item in
                let reason: String = switch item["reason"].string {
                case "brace": japanese ? "括弧で書いた" : "written in braces"
                case "ddl": japanese ? "DDL にあった" : "in the DDL"
                case "name": japanese ? "名が記述に現れた" : "name appeared in the description"
                default: ""
                }
                return reason.isEmpty ? name(item) : name(item) + (japanese ? "（\(reason)）" : " (\(reason))")
            }
            let separator = japanese ? "、" : ", "
            var lines = ["\(stage): " + (rendered.isEmpty ? (japanese ? "提示なし" : "None offered") : rendered.joined(separator: separator))]
            if !omitted.isEmpty { lines.append((japanese ? "上限で落とした語: " : "Omitted by the limit: ") + omitted.map(name).joined(separator: separator)) }
            return lines
        }
    }

    /// Web's "Output limit" row (2026-11-27): each stage with an answer cut at the
    /// output limit, in the order a work calls them, and the sends the core made
    /// again with reduced thinking. Nil when no answer was cut.
    func outputLimitText(japanese: Bool) -> String? {
        Self.outputLimitText(metrics: metrics, japanese: japanese)
    }

    static func outputLimitText(metrics: [ProviderAttemptMetric], japanese: Bool) -> String? {
        let order: [(ProviderObservationStage, String, String)] = [
            (.read_and_draw, "言葉で描く", "In words"), (.image, "画像から書く", "Written from a picture"),
            (.sketch, "写生", "Sketch"), (.title, "題名", "Title"), (.catalog, "色カタログ", "Color catalog"),
            (.stage1, "型を埋める", "Fill the plan"),
            (.composition, "構図の読み", "Composition reading"), (.laws, "法則", "Laws"),
            (.colors, "配色", "Colors"), (.stage2, "補完", "Completion"),
        ]
        let rows = order.compactMap { stage, ja, en -> String? in
            let sends = metrics.filter { $0.displayStage == stage }
            let cuts = sends.filter { $0.outputLimitCut == true }.count
            guard cuts > 0 else { return nil }
            let reduced = sends.filter { $0.thinking == "reduced" }.count
            if japanese {
                return "\(ja)：\(cuts) 回切れた" + (reduced > 0 ? "、思考を浅くして \(reduced) 回送り直した" : "")
            }
            func times(_ count: Int) -> String { "\(count) \(count == 1 ? "time" : "times")" }
            return "\(en): cut \(times(cuts))" + (reduced > 0 ? ", sent again with less thinking \(times(reduced))" : "")
        }
        return rows.isEmpty ? nil : rows.joined(separator: japanese ? "。" : "; ")
    }

    /// Web's "tokens in / out" (CanvasGenerationInfo.svelte): from the saved record by the core's
    /// `usage_totals`, as the Server's row keeps it, in Web's `groupDigits` and "-" for an unreported count.
    /// A work saved before the record keeps the total from its sends' metrics.
    func tokenTotal(input: Bool) -> String? {
        if let providerUsage {
            guard let totals = try? ProviderUsageRecord.totals(providerUsage) else { return nil }
            return Self.tokenCount(input ? totals.input : totals.output)
        }
        let values = metrics.compactMap { input ? $0.usage?.inputTokens : $0.usage?.outputTokens }
        guard !values.isEmpty else { return nil }
        // A partial record does not become an invented aggregate.
        guard values.count == metrics.filter({ $0.sent }).count else { return nil }
        return values.reduce(UInt64(0)) { $0 &+ $1 }.formatted()
    }

    /// `tokenTotal` as a number, for the Score (JSON) tab's `tokens_in` and `tokens_out`.
    func tokenTotalValue(input: Bool) -> UInt64? {
        if let providerUsage {
            guard let totals = try? ProviderUsageRecord.totals(providerUsage) else { return nil }
            return input ? totals.input : totals.output
        }
        let values = metrics.compactMap { input ? $0.usage?.inputTokens : $0.usage?.outputTokens }
        guard !values.isEmpty, values.count == metrics.filter({ $0.sent }).count else { return nil }
        return values.reduce(UInt64(0)) { $0 &+ $1 }
    }
}

extension SavedGenerationInformation {
    /// One stage's sends in Web's token detail (`ProviderStageUsage` of generation-info-tokens.ts).
    struct TokenStageRow: Equatable {
        let stage: String
        let sends: Int
        let unreportedSends: Int
        let inputTokens: UInt64?
        let outputTokens: UInt64?
        let thinkingSent: [String]?
    }

    /// Web `TOKEN_STAGES`: the stages in the order a work calls them.
    static let tokenStages = ["read_and_draw", "image", "stage1", "composition", "laws", "colors", "stage2"]
    /// Web `TOKEN_STAGE_LABELS`: the message that names each stage's row (with ja.ts as the native fallback).
    /// A stage without one shows its own name.
    static let tokenStageLabels: [String: (key: String, fallback: String)] = [
        "read_and_draw": ("provenanceTokenStageReadAndDraw", "言葉で描く"), "image": ("provenanceTokenStagePicture", "画像から書く"),
        "stage1": ("provenanceTokenStageStage1", "型を埋める・写生・色カタログ"), "composition": ("provenanceTokenStageComposition", "構図の読み"),
        "laws": ("provenanceTokenStageLaws", "法則"), "colors": ("provenanceTokenStageColors", "配色"),
        "stage2": ("provenanceTokenStageStage2", "補完"),
    ]

    /// Web `tokenStageRows`: the rows of the stages that sent, known stages first in call order, then any
    /// other by its name. Stage 1, the sketch and the catalog share one row. A work without the record has none.
    static func tokenStageRows(_ record: ExactJSON?) -> [TokenStageRow] {
        guard let record = record?.object else { return [] }
        func row(_ stage: String, _ entry: ExactJSON) -> TokenStageRow {
            func count(_ key: String) -> UInt64? { entry[key].number.flatMap(UInt64.init) }
            return TokenStageRow(stage: stage, sends: entry["sends"].number.flatMap(Int.init) ?? 0,
                unreportedSends: entry["unreported_sends"].number.flatMap(Int.init) ?? 0,
                inputTokens: count("input_tokens"), outputTokens: count("output_tokens"),
                thinkingSent: entry["thinking_sent"].array.map { $0.compactMap(\.string) })
        }
        let combined = ["stage1", "sketch", "catalog"].compactMap { stage in
            record[stage].flatMap { $0.object == nil ? nil : row("stage1", $0) }
        }
        func sum(_ value: (TokenStageRow) -> UInt64?) -> UInt64? {
            let values = combined.compactMap(value)
            return values.isEmpty ? nil : values.reduce(0, +)
        }
        let stage1: TokenStageRow? = combined.count <= 1 ? combined.first : TokenStageRow(stage: "stage1",
            sends: combined.reduce(0) { $0 + $1.sends }, unreportedSends: combined.reduce(0) { $0 + $1.unreportedSends },
            inputTokens: sum(\.inputTokens), outputTokens: sum(\.outputTokens),
            thinkingSent: combined.contains { $0.thinkingSent != nil }
                ? combined.flatMap { $0.thinkingSent ?? [] }.reduce(into: [String]()) { if !$0.contains($1) { $0.append($1) } } : nil)
        var display: [String: TokenStageRow] = [:]
        for (stage, entry) in record where !["stage1", "sketch", "catalog"].contains(stage) && entry.object != nil {
            display[stage] = row(stage, entry)
        }
        display["stage1"] = stage1
        let names = tokenStages.filter { display[$0] != nil } + display.keys.filter { !tokenStages.contains($0) }.sorted()
        return names.compactMap { display[$0] }.filter { $0.sends > 0 }
    }

    /// Web `provenanceTokenSends(sends, unreported)`. The export holds its plural form without the unreported
    /// part (`template`); the singular and the unreported part are ja.ts and en.ts as written.
    static func tokenSends(_ sends: Int, unreported: Int, english: Bool, template: String?) -> String {
        let plural = template ?? (english ? "%@ sends" : "送信 %@ 回")
        var text = english && sends == 1 ? "\(sends) send" : String(format: plural, String(sends))
        if unreported > 0 { text += english ? ", \(unreported) without a count" : "、うち \(unreported) 回は数の報告なし" }
        return text
    }

    /// Web `groupDigits` (en-US grouping whatever the UI language) with "-" for a count not reported.
    static func tokenCount(_ value: UInt64?) -> String {
        value.map { $0.formatted(.number.grouping(.automatic).locale(Locale(identifier: "en_US"))) } ?? "-"
    }
}

/// Web `catalogReadingDetails`: preserve the recorded reading rather than rebuilding it.
struct CatalogReadingDetails: Equatable {
    let method: String
    let text: String
    let dropped: String?
    init(_ record: ExactJSON, japanese: Bool) {
        switch record["method"].string {
        case "model": method = japanese ? "光と色の読みから選んだ" : "Chosen from the light and color reading"
        case "seed": method = japanese ? "読めるものが無く、実行の種で選んだ" : "Nothing could be read; chosen by the run's seed"
        default: method = japanese ? "選びに失敗し既定のカタログ" : "The choice failed; the default catalog"
        }
        text = record["reading_text"].string ?? ""
        let axes = record["dropped_axes"].number.flatMap(Int.init) ?? 0
        let colors = record["dropped_colors"].number.flatMap(Int.init) ?? 0
        dropped = axes + colors > 0 ? (japanese ? "記述に無いため落とした項目：軸 \(axes)・色 \(colors)" : "Dropped as not in the description: \(axes) \(axes == 1 ? "axis" : "axes"), \(colors) \(colors == 1 ? "color" : "colors")") : nil
    }
}

/// Same definitions as the Server's web/src/lib/svgWeight.ts: containers and
/// annotations are excluded, points tokens plus pairs of path numbers are counted.
struct SavedSVGWeight {
    private static let objectsPattern = try? NSRegularExpression(pattern: #"<([a-zA-Z][a-zA-Z0-9_-]*)"#)
    private static let pointsPattern = try? NSRegularExpression(pattern: #"points="([^"]*)""#)
    private static let pathPattern = try? NSRegularExpression(pattern: #"\bd="([^"]*)""#)
    private static let numberPattern = try? NSRegularExpression(pattern: #"-?\d+(?:\.\d+)?(?:[eE][-+]?\d+)?"#)
    let bytes: Int
    let objects: Int
    let points: Int

    init(_ source: String) {
        bytes = source.utf8.count
        let text = source as NSString
        func captures(_ regex: NSRegularExpression?, in input: NSString) -> [String] {
            guard let regex else { return [] }
            return regex.matches(in: input as String, range: NSRange(location: 0, length: input.length))
                .map { input.substring(with: $0.range(at: 1)) }
        }
        let structure = Set(["svg", "title", "desc", "metadata", "defs"])
        objects = captures(Self.objectsPattern, in: text).filter { !structure.contains($0) }.count
        let pointTokens = captures(Self.pointsPattern, in: text)
            .reduce(0) { $0 + $1.split(whereSeparator: \.isWhitespace).count }
        let pathPoints = captures(Self.pathPattern, in: text).reduce(0) { count, path in
            count + (Self.numberPattern?.numberOfMatches(in: path, range: NSRange(path.startIndex..., in: path)) ?? 0) / 2
        }
        points = pointTokens + pathPoints
    }
}
