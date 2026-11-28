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
    let generation: Int?
    let edge: LineageEdge?
    let annotation: LibraryAnnotation

    let prompts: [ExactJSON]?

    init(presentation: SavedWorkPresentation?, context: SavedAuthoringContext?, metrics: [ProviderAttemptMetric],
         generation: Int?, edge: LineageEdge?, annotation: LibraryAnnotation) {
        self.presentation = presentation; self.context = context; self.metrics = metrics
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
            case "review_description_ddl": japanese ? "見直す" : "Review"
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
                return reason.isEmpty ? name(item) : "\(name(item))（\(reason)）"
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

    func tokenTotal(input: Bool) -> String? {
        let values = metrics.compactMap { input ? $0.usage?.inputTokens : $0.usage?.outputTokens }
        guard !values.isEmpty else { return nil }
        // A partial record does not become an invented aggregate.
        guard values.count == metrics.filter({ $0.sent }).count else { return nil }
        return values.reduce(UInt64(0)) { $0 &+ $1 }.formatted()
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
        dropped = axes + colors > 0 ? (japanese ? "記述に無いため落とした項目：軸 \(axes)・色 \(colors)" : "Dropped as not in the description: \(axes) axes, \(colors) colors") : nil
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
