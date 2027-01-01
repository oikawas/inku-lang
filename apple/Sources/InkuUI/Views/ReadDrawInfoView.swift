import SwiftUI
import InkuHost

/// The saved read-and-draw record, in CanvasGenerationInfo's order and vocabulary.
struct ReadDrawInfoView: View {
    let record: ExactJSON
    let display: DisplaySettings
    var compositionSnapshot: CompositionRecordSnapshot?
    var showsReading = true
    @Environment(\.inkuPhoneLayout) private var phoneLayout
    @Environment(\.inkuStacksLabels) private var stacksLabels
    private var phone: Bool { phoneLayout || stacksLabels }
    private var ja: Bool { display.preferences.language != "en" }
    private func l(_ jaText: String, _ en: String) -> String { ja ? jaText : en }
    private var sep: String { ja ? "、" : ", " }
    private func namedLaw(_ code: String) -> String {
        let name = CompositionNames.lawName(code, language: display.preferences.language)
        return name == code ? code : name + (ja ? "（\(code)）" : " (\(code))")
    }
    private func namedColorLaw(_ code: String) -> String {
        let name = CompositionNames.colorLawName(code, language: display.preferences.language)
        return name == code ? code : name + (ja ? "（\(code)）" : " (\(code))")
    }
    private func label(_ value: String?, _ table: [String: (String, String)]) -> String {
        guard let value else { return "" }
        guard let pair = table[value] else { return value }
        return l(pair.0, pair.1)
    }
    private let forms: [String: (String, String)] = ["one_corner": ("一角", "one corner"), "all_over": ("全面", "all over"), "bands": ("横の帯", "bands"), "dividing_line": ("場を分ける線", "dividing line"), "grid": ("格子", "grid"), "flock_and_stray": ("群れと一つの逸脱", "flock and a stray"), "unequal_triangle": ("不等辺の三角", "unequal triangle")]
    private let roles: [String: (String, String)] = ["field": ("場", "field"), "focal": ("主", "focal"), "secondary": ("従", "secondary"), "scattered": ("散在", "scattered"), "accent": ("添え", "accent")]
    private let kinds: [String: (String, String)] = ["cluster": ("1か所の形", "cluster"), "row": ("列", "row"), "surface": ("面", "surface"), "line": ("線", "line")]
    private let measures: [String: (String, String)] = ["ok": ("合う", "fits"), "off": ("少しずれ", "a little off"), "far": ("大きくずれ", "far off"), "fitted": ("合わせた", "fitted"), "clamped": ("範囲の端に合わせた", "clamped"), "off_canvas": ("画の外", "off the canvas"), "held": ("元のまま残した", "left as written"), "unmeasurable": ("測れない", "unmeasurable"), "not_measured": ("測っていない", "not measured")]
    private let figures: [String: (String, String)] = ["speaker": ("語り手", "speaker"), "speaker_part": ("語り手の体の一部", "part of the speaker's body"), "addressee": ("語りかける相手", "addressee"), "third": ("ほかの人", "someone else")]
    private let changes: [String: (String, String)] = ["color_word": ("色の語を書き換えた", "color word rewritten"), "printed": ("数つきで印字し直した", "printed again with numbers"), "ground": ("背景の文を替えた", "background sentence changed"), "ground_added": ("背景の文を足した", "background sentence added")]
    var reading: String { DrawPresentation.readingNote(record["reading_state"].string, japanese: ja) }
    var dropped: [String] {
        let items = (record["dropped_items"].array ?? []).map { item in
            [item["kind"].string, item["quote"].string.map { "「\($0)」" }, item["image"].string].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " ")
        }
        let quotes = (record["dropped_quotes"].object ?? [:]).keys.sorted().map { "\($0) 「\(record["dropped_quotes"][$0].string ?? "")」" }
        return items + quotes
    }
    func round(_ r: ExactJSON) -> String {
        let name = r["stage"].string == "review_description_ddl" || r["stage"].string == "review_image_ddl" ? l("見比べ", "Review") : l("書く", "Writing")
        let again = r["asked_again"].bool == true ? l("（聞き直し）", " (asked again)") : ""
        let instructions = r["instructions"].number ?? "0", problems = r["problems"].number ?? "0"
        let count = l("指示 \(instructions)・直す行 \(problems)", "\(instructions) \(instructions == "1" ? "instruction" : "instructions"), \(problems) \(problems == "1" ? "line" : "lines") to fix")
        let list = (r["figures"].array ?? []).map { label($0["who"].string, figures) + ": " + ($0["what"].string ?? "") }.joined(separator: sep)
        return name + again + " · " + count + (list.isEmpty ? "" : " · " + list)
    }
    func card(_ card: ExactJSON) -> String {
        let built = card["built"].bool == true
        var status = built ? l("作った", "built") : l("作らなかった", "not built")
        if !built, let reason = card["reason"].string, !reason.isEmpty {
            let text: String
            if reason == "crowded_marks" {
                text = l("粒が大きく重なる", "marks overlap too much")
            } else {
                text = reason == "rewritten_in_review"
                    ? l("見直しで描き手が書き直した", "rewritten in review") : reason
            }
            status += display.inParentheses(text)
            if card["unit_removed"].bool == true {
                status += l("、敷けなかった文様の単位を外した", ", removed the unused pattern unit")
            }
        }
        let motif = card["motif"]
        let text = motif.string ?? motif.array?.compactMap { $0["text"].string }.joined(separator: " ") ?? ""
        let row = (card["law"].string ?? "") + " · " + status
        return text.isEmpty ? row : row + " · " + text
    }
    func compositionState(_ c: ExactJSON) -> String {
        if c["state"].string == "used" { return l("構図と法則を決め、それに沿って書いた", "A composition and laws were decided, and the DDL was written toward them") }
        if c["state"].string == "fallback" {
            let reason = c["fallback"].string == "refused" ? l("答えが決まりに合わなかった", "the answers broke the rules") : (c["fallback"].string ?? "")
            return l("構図と法則を決められず、構図と法則なしで書いた（\(reason)）", "No composition and laws could be decided, so it was written without them (\(reason))")
        }
        return l("構図と法則を決めている途中", "Deciding the composition and laws")
    }
    /// The colors' state as Web's `compositionColorsStateNote` words it; colors with
    /// nothing to choose name why (2026-12-07).
    func colorsState(_ colors: ExactJSON) -> String {
        if colors["state"].string == "used" { return l("配色を選び、当てて確定した", "Colors were chosen and applied before the commit") }
        let reason = colors["fallback"].string == "nothing_to_choose" ? l("記述が全ての色を言うので、塗り替えない", "the description names every color, so nothing is recolored") : (colors["fallback"].string ?? "")
        return l("配色を当てられず、配色の前の指示書で確定した（\(reason)）", "No colors could be applied, so the DDL before them was committed (\(reason))")
    }
    func counts(_ values: [String], table: [String: (String, String)]) -> String {
        var order: [String] = []; var tally: [String: Int] = [:]
        for value in values { if tally[value] == nil { order.append(value) }; tally[value, default: 0] += 1 }
        return order.map { "\(label($0, table)) \(tally[$0]!)" }.joined(separator: sep)
    }
    @ViewBuilder private func group<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        GroupBox { VStack(alignment: .leading, spacing: 10, content: content).frame(maxWidth: .infinity, alignment: .leading).padding(6) } label: { Text(title).inkuFont(12, weight: .semibold).foregroundStyle(.secondary) }
    }
    private func row(_ title: String, _ value: String, _ hint: String) -> some View {
        (inkuLabelValueLayout(phone: phone)) {
            Text(title).foregroundStyle(.secondary).inkuFixedWidth(190, alignment: .leading).inkuTooltip(display.tooltip(title, serverKey: hint))
            Text(value.isEmpty ? "-" : value).frame(maxWidth: .infinity, alignment: .leading)
        }.inkuFont(13)
    }
    @ViewBuilder private func list(_ title: String, _ lines: [String], numbered: Bool = false) -> some View {
        if !lines.isEmpty {
            Text(title).inkuFont(12).foregroundStyle(.secondary)
            ForEach(Array(lines.enumerated()), id: \.offset) { index, line in
                Text((numbered ? "\(index + 1). " : "• ") + line).inkuFont(13).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    private func pre(_ value: String) -> some View {
        Text(value).inkuFont(12, design: .monospaced, fixedSizeOutsidePhone: 12).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading).padding(8).background(InkuColor.bg2)
    }
    static func reviewStateNote(_ record: ExactJSON, japanese: Bool) -> String {
        func review(_ row: ExactJSON) -> Bool {
            row["stage"].string == "review_description_ddl" || row["stage"].string == "review_image_ddl"
        }
        let answers = (record["rounds"].array ?? []).filter(review)
        let stops = (record["stops"].array ?? []).filter(review)
        if answers.count > stops.filter({ $0["reason"].string == "undrawable" }).count {
            return japanese ? "描いた画を見て一度直した" : "Corrected once beside its drawing"
        }
        guard let stop = stops.last else { return japanese ? "見比べなし" : "Not reviewed" }
        let reason: String
        switch stop["reason"].string ?? "" {
        case "input_over_budget": reason = japanese ? "入力が長く、モデル設定の TPM の枠に収まらないので単独で送ったが、提供元に断られた。少し待って描き直すか、契約の枠を確かめるか、ほかのモデルを選ぶ" : "the input is too long for the TPM set for the model service, so it was sent by itself, and the provider refused it; paint again a little later, check your plan's limit or choose another model"
        case "rate_limited": reason = japanese ? "提供元の制限か、モデル設定の RPM・TPM・RPD の枠で送れなかった" : "the provider's limit, or the RPM, TPM or RPD set for the model service, stopped it"
        case "transport_timeout": reason = japanese ? "モデルの答えが時間内に返らなかった" : "the model did not answer in time"
        case "transport_unavailable": reason = japanese ? "モデルに接続できなかった" : "the model could not be reached"
        case "provider_rejected": reason = japanese ? "提供元が要求を断った。画像を読めないモデルの場合もある" : "the provider refused the request; the model may not read images"
        case "malformed_payload": reason = japanese ? "モデルの答えを読めなかった" : "the model's answer could not be read"
        case "schema_violation": reason = japanese ? "モデルの答えが決まった形でなかった" : "the model's answer was not in the expected form"
        case "semantic_violation": reason = japanese ? "モデルの答えを描画に使えなかった" : "the model's answer could not be used"
        case "undrawable": reason = japanese ? "モデルの答えを描けなかった" : "the model's answer could not be drawn"
        case "undrawn": reason = japanese ? "見比べる画を描けなかった" : "its drawing could not be made"
        case "prompt": reason = japanese ? "頼む文を作れなかった" : "the request could not be made"
        case "output_limit_reached": reason = japanese ? "モデルの出力が上限の長さに達した" : "the model's output reached its length limit"
        case "nothing_to_choose": reason = japanese ? "記述が全ての色を言うので、塗り替えない" : "the description names every color, so nothing is recolored"
        case let other: reason = other
        }
        return japanese ? "見比べて直せなかった（\(reason)）" : "Could not be corrected beside its drawing (\(reason))"
    }

    var body: some View {
        let rounds = record["rounds"].array ?? []
        let labels = record["source_labels"].array?.compactMap(\.string) ?? []
        VStack(alignment: .leading, spacing: 16) {
            if showsReading { group(l("言葉で描く", "In words")) {
                row(l("描き方", "Drawing"), l("言葉で描く", "In words"), "provenanceHintDrawRoute")
                row(l("読み", "Reading"), reading, "provenanceHintReading")
                row(l("見比べ", "Review"), Self.reviewStateNote(record, japanese: ja), "provenanceHintReadReview")
                if !labels.isEmpty { row(l("札", "Labels"), labels.joined(separator: " / "), "provenanceHintReadLabels") }
                if let text = record["reading_text"].string, !text.isEmpty { pre(text) }
                list(l("記述と札に無いため落とした項目", "Dropped: not in the description or its labels"), dropped)
                list(l("回の記録", "Rounds"), rounds.map(round), numbered: true)
                if let text = record["before_review"].string, !text.isEmpty { DisclosureGroup(l("見比べる前の指示書", "Instructions before the review")) { pre(text) } }
            } }
            if record["composition"].object != nil { composition(record["composition"]) }
        }
    }
    @ViewBuilder private func composition(_ c: ExactJSON) -> some View {
        let answer = c["answer"], things = answer["things"].array ?? []
        let last = c["measures"].array?.last?["after"].array ?? []
        let misses = last.filter { !["ok", "fitted", "clamped", "not_measured"].contains($0["state"].string ?? "") }
        let colors = c["colors"], colorChanges = colors["changes"].array ?? []
        group(l("構図と法則", "Composition and laws")) {
            row(l("状態", "State"), compositionState(c), "provenanceHintComposition")
            if answer.object != nil {
                if compositionSnapshot?.own == nil, let inherited = compositionSnapshot?.inherited {
                    let via = derivationKindLabel(inherited["via"].array?.first?.string ?? "", display: display)
                    let at = inherited["at"].number.flatMap(Double.init).map { Date(timeIntervalSince1970: $0 / 1000).formatted(date: .abbreviated, time: .shortened) } ?? "—"
                    Text(display.label("この作品は「\(via)」の子です。下は、親の作品（\(at)）の構図と法則です。", "This work is a child of \(via). Below is the parent’s composition (\(at)).")).inkuFont(12).foregroundStyle(.secondary)
                }
                let source = compositionSnapshot?.metadata["thesis_source"].string
                let thesisOrigin = source == "proposed" ? display.webCopy("compositionThesisProposed", "AI が出した") : source == "author" ? display.webCopy("compositionThesisAuthorWrote", "作者が書いた") : ""
                let requested = l("（作者が選んだ）", " (chosen by the author)")
                let thesisNote = c["requested_thesis"].string != nil && !thesisOrigin.isEmpty ? l("（\(thesisOrigin)）", " (\(thesisOrigin))") : ""
                row(l("命題", "Thesis"), (answer["thesis"].string ?? "") + thesisNote, "provenanceHintComposition")
                let form = answer["form"].string ?? ""
                row(l("画の型", "Form"), CompositionNames.formName(form, language: display.preferences.language) + (c["requested_form"].string == nil ? "" : requested), "provenanceHintComposition")
                let main = answer["main_law"].string ?? ""
                row(l("主の法則", "Main law"), namedLaw(main) + (c["requested_main_law"].string == nil ? "" : requested), "provenanceHintComposition")
                row(l("法則", "Laws"), (answer["laws"].object ?? [:]).keys.sorted().map(namedLaw).joined(separator: sep), "provenanceHintComposition")
            }
            if !last.isEmpty { row(l("最後の測り", "Last measure"), counts(last.map { $0["state"].string ?? "" }, table: measures), "provenanceHintCompositionMeasure") }
            if let reason = answer["reason"].string, !reason.isEmpty { Text(l("理由", "Reason") + ": " + reason).inkuFont(12).foregroundStyle(.secondary) }
            list(l("物", "Things"), things.map { thing in
                (thing["thing"].number ?? "") + " " + (thing["what"].string ?? "") + " · " + label(thing["role"].string, roles) + " · " + label(thing["kind"].string, kinds) + (thing["quote"].string.map { " · 「\($0)」" } ?? "")
            })
            list(l("法則が決めた目標", "Targets the laws set"), c["targets"].array?.compactMap(\.string) ?? [])
            list(l("合わなかった組", "Pairs that did not fit"), misses.map { m in
                let number = m["thing"].number ?? m["thing"].array?.compactMap(\.number).joined(separator: "・") ?? ""
                let thing = things.first { $0["thing"].number == number }.map { number + display.inParentheses($0["what"].string ?? "") } ?? number
                return (m["law"].string ?? "") + " · " + l("物", "thing") + " " + thing + " · " + label(m["state"].string, measures)
            })
            list(l("カード", "Cards"), (c["cards"].array ?? []).map(card))
            if colors.object != nil {
                Text(l("配色", "Colors")).inkuFont(12).foregroundStyle(.secondary)
                row(l("状態", "State"), colorsState(colors), "provenanceHintCompositionColors")
                if let law = colors["main_law"].string, !law.isEmpty { row(l("主の法則", "Main law"), namedColorLaw(law), "provenanceHintCompositionColors") }
                if let laws = colors["laws"].array, !laws.isEmpty { row(l("法則", "Laws"), laws.compactMap(\.string).map(namedColorLaw).joined(separator: sep), "provenanceHintCompositionColors") }
                if let ground = colors["ground"].string, !ground.isEmpty { row(l("地", "Ground"), label(ground, ["white": ("白", "white"), "black": ("黒", "black"), "blue": ("青", "blue"), "red": ("赤", "red"), "green": ("緑", "green"), "gray": ("灰", "gray"), "yellow": ("黄", "yellow"), "orange": ("橙", "orange"), "purple": ("紫", "purple")]), "provenanceHintCompositionColors") }
                if !colorChanges.isEmpty {
                    row(l("変えた文", "Lines changed"), counts(colorChanges.map { $0["how"].string ?? "" }, table: changes), "provenanceHintCompositionColors")
                    DisclosureGroup(l("配色が変えた文", "The lines the colors changed")) {
                        ForEach(Array(colorChanges.enumerated()), id: \.offset) { _, change in
                            Text("• " + (change["before"].string.map { $0 + " → " } ?? "") + (change["after"].array?.compactMap(\.string).joined(separator: " ") ?? "")).inkuFont(13)
                        }
                    }
                }
            }
            if let known = c["known"].array, !known.isEmpty {
                DisclosureGroup(l("文ごとの物", "The thing each sentence draws")) {
                    ForEach(Array(known.enumerated()), id: \.offset) { index, sentence in
                        let number = sentence["thing"].number ?? ""
                        let thing = things.first { $0["thing"].number == number }.map { number + display.inParentheses($0["what"].string ?? "") } ?? number
                        Text("\(index + 1). " + l("物", "thing") + " " + thing + ": " + (sentence["text"].string ?? "")).inkuFont(13)
                    }
                }
            }
        }
    }
}
