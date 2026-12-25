import Foundation
import InkuCore

/// Presentation vocabulary shared with web/src/lib/draw-route.ts and sketch.ts.
enum DrawPresentation {
    struct Step { let label: String; let kind: String }
    /// The steps' ids and kinds come from the core (`saved_work` `draw_flow`), remembered per combination because the
    /// view body asks on every pass; the wording per id stays here.
    private static let wording: [String: (ja: String, en: String)] = [
        "description": ("記述", "Description"), "sketch": ("写生", "Sketch from life"), "fill": ("型を埋める", "Fill the plan"),
        "composition": ("構図と法則", "Composition and laws"), "colors": ("配色", "Colors"), "write": ("書く", "Writing"),
        "review": ("見比べ", "Review"), "picture": ("画", "Picture"),
    ]
    nonisolated(unsafe) private static var remembered: [String: [(id: String, kind: String)]] = [:]
    private static let lock = NSLock()

    private static func coreFlow(route: String, sketch: Bool, composition: Bool) -> [(id: String, kind: String)] {
        let key = "\(route)|\(sketch)|\(composition)"
        lock.lock(); defer { lock.unlock() }
        if let known = remembered[key] { return known }
        let request: [String: Any] = ["action": "draw_flow", "route": route, "sketch": sketch, "composition": composition]
        guard let data = try? JSONSerialization.data(withJSONObject: request),
              let answer = try? JSONSerialization.jsonObject(with: InkuCore.savedWork(data)) as? [String: Any],
              answer["outcome"] as? String == "ok", let rows = answer["steps"] as? [[String]] else { return [] }
        let steps = rows.compactMap { $0.count == 2 ? (id: $0[0], kind: $0[1]) : nil }
        remembered[key] = steps
        return steps
    }

    static func flow(route: String, sketch: Bool, composition: Bool, japanese: Bool) -> [Step] {
        coreFlow(route: route, sketch: sketch, composition: composition).map { row in
            let words = wording[row.id]
            return Step(label: words.map { japanese ? $0.ja : $0.en } ?? row.id, kind: row.kind)
        }
    }
    static func readingNote(_ state: String?, japanese: Bool) -> String {
        let pair: (String, String)
        switch state {
        case "read": pair = ("記述を読み、その読みで書いた", "The description was read, and written from the reading")
        case "supplied": pair = ("作者が直した読みで書いた", "Written from the author's edited reading")
        case "fallback": pair = ("読みが届かず、記述だけから書いた", "The reading did not answer, so it was written from the description alone")
        case "pending": pair = ("読んでいる途中", "Reading")
        default: pair = ("読まずに記述だけから書いた", "Written from the description alone, without a reading")
        }
        return japanese ? pair.0 : pair.1
    }
    static func sketchGrain(_ grain: String?, japanese: Bool) -> String? {
        switch grain {
        case "fine": return japanese ? "細かく" : "Fine"
        case "coarse": return japanese ? "大きく" : "Coarse"
        default: return nil
        }
    }

    static func canvasRecord(_ id: String?, canvases: [CanvasOption]) -> String? {
        canvases.first { $0.id == id }?.label ?? id
    }

    /// The sketch of the work on screen for the strip above the canvas, readable without the row's name (Web `sketchStateShort`).
    static func sketchShort(_ state: String?, japanese: Bool, chosen: String? = nil) -> String {
        let pair: (String, String)
        switch state {
        case "fine", "coarse", "supplemented": pair = ("写生あり", "Sketch from life")
        case "not_needed": pair = ("写生あり（補いなし）", "Sketch from life, as is")
        case "fallback": pair = ("写生は届かず", "Sketch from life, no answer")
        case "off": pair = ("写生なし", "No sketch from life")
        case "not_applicable": pair = ("写生の対象外", "Sketch from life not applicable")
        // Without a record of the outcome, the choice alone is known.
        default: pair = chosen == "off" ? ("写生なし", "No sketch from life")
            : chosen == "on" ? ("写生あり（結果の記録なし）", "Sketch from life, outcome not recorded")
            : ("写生の記録なし", "Sketch from life not recorded")
        }
        return japanese ? pair.0 : pair.1
    }
    static func sketchNote(_ state: String?, japanese: Bool) -> String {
        let pair: (String, String)
        switch state {
        case "fine", "coarse": return ""
        case "supplemented": pair = ("記述に足りない場所の広がりや季節・時刻の光を補って描いた", "The layer supplemented the extent of place or the seasonal or time-of-day light the description left out")
        case "not_needed": pair = ("写生を通したが、補うものがなかった", "The layer ran and found nothing to add")
        case "fallback": pair = ("写生を試みたが届かず、記述のまま解釈した", "The layer was tried, did not answer, and the description was read as it stood")
        case "off": pair = ("写生を通さずに描いた", "Drawn without the layer")
        case "not_applicable": pair = ("この経路は写生を通らない", "This path does not go through the layer")
        default: pair = ("写生が記録される前に描かれた（切って描いたのではない）", "Drawn before the layer was recorded, which is not the same as off")
        }
        return japanese ? pair.0 : pair.1
    }

    static func catalogSummary(mode: String, id: String?, catalogs: [ColorCatalogOption], auto: String, random: String, missing: String) -> String {
        if mode == "auto" { return auto }
        if mode == "random" { return random }
        guard let id else { return missing }
        return catalogs.first { $0.id == id }?.name ?? ColorCatalogDisplay.name(id: id) ?? id
    }

    static func batchRow(activeID: String?, rows: [BatchRow], completed: Int, failed: Int) -> Int {
        activeID.flatMap { id in rows.firstIndex { $0.id == id } }.map { $0 + 1 } ?? (completed + failed)
    }
}

extension DisplaySettings {
    /// A value the strip above the canvas can say by itself: "Off" beside an icon names nothing (Web `stripOptionText`).
    /// Nil where the row's own text already reads alone.
    func stripOptionText(_ key: String, _ value: String?) -> String? {
        switch (key, value) {
        case ("composition", "on"): webCopy("stripCompositionOn", "構図あり")
        case ("composition", "off"): webCopy("stripCompositionOff", "構図なし")
        // The option lifts the limit: on means there is none.
        case ("wild", "on"): webCopy("stripStrokeUnlimited", "制限なし")
        case ("wild", "off"): webCopy("stripStrokeLimited", "制限あり")
        case ("placement", "words"): webCopy("stripPlacementWords", "位置は言葉と数")
        case ("placement", "numbers"): webCopy("stripPlacementNumbers", "位置は数だけ")
        default: nil
        }
    }
}
